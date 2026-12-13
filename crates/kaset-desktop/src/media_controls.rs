//! Windows SMTC (System Media Transport Controls): overlay media, taskbar,
//! dan tombol media keyboard (v1.3.0 Batch 3).
//!
//! Bagian murni (pemetaan perintah, kapan perlu mengirim pembaruan) berlaku di
//! semua OS dan diuji di sana; [`Sesi`] hanya nyata di Windows dan dijalankan
//! oleh thread `kaset-os` (`os_integration`), yang memiliki HWND + pompa pesan.

// Di luar Windows tidak ada pemanggil produksi (hanya test).
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use std::time::{Duration, Instant};

use souvlaki::{MediaControlEvent, SeekDirection};

use crate::os_integration::{OsEvent, OsPlayback};

/// Langkah seek untuk tombol maju/mundur tanpa besaran.
const LANGKAH_SEEK_MS: i64 = 10_000;
/// Selama berputar, posisi timeline disegarkan paling sering sekali per ini
/// (Windows menginterpolasi di antaranya).
const SEGARKAN_POSISI: Duration = Duration::from_secs(5);
/// Selisih dari posisi perkiraan yang dianggap seek dan dikirim segera.
const LOMPAT_MS: u64 = 2_000;

/// Perintah dari OS → perintah aplikasi.
pub(crate) fn perintah(ev: &MediaControlEvent) -> Option<OsEvent> {
    use MediaControlEvent as M;
    let arah = |a: &SeekDirection, ms: i64| match a {
        SeekDirection::Forward => ms,
        SeekDirection::Backward => -ms,
    };
    match ev {
        M::Play => Some(OsEvent::Play),
        M::Pause => Some(OsEvent::Pause),
        M::Toggle => Some(OsEvent::PlayPause),
        M::Next => Some(OsEvent::Next),
        M::Previous => Some(OsEvent::Previous),
        M::Stop => Some(OsEvent::Stop),
        M::Raise => Some(OsEvent::ShowWindow),
        M::Quit => Some(OsEvent::Quit),
        M::Seek(a) => Some(OsEvent::Geser(arah(a, LANGKAH_SEEK_MS))),
        M::SeekBy(a, d) => Some(OsEvent::Geser(arah(
            a,
            d.as_millis().min(i64::MAX as u128) as i64,
        ))),
        M::SetPosition(p) => Some(OsEvent::SeekKe(p.0.as_millis().min(i64::MAX as u128) as i64)),
        M::SetVolume(_) | M::OpenUri(_) => None,
    }
}

/// URL thumbnail cadangan (dimuat OS sendiri, tanpa menahan aplikasi).
pub(crate) fn cover_daring(video_id: &str) -> Option<String> {
    (!video_id.is_empty()).then(|| format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg"))
}

/// URL berkas lokal untuk souvlaki di Windows: `file://` + path **apa adanya**
/// (souvlaki membuang awalan itu lalu membuka sisanya sebagai path Windows,
/// jadi `file:///C:/…` justru gagal).
pub(crate) fn cover_lokal(path: &std::path::Path) -> String {
    format!("file://{}", path.display())
}

/// Identitas pembaruan: berubah berarti harus dikirim.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Kunci {
    pub judul: String,
    pub artis: String,
    pub album: String,
    pub durasi_ms: Option<u64>,
    pub playback: OsPlayback,
}

/// Pembatas laju: kirim saat lagu/status berubah, saat posisi melompat (seek),
/// atau berkala selama berputar.
#[derive(Debug, Default)]
pub(crate) struct Pelacak {
    terakhir: Option<(Kunci, u64, Instant)>,
}

impl Pelacak {
    pub(crate) fn perlu_kirim(&mut self, kunci: &Kunci, posisi_ms: u64, kini: Instant) -> bool {
        let kirim = match &self.terakhir {
            None => true,
            Some((lama, pos, saat)) => {
                let lewat = kini.saturating_duration_since(*saat);
                let berputar = kunci.playback == OsPlayback::Playing;
                let perkiraan = if berputar {
                    pos.saturating_add(lewat.as_millis() as u64)
                } else {
                    *pos
                };
                lama != kunci
                    || posisi_ms.abs_diff(perkiraan) > LOMPAT_MS
                    || (berputar && lewat >= SEGARKAN_POSISI)
            }
        };
        if kirim {
            self.terakhir = Some((kunci.clone(), posisi_ms, kini));
        }
        kirim
    }
}

#[cfg(target_os = "windows")]
mod sesi {
    use std::ffi::c_void;
    use std::sync::mpsc::Sender;
    use std::time::Duration;

    use souvlaki::{MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};

    use crate::os_integration::{OsEvent, OsPlayback, OsUpdate};

    /// (judul, artis, album, durasi, cover).
    type Sidik = (String, String, String, Option<u64>, Option<String>);

    /// Sesi SMTC yang terikat ke satu HWND.
    pub(crate) struct Sesi {
        kontrol: MediaControls,
        /// Metadata terakhir; posisi saja yang berubah tidak perlu memuat cover lagi.
        terpasang: Option<Sidik>,
    }

