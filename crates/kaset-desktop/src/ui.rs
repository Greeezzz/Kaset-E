//! Komponen UI kecil yang dipakai berulang (Tahap 5A).
//!
//! Tujuannya hanya memendekkan `main.rs`: bukan sistem komponen. Semua builder
//! mengembalikan `Div` biasa supaya pemanggil tetap bisa merantai `.on_click`,
//! `.id`, atau `.when` seperti elemen GPUI lain.

use gpui::{div, prelude::*, px, AnyView, App, Div, SharedString, Stateful, Window};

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

/// CTA primer bergaya mockup: blok aksen dengan sudut nyaris siku (chamfer
/// didekati radius 3 px karena GPUI tidak punya clip-path), label mono tebal.
pub fn cta(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .flex_none()
        .h(px(36.0))
        .px_4()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .bg(theme::accent())
        .text_color(theme::accent_ink())
        .text_size(theme::ts_label())
        .font_family(theme::font_mono())
        .font_weight(gpui::FontWeight::BOLD)
        .hover(|s| s.opacity(0.86))
        .child(text.into())
}

/// Chip kecil bergaya mockup (`mc-pill`): latar panel-2, teks redup, aktif
/// memakai aksen penuh.
pub fn pill(id: impl Into<SharedString>, text: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .flex_none()
        .h(px(24.0))
        .px_2p5()
        .flex()
        .items_center()
        .rounded(theme::r_micro())
        .border_1()
        .border_color(if on { theme::accent() } else { theme::line() })
        .bg(if on {
            theme::accent()
        } else {
            theme::panel_2()
        })
        .text_color(if on {
            theme::accent_ink()
        } else {
            theme::muted()
        })
        .text_size(theme::ts_label())
        .font_family(theme::font_mono())
        .font_weight(gpui::FontWeight::MEDIUM)
        .whitespace_nowrap()
        .hover(|s| {
            if on {
                s.opacity(0.88)
            } else {
                s.bg(theme::panel_3()).text_color(theme::ink())
            }
        })
        .child(text.into())
}

/// Badge angka kecil berlatar aksen transparan (`6 FIXES`, `#042 / 479`).
pub fn badge(_id: impl Into<SharedString>, text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px_2()
        .h(px(20.0))
        .flex()
        .items_center()
        .rounded(theme::r_micro())
        .bg(theme::accent_soft())
        .text_color(theme::accent_text())
        .text_size(theme::ts_label())
        .font_family(theme::font_mono())
        .font_weight(gpui::FontWeight::BOLD)
        .child(text.into())
}

/// Kartu permukaan mockup (`.surface-card`): panel, garis tipis, sudut 14 px.
pub fn surface_card() -> Div {
    bracketed(
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .rounded(theme::r_micro())
            .bg(theme::panel())
            .border_1()
            .border_color(theme::line()),
    )
}

/// Corner bracket Endfield: siku 10 px di kiri-atas & kanan-bawah.
///
/// Pengganti chamfer (GPUI tidak punya clip-path). Siku digambar sebagai
/// child `absolute` sehingga tidak ikut alur flex/gap pemanggil; elemen dibuat
/// `relative` di sini. Dekoratif murni — tanpa interaksi.
pub fn bracketed(el: Div) -> Div {
    let siku = |atas: bool| {
        let d = div()
            .absolute()
            .w(px(10.0))
            .h(px(10.0))
            .border_color(theme::line_strong());
        if atas {
            d.top_0().left_0().border_t_2().border_l_2()
        } else {
            d.bottom_0().right_0().border_b_2().border_r_2()
        }
    };
    el.relative().child(siku(true)).child(siku(false))
}

/// Garis aksen pendek di atas judul halaman (`AccentHairline`).
pub fn hairline() -> Div {
    div()
        .w(px(28.0))
        .h(px(2.0))
        .rounded(theme::r_micro())
        .bg(theme::accent())
}

/// Pemisah tipis di dalam kartu.
pub fn card_rule() -> Div {
    div().h(px(1.0)).w_full().bg(theme::line())
}

/// Switch pill taktis (mockup `.pill-switch`). Aksi dipasang pemanggil.
pub fn switch(id: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex_none()
        .relative()
        .w(px(44.0))
        .h(px(24.0))
        .rounded(theme::r_micro())
        .cursor_pointer()
        .bg(if on {
            theme::accent()
        } else {
            theme::panel_3()
        })
        .border_1()
        .border_color(if on {
            theme::accent()
        } else {
            theme::line_strong()
        })
        .child(
            div()
                .absolute()
                .top(px(2.0))
                .left(if on { px(22.0) } else { px(2.0) })
                .w(px(18.0))
                .h(px(18.0))
                .rounded(theme::r_micro())
                .bg(if on {
                    theme::accent_ink()
                } else {
                    theme::muted()
                }),
        )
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

/// Tooltip taktis (label mono + hint shortcut opsional di kotak kecil).
///
/// Dipasang lewat `.tooltip(ui::tip("ACAK", Some("S")))` pada elemen ber-`id`.
pub struct Tip {
    label: SharedString,
    kunci: Option<SharedString>,
}

impl Render for Tip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .bg(theme::panel_3())
            .border_1()
            .border_color(theme::line_strong())
            .text_size(theme::ts_label())
            .font_family(theme::font_mono())
            .text_color(theme::ink())
            .child(self.label.clone())
            .when_some(self.kunci.clone(), |el, k| {
                el.child(
                    div()
                        .px_1()
                        .border_1()
                        .border_color(theme::line_strong())
                        .text_color(theme::accent_text())
                        .child(k),
                )
            })
    }
}

/// Builder tooltip untuk `StatefulInteractiveElement::tooltip`.
pub fn tip(
    label: &'static str,
    kunci: Option<&'static str>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |_window, cx| {
        cx.new(|_| Tip {
            label: SharedString::from(label),
            kunci: kunci.map(SharedString::from),
        })
        .into()
    }
}
