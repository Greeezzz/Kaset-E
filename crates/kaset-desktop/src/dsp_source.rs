//! Pembungkus `rodio::Source` yang menjalankan audio engine `kaset-core`
//! (normalisasi → EQ 10-band → soft-limiter) di jalur PCM.
//!
//! Parameter dibagikan lewat [`KontrolDsp`]: UI menulis, thread output rodio
//! hanya mengintip satu atomik tiap beberapa ratus frame, jadi menggeser slider
//! tidak pernah menahan callback audio. Perubahan di-ramp di dalam
//! [`Prosesor`], sehingga tidak ada klik/pop.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kaset_core::audio_dsp::{gain_normalisasi_db, AudioSettings, Prosesor, BAND};
use rodio::Source;

/// Seberapa sering (dalam frame) versi parameter diperiksa (~6 ms).
const CEK_TIAP_FRAME: u32 = 256;

#[derive(Debug, Clone, Copy)]
struct Param {
    normalisasi: bool,
    gain_eq: [f32; BAND],
    loudness_db: Option<f32>,
}

impl Param {
    fn normalisasi_db(&self) -> f32 {
        if self.normalisasi {
            gain_normalisasi_db(self.loudness_db)
        } else {
            0.0
        }
    }
}

/// Parameter audio engine yang dibagi antara UI dan thread output.
pub struct KontrolDsp {
    versi: AtomicU64,
    param: Mutex<Param>,
}

impl Default for KontrolDsp {
    fn default() -> Self {
        let awal = AudioSettings::default();
        Self {
            versi: AtomicU64::new(1),
            param: Mutex::new(Param {
                normalisasi: awal.normalisasi,
                gain_eq: awal.eq.gain_efektif(),
                loudness_db: None,
            }),
        }
    }
}

impl KontrolDsp {
    fn ubah(&self, f: impl FnOnce(&mut Param)) {
        if let Ok(mut p) = self.param.lock() {
            f(&mut p);
        }
        self.versi.fetch_add(1, Ordering::Release);
    }

    pub fn atur(&self, s: &AudioSettings) {
        self.ubah(|p| {
            p.normalisasi = s.normalisasi;
            p.gain_eq = s.eq.gain_efektif();
        });
    }

    /// Loudness lagu yang akan diputar (`None` = tidak diketahui).
    pub fn atur_loudness(&self, loudness_db: Option<f32>) {
        self.ubah(|p| p.loudness_db = loudness_db);
    }

    fn baca(&self) -> Option<([f32; BAND], f32)> {
        // `try_lock`: thread audio tidak boleh menunggu thread UI.
        self.param
            .try_lock()
            .ok()
            .map(|p| (p.gain_eq, p.normalisasi_db()))
    }
}

/// Sumber PCM `f32` yang sudah diproses.
pub struct SumberDsp<S> {
    dalam: S,
    kontrol: Arc<KontrolDsp>,
    prosesor: Prosesor,
    versi_terpakai: u64,
    channel: u16,
    hitung_frame: u32,
}

impl<S: Source<Item = f32>> SumberDsp<S> {
    pub fn baru(dalam: S, kontrol: Arc<KontrolDsp>) -> Self {
        let mut prosesor = Prosesor::baru(dalam.sample_rate(), dalam.channels());
        let versi = kontrol.versi.load(Ordering::Acquire);
        let versi_terpakai = match kontrol.baca() {
            Some((eq, norm)) => {
                prosesor.atur(eq, norm);
                // Lagu baru mulai tepat di target; ramp hanya untuk perubahan live.
                prosesor.langsung();
                versi
            }
            None => 0,
        };
        Self {
            dalam,
            kontrol,
            prosesor,
            versi_terpakai,
            channel: 0,
            hitung_frame: 0,
        }
    }

    fn awal_frame(&mut self) {
        if self.hitung_frame == 0 {
            self.prosesor
                .atur_format(self.dalam.sample_rate(), self.dalam.channels());
            let versi = self.kontrol.versi.load(Ordering::Acquire);
            if versi != self.versi_terpakai {
                if let Some((eq, norm)) = self.kontrol.baca() {
                    self.prosesor.atur(eq, norm);
                    self.versi_terpakai = versi;
                }
            }
        }
        self.hitung_frame = (self.hitung_frame + 1) % CEK_TIAP_FRAME;
        self.prosesor.maju_frame();
    }
}

impl<S: Source<Item = f32>> Iterator for SumberDsp<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let x = self.dalam.next()?;
        if self.channel == 0 {
            self.awal_frame();
        }
        let y = self.prosesor.proses_sampel(usize::from(self.channel), x);
        self.channel = (self.channel + 1) % self.dalam.channels().max(1);
        Some(y)
    }
}

impl<S: Source<Item = f32>> Source for SumberDsp<S> {
    fn current_frame_len(&self) -> Option<usize> {
        self.dalam.current_frame_len()
    }

    fn channels(&self) -> u16 {
        self.dalam.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.dalam.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.dalam.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.dalam.try_seek(pos)?;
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

    fn sumber(kontrol: &Arc<KontrolDsp>, data: Vec<f32>) -> Vec<f32> {
        SumberDsp::baru(SamplesBuffer::new(2, 48_000, data), Arc::clone(kontrol)).collect()
    }

    #[test]
    fn tanpa_efek_bit_clean() {
        let k = Arc::new(KontrolDsp::default());
        let data: Vec<f32> = (0..4_000).map(|i| (i % 101) as f32 / 101.0 - 0.5).collect();
        assert_eq!(sumber(&k, data.clone()), data);
    }

    #[test]
    fn loudness_meredam_dan_toggle_mengembalikan() {
        let k = Arc::new(KontrolDsp::default());
        k.atur_loudness(Some(6.0));
        let data = vec![0.5_f32; 4_000];
        let keluar = sumber(&k, data.clone());
        assert!((keluar[100] - 0.2506).abs() < 1e-3, "{}", keluar[100]);
        let s = AudioSettings {
            normalisasi: false,
            ..Default::default()
        };
        k.atur(&s);
        assert_eq!(sumber(&k, data.clone()), data);
    }
}
