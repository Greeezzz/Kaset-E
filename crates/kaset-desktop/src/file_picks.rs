//! Dialog file native dan hasilnya: impor CSV, cover playlist, dan foto profil.

use std::sync::{Arc, Mutex};

use gpui::Context;

use kaset_core::import::cocok::{pilih_terbaik, Kandidat, Keputusan};
use kaset_core::models::Track;
use kaset_core::state::AppState;
use kaset_core::{db, import};

use crate::model::{muat_playlist, FormOutcome, ToastKind};
use crate::{auth_sync, files, import_dialog, stats_view, Root};

impl Root {
    /// Tombol `CSV` di sidebar: langsung buka file picker native.
    pub(crate) fn pick_csv_file(&mut self, cx: &mut Context<Self>) {
        files::pick_csv(Arc::clone(&self.pick_queue));
        self.form_ok = true;
        self.form_status = Some(
            self.bi(
                "Pilih berkas CSV/JSON di jendela dialog...",
                "Choose a CSV/JSON file in the dialog window...",
            )
            .into(),
        );
        cx.notify();
    }

    /// Semua hasil dialog file native mendarat di sini.
    pub(crate) fn handle_pick(&mut self, pick: files::PickResult, cx: &mut Context<Self>) {
        match pick {
            files::PickResult::Csv(Some(path)) => import_dialog::buka(self, path, cx),
            files::PickResult::Csv(None) => {}
            files::PickResult::Lrc(Some(path)) => self.impor_lrc_path(path, cx),
            files::PickResult::Lrc(None) => {}
            files::PickResult::SavedText(hasil) => match hasil {
                Ok(path) => self.show_toast(
                    format!("{}: {}", self.bi("Disimpan", "Saved"), path.display()),
                    ToastKind::Ok,
                ),
                Err(e) => self.show_toast(e, ToastKind::Danger),
            },
            files::PickResult::OpenedText { path, content } => {
                self.terapkan_backup(path, content, cx)
            }
            files::PickResult::StatsText { content } => match content {
                Ok(isi) => {
                    stats_view::impor(self, &isi);
                    cx.notify();
                }
                Err(e) => {
                    self.show_toast(e, ToastKind::Danger);
                    cx.notify();
                }
            },
            files::PickResult::CropSource {
                target,
                path,
                bytes,
                img_w,
                img_h,
            } => {
                // Tolak hasil dialog avatar yang dibuka sebelum logout / ganti akun.
                if let files::CropTarget::Avatar {
                    auth_gen,
                    ref user_id,
                } = target
                {
                    let aktif_uid = self.auth.session.as_ref().map(|s| s.user_id.as_str());
                    if !auth_sync::auth_gen_aktif(auth_gen) || aktif_uid != user_id.as_deref() {
                        tracing::info!(
                            auth_gen,
                            "mengabaikan hasil pilih foto profil dari sesi akun lama"
                        );
                        return;
                    }
                }
                self.overlay = Some(crate::overlay::Overlay::CropImage {
                    target,
                    preview_path: path,
                    raw_bytes: bytes,
                    img_w,
                    img_h,
                    zoom: 1.0,
                    pan_x: 0.0,
                    pan_y: 0.0,
                    dragging: false,
                    last_mouse: None,
                });
                cx.notify();
            }
            files::PickResult::CropError(err) => {
                self.show_toast(
                    format!(
                        "{}: {err}",
                        self.bi("Gambar gagal dibuka", "Failed to open image")
                    ),
                    ToastKind::Danger,
                );
                cx.notify();
            }
            files::PickResult::Cover {
                playlist_id,
                name,
                error,
            } => match (name, error) {
                (Some(name), _) => self.terapkan_cover_playlist(playlist_id, name, cx),
                (None, Some(err)) => {
                    self.show_toast(
                        format!("{}: {err}", self.bi("Cover gagal", "Cover failed")),
                        ToastKind::Danger,
                    );
                    cx.notify();
                }
                _ => {}
            },
            files::PickResult::Avatar(hasil) => match hasil {
                Ok(jpeg_bytes) => {
                    if let Err(e) = auth_sync::simpan_avatar_lokal(&jpeg_bytes) {
                        self.show_toast(
                            format!(
                                "{}: {e}",
                                self.bi("Gagal simpan avatar", "Failed to save avatar")
                            ),
                            ToastKind::Danger,
                        );
                    } else {
                        let _ =
                            db::set_setting(&self.state.db, "profil_avatar_pending_upload", "1");
                        let _ = db::set_setting(&self.state.db, "profil_avatar_reset_google", "0");
                        self.jadwalkan_auto_sync();
                        self.push_public_profile_async();
                        self.show_toast(
                            self.bi("Foto profil berhasil diperbarui", "Profile photo updated"),
                            ToastKind::Ok,
                        );
                    }
                    cx.notify();
                }
                Err(err) => {
                    if !err.is_empty() {
                        self.show_toast(
                            format!("{}: {err}", self.bi("Avatar gagal", "Avatar failed")),
                            ToastKind::Danger,
                        );
                        cx.notify();
                    }
                }
            },
            files::PickResult::Wallpaper(hasil) => match hasil {
                Ok(path) => {
                    self.terapkan_wallpaper(Some(path), cx);
                }
                Err(err) => {
                    if !err.is_empty() {
                        self.show_toast(
                            format!(
                                "{}: {err}",
                                self.bi("Latar belakang gagal", "Background failed")
                            ),
                            ToastKind::Danger,
                        );
                        cx.notify();
                    }
                }
            },
        }
    }