    impl Sesi {
        pub(crate) fn baru(hwnd: *mut c_void, tx: Sender<OsEvent>) -> Option<Self> {
            let mut kontrol = match MediaControls::new(PlatformConfig {
                display_name: "Kaset",
                dbus_name: "kaset",
                hwnd: Some(hwnd),
            }) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!(error = %e, "SMTC tidak tersedia — media keys tetap via tray");
                    return None;
                }
            };
            if let Err(e) = kontrol.attach(move |ev| {
                if let Some(p) = super::perintah(&ev) {
                    let _ = tx.send(p);
                }
            }) {
                tracing::warn!(error = %e, "SMTC attach gagal");
            }
            Some(Self {
                kontrol,
                terpasang: None,
            })
        }

        pub(crate) fn terapkan(&mut self, u: &OsUpdate) {
            let meta = (
                u.title.clone(),
                u.artist.clone(),
                u.album.clone(),
                u.duration_ms,
                u.cover_path.clone().or_else(|| u.cover_url.clone()),
            );
            if self.terpasang.as_ref() != Some(&meta) {
                self.pasang_metadata(u);
                self.terpasang = Some(meta);
            }
            let progress = Some(MediaPosition(Duration::from_millis(u.position_ms)));
            let playback = match u.playback {
                OsPlayback::Playing => MediaPlayback::Playing { progress },
                OsPlayback::Paused => MediaPlayback::Paused { progress },
                OsPlayback::Stopped => MediaPlayback::Stopped,
            };
            if let Err(e) = self.kontrol.set_playback(playback) {
                tracing::debug!(error = %e, "SMTC: status gagal diperbarui");
            }
        }

        /// Teks dipasang dulu **tanpa** cover: kalau cover gagal dimuat,
        /// souvlaki berhenti di tengah jalan dan judul tidak ikut diperbarui.
        fn pasang_metadata(&mut self, u: &OsUpdate) {
            let dasar = |cover| MediaMetadata {
                title: Some(&u.title),
                artist: Some(&u.artist),
                album: Some(&u.album),
                cover_url: cover,
                duration: u.duration_ms.map(Duration::from_millis),
            };
            if let Err(e) = self.kontrol.set_metadata(dasar(None)) {
                tracing::warn!(error = %e, "SMTC: metadata gagal diperbarui");
                return;
            }
            let lokal = u.cover_path.as_deref();
            let berhasil = lokal.is_some_and(|c| self.kontrol.set_metadata(dasar(Some(c))).is_ok());
            if !berhasil {
                if let Some(c) = u.cover_url.as_deref() {
                    if let Err(e) = self.kontrol.set_metadata(dasar(Some(c))) {
                        tracing::debug!(error = %e, "SMTC: cover gagal dimuat");
                    }
                }
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub(crate) use sesi::Sesi;

#[cfg(test)]
mod tests {
    use super::*;
    use souvlaki::MediaPosition;

    #[test]
    fn perintah_os_termasuk_seek() {
        use MediaControlEvent as M;
        assert_eq!(perintah(&M::Toggle), Some(OsEvent::PlayPause));
        assert_eq!(perintah(&M::Next), Some(OsEvent::Next));
        assert_eq!(
            perintah(&M::Seek(SeekDirection::Backward)),
            Some(OsEvent::Geser(-10_000))
        );
        assert_eq!(
            perintah(&M::SeekBy(SeekDirection::Forward, Duration::from_secs(3))),
            Some(OsEvent::Geser(3_000))
        );
        assert_eq!(
            perintah(&M::SetPosition(MediaPosition(Duration::from_secs(61)))),
            Some(OsEvent::SeekKe(61_000))
        );
        assert_eq!(perintah(&M::SetVolume(0.5)), None);
    }

    #[test]
    fn pembaruan_dibatasi() {
        let t0 = Instant::now();
        let dtk = |n| t0 + Duration::from_secs(n);
        let mut p = Pelacak::default();
        let mut k = Kunci {
            judul: "A".into(),
            artis: "B".into(),
            album: "Kaset".into(),
            durasi_ms: Some(200_000),
            playback: OsPlayback::Playing,
        };
        assert!(p.perlu_kirim(&k, 0, t0));
        assert!(!p.perlu_kirim(&k, 1_000, dtk(1)), "posisi wajar");
        assert!(p.perlu_kirim(&k, 60_000, dtk(2)), "seek");
        assert!(p.perlu_kirim(&k, 65_000, dtk(7)), "berkala");
        k.playback = OsPlayback::Paused;
        assert!(p.perlu_kirim(&k, 65_200, dtk(8)), "status berubah");
        assert!(!p.perlu_kirim(&k, 65_200, dtk(30)), "jeda tidak disegarkan");
        k.judul = "C".into();
        assert!(p.perlu_kirim(&k, 65_200, dtk(31)));
    }

    #[test]
    fn url_cover_sesuai_souvlaki() {
        let p = std::path::Path::new(r"C:\Users\x\covers\abc.jpg");
        let u = cover_lokal(p);
        assert_eq!(
            u.trim_start_matches("file://"),
            r"C:\Users\x\covers\abc.jpg"
        );
        assert_eq!(cover_daring(""), None);
        assert!(cover_daring("abc").is_some_and(|u| u.ends_with("/abc/hqdefault.jpg")));
    }
}
