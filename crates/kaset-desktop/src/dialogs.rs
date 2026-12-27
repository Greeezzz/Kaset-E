//! Overlay & dialog modal: menu konteks, picker playlist, edit playlist, konfirmasi hapus.

use std::time::{Duration, Instant};

use gpui::{Context, FocusHandle, KeyDownEvent, Window};

use kaset_core::db;

use crate::model::{muat_playlist, PlaylistRow, ToastKind, TrackRow};
use crate::overlay::{EditField, Overlay};
use crate::{overlay, text_input, Root};

impl Root {
    /// Ada lapisan mengambang yang sedang menangkap input.
    fn overlay_aktif(&self) -> bool {
        self.overlay.is_some() || self.sort_menu_open || self.profile_menu || self.create_menu
    }

    /// Klik baru saja menutup lapisan; abaikan klik di belakangnya.
    pub(crate) fn klik_diblokir(&self) -> bool {
        self.overlay_aktif()
            || self
                .suppress_click_until
                .is_some_and(|t| Instant::now() < t)
    }

    pub(crate) fn tahan_klik(&mut self) {
        self.suppress_click_until = Some(Instant::now() + Duration::from_millis(120));
    }

    pub(crate) fn mix_close(&mut self, cx: &mut Context<Self>) {
        self.mix = None;
        cx.notify();
    }

    // ===== Overlay =====
    pub(crate) fn close_overlay(&mut self, cx: &mut Context<Self>) {
        self.overlay = None;
        self.tahan_klik();
        cx.notify();
    }

    pub(crate) fn open_playlist_menu_at(
        &mut self,
        pl: &PlaylistRow,
        pos: (f32, f32),
        cx: &mut Context<Self>,
    ) {
        self.overlay = Some(Overlay::PlaylistMenu {
            id: pl.id,
            name: pl.name.clone(),
            pos: Some(pos),
        });
        cx.notify();
    }

    pub(crate) fn open_track_menu_at(
        &mut self,
        trk: &TrackRow,
        playlist_id: Option<i64>,
        pos: (f32, f32),
        cx: &mut Context<Self>,
    ) {
        self.overlay = Some(Overlay::TrackMenu {
            track: trk.clone(),
            playlist_id,
            pos: Some(pos),
        });
        cx.notify();
    }

    pub(crate) fn open_picker(
        &mut self,
        trk: TrackRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // B6: input nama playlist baru ikut urutan Tab bersama tombol picker.
        let focus = cx.focus_handle().tab_stop(true);
        focus.focus(window);
        self.overlay = Some(Overlay::Picker {
            track: trk,
            new_name: String::new(),
            new_caret: text_input::Caret::default(),
            focus,
            creating: false,
        });
        cx.notify();
    }

