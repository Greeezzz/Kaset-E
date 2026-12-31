//! Simpan & lanjutkan posisi putar, plus mengisi durasi lagu yang metadatanya
//! kosong.
//!
//! Posisi ditulis lewat `kaset_core::db::posisi`: tiap ~5 detik saat memutar,
//! langsung saat jeda, seek, ganti lagu, dan saat aplikasi ditutup. Saat dibuka
//! lagi lagu terakhir tampil JEDA di posisinya; audio baru dimuat setelah Play.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use gpui::Context;

use kaset_core::db::{self, posisi as catatan};

use crate::audio::PlaybackStatus;
use crate::model::TrackRow;
use crate::Root;

const JEDA_SIMPAN: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(crate) struct StatusPosisi {
    /// Titik lanjut yang belum sampai ke mesin audio: lagu sesi lalu yang masih
    /// jeda, atau yang sedang dimuat untuk dilanjutkan. Selama terisi, posisi
    /// mesin audio tidak boleh menimpa catatan.
    pub(crate) tunggu: Option<(String, u64)>,
    tertulis: Option<Tertulis>,
}

struct Tertulis {
    video_id: String,
    ms: u64,
    jeda: bool,
    kapan: Instant,
}

/// Apakah catatan perlu ditulis ulang (hemat disk saat lagu berjalan).
fn perlu_tulis(
    lama: Option<&Tertulis>,
    video_id: &str,
    ms: u64,
    jeda: bool,
    kini: Instant,
) -> bool {
    let Some(l) = lama else { return true };
    if l.video_id != video_id || l.jeda != jeda {
        return true;
    }
    if jeda {
        l.ms != ms
    } else {
        kini.saturating_duration_since(l.kapan) >= JEDA_SIMPAN
    }
}

impl Root {
    fn id_aktif(&self) -> Option<String> {
        self.selected_track.as_ref().map(|t| t.video_id.clone())
    }

    pub(crate) fn tulis_posisi(&mut self, video_id: &str, ms: u64, jeda: bool) {
        if let Err(e) = catatan::simpan(&self.state.db, video_id, ms) {
            tracing::warn!(error = %e, "gagal menyimpan posisi putar");
            return;
        }
        self.posisi.tertulis = Some(Tertulis {
            video_id: video_id.to_string(),
            ms,
            jeda,
            kapan: Instant::now(),
        });
    }

    /// Dipanggil tiap tick.
    pub(crate) fn catat_posisi(&mut self) {
        let snap = self.audio.snapshot();
        // `pindah` belum diproses = lagu aktif di UI masih lagu lama.
        if snap.generation != self.play_gen.load(Ordering::SeqCst) || snap.pindah.is_some() {
            return;
        }
        let Some(id) = self.id_aktif() else { return };
        let jeda = match snap.status {
            PlaybackStatus::Playing => {
                self.posisi.tunggu = None;
                false
            }
            PlaybackStatus::Paused if self.posisi.tunggu.is_none() => true,
            _ => return,
        };
        let lama = self.posisi.tertulis.as_ref();
        if perlu_tulis(lama, &id, snap.position_ms, jeda, Instant::now()) {
            self.tulis_posisi(&id, snap.position_ms, jeda);
        }
    }

    /// Simpan posisi terkini tanpa menunggu jadwal (jendela ditutup / keluar).
    pub(crate) fn simpan_posisi_akhir(&mut self) {
        let snap = self.audio.snapshot();
        let aktif = matches!(
            snap.status,
            PlaybackStatus::Playing | PlaybackStatus::Paused
        );
        if !aktif
            || self.posisi.tunggu.is_some()
            || snap.generation != self.play_gen.load(Ordering::SeqCst)
        {
            return;
        }
        if let Some(id) = self.id_aktif() {
            self.tulis_posisi(&id, snap.position_ms, true);
        }
    }

    /// Lagu habis secara alami: sesi berikutnya mulai dari awal.
    pub(crate) fn posisi_lagu_habis(&mut self) {
        if let Some(id) = self.id_aktif() {
            self.tulis_posisi(&id, 0, true);
        }
    }

    /// Seek. `true` bila belum ada audio di mesin, sehingga yang dipindah
    /// hanya titik lanjutnya.
    pub(crate) fn seek_posisi(&mut self, ms: u64) -> bool {
        let snap = self.audio.snapshot();
        let Some(id) = self.id_aktif() else {
            return false;
        };
        let menunggu = !matches!(snap.status, PlaybackStatus::Playing)
            && self.posisi.tunggu.as_ref().is_some_and(|(v, _)| *v == id);
        if menunggu {
            self.posisi.tunggu = Some((id.clone(), ms));
            self.audio
                .set_mulai(self.play_gen.load(Ordering::SeqCst), ms);
            self.tulis_posisi(&id, ms, true);
        } else if matches!(
            snap.status,
            PlaybackStatus::Playing | PlaybackStatus::Paused
        ) {
            let jeda = matches!(snap.status, PlaybackStatus::Paused);
            self.tulis_posisi(&id, ms, jeda);
        }
        menunggu
    }

