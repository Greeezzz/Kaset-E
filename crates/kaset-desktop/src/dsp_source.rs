//! Dek pemutaran: sumber `rodio` yang menjalankan audio engine `kaset-core`
//! (normalisasi → EQ 10-band → soft-limiter) dan menyambung antar-lagu
//! (gapless / crossfade, v1.3.0 Batch 3).
//!
//! Semua lagu diubah ke format keluaran yang sama (stereo, laju perangkat)
//! sehingga dua lagu bisa dicampur sampel demi sampel. Normalisasi dihitung
//! **per lagu** sebelum dicampur; hasil campurannya lewat EQ + limiter.
//!
//! Parameter dibagikan lewat [`KontrolDsp`] dan [`KontrolDek`]: thread output
//! hanya mengintip atomik, jadi menggeser slider tidak pernah menahan callback
//! audio. Perubahan di-ramp di dalam [`Prosesor`], sehingga tidak ada klik/pop.

use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kaset_core::audio_dsp::{gain_lagu_linear, gain_normalisasi_db, AudioSettings, Prosesor, BAND};
use kaset_core::audio_transisi::{gain_keluar, gain_masuk};
use rodio::source::UniformSourceIterator;
use rodio::Source;

/// Jumlah kanal keluaran dek.
pub const KANAL_DEK: u16 = 2;
/// Crossfade yang tersisa lebih pendek dari ini tidak dimulai (disambung saja).
const FADE_TERPENDEK_MS: u64 = 250;
/// Seberapa sering (dalam frame) versi parameter diperiksa (~6 ms).
const CEK_TIAP_FRAME: u32 = 256;
/// Durasi micro-fade jeda/lanjut (~12 ms) untuk mencegah bunyi klik/pop.
const FADE_JEDA_MS: u64 = 12;

#[derive(Debug, Clone, Copy)]
struct Param {
    normalisasi: bool,
    gain_eq: [f32; BAND],
}

impl Param {
    fn normalisasi_db(&self, loudness_db: Option<f32>) -> f32 {
        if self.normalisasi {
            gain_normalisasi_db(loudness_db)
        } else {
            0.0
        }
    }
}

/// Tingkat sinyal stereo real-time (0.0..=1.0, skala perseptual -48..0 dB)
/// untuk VU meter di Dek Kaset, Lirik Layar Penuh, dan Floating Lyrics.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct VuLevels {
    pub left: f32,
    pub right: f32,
    pub peak_l: f32,
    pub peak_r: f32,
}

/// Konversi amplitudo linear ke 0.0..=1.0 memakai skala desibel (-48 dB .. 0 dB).
fn amp_ke_vu(amp: f32) -> f32 {
    if amp <= 1e-5 {
        return 0.0;
    }
    let db = 20.0 * amp.log10();
    ((db + 48.0) / 48.0).clamp(0.0, 1.0)
}

/// Parameter audio engine yang dibagi antara UI dan thread output.
pub struct KontrolDsp {
    versi: AtomicU64,
    jeda: AtomicBool,
    param: Mutex<Param>,
    vu_l: AtomicU32,
    vu_r: AtomicU32,
    peak_l: AtomicU32,
    peak_r: AtomicU32,
}

impl Default for KontrolDsp {
    fn default() -> Self {
        let awal = AudioSettings::default();
        Self {
            versi: AtomicU64::new(1),
            jeda: AtomicBool::new(false),
            param: Mutex::new(Param {
                normalisasi: awal.normalisasi,
                gain_eq: awal.eq.gain_efektif(),
            }),
            vu_l: AtomicU32::new(0.0f32.to_bits()),
            vu_r: AtomicU32::new(0.0f32.to_bits()),
            peak_l: AtomicU32::new(0.0f32.to_bits()),
            peak_r: AtomicU32::new(0.0f32.to_bits()),
        }
    }
}

impl KontrolDsp {
    pub fn atur(&self, s: &AudioSettings) {
        if let Ok(mut p) = self.param.lock() {
            p.normalisasi = s.normalisasi;
            p.gain_eq = s.eq.gain_efektif();
        }
        self.versi.fetch_add(1, Ordering::Release);
    }

