//! Aksi panel kanan & lirik: buka/tutup panel antrean/lirik, lirik lebar, layar penuh,
//! dan pemuatan lirik.

use std::sync::Arc;

use gpui::Context;

use kaset_core::db;
use kaset_core::lyrics::lrc::parse_lrc;

use crate::model::{ToastKind, TrackRow};
use crate::queue_panel::PanelTab;
use crate::{lyrics, Root};

/// Sama dengan `src/lib/kasetlyric.ts`; satu URL, tanpa konfigurasi.
const KASETLYRIC_URL: &str = "https://arimakaori.github.io/kasetlyric/";

impl Root {
    /// Tombol pintas KasetLyric: buka web lirik di browser default.
    pub(crate) fn buka_kasetlyric(&mut self, cx: &mut Context<Self>) {
        match open::that(KASETLYRIC_URL) {
            Ok(_) => self.show_toast(
                self.t(kaset_core::i18n::Kunci::KasetLyricTip),
                ToastKind::Info,
            ),
            Err(e) => self.show_toast(
                format!(
                    "{}: {e}",
                    self.bi("Gagal membuka browser", "Failed to open browser")
                ),
                ToastKind::Danger,
            ),
        }
        cx.notify();
    }

    /// Buka tampilan Lirik penuh di Main Stage; sembunyikan panel kanan sementara
    /// bila preferensi `lyrics_autohide_right` aktif.
    pub(crate) fn buka_lirik_lebar(&mut self, cx: &mut Context<Self>) {
        if !self.lyrics_open && self.lyrics_autohide_right {
            self.lyrics_prev_panel_open = Some(self.panel_open);
            self.panel_open = false;
        }
        self.lyrics_open = true;
        self.lyrics_user_scrolled = false;
        if let Some(i) = self.lyrics_active {
            // Buka di tengah lagu = langsung posisikan baris aktif ~32% layar.
            self.gulir_ke_baris(false, i, false, cx);
        }
        if let Some(track) = self.selected_track.clone() {
            if matches!(self.lyrics_state, lyrics::LyricsState::Idle) {
                self.muat_lirik(&track, cx);
            }
        }
        cx.notify();
    }

    /// Keluar dari tampilan Lirik dan pulihkan status panel kanan sebelumnya.
    pub(crate) fn keluar_lirik_bersih(&mut self) {
        if self.lyrics_open {
            self.lyrics_open = false;
            if let Some(prev) = self.lyrics_prev_panel_open.take() {
                self.panel_open = prev;
            }
        }
    }

    pub(crate) fn tutup_lirik_lebar(&mut self, cx: &mut Context<Self>) {
        self.keluar_lirik_bersih();
        cx.notify();
    }

    pub(crate) fn toggle_lyrics(&mut self, cx: &mut Context<Self>) {
        if self.lyrics_open {
            self.tutup_lirik_lebar(cx);
        } else {
            self.buka_lirik_lebar(cx);
        }
    }

    pub(crate) fn toggle_sidebar_collapsed(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        let _ = db::set_setting(
            &self.state.db,
            "ui.sidebar_collapsed",
            if self.sidebar_collapsed { "1" } else { "0" },
        );
        cx.notify();
    }

    pub(crate) fn toggle_lyrics_autohide_right(&mut self, cx: &mut Context<Self>) {
        self.lyrics_autohide_right = !self.lyrics_autohide_right;
        let _ = db::set_setting(
            &self.state.db,
            "ui.lyrics_autohide_right",
            if self.lyrics_autohide_right { "1" } else { "0" },
        );
        cx.notify();
    }

    pub(crate) fn toggle_queue_panel(&mut self, cx: &mut Context<Self>) {
        if self.panel_open && !self.right_now_playing && self.panel_tab == PanelTab::Queue {
            if self.lyrics_open {
                self.panel_open = false;
            } else {
                self.right_now_playing = true;
            }
            cx.notify();
            return;
        }
        self.refresh_queue();
        self.panel_open = true;
        self.right_now_playing = false;
        self.panel_tab = PanelTab::Queue;
        cx.notify();
    }

    /// Muat lirik di background; hasil dibaca loop poll lewat `lyrics_result`.
    pub(crate) fn muat_lirik(&mut self, track: &TrackRow, cx: &mut Context<Self>) {
        let gen = lyrics::gen_naik(&self.lyrics_gen);
        self.lyrics_state = lyrics::LyricsState::Loading;
        self.lyrics_active = None;
        // Offset sinkronisasi tersimpan per lagu.
        self.lyrics_offset = db::lyrics::get_lyrics(&self.state.db, &track.video_id)
            .ok()
            .flatten()
            .map(|l| l.offset_ms)
            .unwrap_or(0);
        cx.notify();

        let state = Arc::clone(&self.state);
        let slot = Arc::clone(&self.lyrics_result);
        let video_id = track.video_id.clone();
        let title = track.title.clone();
        let artist = track.artist.clone();
        let durasi = track.duration_ms.map(|d| d as f64 / 1000.0);
        let bahasa = self.bahasa_aktif();
        self.rt.spawn(async move {
            let hasil = lyrics::muat(&state, &video_id, &title, &artist, durasi, bahasa).await;
            if let Ok(mut g) = slot.lock() {
                *g = Some((gen, hasil));
            }
        });
    }

    /// Muat lirik dari cache SQLite saja (tanpa jaringan) untuk strip mini-player.
    /// Jalur mini hanya mengenal AKSARA + LATIN; terjemahan diabaikan total dan
    /// tidak pernah dibaca maupun dimuat di sini.
    pub(crate) fn muat_lirik_lokal(&mut self, track: &TrackRow, cx: &mut Context<Self>) {
        let cache = db::lyrics::get_lyrics(&self.state.db, &track.video_id)
            .ok()
            .flatten();
        let Some(item) = cache else {
            self.lyrics_offset = 0;
            return;
        };
        self.lyrics_offset = item.offset_ms;
        let parsed = parse_lrc(&item.lrc);
        if parsed.lines.is_empty() {
            return;
        }

        self.lyrics_active = None;
        self.lyrics_user_scrolled = false;
        self.lyrics_roman_lines = if self.lyrics_roman {
            lyrics::hitung_roman(&parsed)
        } else {
            Vec::new()
        };
        self.lyrics_state = lyrics::LyricsState::Ready(parsed);
        self.recompute_active(cx);
        cx.notify();
    }

    pub(crate) fn toggle_fullscreen_lyrics(&mut self, cx: &mut Context<Self>) {
        self.lyrics_fullscreen = !self.lyrics_fullscreen;
        self.lyrics_user_scrolled = false;
        if self.lyrics_fullscreen {
            if let (Some(i), lyrics::LyricsState::Ready(p)) =
                (self.lyrics_active, &self.lyrics_state)
            {
                if i < p.lines.len() {
                    self.gulir_ke_baris(true, i, false, cx);
                }
            }
            if let Some(t) = self.selected_track.clone() {
                if matches!(self.lyrics_state, lyrics::LyricsState::Idle) {
                    self.muat_lirik(&t, cx);
                }
            }
        }
        cx.notify();
    }
}
