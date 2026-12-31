//! Shortcut keyboard global dan fokus keyboard (POLISH-UIUX B6): handler tombol root,
//! `Tab`/`Shift+Tab`, dan status modal.

use gpui::{Context, KeyDownEvent, Window};

use crate::model::{ActiveView, SearchState, SidebarForm};
use crate::overlay::{EditField, Overlay};
use crate::{mix_dialog, otp_dialog, text_input, Root};

impl Root {
    // ===== Fokus keyboard (B6) =====

    /// Ada lapisan modal di atas UI utama: overlay (menu/picker/edit/konfirmasi),
    /// dialog mix, OTP, atau import. Selama ini `true`, tombol lapisan dasar
    /// (player bar) bukan `tab_stop` dan tidak bereaksi ke `Enter`/`Spasi`.
    pub(crate) fn modal_aktif(&self) -> bool {
        self.overlay.is_some()
            || self.mix.is_some()
            || self.otp.is_some()
            || self.import.is_some()
            || self.quote_dialog.is_some()
            || self.social.qr_modal.is_some()
            || self.audio_panel_open
    }

    /// Pindah fokus ke tombol berikut/sebelumnya dan nyalakan mode keyboard.
    pub(crate) fn fokus_tab(&mut self, mundur: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.fokus_kb = true;
        if mundur {
            window.focus_prev();
        } else {
            window.focus_next();
        }
        // Modal Edit Playlist: `field` mengikuti input yang terakhir fokus (sorotan input
        // dan `edit_kembalikan_fokus` membacanya).
        if let Some(Overlay::EditPlaylist {
            field,
            name_focus,
            desc_focus,
            ..
        }) = &mut self.overlay
        {
            if name_focus.is_focused(window) {
                *field = EditField::Name;
            } else if desc_focus.is_focused(window) {
                *field = EditField::Desc;
            }
        }
        cx.notify();
    }