    /// Play pada lagu yang posisinya masih menunggu, atau pulihkan lagu yang
    /// berhenti karena error/idle. `true` bila ditangani.
    pub(crate) fn lanjutkan_tertunda(&mut self, cx: &mut Context<Self>) -> bool {
        if matches!(
            self.audio_snap.status,
            PlaybackStatus::Playing | PlaybackStatus::Loading
        ) {
            return false;
        }
        let gagal_atau_idle = matches!(
            self.audio_snap.status,
            PlaybackStatus::Error(_) | PlaybackStatus::Idle
        );
        if let Some((id, ms)) = self.posisi.tunggu.clone() {
            if let Some(track) = self.selected_track.clone().filter(|t| t.video_id == id) {
                if gagal_atau_idle {
                    if let Ok(mut c) = self.prefetch.lock() {
                        let _ = c.ambil(&track.video_id, db::now_ms());
                    }
                }
                self.mulai_putar(track, ms, cx);
                return true;
            }
        }
        // Tanpa titik lanjut tapi perangkat hilang, atau berhenti karena error/idle
        // (mis. sinyal drop saat background): muat ulang lagu aktif dari awal/posisi.
        if self.audio_snap.perangkat_hilang || gagal_atau_idle {
            if let Some(track) = self.selected_track.clone() {
                if let Ok(mut c) = self.prefetch.lock() {
                    let _ = c.ambil(&track.video_id, db::now_ms());
                }
                let resume_ms =
                    catatan::posisi_aman(self.audio_snap.position_ms, track.duration_ms);
                self.mulai_putar(track, resume_ms, cx);
                return true;
            }
        }
        false
    }

    /// Mesin audio menjeda sendiri karena perangkat keluaran hilang. Simpan
    /// titik lanjut; `Play` berikutnya memuat ulang lagu dari posisi ini di
    /// perangkat bawaan yang aktif (EQ, Tape Warmth, -14 LUFS, volume ikut
    /// terpasang karena dek dibuat ulang lewat jalur putar biasa).
    pub(crate) fn saat_perangkat_hilang(&mut self, posisi_ms: u64, cx: &mut Context<Self>) {
        // Percobaan ulang yang menunggu jadwal tidak relevan lagi.
        self.ulang.batal();
        if let Some(track) = self.selected_track.clone() {
            let ms = catatan::posisi_aman(posisi_ms, track.duration_ms);
            self.tulis_posisi(&track.video_id, ms, true);
            self.posisi.tunggu = (ms > 0).then(|| (track.video_id.clone(), ms));
        }
        self.prefetch_siap_pada = None;
        self.prefetch_gen.fetch_add(1, Ordering::SeqCst);
        self.show_toast(
            self.bi(
                "Perangkat audio terputus — pemutaran dijeda. Tekan putar untuk lanjut di perangkat yang aktif.",
                "Audio device disconnected — playback paused. Press play to resume on the active device.",
            ),
            crate::model::ToastKind::Info,
        );
        cx.notify();
    }

    /// Tidak ada perangkat audio saat Play: kembalikan status JEDA di titik
    /// lanjut supaya posisi tetap terlihat dan Play bisa dicoba lagi.
    pub(crate) fn kembali_jeda_tanpa_perangkat(&mut self) {
        let Some(track) = self.selected_track.clone() else {
            return;
        };
        let ms = self
            .posisi
            .tunggu
            .as_ref()
            .filter(|(id, _)| *id == track.video_id)
            .map(|(_, ms)| *ms)
            .unwrap_or(0);
        self.audio.pulihkan_jeda(ms, track.duration_ms.unwrap_or(0));
    }