    /// Ubah status jeda langsung (lock-free) agar callback audio bereaksi instan.
    pub fn atur_jeda(&self, jeda: bool) {
        self.jeda.store(jeda, Ordering::Release);
    }

    /// Apakah keluaran dek sedang dijeda secara real-time.
    pub fn dijeda(&self) -> bool {
        self.jeda.load(Ordering::Acquire)
    }

    /// Baca level VU stereo terakhir secara lock-free (aman dipanggil 30 fps dari UI).
    pub fn vu_levels(&self) -> VuLevels {
        VuLevels {
            left: f32::from_bits(self.vu_l.load(Ordering::Relaxed)).clamp(0.0, 1.0),
            right: f32::from_bits(self.vu_r.load(Ordering::Relaxed)).clamp(0.0, 1.0),
            peak_l: f32::from_bits(self.peak_l.load(Ordering::Relaxed)).clamp(0.0, 1.0),
            peak_r: f32::from_bits(self.peak_r.load(Ordering::Relaxed)).clamp(0.0, 1.0),
        }
    }

    /// Nolkan bacaan VU (saat stop atau sumber habis).
    pub fn reset_vu(&self) {
        let nol = 0.0f32.to_bits();
        self.vu_l.store(nol, Ordering::Relaxed);
        self.vu_r.store(nol, Ordering::Relaxed);
        self.peak_l.store(nol, Ordering::Relaxed);
        self.peak_r.store(nol, Ordering::Relaxed);
    }

    fn simpan_vu(&self, lv: VuLevels) {
        self.vu_l.store(lv.left.to_bits(), Ordering::Relaxed);
        self.vu_r.store(lv.right.to_bits(), Ordering::Relaxed);
        self.peak_l.store(lv.peak_l.to_bits(), Ordering::Relaxed);
        self.peak_r.store(lv.peak_r.to_bits(), Ordering::Relaxed);
    }

    fn baca(&self) -> Option<Param> {
        // `try_lock`: thread audio tidak boleh menunggu thread UI.
        self.param.try_lock().ok().map(|p| *p)
    }
}

/// Sumber PCM `f32` apa adanya, sebelum diubah ke format dek.
pub type SumberMentah = Box<dyn Source<Item = f32> + Send>;

/// Menyembunyikan batas paket decoder: format satu lagu tidak berubah, dan
/// konverter `rodio` tidak boleh mengira lagunya habis di ujung paket.
struct FormatTetap(SumberMentah);

impl Iterator for FormatTetap {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        self.0.next()
    }
}

impl Source for FormatTetap {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        self.0.channels().max(1)
    }

    fn sample_rate(&self) -> u32 {
        self.0.sample_rate().max(1)
    }

    fn total_duration(&self) -> Option<Duration> {
        self.0.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.0.try_seek(pos)
    }
}

/// Satu lagu yang siap masuk dek.
pub struct Trek {
    sumber: UniformSourceIterator<FormatTetap, f32>,
    loudness_db: Option<f32>,
    /// Panjang lagu dalam frame keluaran (`0` = tidak diketahui).
    durasi_frame: u64,
    token: u64,
    /// Menahan sumber daya pendukung (file temporer) selama lagu dipakai.
    _jaga: Option<Box<dyn Any + Send>>,
}

impl Trek {
    pub fn baru(
        sumber: SumberMentah,
        laju: u32,
        loudness_db: Option<f32>,
        durasi_ms: u64,
        token: u64,
        jaga: Option<Box<dyn Any + Send>>,
    ) -> Self {
        Self {
            sumber: UniformSourceIterator::new(FormatTetap(sumber), KANAL_DEK, laju),
            loudness_db,
            durasi_frame: ms_ke_frame(durasi_ms, laju),
            token,
            _jaga: jaga,
        }
    }
}

fn ms_ke_frame(ms: u64, laju: u32) -> u64 {
    ms.saturating_mul(u64::from(laju)) / 1_000
}

impl Trek {
    /// Durasi yang dipakai dek (`0` = tidak diketahui).
    pub fn durasi_ms(&self, laju: u32) -> u64 {
        self.durasi_frame.saturating_mul(1_000) / u64::from(laju.max(1))
    }
}