    /// Jaga fokus tetap di pohon `root` (dipanggil di awal `render`).
    ///
    /// Dialog/menu yang ditutup atau tombol yang tak dirender lagi membuat gpui jatuh ke
    /// node akar jendela, dan handler shortcut di `root` tidak terpanggil sama sekali.
    pub(crate) fn pulihkan_fokus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.root_focused {
            self.root_focus.focus(window);
            self.root_focused = true;
        }
        // B6: jaga fokus tetap di pohon `root`. Kalau elemen yang fokus hilang
        // (dialog ditutup, tombol tak dirender lagi), gpui jatuh ke node akar
        // jendela dan handler shortcut di `root` tidak terpanggil sama sekali.
        // - Modal baru ditutup → fokus balik ke root (kecuali sedang di input).
        // - Handle fokus sudah dilepas (elemennya tidak dirender lagi) → root.
        // Sengaja TIDAK memakai `contains_focused`: dialog Edit/Picker memfokuskan
        // inputnya sebelum input itu ada di frame, cek pohon akan mencurinya.
        let modal = self.modal_aktif();
        let modal_ditutup = self.modal_tadi && !modal;
        self.modal_tadi = modal;
        let fokus_input = self.search_focus.is_focused(window)
            || self.form_focus.is_focused(window)
            || self.lyrics_search_focus.is_focused(window)
            || self.track_filter_focus.is_focused(window)
            || self.accent_hex_focus.is_focused(window)
            || self.social.search_focus.is_focused(window)
            || self.social.composer_focus.is_focused(window)
            || self.social.composer_quote_focus.is_focused(window)
            || self.debar.join_focus.is_focused(window)
            || self.debar.chat_focus.is_focused(window);
        if (modal_ditutup && !fokus_input) || window.focused(cx).is_none() {
            self.root_focus.focus(window);
        }
    }

    /// Handler tombol tingkat root: fullscreen, `Tab`, dialog/menu aktif, lalu shortcut global.
    ///
    /// Urutan cabang sengaja dipertahankan: yang lebih awal menang. Hint shortcut di akhir juga
    /// tampil di tooltip player bar (`player_bar.rs`) — ubah keduanya bersamaan.
    pub(crate) fn tangani_tombol(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &ev.keystroke;

        // Mode mini punya shortcut sendiri; `Tab` tetap berpindah tombol.
        if self.mini.is_some() && ks.key != "tab" {
            self.tombol_mini(ev, window, cx);
            return;
        }

        if ks.key == "f11" || (ks.modifiers.alt && ks.key == "enter") {
            window.toggle_fullscreen();
            return;
        }

        // B6: Tab / Shift+Tab berpindah antar tombol. Input teks
        // menghentikan propagasi tombolnya sendiri, jadi Tab baru sampai
        // sini kalau fokus tidak sedang di input. Selama modal terbuka
        // hanya tombol modal yang `tab_stop` (fokus terkurung di modal).
        if ks.key == "tab" && !ks.modifiers.control && !ks.modifiers.alt && !ks.modifiers.platform {
            self.fokus_tab(ks.modifiers.shift, window, cx);
            return;
        }

        if self.social.qr_modal.is_some() {
            if ks.key == "escape" {
                self.close_qr_dialog(cx);
            }
            return;
        }

        if self.quote_dialog.is_some() {
            if ks.key == "escape" {
                self.close_quote_dialog(cx);
            }
            return;
        }

        if self.lyrics_fullscreen {
            match ks.key.as_str() {
                "f" if !ks.modifiers.control
                    && !ks.modifiers.alt
                    && !ks.modifiers.platform
                    && !self.lyrics_search_focus.is_focused(window) =>
                {
                    self.toggle_fullscreen_lyrics(cx);
                    return;
                }
                "escape" if self.lyrics_search_open => {
                    self.tutup_cari_lirik(window, cx);
                    return;
                }
                "escape" => {
                    self.toggle_fullscreen_lyrics(cx);
                    return;
                }
                // Ditahan (key repeat) tidak boleh men-toggle berulang.
                "space" if !ev.is_held => {
                    self.tekan_putar(cx);
                    return;
                }
                _ => {}
            }
        }

        if self.mix.is_some() {
            use text_input::Aksi;
            let mut nama = self
                .mix
                .as_ref()
                .map(|m| m.nama.clone())
                .unwrap_or_default();
            let aksi = text_input::kunci(&mut nama, &mut self.mix_caret, ks, 80);
            match aksi {
                Aksi::Batal => {
                    self.mix_close(cx);
                    return;
                }
                Aksi::Kirim => {
                    if let Some(m) = self.mix.as_mut() {
                        m.nama = nama;
                    }
                    mix_dialog::buat(self, cx);
                    return;
                }
                Aksi::Salin(t) | Aksi::Potong(t) => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                }
                Aksi::Tempel => {
                    if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                        text_input::sisip(&mut nama, &mut self.mix_caret, t.trim(), 80);
                    }
                }
                _ => {}
            }
            if let Some(m) = self.mix.as_mut() {
                m.nama = nama;
            }
            cx.notify();
            return;
        }

        if self.otp.is_some() {
            otp_dialog::ketik(self, ks, cx);
            return;
        }

        if self.import.is_some() {
            if ks.key == "escape" {
                self.import_close(cx);
            }
            return;
        }

        if self.audio_panel_open {
            if ks.key == "escape" {
                self.tutup_panel_audio(cx);
            }
            return;
        }

        if self.sleep_menu_open {
            if ks.key == "escape" {
                self.sleep_menu_open = false;
                cx.notify();
            }
            return;
        }

        // Overlay aktif: Esc menutup, tombol lain ditangani input overlay.
        if self.overlay.is_some() {
            if ks.key == "escape" {
                self.close_overlay(cx);
            }
            return;
        }

        let typing = self.search_focus.is_focused(window)
            || self.form_focus.is_focused(window)
            || self.lyrics_search_focus.is_focused(window)
            || self.import_focus.is_focused(window)
            || self.track_filter_focus.is_focused(window);

        if !typing && self.track_filter_open {
            use text_input::Aksi;
            match text_input::kunci(
                &mut self.track_filter,
                &mut self.track_filter_caret,
                ks,
                120,
            ) {
                Aksi::Batal => {
                    self.track_filter_open = false;
                    self.track_filter.clear();
                    self.track_filter_caret = text_input::Caret::default();
                }
                Aksi::Salin(t) | Aksi::Potong(t) => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                }
                Aksi::Tempel => {
                    if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                        text_input::sisip(
                            &mut self.track_filter,
                            &mut self.track_filter_caret,
                            t.trim(),
                            120,
                        );
                    }
                }
                _ => {}
            }
            cx.notify();
            return;
        }

        if !typing && self.pl_filter_open {
            use text_input::Aksi;
            match text_input::kunci(&mut self.pl_filter, &mut self.pl_filter_caret, ks, 120) {
                Aksi::Batal => {
                    self.pl_filter_open = false;
                    self.pl_filter.clear();
                    self.pl_filter_caret = text_input::Caret::default();
                }
                Aksi::Salin(t) | Aksi::Potong(t) => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                }
                Aksi::Tempel => {
                    if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                        text_input::sisip(
                            &mut self.pl_filter,
                            &mut self.pl_filter_caret,
                            t.trim(),
                            120,
                        );
                    }
                }
                _ => {}
            }
            cx.notify();
            return;
        }

        if ks.modifiers.control && ks.key == "m" {
            if !typing {
                self.masuk_mini(window, cx);
            }
            return;
        }
        if ks.modifiers.control && ks.key == "q" {
            self.toggle_queue_panel(cx);
            return;
        }
        if ks.modifiers.control && ks.key == "k" {
            self.fokus_cari(window, cx);
            return;
        }
        if ks.modifiers.control && ks.key == "l" {
            self.toggle_lyrics(cx);
            return;
        }
        if ks.key == "escape" && (self.profile_menu || self.create_menu || self.sort_menu_open) {
            self.profile_menu = false;
            self.create_menu = false;
            self.sort_menu_open = false;
            cx.notify();
            return;
        }
        if ks.key == "escape" && self.lyrics_fullscreen {
            self.toggle_fullscreen_lyrics(cx);
            return;
        }
        if ks.key == "escape" && self.lyrics_open {
            self.tutup_lirik_lebar(cx);
            return;
        }
        if ks.key == "escape" && self.view == ActiveView::Kaset {
            self.tutup_kaset(cx);
            return;
        }
        if ks.key == "escape" && self.view == ActiveView::Artist && self.search_query.is_empty() {
            self.tutup_artis(cx);
            return;
        }
        if ks.key == "escape" {
            if self.form_mode != SidebarForm::None {
                self.form_mode = SidebarForm::None;
                self.form_input.clear();
            } else if !self.search_query.is_empty() {
                self.search_query.clear();
                self.search_caret = text_input::Caret::default();
                self.search_state = SearchState::Idle;
                self.search_note = None;
            } else if window.is_fullscreen() {
                window.toggle_fullscreen();
                return;
            } else {
                self.search_query.clear();
                self.search_caret = text_input::Caret::default();
                self.search_state = SearchState::Idle;
                self.search_note = None;
            }
            self.root_focus.focus(window);
            cx.notify();
            return;
        }
        if ks.modifiers.control
            && ks.key == "z"
            && !typing
            && self.toast.as_ref().is_some_and(|t| t.urungkan.is_some())
        {
            self.jalankan_urungkan(cx);
            return;
        }
        if ks.modifiers.control && ks.key == "f" {
            if !typing && matches!(self.view, ActiveView::Playlist(_) | ActiveView::Favorites) {
                self.track_filter_open = true;
                self.track_filter_focus.focus(window);
                self.track_filter_caret.koreksi(&self.track_filter);
                cx.notify();
            }
            return;
        }
        if ks.modifiers.shift && ks.key == "left" {
            if !typing {
                self.tekan_prev(cx);
            }
            return;
        }
        if ks.modifiers.shift && ks.key == "right" {
            if !typing {
                self.tekan_next(cx);
            }
            return;
        }
        if typing || ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        // Hint shortcut ini juga tampil di tooltip player bar
        // (`player_bar.rs`) — ubah keduanya bersamaan.
        match ks.key.as_str() {
            // Ditahan (key repeat) tidak boleh men-toggle berulang.
            "space" if !ev.is_held => self.tekan_putar(cx),
            "left" => self.seek_delta(-5000, cx),
            "right" => self.seek_delta(5000, cx),
            "up" => self.nudge_volume(0.05, cx),
            "down" => self.nudge_volume(-0.05, cx),
            "m" => self.toggle_mute(cx),
            "s" => self.toggle_shuffle(cx),
            "r" => self.cycle_repeat(cx),
            "l" => self.toggle_lyrics(cx),
            // Lirik fullscreen (keluarnya `F`/`Esc` ditangani di atas).
            "f" if self.selected_track.is_some() => self.toggle_fullscreen_lyrics(cx),
            "q" => self.toggle_queue_panel(cx),
            _ => {}
        }
    }
}