    /// Terapkan hasil Crop 1:1 dari modal `Overlay::CropImage`.
    pub(crate) fn terapkan_crop_aktif(&mut self, cx: &mut Context<Self>) {
        let Some(crate::overlay::Overlay::CropImage {
            target,
            raw_bytes,
            img_w,
            img_h,
            zoom,
            pan_x,
            pan_y,
            ..
        }) = self.overlay.take()
        else {
            return;
        };

        let side = img_w.min(img_h).max(1) as f32 / zoom.clamp(1.0, 4.0);
        let disp_scale = 260.0 / side;
        let center_x = (0.5 - (pan_x / disp_scale) / (img_w.max(1) as f32)).clamp(0.0, 1.0);
        let center_y = (0.5 - (pan_y / disp_scale) / (img_h.max(1) as f32)).clamp(0.0, 1.0);

        match kaset_core::playlist_cover::crop_and_encode(&raw_bytes, center_x, center_y, zoom) {
            Ok(jpeg_bytes) => match target {
                files::CropTarget::Avatar { auth_gen, user_id } => {
                    let aktif_uid = self.auth.session.as_ref().map(|s| s.user_id.as_str());
                    if !auth_sync::auth_gen_aktif(auth_gen) || aktif_uid != user_id.as_deref() {
                        tracing::info!(
                            auth_gen,
                            "membatalkan simpan avatar karena sesi akun telah berubah"
                        );
                    } else if let Err(e) = auth_sync::simpan_avatar_lokal(&jpeg_bytes) {
                        self.show_toast(
                            format!(
                                "{}: {e}",
                                self.bi("Gagal simpan avatar", "Failed to save avatar")
                            ),
                            ToastKind::Danger,
                        );
                    } else {
                        let _ =
                            db::set_setting(&self.state.db, "profil_avatar_pending_upload", "1");
                        let _ = db::set_setting(&self.state.db, "profil_avatar_reset_google", "0");
                        self.jadwalkan_auto_sync();
                        self.push_public_profile_async();
                        self.show_toast(
                            self.bi("Foto profil berhasil diperbarui", "Profile photo updated"),
                            ToastKind::Ok,
                        );
                    }
                }
                files::CropTarget::PlaylistCover(playlist_id) => {
                    let saved = (|| -> Result<String, String> {
                        let dir = kaset_core::paths::playlist_covers_dir().ok_or_else(|| {
                            self.bi("Folder data tidak tersedia", "Data directory unavailable")
                                .to_string()
                        })?;
                        let name = kaset_core::playlist_cover::file_name_for(playlist_id);
                        kaset_core::playlist_cover::write(&dir, &name, &jpeg_bytes).map_err(
                            |e| {
                                format!(
                                    "{}: {e}",
                                    self.bi("Gagal menyimpan cover", "Failed to save cover")
                                )
                            },
                        )?;
                        Ok(name)
                    })();
                    match saved {
                        Ok(name) => self.terapkan_cover_playlist(playlist_id, name, cx),
                        Err(e) => self.show_toast(e, ToastKind::Danger),
                    }
                }
            },
            Err(e) => self.show_toast(
                format!("{}: {e}", self.bi("Crop gagal", "Crop failed")),
                ToastKind::Danger,
            ),
        }
        self.tahan_klik();
        cx.notify();
    }