/// Kendali satu dek dari thread audio engine.
#[derive(Default)]
pub struct KontrolDek {
    berikut: Mutex<Option<Trek>>,
    ada_berikut: AtomicBool,
    fade_ms: AtomicU64,
    batal_ekor: AtomicBool,
    posisi_frame: AtomicU64,
    /// Token lagu yang baru naik ke depan (`0` = tidak ada).
    pindah: AtomicU64,
    sedang_fade: AtomicBool,
}

impl KontrolDek {
    /// Titipkan lagu berikutnya; disambung saat lagu aktif habis.
    pub fn siapkan(&self, trek: Trek) {
        if let Ok(mut b) = self.berikut.lock() {
            *b = Some(trek);
            self.ada_berikut.store(true, Ordering::Release);
        }
    }

    /// Lepas lagu titipan (antrean berubah / mode dimatikan).
    pub fn batal_siapkan(&self) {
        if let Ok(mut b) = self.berikut.lock() {
            *b = None;
            self.ada_berikut.store(false, Ordering::Release);
        }
    }

    /// Durasi crossfade untuk sambungan berikutnya (`0` = gapless).
    pub fn atur_fade(&self, ms: u64) {
        self.fade_ms.store(ms, Ordering::Release);
    }

    /// Putus sisa lagu lama (jeda di tengah crossfade).
    pub fn batalkan_ekor(&self) {
        if self.sedang_fade() {
            self.batal_ekor.store(true, Ordering::Release);
        }
    }

    pub fn sedang_fade(&self) -> bool {
        self.sedang_fade.load(Ordering::Acquire)
    }

    pub fn posisi_ms(&self, laju: u32) -> u64 {
        self.posisi_frame
            .load(Ordering::Relaxed)
            .saturating_mul(1_000)
            / u64::from(laju.max(1))
    }

    /// Token lagu yang baru mengambil alih; hanya dilaporkan sekali.
    pub fn ambil_pindah(&self) -> Option<u64> {
        Some(self.pindah.swap(0, Ordering::AcqRel)).filter(|t| *t != 0)
    }
}

/// Sumber yang diumpankan ke `Sink`: lagu aktif + sisa lagu lama saat crossfade.
pub struct SumberDek {
    kini: Trek,
    ekor: Option<Trek>,
    dek: Arc<KontrolDek>,
    kontrol: Arc<KontrolDsp>,
    prosesor: Prosesor,
    param: Param,
    versi_terpakai: u64,
    laju: u32,
    channel: u16,
    hitung_frame: u32,
    posisi: u64,
    fade_jalan: u64,
    fade_total: u64,
    gain_baru: f32,
    gain_lama: f32,
    /// Gain lagu lama relatif terhadap lagu baru (acuan [`Prosesor`]).
    rasio_ekor: f32,
    /// Pengali micro-fade jeda/lanjut (1.0 = bunyi penuh, 0.0 = hening).
    fade_jeda: f32,
    /// Besar langkah micro-fade per frame (~12 ms).
    langkah_jeda: f32,
    /// Frame saat ini hening penuh karena dijeda (kanal 1 ikut hening tanpa maju).
    sedang_hening_jeda: bool,
    // Akumulator & amplop VU meter stereo (lock-free, update tiap CEK_TIAP_FRAME).
    vu_sum_l: f32,
    vu_sum_r: f32,
    vu_max_l: f32,
    vu_max_r: f32,
    vu_frames: u32,
    vu_env_l: f32,
    vu_env_r: f32,
    vu_peak_l: f32,
    vu_peak_r: f32,
    vu_hold_l: u32,
    vu_hold_r: u32,
    vu_idle_frames: u32,
}

