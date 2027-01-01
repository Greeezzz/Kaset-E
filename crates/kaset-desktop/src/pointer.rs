//! Handler mouse tingkat root: seret scrollbar/sidebar/volume dan pelepasan fokus input.

use gpui::{Context, MouseButton, Window};

use crate::model::clamp_sidebar_width;
use crate::{player_bar, Root};

impl Root {
    /// Klik kiri tingkat root: akhiri mode keyboard, lepas fokus input, dan mulai seret scrollbar.
    pub(crate) fn tangani_mouse_down(
        &mut self,
        ev: &gpui::MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // B6: klik mouse mengakhiri mode navigasi keyboard.
        if self.fokus_kb {
            self.fokus_kb = false;
            cx.notify();
        }
        // Lepas fokus input aktif saat klik di luar elemen input.
        if self.search_focus.is_focused(window) {
            let bar = self.search_bounds.get();
            let drop = self.search_drop_bounds.get();
            let di_bar = bar.size.width > gpui::px(0.0) && bar.contains(&ev.position);
            let di_drop = drop.size.width > gpui::px(0.0) && drop.contains(&ev.position);
            if !di_bar && !di_drop {
                self.search_force_closed = true;
                self.root_focus.focus(window);
                cx.notify();
            }
        }
        if self.form_focus.is_focused(window)
            || self.lyrics_search_focus.is_focused(window)
            || self.track_filter_focus.is_focused(window)
            || self.accent_hex_focus.is_focused(window)
        {
            self.root_focus.focus(window);
            cx.notify();
        }
        if self.track_filter_open || self.pl_filter_open {
            self.track_filter_open = false;
            self.pl_filter_open = false;
            cx.notify();
        }
        // Seret scrollbar taktis daftar lagu.
        if self.pl_scroll_model.aktif() {
            self.pl_scroll_model
                .seret(&self.pl_scroll, f32::from(ev.position.y));
            cx.notify();
        }
        // Seret scrollbar lirik (inline / layar penuh).
        if self.seret_scrollbar_lirik(f32::from(ev.position.y)) {
            cx.notify();
        }
    }

    /// Gerak mouse tingkat root: seret sidebar/scrollbar/volume, dan lepas bila tombol sudah dilepas.
    pub(crate) fn tangani_mouse_move(&mut self, ev: &gpui::MouseMoveEvent, cx: &mut Context<Self>) {
        if ev.pressed_button != Some(MouseButton::Left) {
            let was_resizing = self.sidebar_resizing;
            let any_active = was_resizing
                || self.pl_scroll_model.aktif()
                || self.queue_scroll_model.aktif()
                || self.lirik_scroll_model.aktif()
                || self.lirik_fs_scroll_model.aktif();
            self.sidebar_resizing = false;
            self.pl_scroll_model.lepas();
            self.queue_scroll_model.lepas();
            self.lirik_scroll_model.lepas();
            self.lirik_fs_scroll_model.lepas();
            if was_resizing {
                self.simpan_sidebar_width();
            }
            if any_active {
                cx.notify();
                return;
            }
        }
        if self.sidebar_resizing {
            let baru = clamp_sidebar_width(f32::from(ev.position.x));
            if (baru - self.sidebar_width).abs() > 0.25 {
                self.sidebar_width = baru;
                cx.notify();
            }
            return;
        }
        if self.pl_scroll_model.aktif() {
            self.pl_scroll_model
                .seret(&self.pl_scroll, f32::from(ev.position.y));
            cx.notify();
            return;
        }
        if self.queue_scroll_model.aktif() {
            self.queue_scroll_model
                .seret(&self.queue_scroll, f32::from(ev.position.y));
            cx.notify();
            return;
        }
        if self.seret_scrollbar_lirik(f32::from(ev.position.y)) {
            cx.notify();
            return;
        }
        if self.vol_drag {
            let f = player_bar::frac_di(self.vol_bounds.get(), ev.position) as f32;
            self.audio.set_volume(f);
            self.audio_snap = self.audio.snapshot();
            cx.notify();
        }
        if self.hue_drag {
            let f = player_bar::frac_di(self.hue_bounds.get(), ev.position) as f32;
            self.set_accent_hsv(
                f * 360.0,
                self.accent_sat.max(0.15),
                self.accent_val.max(0.25),
                cx,
            );
        }
        if self.sv_drag {
            let b = self.sv_bounds.get();
            let w = f32::from(b.size.width).max(1.0);
            let h = f32::from(b.size.height).max(1.0);
            let s = ((f32::from(ev.position.x) - f32::from(b.origin.x)) / w).clamp(0.0, 1.0);
            let v = (1.0 - (f32::from(ev.position.y) - f32::from(b.origin.y)) / h).clamp(0.0, 1.0);
            self.set_accent_hsv(self.accent_hue, s, v, cx);
        }
        if self.wp_opacity_drag {
            let f = player_bar::frac_di(self.wp_opacity_bounds.get(), ev.position) as f32;
            let op = 0.10 + f * 0.90;
            self.set_wallpaper_opacity(op, cx);
        }
        if self.ui_opacity_drag {
            let f = player_bar::frac_di(self.ui_opacity_bounds.get(), ev.position) as f32;
            let span = crate::theme::UI_OPACITY_MAX - crate::theme::UI_OPACITY_MIN;
            self.set_ui_opacity(crate::theme::UI_OPACITY_MIN + f * span, cx);
        }
    }

    /// Tombol kiri dilepas (di dalam maupun di luar jendela): akhiri semua seret dan seek.
    pub(crate) fn lepas_mouse(&mut self, cx: &mut Context<Self>) {
        self.vol_drag = false;
        if self.hue_drag || self.sv_drag {
            self.hue_drag = false;
            self.sv_drag = false;
            self.simpan_accent_custom();
        }
        if self.wp_opacity_drag {
            self.wp_opacity_drag = false;
            self.simpan_wallpaper_opacity();
        }
        if self.ui_opacity_drag {
            self.ui_opacity_drag = false;
            self.simpan_ui_opacity();
        }
        self.lepas_eq();
        if self.sidebar_resizing {
            self.sidebar_resizing = false;
            self.simpan_sidebar_width();
        }
        self.pl_scroll_model.lepas();
        self.queue_scroll_model.lepas();
        self.lirik_scroll_model.lepas();
        self.lirik_fs_scroll_model.lepas();
        player_bar::selesaikan_seek(self, cx);
        cx.notify();
    }
}