    /// Kembalikan foto profil ke foto bawaan akun Google / inisial lokal.
    pub(crate) fn reset_avatar_google(&mut self, cx: &mut Context<Self>) {
        auth_sync::hapus_avatar_lokal();
        let _ = db::set_setting(&self.state.db, "profil_avatar_pending_upload", "0");
        let _ = db::set_setting(&self.state.db, "profil_avatar_reset_google", "1");
        let _ = db::set_setting(&self.state.db, "profil_avatar_cached_url", "");
        self.jadwalkan_auto_sync();
        self.push_public_profile_async();
        self.show_toast(
            if self.auth.masuk() {
                self.bi(
                    "Foto profil direset ke Google",
                    "Profile photo reset to Google",
                )
            } else {
                self.bi("Foto profil dihapus", "Profile photo removed")
            },
            ToastKind::Info,
        );
        cx.notify();
    }

    /// Pasang cover kustom hasil dialog pada playlist.
    fn terapkan_cover_playlist(&mut self, id: i64, name: String, cx: &mut Context<Self>) {
        let lama = self
            .load
            .playlists
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.cover_path.clone());

        if let Err(e) = db::playlist::update_details(
            &self.state.db,
            id,
            None,
            None,
            Some("custom"),
            Some(Some(&name)),
        ) {
            self.show_toast(
                format!(
                    "{}: {e}",
                    self.bi("Gagal menyimpan cover", "Failed to save cover")
                ),
                ToastKind::Danger,
            );
            cx.notify();
            return;
        }
        // Kosongkan cover_url lama agar sync berikutnya mengunggah cover baru ke Supabase Storage.
        let _ = db::playlist::set_cover_url(&self.state.db, id, None);
        if let (Some(old), Some(dir)) = (lama, kaset_core::paths::playlist_covers_dir()) {
            if old != name {
                kaset_core::playlist_cover::remove(&dir, &old);
            }
        }
        self.selesaikan_cover(id, cx);
        self.jadwalkan_auto_sync();
        self.show_toast(
            self.bi(
                "Cover playlist berhasil diperbarui",
                "Playlist cover updated",
            ),
            ToastKind::Ok,
        );
    }

    /// Tombol `PILIH COVER` di modal edit: dialog gambar native.
    pub(crate) fn pick_playlist_cover(&mut self, id: i64, cx: &mut Context<Self>) {
        files::pick_cover(Arc::clone(&self.pick_queue), id);
        cx.notify();
    }

    /// Hapus cover kustom → kembali ke mosaik/generatif.
    pub(crate) fn hapus_cover_playlist(&mut self, id: i64, cx: &mut Context<Self>) {
        let lama = self
            .load
            .playlists
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.cover_path.clone());
        if let Err(e) =
            db::playlist::update_details(&self.state.db, id, None, None, Some("auto"), Some(None))
        {
            self.show_toast(
                format!(
                    "{}: {e}",
                    self.bi("Gagal menghapus cover", "Failed to remove cover")
                ),
                ToastKind::Danger,
            );
            cx.notify();
            return;
        }
        if let (Some(old), Some(dir)) = (lama, kaset_core::paths::playlist_covers_dir()) {
            kaset_core::playlist_cover::remove(&dir, &old);
        }
        self.selesaikan_cover(id, cx);
        self.jadwalkan_auto_sync();
        self.show_toast(
            self.bi("Cover playlist dihapus", "Playlist cover removed"),
            ToastKind::Info,
        );
    }

    fn selesaikan_cover(&mut self, id: i64, cx: &mut Context<Self>) {
        self.load = muat_playlist(&self.state);
        self.saved_dirty = true;
        if self.view.is_playlist() && self.selected_playlist.as_ref().map(|p| p.id) == Some(id) {
            if let Some(row) = self.load.playlists.iter().find(|p| p.id == id).cloned() {
                self.selected_playlist = Some(row);
            }
        }
        cx.notify();
    }
}