impl SumberDek {
    pub fn baru(kini: Trek, laju: u32, dek: Arc<KontrolDek>, kontrol: Arc<KontrolDsp>) -> Self {
        let versi = kontrol.versi.load(Ordering::Acquire);
        let (param, versi_terpakai) = match kontrol.baca() {
            Some(p) => (p, versi),
            None => (
                Param {
                    normalisasi: true,
                    gain_eq: [0.0; BAND],
                },
                0,
            ),
        };
        let fade_awal = if kontrol.dijeda() { 0.0 } else { 1.0 };
        let frame_fade = ms_ke_frame(FADE_JEDA_MS, laju).max(1) as f32;
        let mut dek_baru = Self {
            kini,
            ekor: None,
            dek,
            kontrol,
            prosesor: Prosesor::baru(laju, KANAL_DEK),
            param,
            versi_terpakai,
            laju,
            channel: 0,
            hitung_frame: 0,
            posisi: 0,
            fade_jalan: 0,
            fade_total: 0,
            gain_baru: 1.0,
            gain_lama: 0.0,
            rasio_ekor: 1.0,
            fade_jeda: fade_awal,
            langkah_jeda: 1.0 / frame_fade,
            sedang_hening_jeda: fade_awal <= 0.0,
            vu_sum_l: 0.0,
            vu_sum_r: 0.0,
            vu_max_l: 0.0,
            vu_max_r: 0.0,
            vu_frames: 0,
            vu_env_l: 0.0,
            vu_env_r: 0.0,
            vu_peak_l: 0.0,
            vu_peak_r: 0.0,
            vu_hold_l: 0,
            vu_hold_r: 0,
            vu_idle_frames: 0,
        };
        // Lagu baru mulai tepat di target; ramp hanya untuk perubahan live.
        dek_baru.terapkan(true);
        dek_baru
    }

    fn terapkan(&mut self, lompat: bool) {
        let norm = self.param.normalisasi_db(self.kini.loudness_db);
        self.prosesor.atur(self.param.gain_eq, norm);
        if lompat {
            self.prosesor.langsung();
        }
        if let Some(ekor) = &self.ekor {
            let lama = self.param.normalisasi_db(ekor.loudness_db);
            let eq = &self.param.gain_eq;
            self.rasio_ekor =
                gain_lagu_linear(eq, lama, self.laju) / gain_lagu_linear(eq, norm, self.laju);
        }
    }

    fn akhiri_fade(&mut self) {
        if self.ekor.take().is_some() {
            self.prosesor.jaga_puncak(false);
            self.dek.sedang_fade.store(false, Ordering::Release);
        }
        self.gain_baru = 1.0;
    }

    fn ambil_berikut(&mut self) -> Option<Trek> {
        let mut b = self.dek.berikut.lock().ok()?;
        self.dek.ada_berikut.store(false, Ordering::Release);
        b.take()
    }

    /// Lagu `trek` jadi lagu aktif; kembalikan lagu lama.
    fn naikkan(&mut self, trek: Trek) -> Trek {
        let token = trek.token;
        let lama = std::mem::replace(&mut self.kini, trek);
        self.posisi = 0;
        self.dek.posisi_frame.store(0, Ordering::Relaxed);
        self.dek.pindah.store(token, Ordering::Release);
        lama
    }

    /// Sambung tanpa jeda saat lagu aktif habis.
    fn sambung(&mut self) -> bool {
        self.akhiri_fade();
        let Some(trek) = self.ambil_berikut() else {
            return false;
        };
        let _ = self.naikkan(trek);
        self.terapkan(true);
        true
    }

    /// Mulai crossfade bila sisa lagu aktif sudah masuk jendelanya.
    fn periksa_crossfade(&mut self) {
        if self.ekor.is_some() || !self.dek.ada_berikut.load(Ordering::Acquire) {
            return;
        }
        let fade = ms_ke_frame(self.dek.fade_ms.load(Ordering::Acquire), self.laju);
        if fade == 0 || self.kini.durasi_frame == 0 {
            return;
        }
        let sisa = self.kini.durasi_frame.saturating_sub(self.posisi);
        if sisa > fade || sisa < ms_ke_frame(FADE_TERPENDEK_MS, self.laju) {
            return;
        }
        let Some(trek) = self.ambil_berikut() else {
            return;
        };
        let lama = self.naikkan(trek);
        self.ekor = Some(lama);
        self.fade_jalan = 0;
        self.fade_total = sisa.max(1);
        self.gain_baru = 0.0;
        self.prosesor.jaga_puncak(true);
        self.dek.sedang_fade.store(true, Ordering::Release);
        self.terapkan(true);
    }

