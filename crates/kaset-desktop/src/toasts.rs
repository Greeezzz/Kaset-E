//! Toast global, URUNGKAN (POLISH-UIUX B4), dan toast khusus layar penuh lirik.

use std::time::Instant;

use gpui::Context;

use kaset_core::db;

use crate::model::{muat_playlist, Toast, ToastKind, Urungkan};
use crate::Root;

impl Root {
    pub(crate) fn show_toast(&mut self, message: impl Into<String>, kind: ToastKind) {
        self.toast = Some(Toast {
            message: message.into(),
            kind,
            at: Instant::now(),
            urungkan: None,
        });
    }

    /// Toast dengan tombol URUNGKAN (juga Ctrl+Z selama toast tampil).
    pub(crate) fn show_toast_urungkan(&mut self, message: impl Into<String>, urungkan: Urungkan) {
        self.toast = Some(Toast {
            message: message.into(),
            kind: ToastKind::Info,
            at: Instant::now(),
            urungkan: Some(urungkan),
        });
    }

    /// `video_id` lagu yang sedang diputar (penjaga snapshot antrean).
    pub(crate) fn lagu_aktif_id(&self) -> Option<String> {
        self.selected_track.as_ref().map(|t| t.video_id.clone())
    }

    /// Jalankan URUNGKAN dari toast yang sedang tampil (kalau ada).
    pub(crate) fn jalankan_urungkan(&mut self, cx: &mut Context<Self>) {
        let Some(aksi) = self.toast.as_mut().and_then(|t| t.urungkan.take()) else {
            return;
        };
        match aksi {
            Urungkan::Antrean { snapshot, lagu } => {
                if self.lagu_aktif_id() != lagu {
                    self.show_toast(
                        "Tidak bisa diurungkan: lagu sudah berganti",
                        ToastKind::Danger,
                    );
                } else {
                    self.state.with_queue(|q| *q = *snapshot);
                    self.refresh_queue();
                    self.show_toast("Antrean dipulihkan", ToastKind::Ok);
                }
            }
            Urungkan::PlaylistBanyak { pid, entri } => {
                match kaset_core::import::bersihkan::pulihkan(&self.state.db, pid, &entri) {
                    Ok(n) => {
                        self.load = muat_playlist(&self.state);
                        self.saved_dirty = true;
                        self.jadwalkan_auto_sync();
                        self.load_collection(cx);
                        self.show_toast(format!("{n} lagu dikembalikan"), ToastKind::Ok);
                    }
                    Err(e) => {
                        self.show_toast(format!("Gagal mengurungkan: {e}"), ToastKind::Danger)
                    }
                }
            }
            Urungkan::Playlist { pid, track, posisi } => {
                match db::playlist::restore_track_at(&self.state.db, pid, &track, posisi) {
                    Ok(()) => {
                        self.load = muat_playlist(&self.state);
                        self.saved_dirty = true;
                        self.jadwalkan_auto_sync();
                        self.load_collection(cx);
                        self.show_toast("Lagu dikembalikan ke playlist", ToastKind::Ok);
                    }
                    Err(e) => {
                        self.show_toast(format!("Gagal mengurungkan: {e}"), ToastKind::Danger)
                    }
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn show_fs_toast(&mut self, message: impl Into<String>) {
        self.lyrics_fs_toast = Some((message.into(), Instant::now()));
    }
}