/// Cocokkan lagu hasil CSV ke katalog YouTube lalu simpan ke playlist.
///
/// Dipakai UI sidebar dan `--import-csv` di CLI supaya dua jalur itu tidak
/// pernah berbeda perilaku. Playlist dengan nama sama digabung, bukan diduplikasi.
pub(crate) async fn jalankan_impor_csv(
    state: &Arc<AppState>,
    nama: &str,
    lagu: &[import::LaguImport],
    progress: Option<Arc<Mutex<(usize, usize)>>>,
) -> FormOutcome {
    let mut dipilih: Vec<Track> = Vec::new();
    let mut review = 0usize;
    let mut tidak = 0usize;
    let total = lagu.len();

    for (i, l) in lagu.iter().enumerate() {
        let kueri = format!("{} {}", l.judul, l.artis);
        let kueri: String = kueri.chars().take(120).collect();
        let hasil = tokio::time::timeout(
            std::time::Duration::from_secs(15),
            state.catalog().search(&kueri),
        )
        .await
        .ok()
        .and_then(|r| r.ok());

        let kandidat: Vec<Kandidat> = hasil
            .as_ref()
            .map(|r| {
                r.tracks
                    .iter()
                    .take(8)
                    .map(|t| Kandidat {
                        video_id: t.video_id.clone(),
                        judul: t.title.clone(),
                        artis: t.artist.clone(),
                        durasi_ms: t.duration_ms.map(|d| d as i64),
                    })
                    .collect()
            })
            .unwrap_or_default();

        match pilih_terbaik(&l.judul, &l.artis, &l.artis_lengkap, l.durasi_ms, &kandidat) {
            Some((k, p)) if p.keputusan == Keputusan::Otomatis => {
                dipilih.push(Track {
                    cover_key: Track::cover_key_for(&k.video_id),
                    video_id: k.video_id,
                    title: k.judul,
                    artist: k.artis,
                    album: l.album.clone(),
                    duration_ms: k.durasi_ms.map(|d| d.max(0) as u64),
                });
            }
            Some((_, p)) if p.keputusan == Keputusan::Review => review += 1,
            _ => tidak += 1,
        }

        if (i + 1) % 5 == 0 || i + 1 == total {
            if let Some(p) = &progress {
                if let Ok(mut p) = p.lock() {
                    *p = (i + 1, total);
                }
            }
        }
    }

    if dipilih.is_empty() {
        return FormOutcome {
            ok: false,
            message: format!(
                "Tidak ada lagu yang cocok otomatis ({} perlu review, {} tidak ditemukan).",
                review, tidak
            ),
            playlist_id: None,
        };
    }

    let target = db::playlist::list(&state.db)
        .ok()
        .and_then(|v| v.into_iter().find(|p| p.name.eq_ignore_ascii_case(nama)))
        .map(|p| p.id);

    match db::playlist::impor_lagu(&state.db, target, nama, &dipilih) {
        Ok(simpan) => {
            tracing::info!(
                playlist_id = simpan.playlist_id,
                ditambahkan = simpan.ditambahkan,
                review,
                tidak,
                "impor CSV Spotify selesai"
            );
            FormOutcome {
                ok: true,
                message: format!(
                    "\"{nama}\": {} lagu disimpan ({} perlu review, {} tidak ditemukan).",
                    simpan.ditambahkan, review, tidak
                ),
                playlist_id: Some(simpan.playlist_id),
            }
        }
        Err(e) => FormOutcome {
            ok: false,
            message: format!("Gagal menyimpan: {e}"),
            playlist_id: None,
        },
    }
}