    /// Perbarui bacaan VU atomik dari blok sampel stereo (~5 ms per blok).
    fn flush_vu(&mut self) {
        let n = self.vu_frames.max(1) as f32;
        let rms_l = (self.vu_sum_l / n).sqrt();
        let rms_r = (self.vu_sum_r / n).sqrt();
        let target_l = amp_ke_vu(rms_l);
        let target_r = amp_ke_vu(rms_r);
        let p_target_l = amp_ke_vu(self.vu_max_l);
        let p_target_r = amp_ke_vu(self.vu_max_r);

        // Fast attack, smooth ballistic decay (menyerupai VU meter analog/LED).
        let smooth = |cur: f32, tgt: f32| {
            let alpha = if tgt > cur { 0.62 } else { 0.16 };
            let v = cur + (tgt - cur) * alpha;
            if v < 0.002 {
                0.0
            } else {
                v
            }
        };
        self.vu_env_l = smooth(self.vu_env_l, target_l);
        self.vu_env_r = smooth(self.vu_env_r, target_r);

        // Peak-hold (~60 blok ≈ 320 ms di 48 kHz) lalu turun perlahan.
        let update_peak = |cur: &mut f32, hold: &mut u32, tgt: f32| {
            if tgt >= *cur {
                *cur = tgt;
                *hold = 60;
            } else if *hold > 0 {
                *hold -= 1;
            } else {
                *cur = (*cur - 0.018).max(0.0);
            }
        };
        update_peak(&mut self.vu_peak_l, &mut self.vu_hold_l, p_target_l);
        update_peak(&mut self.vu_peak_r, &mut self.vu_hold_r, p_target_r);

        self.kontrol.simpan_vu(VuLevels {
            left: self.vu_env_l,
            right: self.vu_env_r,
            peak_l: self.vu_peak_l,
            peak_r: self.vu_peak_r,
        });

        self.vu_sum_l = 0.0;
        self.vu_sum_r = 0.0;
        self.vu_max_l = 0.0;
        self.vu_max_r = 0.0;
        self.vu_frames = 0;
    }

    fn awal_frame(&mut self) {
        if self.dek.batal_ekor.swap(false, Ordering::AcqRel) {
            self.akhiri_fade();
        }
        if self.hitung_frame == 0 {
            let versi = self.kontrol.versi.load(Ordering::Acquire);
            if versi != self.versi_terpakai {
                if let Some(p) = self.kontrol.baca() {
                    self.param = p;
                    self.versi_terpakai = versi;
                    self.terapkan(false);
                }
            }
        }
        self.hitung_frame = (self.hitung_frame + 1) % CEK_TIAP_FRAME;
        self.periksa_crossfade();
        if self.ekor.is_some() {
            let t = self.fade_jalan as f32 / self.fade_total.max(1) as f32;
            self.gain_baru = gain_masuk(t);
            self.gain_lama = gain_keluar(t) * self.rasio_ekor;
            self.fade_jalan += 1;
            if self.fade_jalan > self.fade_total {
                self.akhiri_fade();
            }
        }
        self.prosesor.maju_frame();
        self.posisi += 1;
        self.dek.posisi_frame.store(self.posisi, Ordering::Relaxed);
    }
}