    pub(crate) fn picker_start_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Overlay::Picker {
            creating,
            focus,
            new_caret,
            new_name,
            ..
        }) = &mut self.overlay
        {
            *creating = true;
            *new_caret = text_input::Caret::di_akhir(new_name);
            focus.focus(window);
        }
        cx.notify();
    }

    pub(crate) fn picker_key(
        &mut self,
        ev: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use text_input::Aksi;
        let aksi = {
            let Some(Overlay::Picker {
                new_name,
                new_caret,
                creating,
                ..
            }) = &mut self.overlay
            else {
                return;
            };
            if !*creating {
                return;
            }
            text_input::kunci(new_name, new_caret, &ev.keystroke, 80)
        };
        match aksi {
            Aksi::Kirim => self.picker_create(cx),
            Aksi::Batal => self.close_overlay(cx),
            Aksi::Salin(t) | Aksi::Potong(t) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                cx.notify();
            }
            Aksi::Tempel => {
                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    if let Some(Overlay::Picker {
                        new_name,
                        new_caret,
                        ..
                    }) = &mut self.overlay
                    {
                        text_input::sisip(new_name, new_caret, t.trim(), 80);
                    }
                }
                cx.notify();
            }
            _ => cx.notify(),
        }
    }

    pub(crate) fn pick_playlist(&mut self, pid: i64, trk: &TrackRow, cx: &mut Context<Self>) {
        let track = trk.to_track();
        match db::playlist::add_track(&self.state.db, pid, &track) {
            Ok(()) => {
                crate::seasonal_ui::catat_interaksi_harian(&self.state.db);
                self.load = muat_playlist(&self.state);
                self.saved_dirty = true;
                self.jadwalkan_auto_sync();
                if let Some(pl) = self.load.playlists.iter().find(|p| p.id == pid) {
                    self.show_toast(
                        format!("{} {}", self.bi("Ditambahkan ke", "Added to"), pl.name),
                        ToastKind::Ok,
                    );
                }
                self.close_overlay(cx);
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

    pub(crate) fn picker_create(&mut self, cx: &mut Context<Self>) {
        let Some(Overlay::Picker {
            track, new_name, ..
        }) = &self.overlay
        else {
            return;
        };
        let name = new_name.trim().to_string();
        if name.is_empty() {
            let msg = self.bi("Nama playlist belum diisi", "Please enter a playlist name");
            self.show_toast(msg, ToastKind::Danger);
            cx.notify();
            return;
        }
        let trk = track.clone();
        match db::playlist::create(&self.state.db, &name) {
            Ok(pl) => {
                let t = trk.to_track();
                if let Err(e) = db::playlist::add_track(&self.state.db, pl.id, &t) {
                    self.show_toast(
                        format!("{}: {e}", self.bi("Gagal", "Failed")),
                        ToastKind::Danger,
                    );
                } else {
                    crate::seasonal_ui::catat_interaksi_harian(&self.state.db);
                    self.show_toast(
                        format!(
                            "{} {name}",
                            self.bi("Dibuat & ditambahkan ke", "Created & added to")
                        ),
                        ToastKind::Ok,
                    );
                }
                self.load = muat_playlist(&self.state);
                self.saved_dirty = true;
                self.jadwalkan_auto_sync();
                self.close_overlay(cx);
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

    pub(crate) fn open_profile_photo_menu(&mut self, cx: &mut Context<Self>) {
        self.overlay = Some(Overlay::ProfilePhotoMenu);
        cx.notify();
    }

    pub(crate) fn open_edit_profile_name(
        &mut self,
        current_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name_focus = cx.focus_handle().tab_stop(true);
        let handle_focus = cx.focus_handle().tab_stop(true);
        let bio_focus = cx.focus_handle().tab_stop(true);
        let caret = text_input::Caret::di_akhir(&current_name);
        let handle = self.effective_handle();
        let handle_caret = text_input::Caret::di_akhir(&handle);
        let bio = self.profile_bio.clone();
        let bio_caret = text_input::Caret::di_akhir(&bio);
        self.social.handle_check = crate::social_state::HandleCheckState::Idle;
        self.social.handle_check_pending = None;
        name_focus.focus(window);
        self.overlay = Some(Overlay::EditProfileName {
            name: current_name,
            caret,
            focus: name_focus,
            handle,
            handle_caret,
            handle_focus,
            bio,
            bio_caret,
            bio_focus,
            field: EditField::Name,
        });
        cx.notify();
    }

    pub(crate) fn profile_edit_focus(
        &mut self,
        target: EditField,
        handle: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        handle.focus(window);
        if let Some(Overlay::EditProfileName { field, .. }) = &mut self.overlay {
            *field = target;
        }
        cx.notify();
    }

    pub(crate) fn profile_name_key(
        &mut self,
        target: EditField,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ev.keystroke.key == "tab" {
            self.fokus_tab(ev.keystroke.modifiers.shift, window, cx);
            return;
        }
        use text_input::Aksi;
        let (aksi, handle_snapshot) = {
            let Some(Overlay::EditProfileName {
                name,
                caret,
                handle,
                handle_caret,
                bio,
                bio_caret,
                ..
            }) = &mut self.overlay
            else {
                return;
            };
            let aksi = match target {
                EditField::Name => text_input::kunci(name, caret, &ev.keystroke, 40),
                EditField::Handle => text_input::kunci(handle, handle_caret, &ev.keystroke, 24),
                EditField::Desc => text_input::kunci(bio, bio_caret, &ev.keystroke, 140),
            };
            (aksi, (target == EditField::Handle).then(|| handle.clone()))
        };
        match aksi {
            Aksi::Batal => self.close_overlay(cx),
            Aksi::Kirim => self.save_profile_name(cx),
            Aksi::Salin(t) | Aksi::Potong(t) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                if let Some(h) = handle_snapshot {
                    self.schedule_handle_check(&h);
                }
                cx.notify();
            }
            Aksi::Tempel => {
                let mut pasted_handle = None;
                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    if let Some(Overlay::EditProfileName {
                        name,
                        caret,
                        handle,
                        handle_caret,
                        bio,
                        bio_caret,
                        ..
                    }) = &mut self.overlay
                    {
                        match target {
                            EditField::Name => text_input::sisip(name, caret, t.trim(), 40),
                            EditField::Handle => {
                                text_input::sisip(
                                    handle,
                                    handle_caret,
                                    t.trim().trim_start_matches('@'),
                                    24,
                                );
                                pasted_handle = Some(handle.clone());
                            }
                            EditField::Desc => text_input::sisip(bio, bio_caret, t.trim(), 140),
                        }
                    }
                }
                if let Some(h) = pasted_handle {
                    self.schedule_handle_check(&h);
                }
                cx.notify();
            }
            Aksi::Berubah => {
                if let Some(h) = handle_snapshot {
                    self.schedule_handle_check(&h);
                }
                cx.notify();
            }
            _ => cx.notify(),
        }
    }

    pub(crate) fn save_profile_name(&mut self, cx: &mut Context<Self>) {
        let Some(Overlay::EditProfileName {
            name, handle, bio, ..
        }) = &self.overlay
        else {
            return;
        };
        let clean = name.trim().to_string();
        let clean_bio = bio.trim().to_string();
        let raw_handle = handle.trim().trim_start_matches('@').to_string();
        if clean.is_empty() {
            let msg = self.bi(
                "Nama tampilan tidak boleh kosong",
                "Display name cannot be empty",
            );
            self.show_toast(msg, ToastKind::Danger);
            cx.notify();
            return;
        }
        let valid_handle = match kaset_core::social::validate_handle(&raw_handle) {
            Ok(h) => h,
            Err(e) => {
                self.show_toast(e.to_string(), ToastKind::Danger);
                cx.notify();
                return;
            }
        };
        if matches!(
            &self.social.handle_check,
            crate::social_state::HandleCheckState::Taken(h) if h == &valid_handle
        ) {
            self.show_toast(
                self.bi(
                    "Handle sudah dipakai pengguna lain",
                    "This handle is already taken",
                ),
                ToastKind::Danger,
            );
            cx.notify();
            return;
        }
        let _ = db::set_setting(&self.state.db, "profile.display_name", &clean);
        let _ = db::set_setting(&self.state.db, "profil_nama", &clean);
        let _ = db::set_setting(&self.state.db, "profile.bio", &clean_bio);
        let _ = db::set_setting(
            &self.state.db,
            crate::social_state::SETTING_PROFILE_HANDLE,
            &valid_handle,
        );
        self.profile_display_name = Some(clean.clone());
        self.profile_bio = clean_bio;
        self.social.my_handle = valid_handle;
        if let Some(sesi) = self.auth.session.as_mut() {
            sesi.name = clean;
        }
        self.jadwalkan_auto_sync();
        self.push_public_profile_async();
        let msg = self.bi("Profil diperbarui", "Profile updated");
        self.show_toast(msg, ToastKind::Ok);
        self.close_overlay(cx);
    }

    // ===== Edit playlist =====
    pub(crate) fn open_edit_playlist(
        &mut self,
        id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pl) = self.load.playlists.iter().find(|p| p.id == id) else {
            return;
        };
        let name = pl.name.clone();
        let desc = pl.description.clone().unwrap_or_default();
        // B6: kedua input ikut urutan Tab bersama chip/tombol modal (seperti picker).
        let name_focus = cx.focus_handle().tab_stop(true);
        let desc_focus = cx.focus_handle().tab_stop(true);
        self.track_filter_open = false;
        self.pl_filter_open = false;
        name_focus.focus(window);
        self.overlay = Some(Overlay::EditPlaylist {
            id,
            name_caret: text_input::Caret::di_akhir(&name),
            desc_caret: text_input::Caret::di_akhir(&desc),
            name,
            desc,
            mode: pl.cover_mode.clone(),
            field: EditField::Name,
            name_focus,
            desc_focus,
        });
        cx.notify();
    }

    pub(crate) fn edit_focus(
        &mut self,
        field: EditField,
        handle: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        handle.focus(window);
        if let Some(Overlay::EditPlaylist { field: f, .. }) = &mut self.overlay {
            *f = field;
        }
        cx.notify();
    }

    /// Klik mouse pada chip/tombol cover tidak boleh mencuri fokus dari input: sebelum B6
    /// tombol itu tidak fokusable, jadi mengetik nama bisa dilanjutkan setelah memilih
    /// mode cover. Mode keyboard (`fokus_kb`) dibiarkan — fokus tetap di tombol yang
    /// ditekan lewat `Enter`/`Spasi`.
    pub(crate) fn edit_kembalikan_fokus(&self, window: &mut Window) {
        if self.fokus_kb {
            return;
        }
        if let Some(Overlay::EditPlaylist {
            field,
            name_focus,
            desc_focus,
            ..
        }) = &self.overlay
        {
            match field {
                EditField::Name => name_focus.focus(window),
                EditField::Desc | EditField::Handle => desc_focus.focus(window),
            }
        }
    }

    pub(crate) fn edit_key(
        &mut self,
        field: EditField,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ev.keystroke.key == "tab" {
            // B6: input menghentikan propagasi tombolnya, jadi `Tab` tidak sampai ke handler
            // root dan harus dialihkan di sini. Urutan: Nama → Bio → chip/tombol modal →
            // (balik ke Nama); `Shift+Tab` kebalikannya.
            self.fokus_tab(ev.keystroke.modifiers.shift, window, cx);
            return;
        }
        use text_input::Aksi;
        let aksi = {
            let Some(Overlay::EditPlaylist {
                name,
                desc,
                name_caret,
                desc_caret,
                ..
            }) = &mut self.overlay
            else {
                return;
            };
            match field {
                EditField::Name => text_input::kunci(name, name_caret, &ev.keystroke, 60),
                EditField::Desc | EditField::Handle => {
                    text_input::kunci(desc, desc_caret, &ev.keystroke, 180)
                }
            }
        };
        match aksi {
            Aksi::Kirim => {
                if let Some(Overlay::EditPlaylist { id, .. }) = &self.overlay {
                    let id = *id;
                    self.save_edit_playlist(id, cx);
                }
            }
            Aksi::Batal => self.close_overlay(cx),
            Aksi::Salin(t) | Aksi::Potong(t) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                cx.notify();
            }
            Aksi::Tempel => {
                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    if let Some(Overlay::EditPlaylist {
                        name,
                        desc,
                        name_caret,
                        desc_caret,
                        ..
                    }) = &mut self.overlay
                    {
                        match field {
                            EditField::Name => {
                                text_input::sisip(name, name_caret, t.trim(), 60);
                            }
                            EditField::Desc | EditField::Handle => {
                                text_input::sisip(desc, desc_caret, t.trim(), 180);
                            }
                        }
                    }
                }
                cx.notify();
            }
            _ => cx.notify(),
        }
    }

    pub(crate) fn save_edit_playlist(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(Overlay::EditPlaylist { name, desc, .. }) = &self.overlay else {
            return;
        };
        if name.trim().is_empty() {
            let msg = self.bi(
                "Nama playlist tidak boleh kosong",
                "Playlist name cannot be empty",
            );
            self.show_toast(msg, ToastKind::Danger);
            cx.notify();
            return;
        }
        let name = name.clone();
        let desc = desc.clone();
        match overlay::simpan_detail(self, id, &name, &desc) {
            Ok(()) => {
                self.load = muat_playlist(&self.state);
                self.saved_dirty = true;
                self.jadwalkan_auto_sync();
                if let Some(sel) = self.selected_playlist.as_mut() {
                    if sel.id == id {
                        sel.name = name.clone();
                        sel.description = if desc.trim().is_empty() {
                            None
                        } else {
                            Some(desc.clone())
                        };
                    }
                }
                let msg = self.bi("Playlist diperbarui", "Playlist updated");
                self.show_toast(msg, ToastKind::Ok);
                self.close_overlay(cx);
            }
            Err(e) => {
                self.show_toast(
                    format!("{}: {e}", self.bi("Gagal menyimpan", "Failed to save")),
                    ToastKind::Danger,
                );
                cx.notify();
            }
        }
    }

    pub(crate) fn open_confirm_delete(&mut self, id: i64, cx: &mut Context<Self>) {
        let name = self
            .load
            .playlists
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Playlist".into());
        self.overlay = Some(Overlay::ConfirmDelete { id, name });
        cx.notify();
    }
}
