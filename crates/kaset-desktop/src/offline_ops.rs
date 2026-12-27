//! Unduhan offline: perintah unduh/batal/hapus dan penanda status di UI.

use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, Context, Div, SharedString};

use crate::model::{ToastKind, TrackRow};
use crate::{assets, offline_manager, theme, Root};

impl Root {
    // --------------------------------------------------------- offline 4B-2B

    fn permintaan_unduh(trk: &TrackRow) -> offline_manager::UnduhPermintaan {
        offline_manager::UnduhPermintaan {
            video_id: trk.video_id.clone(),
            title: trk.title.clone(),
            artist: trk.artist.clone(),
            album: String::new(),
            duration_secs: (trk.duration_ms.unwrap_or(0) / 1000) as i64,
            cover_url: format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", trk.video_id),
        }
    }

    pub(crate) fn unduh_track(&mut self, trk: &TrackRow, cx: &mut Context<Self>) {
        self.offline.unduh(Self::permintaan_unduh(trk));
        self.show_toast(
            format!("{}: {}", self.bi("Mengunduh", "Downloading"), trk.title),
            ToastKind::Info,
        );
        cx.notify();
    }

    pub(crate) fn batal_unduh_track(&mut self, trk: &TrackRow, cx: &mut Context<Self>) {
        self.offline.batal(&trk.video_id);
        self.show_toast(
            format!(
                "{}: {}",
                self.bi("Unduhan dibatalkan", "Download cancelled"),
                trk.title
            ),
            ToastKind::Info,
        );
        cx.notify();
    }

    pub(crate) fn hapus_unduhan_track(&mut self, trk: &TrackRow, cx: &mut Context<Self>) {
        self.offline.hapus(&trk.video_id);
        self.show_toast(
            format!(
                "{}: {}",
                self.bi("Unduhan dihapus", "Download removed"),
                trk.title
            ),
            ToastKind::Info,
        );
        cx.notify();
    }

    pub(crate) fn unduh_playlist(&mut self, cx: &mut Context<Self>) {
        let daftar: Vec<TrackRow> = self.tracks.clone();
        for trk in &daftar {
            if !self.offline_snap.offline_ids.contains(&trk.video_id) {
                self.offline.unduh(Self::permintaan_unduh(trk));
            }
        }
        self.show_toast(
            self.bi(
                "Antrean unduhan playlist dimulai",
                "Playlist download queue started",
            ),
            ToastKind::Info,
        );
        cx.notify();
    }

    pub(crate) fn batal_unduh_playlist(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<String> = offline_manager::OfflineManager::ids_unik(
            &self
                .tracks
                .iter()
                .map(|t| t.video_id.clone())
                .collect::<Vec<_>>(),
        );
        self.offline.batal_banyak(&ids);
        self.show_toast(
            self.bi(
                "Antrean unduhan playlist dibatalkan",
                "Playlist download queue cancelled",
            ),
            ToastKind::Info,
        );
        cx.notify();
    }

    /// Konfirmasi dua klik khas GPUI untuk hapus seluruh unduhan.
    pub(crate) fn hapus_semua_unduhan_konfirmasi(&mut self, cx: &mut Context<Self>) {
        if self.offline_snap.jumlah() == 0 {
            return;
        }
        let kini = Instant::now();
        let lanjut = self
            .offline_confirm
            .is_some_and(|t| kini.duration_since(t) < Duration::from_secs(4));
        if lanjut {
            self.offline_confirm = None;
            self.offline.hapus_semua();
            self.show_toast(
                self.bi("Semua unduhan dihapus", "All downloads deleted"),
                ToastKind::Ok,
            );
        } else {
            self.offline_confirm = Some(kini);
            self.show_toast(
                self.bi(
                    "Tekan Hapus semua unduhan sekali lagi untuk konfirmasi",
                    "Click Delete all downloads again to confirm",
                ),
                ToastKind::Danger,
            );
        }
        cx.notify();
    }

    /// Ikon penanda offline kecil: `download` = sedang/antre diunduh,
    /// `offline` = sudah tersimpan. Warna ikut aksen teks.
    pub(crate) fn penanda_offline(&self, video_id: &str, size: f32) -> Option<gpui::Svg> {
        let nama = if self.offline_snap.downloading_ids.contains(video_id)
            || self.offline_snap.queued_ids.contains(video_id)
        {
            "download"
        } else if self.offline_snap.offline_ids.contains(video_id) {
            "offline"
        } else {
            return None;
        };
        Some(assets::icon(nama, size, theme::accent_text()).flex_none())
    }

    /// Label artis + penanda offline (ikon SVG). Gaya teks (ukuran, font,
    /// warna) diwarisi dari elemen induk pemanggil.
    pub(crate) fn artis_dengan_penanda(&self, trk: &TrackRow) -> Div {
        div()
            .min_w(px(0.0))
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(
                div()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .line_clamp(1)
                    .child(SharedString::from(trk.artist.clone())),
            )
            .when_some(self.penanda_offline(&trk.video_id, 11.0), |el, ikon| {
                el.child(ikon)
            })
    }

    pub(crate) fn offline_snap_ref(&self) -> &offline_manager::OfflineSnapshot {
        &self.offline_snap
    }

    pub(crate) fn status_offline_track(&self, video_id: &str) -> offline_manager::StatusTrack {
        if self.offline_snap.downloading_ids.contains(video_id)
            || self.offline_snap.queued_ids.contains(video_id)
        {
            offline_manager::StatusTrack::Mengunduh
        } else if self.offline_snap.offline_ids.contains(video_id) {
            offline_manager::StatusTrack::Tersimpan
        } else {
            offline_manager::StatusTrack::Belum
        }
    }
}