    /// Percobaan ulang putaran otomatis atau pemulihan sinyal yang gagal:
    /// resolve baru, URL tersimpan yang mungkin sudah rusak dibuang dulu,
    /// dan lanjutkan dari titik posisi terakhir bila tersimpan.
    pub(crate) fn coba_ulang_putaran(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.audio_snap.status, PlaybackStatus::Error(_)) {
            return; // pengguna sudah melakukan hal lain
        }
        let Some(track) = self.selected_track.clone() else {
            return;
        };
        if let Ok(mut c) = self.prefetch.lock() {
            let _ = c.ambil(&track.video_id, db::now_ms());
        }
        let resume_ms = self
            .posisi
            .tunggu
            .as_ref()
            .filter(|(id, _)| *id == track.video_id)
            .map(|(_, ms)| *ms)
            .unwrap_or(0);
        self.ulang.tandai_otomatis();
        self.mulai_putar(track, resume_ms, cx);
    }

    /// Durasi lagu menurut database (`None` bila kosong/`0`).
    pub(crate) fn durasi_tersimpan(&self, video_id: &str) -> Option<u64> {
        db::tracks::get_track(&self.state.db, video_id)
            .ok()
            .flatten()
            .and_then(|t| t.duration_ms)
            .filter(|&d| d > 0)
    }

    /// Saat aplikasi dibuka: tampilkan lagu terakhir, jeda di posisinya.
    pub(crate) fn pulihkan_posisi(&mut self, cx: &mut Context<Self>) {
        let (id, ms) = match catatan::muat(&self.state.db) {
            Ok(Some(c)) => c,
            Ok(None) => return,
            Err(e) => {
                tracing::warn!(error = %e, "gagal membaca posisi terakhir");
                return;
            }
        };
        // Antrean yang dipulihkan paling akurat; lagu yang diputar di luar
        // antrean (mis. dari Statistik) dibaca dari tabel `tracks`.
        let track = self
            .state
            .queue_snapshot()
            .current()
            .filter(|i| i.track.video_id == id)
            .map(|i| i.track.clone())
            .or_else(|| db::tracks::get_track(&self.state.db, &id).ok().flatten());
        let Some(track) = track else { return };
        let mut track = TrackRow::from_track(&track);
        if track.duration_ms.unwrap_or(0) == 0 {
            track.duration_ms = self.durasi_tersimpan(&id);
        }
        let ms = catatan::posisi_aman(ms, track.duration_ms);
        self.audio.pulihkan_jeda(ms, track.duration_ms.unwrap_or(0));
        self.current_index = self.tracks.iter().position(|t| t.video_id == id);
        self.selected_track = Some(track.clone());
        self.audio_snap = self.audio.snapshot();
        self.posisi.tunggu = Some((id, ms));
        if self.panel_open && self.right_now_playing {
            self.muat_lirik(&track, cx);
        }
    }

    /// Metadata tanpa durasi: pakai durasi dari resolver/decoder, lalu simpan
    /// supaya putaran berikutnya tidak `0` lagi.
    pub(crate) fn adopsi_durasi(&mut self, cx: &mut Context<Self>) {
        let snap = self.audio.snapshot();
        if snap.durasi_ms == 0
            || snap.pindah.is_some()
            || snap.generation != self.play_gen.load(Ordering::SeqCst)
            || !matches!(
                snap.status,
                PlaybackStatus::Playing | PlaybackStatus::Paused
            )
            || self.posisi.tunggu.is_some()
        {
            return;
        }
        let durasi = snap.durasi_ms;
        let Some(aktif) = self.selected_track.as_mut() else {
            return;
        };
        if aktif.duration_ms.unwrap_or(0) > 0 {
            return;
        }
        aktif.duration_ms = Some(durasi);
        let id = aktif.video_id.clone();
        if let Err(e) = db::tracks::isi_durasi(&self.state.db, &id, durasi) {
            tracing::warn!(error = %e, "gagal menyimpan durasi lagu");
        }
        for baris in self
            .tracks
            .iter_mut()
            .chain(self.queue_items.iter_mut())
            .chain(self.user_queue_items.iter_mut())
        {
            if baris.video_id == id && baris.duration_ms.unwrap_or(0) == 0 {
                baris.duration_ms = Some(durasi);
            }
        }
        self.state.with_queue(|q| q.isi_durasi(&id, durasi));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tulis_hemat_saat_memutar_dan_segera_saat_berubah() {
        let t0 = Instant::now();
        let lama = Tertulis {
            video_id: "a".into(),
            ms: 1_000,
            jeda: false,
            kapan: t0,
        };
        let d = |s| t0 + Duration::from_secs(s);
        assert!(perlu_tulis(None, "a", 0, false, t0));
        assert!(!perlu_tulis(Some(&lama), "a", 3_000, false, d(2)));
        assert!(perlu_tulis(Some(&lama), "a", 6_000, false, d(5)));
        assert!(perlu_tulis(Some(&lama), "a", 3_000, true, d(1)));
        assert!(perlu_tulis(Some(&lama), "b", 0, false, d(1)));
        let jeda = Tertulis { jeda: true, ..lama };
        assert!(!perlu_tulis(Some(&jeda), "a", 1_000, true, d(60)));
        assert!(perlu_tulis(Some(&jeda), "a", 9_000, true, d(1)));
    }
}
