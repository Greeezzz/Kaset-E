//! Preferensi tampilan & koleksi yang di-persist: bahasa, tema, latar grid, urutan lagu,
//! urutan sidebar, dan lebar sidebar.

use gpui::Context;

use kaset_core::db;

use crate::model::{
    clamp_sidebar_width, parse_sidebar_sort, parse_sidebar_width, ToastKind, SETTING_SIDEBAR_WIDTH,
};
use crate::{settings_view, theme, Root};

impl Root {
    pub(crate) fn simpan_sort_lagu(&self) {
        let _ = db::set_setting(
            &self.state.db,
            "ui.playlist_sort_mode",
            self.track_sort.kunci(),
        );
        let _ = db::set_setting(
            &self.state.db,
            "ui.playlist_sort_rev",
            if self.track_sort_desc { "1" } else { "0" },
        );
    }

    /// Teks UI sesuai bahasa aktif. Layar baru WAJIB lewat sini.
    pub(crate) fn t(&self, k: kaset_core::i18n::Kunci) -> &'static str {
        kaset_core::i18n::teks(self.bahasa, k)
    }

    pub(crate) fn set_bahasa(&mut self, bahasa: kaset_core::i18n::Bahasa, cx: &mut Context<Self>) {
        if self.bahasa == bahasa {
            return;
        }
        if let Err(e) = kaset_core::i18n::simpan(&self.state.db, bahasa) {
            self.show_toast(
                format!("{}: {e}", self.t(kaset_core::i18n::Kunci::GagalMenyimpan)),
                ToastKind::Danger,
            );
        }
        self.bahasa = bahasa;
        cx.notify();
    }

    #[allow(dead_code)]
    pub(crate) fn toggle_grid(&mut self, cx: &mut Context<Self>) {
        self.grid_bg = !self.grid_bg;
        let nilai = if self.grid_bg { "1" } else { "0" };
        if let Err(e) = db::set_setting(&self.state.db, settings_view::KEY_GRID, nilai) {
            self.show_toast(
                format!("{}: {e}", self.t(kaset_core::i18n::Kunci::GagalMenyimpan)),
                ToastKind::Danger,
            );
        }
        cx.notify();
    }

    /// Ganti tema Terminal Malam <-> Terminal Kertas tanpa restart.
    pub(crate) fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.set_theme(theme::toggle_mode(), cx);
        self.jadwalkan_auto_sync();
        tracing::info!(?self.theme_mode, "tema diganti");
    }

    /// Muat urutan simpan + daftar putar terakhir dari settings (JSON map).
    pub(crate) fn muat_preferensi_koleksi(&mut self) {
        if let Ok(Some(raw)) = db::get_setting(&self.state.db, "last_played") {
            if let Ok(map) = serde_json::from_str::<std::collections::HashMap<i64, i64>>(&raw) {
                self.last_played = map;
            }
        }
        if let Ok(Some(v)) = db::get_setting(&self.state.db, "ui.sidebar_sort_mode") {
            if let Some(recent) = parse_sidebar_sort(&v) {
                self.sort_recent = recent;
            }
        } else if let Ok(Some(v)) = db::get_setting(&self.state.db, "pl_sort_recent") {
            // Migrasi dari kunci lama (sebelum Tahap 8E).
            self.sort_recent = v == "1";
        }
        if let Ok(Some(raw)) = db::get_setting(&self.state.db, SETTING_SIDEBAR_WIDTH) {
            if let Some(w) = parse_sidebar_width(&raw) {
                self.sidebar_width = w;
            }
        }
    }

    pub(crate) fn simpan_sidebar_width(&self) {
        let clamped = clamp_sidebar_width(self.sidebar_width);
        let _ = db::set_setting(
            &self.state.db,
            SETTING_SIDEBAR_WIDTH,
            &format!("{clamped:.1}"),
        );
    }

    pub(crate) fn simpan_preferensi_koleksi(&self) {
        if let Ok(teks) = serde_json::to_string(&self.last_played) {
            let _ = db::set_setting(&self.state.db, "last_played", &teks);
        }
        let _ = db::set_setting(
            &self.state.db,
            "pl_sort_recent",
            if self.sort_recent { "1" } else { "0" },
        );
    }
}
