//! Operasi data playlist/favorit/riwayat: hapus, favorit, hapus lagu, ekspor arsip.

use gpui::Context;

use kaset_core::db;

use crate::model::{muat_playlist, ActiveView, ToastKind, TrackRow, Urungkan};
use crate::{auth_sync, Root};

impl Root {
    /// `video_id` yang sudah ada di playlist mana pun (union semua playlist).
    pub(crate) fn refresh_saved_ids(&mut self) {
        let mut set = std::collections::HashSet::new();
        if let Ok(daftar) = db::playlist::list(&self.state.db) {
            for p in daftar {
                if let Ok(lagu) = db::playlist::tracks(&self.state.db, p.id) {
                    for t in lagu {
                        set.insert(t.video_id);
                    }
                }
            }
        }
        self.saved_track_ids = set;
    }

    pub(crate) fn simpan_playlist_arsip(&mut self, nama: String, cx: &mut Context<Self>) {
        let daftar: Vec<TrackRow> = self
            .stats_rekap
            .as_ref()
            .map(|r| {
                r.top_lagu
                    .iter()
                    .map(|l| TrackRow {
                        video_id: l.video_id.clone(),
                        title: l.judul.clone(),
                        artist: l.artis.clone(),
                        duration_ms: None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        if daftar.is_empty() {
            self.show_toast(
                self.bi(
                    "Belum ada top lagu untuk disimpan",
                    "No top tracks to save yet",
                ),
                ToastKind::Danger,
            );
            cx.notify();
            return;
        }
        match db::playlist::create(&self.state.db, &nama) {
            Ok(pl) => {
                let mut masuk = 0usize;
                for row in &daftar {
                    let t = row.to_track();
                    if db::playlist::add_track(&self.state.db, pl.id, &t).is_ok() {
                        masuk += 1;
                    }
                }
                if masuk > 0 {
                    crate::seasonal_ui::catat_interaksi_harian(&self.state.db);
                }
                self.load = muat_playlist(&self.state);
                self.saved_dirty = true;
                self.jadwalkan_auto_sync();
                let msg = match self.bahasa_aktif() {
                    kaset_core::i18n::Bahasa::Id => {
                        format!("Playlist \"{nama}\" disimpan ({masuk} lagu)")
                    }
                    kaset_core::i18n::Bahasa::En => {
                        format!("Playlist \"{nama}\" saved ({masuk} tracks)")
                    }
                };
                self.show_toast(msg, ToastKind::Ok);
                cx.notify();
            }
            Err(e) => {
                self.show_toast(
                    format!(
                        "{}: {e}",
                        self.bi("Gagal membuat playlist", "Failed to create playlist")
                    ),
                    ToastKind::Danger,
                );
                cx.notify();
            }
        }
    }

    pub(crate) fn delete_playlist(&mut self, id: i64, cx: &mut Context<Self>) {
        match db::playlist::delete(&self.state.db, id) {
            Ok(()) => {
                self.load = muat_playlist(&self.state);
                self.saved_dirty = true;
                self.jadwalkan_auto_sync();
                if self.selected_playlist.as_ref().map(|p| p.id) == Some(id) {
                    self.selected_playlist = None;
                    self.tracks.clear();
                    self.view = ActiveView::Standby;
                }
                self.show_toast(
                    self.bi("Playlist dihapus", "Playlist deleted"),
                    ToastKind::Ok,
                );
            }
            Err(e) => self.show_toast(
                format!("{}: {e}", self.bi("Gagal menghapus", "Failed to delete")),
                ToastKind::Danger,
            ),
        }
        self.close_overlay(cx);
    }

    // ===== Favorit & riwayat =====
    pub(crate) fn toggle_favorite(&mut self, trk: &TrackRow, cx: &mut Context<Self>) {
        self.saved_dirty = true;
        let track = trk.to_track();
        let hasil = if self.fav_ids.contains(&trk.video_id) {
            db::library::remove_favorite(&self.state.db, &trk.video_id)
                .map(|_| false)
                .map_err(|e| e.to_string())
        } else {
            db::library::add_favorite(&self.state.db, &track)
                .map(|_| true)
                .map_err(|e| e.to_string())
        };
        match hasil {
            Ok(now_fav) => {
                self.jadwalkan_auto_sync();
                if now_fav {
                    crate::seasonal_ui::catat_interaksi_harian(&self.state.db);
                    self.fav_ids.insert(trk.video_id.clone());
                    self.show_toast(
                        self.bi("Ditambahkan ke favorit", "Added to liked songs"),
                        ToastKind::Ok,
                    );
                } else {
                    self.fav_ids.remove(&trk.video_id);
                    self.show_toast(
                        self.bi("Dihapus dari favorit", "Removed from liked songs"),
                        ToastKind::Info,
                    );
                }
                if self.view.is_favorites() {
                    self.load_collection(cx);
                } else {
                    cx.notify();
                }
            }
            Err(e) => {
                self.show_toast(
                    format!(
                        "{}: {e}",
                        self.bi("Gagal memperbarui favorit", "Failed to update liked status")
                    ),
                    ToastKind::Danger,
                );
                cx.notify();
            }
        }
    }

    pub(crate) fn clear_history(&mut self, cx: &mut Context<Self>) {
        let sesi = self.auth.session.clone();
        match db::library::clear_history_dan_stats(&self.state.db) {
            Ok((n, _)) => {
                let msg = match self.bahasa_aktif() {
                    kaset_core::i18n::Bahasa::Id => format!("{n} riwayat dihapus"),
                    kaset_core::i18n::Bahasa::En => format!("{n} history entries cleared"),
                };
                self.show_toast(msg, ToastKind::Ok);
                self.home_recent.clear();
                if self.view.is_history() {
                    self.load_collection(cx);
                }
                // Lokal sudah bersih; cloud menyusul supaya sync berikutnya
                // tidak memulihkan riwayat. Hasilnya dipantau `poll_auth`.
                if let Some(sesi) = sesi {
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.hapus_riwayat_rx = Some(rx);
                    auth_sync::mulai_hapus_riwayat_cloud(sesi, tx);
                }
            }
            Err(e) => self.show_toast(
                format!("{}: {e}", self.bi("Gagal", "Failed")),
                ToastKind::Danger,
            ),
        }
        self.close_overlay(cx);
    }

    // ===== Aksi baris lagu =====
    pub(crate) fn remove_track_from_playlist(
        &mut self,
        pid: i64,
        trk: &TrackRow,
        cx: &mut Context<Self>,
    ) {
        // Posisi semula (urutan DB, bukan urutan tampilan yang bisa difilter/sort)
        // untuk URUNGKAN.
        let posisi = db::playlist::tracks(&self.state.db, pid)
            .ok()
            .and_then(|v| v.iter().position(|t| t.video_id == trk.video_id));
        match db::playlist::remove_track(&self.state.db, pid, &trk.video_id) {
            Ok(_) => {
                self.load = muat_playlist(&self.state);
                self.saved_dirty = true;
                self.jadwalkan_auto_sync();
                self.load_collection(cx);
                let removed_msg =
                    self.bi("Lagu dihapus dari playlist", "Track removed from playlist");
                match posisi {
                    Some(posisi) => self.show_toast_urungkan(
                        removed_msg,
                        Urungkan::Playlist {
                            pid,
                            track: Box::new(trk.to_track()),
                            posisi,
                        },
                    ),
                    None => self.show_toast(removed_msg, ToastKind::Ok),
                }
            }
            Err(e) => {
                self.show_toast(
                    format!("{}: {e}", self.bi("Gagal", "Failed")),
                    ToastKind::Danger,
                );
                cx.notify();
            }
        }
    }
}