impl Iterator for SumberDek {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.channel == 0 {
            let jeda = self.kontrol.dijeda();
            if jeda && self.fade_jeda <= 0.0 {
                self.sedang_hening_jeda = true;
                self.vu_idle_frames += 1;
                if self.vu_idle_frames >= CEK_TIAP_FRAME {
                    self.vu_idle_frames = 0;
                    if self.vu_env_l > 0.0
                        || self.vu_env_r > 0.0
                        || self.vu_peak_l > 0.0
                        || self.vu_peak_r > 0.0
                    {
                        self.vu_frames = CEK_TIAP_FRAME;
                        self.flush_vu();
                    }
                }
                self.channel = (self.channel + 1) % KANAL_DEK;
                return Some(0.0);
            }
            self.vu_idle_frames = 0;
            self.sedang_hening_jeda = false;
            if jeda {
                self.fade_jeda = (self.fade_jeda - self.langkah_jeda).max(0.0);
            } else if self.fade_jeda < 1.0 {
                self.fade_jeda = (self.fade_jeda + self.langkah_jeda).min(1.0);
            }
            self.awal_frame();
        } else if self.sedang_hening_jeda {
            self.channel = (self.channel + 1) % KANAL_DEK;
            return Some(0.0);
        }
        let mut x = match self.kini.sumber.next() {
            Some(x) => x,
            // Frame terpotong di ujung lagu: genapi dengan hening.
            None if self.channel != 0 => 0.0,
            None => {
                if !self.sambung() {
                    self.kontrol.reset_vu();
                    return None;
                }
                self.awal_frame();
                match self.kini.sumber.next() {
                    Some(v) => v,
                    None => {
                        self.kontrol.reset_vu();
                        return None;
                    }
                }
            }
        };
        if let Some(ekor) = self.ekor.as_mut() {
            x = x * self.gain_baru + ekor.sumber.next().unwrap_or(0.0) * self.gain_lama;
        }
        let y = self.prosesor.proses_sampel(usize::from(self.channel), x) * self.fade_jeda;
        let abs_y = y.abs();
        if self.channel == 0 {
            self.vu_sum_l += y * y;
            if abs_y > self.vu_max_l {
                self.vu_max_l = abs_y;
            }
        } else {
            self.vu_sum_r += y * y;
            if abs_y > self.vu_max_r {
                self.vu_max_r = abs_y;
            }
            self.vu_frames += 1;
            if self.vu_frames >= CEK_TIAP_FRAME {
                self.flush_vu();
            }
        }
        self.channel = (self.channel + 1) % KANAL_DEK;
        Some(y)
    }
}

