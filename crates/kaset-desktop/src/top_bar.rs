//! Top bar: profil (kiri), Home + Search (tengah), ruang kosong (kanan).

use gpui::{div, prelude::*, px, Context, Div, Stateful, Window};

use crate::{assets, theme, ui, ActiveView, Root, SidebarForm};

pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    let gelap = theme::mode() == theme::Mode::Dark;
    let _ = gelap;

    let kiri = div().flex().flex_row().items_center().gap_1().child(
        div()
            .id("profile-btn")
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_1()
            .py_1()
            .rounded_md()
            .cursor_pointer()
            .hover(|s| s.bg(theme::panel_2()))
            .on_click(cx.listener(|this, _, _w, cx| {
                this.profile_menu = !this.profile_menu;
                cx.notify();
            }))
            .child(
                div()
                    .w(px(30.0))
                    .h(px(30.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(theme::panel_2())
                    .child(assets::icon("user", 16.0, theme::accent_text())),
            )
            .child(assets::icon(
                "sort",
                12.0,
                if root.profile_menu {
                    theme::accent_text()
                } else {
                    theme::muted()
                },
            )),
    );

    let tengah = div()
        .flex_1()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            div()
                .id("home-btn")
                .flex_none()
                .w(px(34.0))
                .h(px(34.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .cursor_pointer()
                .hover(|s| s.bg(theme::panel_2()))
                .on_click(cx.listener(|this, _, _w, cx| this.set_view(ActiveView::Home, cx)))
                .child(assets::icon(
                    "home",
                    18.0,
                    if root.view == ActiveView::Home {
                        theme::accent_text()
                    } else {
                        theme::muted()
                    },
                )),
        )
        .child(
            div()
                .w_full()
                .max_w(px(560.0))
                .child(root.render_search(window, cx)),
        );

    div()
        .w_full()
        .h(px(56.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_3()
        .bg(theme::bg())
        .border_b_1()
        .border_color(theme::line())
        .child(kiri)
        .child(tengah)
        .child(div().w(px(120.0)))
}

fn baris(
    id: &'static str,
    nama: &'static str,
    label: &'static str,
    cx: &mut Context<Root>,
    aksi: fn(&mut Root, &mut Context<Root>),
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_2()
        .py_2()
        .rounded_md()
        .cursor_pointer()
        .hover(|s| s.bg(theme::panel_2()))
        .on_click(cx.listener(move |this, _, _w, cx| aksi(this, cx)))
        .child(assets::icon(nama, 15.0, theme::muted()))
        .child(
            div()
                .text_sm()
                .font_family(theme::font_body())
                .text_color(theme::ink())
                .child(label),
        )
}

/// Tombol create popover di header sidebar (dipakai sidebar).
/// Isi dropdown profil; diposisikan oleh layer overlay di `Root::render`.
pub fn profile_menu(_root: &Root, cx: &mut Context<Root>) -> Stateful<Div> {
    let gelap = theme::mode() == theme::Mode::Dark;
    div()
        .id("profile-menu")
        .w(px(240.0))
        .flex()
        .flex_col()
        .p_1()
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .shadow_lg()
        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
        .child(
            div()
                .px_2()
                .py_2()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::accent_text())
                        .child("PROFIL // KASET"),
                )
                .child(
                    div()
                        .text_sm()
                        .font_family(theme::font_body())
                        .text_color(theme::ink())
                        .child("Pemilik Lokal"),
                ),
        )
        .child(ui::divider())
        .child(baris("pm-stats", "stats", "STATISTIK", cx, |this, cx| {
            this.profile_menu = false;
            this.set_view(ActiveView::Stats, cx);
        }))
        .child(baris(
            "pm-hist",
            "history",
            "RIWAYAT PUTAR",
            cx,
            |this, cx| {
                this.profile_menu = false;
                this.set_view(ActiveView::History, cx);
            },
        ))
        .child(baris("pm-set", "settings", "PENGATURAN", cx, |this, cx| {
            this.profile_menu = false;
            this.set_view(ActiveView::Settings, cx);
        }))
        .child(ui::divider())
        .child(baris(
            "pm-tema",
            if gelap { "sun" } else { "moon" },
            if gelap {
                "TEMA: TERMINAL KERTAS"
            } else {
                "TEMA: TERMINAL MALAM"
            },
            cx,
            |this, cx| this.toggle_theme(cx),
        ))
}

pub fn menu_buat(root: &Root, cx: &mut Context<Root>) -> Stateful<Div> {
    let _ = root;
    div()
        .id("pl-create-menu")
        .w(px(220.0))
        .flex()
        .flex_col()
        .p_1()
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .shadow_lg()
        .child(aksi_buat(
            "pc-baru",
            "Buat Playlist Baru",
            cx,
            |this, cx| {
                this.create_menu = false;
                this.open_form(SidebarForm::NewPlaylist, cx);
            },
        ))
        .child(aksi_buat("pc-mix", "Mix Playlist", cx, |this, cx| {
            this.create_menu = false;
            crate::mix_dialog::buka(this);
            cx.notify();
        }))
        .child(aksi_buat(
            "pc-yt",
            "Impor Tautan YouTube",
            cx,
            |this, cx| {
                this.create_menu = false;
                this.open_form(SidebarForm::ImportYt, cx);
            },
        ))
        .child(aksi_buat("pc-csv", "Impor CSV / JSON", cx, |this, cx| {
            this.create_menu = false;
            this.pick_csv_file(cx);
        }))
}

fn aksi_buat(
    id: &'static str,
    label: &'static str,
    cx: &mut Context<Root>,
    aksi: fn(&mut Root, &mut Context<Root>),
) -> Stateful<Div> {
    div()
        .id(id)
        .px_2()
        .py_2()
        .rounded_md()
        .cursor_pointer()
        .hover(|s| s.bg(theme::panel_2()))
        .on_click(cx.listener(move |this, _, _w, cx| aksi(this, cx)))
        .child(
            div()
                .text_sm()
                .font_family(theme::font_body())
                .text_color(theme::ink())
                .child(label),
        )
}
