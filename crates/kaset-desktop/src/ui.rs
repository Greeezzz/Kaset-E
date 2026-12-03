//! Komponen UI kecil yang dipakai berulang (Tahap 5A).
//!
//! Tujuannya hanya memendekkan `main.rs`: bukan sistem komponen. Semua builder
//! mengembalikan `Div` biasa supaya pemanggil tetap bisa merantai `.on_click`,
//! `.id`, atau `.when` seperti elemen GPUI lain.

use gpui::{div, prelude::*, px, Div, SharedString, Stateful};

use crate::theme;

/// Label teknis mono (uppercase disiapkan pemanggil).
pub fn label(text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .font_family(theme::font_mono())
        .text_color(theme::muted())
        .child(text.into())
}

/// Garis pemisah 1px.
pub fn divider() -> Div {
    div().h(px(1.0)).w_full().bg(theme::line())
}

/// Tombol outline netral.
/// Tombol gaya hantu dengan bingkai & teks merah `danger`.
pub fn danger_ghost(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    ghost(id, text)
        .border_color(theme::danger())
        .text_color(theme::danger())
}

pub fn ghost(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .px_3()
        .py_1()
        .text_xs()
        .font_family(theme::font_mono())
        .border_1()
        .border_color(theme::line())
        .text_color(theme::ink())
        .hover(|s| s.bg(theme::panel_2()))
        .child(text.into())
}

/// Tombol blok kuning (aksi utama).
pub fn primary(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .px_4()
        .py_1()
        .text_xs()
        .font_family(theme::font_mono())
        .bg(theme::accent())
        .text_color(theme::accent_ink())
        .hover(|s| s.opacity(0.85))
        .child(text.into())
}

/// Tombol toggle dengan state aktif jelas (kuning penuh vs outline).
pub fn toggle(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    on: bool,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .px_3()
        .py_1()
        .text_xs()
        .font_family(theme::font_mono())
        .border_1()
        .border_color(if on { theme::accent() } else { theme::line() })
        .bg(if on { theme::accent() } else { theme::panel() })
        .text_color(if on {
            theme::accent_ink()
        } else {
            theme::muted()
        })
        .hover(|s| s.bg(theme::panel_2()))
        .child(text.into())
}

/// Empty state gaya terminal: judul mono + instruksi.
pub fn empty_state(title: &str, hint: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .py_12()
        .child(
            div()
                .text_sm()
                .font_family(theme::font_mono())
                .text_color(theme::accent_text())
                .child(SharedString::from(title.to_string())),
        )
        .child(
            div()
                .text_sm()
                .text_color(theme::muted())
                .child(SharedString::from(hint.to_string())),
        )
}

/// Strip toast melayang (diposisikan pemanggil via `.absolute()`).
pub fn toast(message: &str, color: gpui::Hsla) -> Div {
    div()
        .px_3()
        .py_2()
        .text_xs()
        .font_family(theme::font_mono())
        .bg(theme::panel())
        .border_1()
        .border_color(color)
        .border_l_4()
        .text_color(theme::ink())
        .child(SharedString::from(message.to_string()))
}