impl Source for SumberDek {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        KANAL_DEK
    }

    fn sample_rate(&self) -> u32 {
        self.laju
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.kini.sumber.try_seek(pos)?;
        // Seek selalu membatalkan transisi yang sedang berjalan.
        self.akhiri_fade();
        self.posisi = ms_ke_frame(pos.as_millis() as u64, self.laju);
        self.dek.posisi_frame.store(self.posisi, Ordering::Relaxed);
        self.prosesor.reset_state();
        self.channel = 0;
        self.hitung_frame = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::buffer::SamplesBuffer;

    const LAJU: u32 = 48_000;

    fn trek(data: Vec<f32>, loudness: Option<f32>, token: u64) -> Trek {
        let ms = data.len() as u64 / 2 * 1_000 / u64::from(LAJU);
        Trek::baru(
            Box::new(SamplesBuffer::new(2, LAJU, data)),
            LAJU,
            loudness,
            ms,
            token,
            None,
        )
    }

    fn dek(kontrol: &Arc<KontrolDsp>, t: Trek) -> (SumberDek, Arc<KontrolDek>) {
        let k = Arc::new(KontrolDek::default());
        (
            SumberDek::baru(t, LAJU, Arc::clone(&k), Arc::clone(kontrol)),
            k,
        )
    }

    fn sumber(kontrol: &Arc<KontrolDsp>, data: Vec<f32>, loudness: Option<f32>) -> Vec<f32> {
        dek(kontrol, trek(data, loudness, 1)).0.collect()
    }

    fn tanpa_normalisasi() -> Arc<KontrolDsp> {
        let k = Arc::new(KontrolDsp::default());
        k.atur(&AudioSettings {
            normalisasi: false,
            ..Default::default()
        });
        k
    }

    fn pola(n: usize) -> Vec<f32> {
        (0..n).map(|i| (i % 101) as f32 / 101.0 - 0.5).collect()
    }

    #[test]
    fn tanpa_efek_bit_clean() {
        let k = Arc::new(KontrolDsp::default());
        let data = pola(4_000);
        assert_eq!(sumber(&k, data.clone(), None), data);
    }

    #[test]
    fn loudness_meredam_dan_toggle_mengembalikan() {
        let k = Arc::new(KontrolDsp::default());
        let data = vec![0.5_f32; 4_000];
        let keluar = sumber(&k, data.clone(), Some(6.0));
        assert!((keluar[100] - 0.2506).abs() < 1e-3, "{}", keluar[100]);
        let mati = tanpa_normalisasi();
        assert_eq!(sumber(&mati, data.clone(), Some(6.0)), data);
    }

    #[test]
    fn gapless_menyambung_tanpa_sampel_hilang() {
        let k = Arc::new(KontrolDsp::default());
        let (a, b) = (pola(4_000), vec![0.25_f32; 3_000]);
        let (d, kendali) = dek(&k, trek(a.clone(), None, 1));
        kendali.siapkan(trek(b.clone(), None, 2));
        let keluar: Vec<f32> = d.collect();
        assert_eq!(keluar.len(), a.len() + b.len());
        assert_eq!(&keluar[..a.len()], a.as_slice());
        assert_eq!(&keluar[a.len()..], b.as_slice());
        assert_eq!(kendali.ambil_pindah(), Some(2));
        assert_eq!(kendali.ambil_pindah(), None);
    }

    #[test]
    fn gapless_berganti_gain_tepat_di_batas() {
        let k = Arc::new(KontrolDsp::default());
        let (d, kendali) = dek(&k, trek(vec![0.5; 2_000], Some(6.0), 1));
        kendali.siapkan(trek(vec![0.5; 2_000], Some(0.0), 2));
        let keluar: Vec<f32> = d.collect();
        assert!((keluar[1_999] - 0.2506).abs() < 1e-3);
        assert!((keluar[2_000] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn crossfade_equal_power_dan_posisi_lagu_baru() {
        let k = tanpa_normalisasi();
        // 1 dtk + 1 dtk, fade 500 ms → total 1,5 dtk.
        let (d, kendali) = dek(&k, trek(vec![0.4; 96_000], None, 1));
        kendali.atur_fade(500);
        kendali.siapkan(trek(vec![0.4; 96_000], None, 2));
        let keluar: Vec<f32> = d.collect();
        assert_eq!(keluar.len(), 96_000 + 96_000 - 48_000);
        assert!((keluar[40_000] - 0.4).abs() < 1e-6);
        // Tengah fade: dua sinyal identik × cos45° + sin45°.
        let tengah = 48_000 + 24_000;
        assert!((keluar[tengah] - 0.4 * std::f32::consts::SQRT_2).abs() < 1e-3);
        assert!((keluar[120_000] - 0.4).abs() < 1e-6);
        assert!(
            keluar.windows(3).all(|w| (w[2] - w[0]).abs() < 1e-3),
            "tidak boleh ada lompatan"
        );
        assert_eq!(kendali.ambil_pindah(), Some(2));
        assert_eq!(kendali.posisi_ms(LAJU), 1_000);
        assert!(!kendali.sedang_fade());
    }

    #[test]
    fn crossfade_dua_lagu_penuh_tidak_clipping() {
        let k = tanpa_normalisasi();
        let (d, kendali) = dek(&k, trek(vec![0.99; 96_000], None, 1));
        kendali.atur_fade(500);
        kendali.siapkan(trek(vec![0.99; 96_000], None, 2));
        assert!(d.into_iter().all(|x| x.abs() <= 1.0));
    }

    #[test]
    fn jeda_di_tengah_fade_memutus_lagu_lama() {
        let k = tanpa_normalisasi();
        let (mut d, kendali) = dek(&k, trek(vec![0.4; 96_000], None, 1));
        kendali.atur_fade(500);
        kendali.siapkan(trek(vec![0.1; 96_000], None, 2));
        for _ in 0..60_000 {
            d.next();
        }
        assert!(kendali.sedang_fade());
        kendali.batalkan_ekor();
        let x = d.next().unwrap();
        assert!((x - 0.1).abs() < 1e-6, "{x}");
        assert!(!kendali.sedang_fade());
    }

    #[test]
    fn titipan_dibatalkan_berarti_lagu_habis_biasa() {
        let k = Arc::new(KontrolDsp::default());
        let (d, kendali) = dek(&k, trek(pola(2_000), None, 1));
        kendali.siapkan(trek(pola(2_000), None, 2));
        kendali.batal_siapkan();
        assert_eq!(d.into_iter().count(), 2_000);
        assert_eq!(kendali.ambil_pindah(), None);
    }

    #[test]
    fn laju_berbeda_diubah_ke_format_dek() {
        let k = Arc::new(KontrolDsp::default());
        let mono = Trek::baru(
            Box::new(SamplesBuffer::new(1, 24_000, vec![0.3_f32; 2_400])),
            LAJU,
            None,
            100,
            1,
            None,
        );
        let n = dek(&k, mono).0.count() as i64;
        assert!((n - 9_600).abs() < 16, "{n}");
    }

    #[test]
    fn jeda_instan_micro_fade_hening_tanpa_melompat_posisi() {
        let kontrol = Arc::new(KontrolDsp::default());
        kontrol.atur(&AudioSettings {
            normalisasi: false,
            ..Default::default()
        });
        // 2 detik sinyal DC 0.5 stereo @ 48 kHz.
        let total_frames = LAJU as usize * 2;
        let data = vec![0.5_f32; total_frames * 2];
        let (mut s, k) = dek(&kontrol, trek(data, None, 1));

        // Putar 100 ms pertama.
        let awal_sampel = (LAJU as usize / 10) * 2;
        let mut putar = Vec::with_capacity(awal_sampel);
        for _ in 0..awal_sampel {
            putar.push(s.next().unwrap());
        }
        assert!(putar.last().copied().unwrap_or(0.0).abs() > 0.1);

        // Tekan jeda: harus turun halus ke 0.0 dalam ~12 ms (576 frame = 1152 sampel).
        kontrol.atur_jeda(true);
        let fade_sampel = ((LAJU as usize * FADE_JEDA_MS as usize / 1000) + 4) * 2;
        let mut ekor = Vec::with_capacity(fade_sampel);
        for _ in 0..fade_sampel {
            ekor.push(s.next().unwrap());
        }
        assert_eq!(ekor.last().copied(), Some(0.0));
        let pos_saat_jeda = k.posisi_ms(LAJU);

        // Selama dijeda 1 detik penuh, keluaran mutlak 0.0 dan posisi TIDAK maju.
        for _ in 0..(LAJU as usize * 2) {
            assert_eq!(s.next(), Some(0.0));
        }
        assert_eq!(k.posisi_ms(LAJU), pos_saat_jeda);

        // Resume: langsung kembali berbunyi halus dari posisi yang sama (tidak loncat).
        kontrol.atur_jeda(false);
        let mut lanjut = Vec::with_capacity(fade_sampel);
        for _ in 0..fade_sampel {
            lanjut.push(s.next().unwrap());
        }
        assert!(lanjut.last().copied().unwrap_or(0.0).abs() > 0.1);
        let pos_setelah_lanjut = k.posisi_ms(LAJU);
        assert!(
            pos_setelah_lanjut.saturating_sub(pos_saat_jeda) <= FADE_JEDA_MS + 5,
            "posisi meloncat saat resume: sebelum={pos_saat_jeda}ms sesudah={pos_setelah_lanjut}ms"
        );
    }

    #[test]
    fn vu_meter_merespons_stereo_dan_meluruh_saat_jeda() {
        let kontrol = tanpa_normalisasi();
        // Sinyal stereo asimetris: L = 0.6, R = 0.15 selama 2 detik.
        let frames = LAJU as usize * 2;
        let mut data = Vec::with_capacity(frames * 2);
        for _ in 0..frames {
            data.push(0.6_f32);
            data.push(0.15_f32);
        }
        let (mut s, _k) = dek(&kontrol, trek(data, None, 1));

        // Putar ~100 ms (4800 frame = 9600 sampel).
        for _ in 0..9_600 {
            s.next().unwrap();
        }
        let aktif = kontrol.vu_levels();
        assert!(aktif.left > 0.7, "VU L terlalu kecil: {}", aktif.left);
        assert!(aktif.right > 0.4, "VU R terlalu kecil: {}", aktif.right);
        assert!(
            aktif.left > aktif.right + 0.1,
            "VU stereo harus bedakan L ({}) vs R ({})",
            aktif.left,
            aktif.right
        );
        assert!(aktif.peak_l >= aktif.left - 0.05);

        // Jeda selama 1 detik -> VU harus meluruh ke 0.0.
        kontrol.atur_jeda(true);
        for _ in 0..(LAJU as usize * 2) {
            s.next().unwrap();
        }
        let hening = kontrol.vu_levels();
        assert!(hening.left < 0.01, "VU L tidak meluruh: {}", hening.left);
        assert!(hening.right < 0.01, "VU R tidak meluruh: {}", hening.right);
        assert!(
            hening.peak_l < 0.05,
            "Peak L tidak meluruh: {}",
            hening.peak_l
        );
    }
}
