//! Top bar: profil (kiri), Home + Search (tengah), ruang kosong (kanan).

use gpui::{div, prelude::*, px, Context, Div, SharedString, Stateful, Window};

use crate::model::{ActiveView, SidebarForm};
use crate::{anim, assets, theme, ui, Root};

pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    let gelap = theme::mode() == theme::Mode::Dark;
    let _ = gelap;

    let kiri = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2p5()
        .flex_none()
        .min_w(px(180.0))
        .child(
            div()
                .id("brand-home-btn")
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .hover(|s| s.opacity(0.86))
                .on_click(cx.listener(|this, _, _w, cx| this.set_view(ActiveView::Home, cx)))
                .child(
                    div()
                        .w(px(28.0))
                        .h(px(28.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(3.0))
                        .bg(theme::accent())
                        .text_color(theme::accent_ink())
                        .text_size(theme::ts_title())
                        .font_family(theme::font_display())
                        .font_weight(gpui::FontWeight::BOLD)
                        .child("K"),
                )
                .child(
                    div()
                        .text_size(theme::ts_title())
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::ink())
                        .child("Kaset"),
                ),
        )
        .child(div().h(px(16.0)).w(px(1.0)).bg(theme::line_strong()))
        .child(
            div()
                .id("profile-btn")
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .pl_1()
                .pr_2p5()
                .py_1()
                .rounded(theme::r_micro())
                .bg(theme::panel())
                .border_1()
                .border_color(if root.profile_menu {
                    theme::accent()
                } else {
                    theme::line()
                })
                .cursor_pointer()
                .hover(|s| s.bg(theme::panel_2()))
                .on_click(cx.listener(|this, _, _w, cx| {
                    this.profile_menu = !this.profile_menu;
                    if this.profile_menu {
                        this.create_menu = false;
                        this.sort_menu_open = false;
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .w(px(24.0))
                        .h(px(24.0))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .rounded(theme::r_micro())
                        .overflow_hidden()
                        .bg(theme::panel_2())
                        .when_some(root.auth.avatar(), |el, path| {
                            el.child(
                                gpui::img(path)
                                    .w_full()
                                    .h_full()
                                    .object_fit(gpui::ObjectFit::Cover),
                            )
                        })
                        .when(root.auth.avatar().is_none(), |el| {
                            el.child(assets::icon("user", 13.0, theme::accent_text()))
                        }),
                )
                .child(
                    div()
                        .max_w(px(100.0))
                        .text_xs()
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme::muted())
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(SharedString::from(root.auth.nama().to_string())),
                )
                .child(assets::icon(
                    "sort",
                    11.0,
                    if root.profile_menu {
                        theme::accent_text()
                    } else {
                        theme::muted()
                    },
                ))
                .when(root.auth.syncing, |el| {
                    // Indikator sinkron: bar scan taktis mini (bukan glyph
                    // ◐◓◑◒ yang bentuknya bergantung font fallback).
                    el.child(
                        div()
                            .flex_none()
                            .w(px(18.0))
                            .child(anim::tactical_scanner_bar(
                                root.anim_phase,
                                theme::accent_text(),
                            )),
                    )
                }),
        );

    let home_aktif = root.view == ActiveView::Home;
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
                .w(px(36.0))
                .h(px(36.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::r_micro())
                .bg(theme::panel())
                .border_1()
                .border_color(if home_aktif {
                    theme::accent()
                } else {
                    theme::line()
                })
                .cursor_pointer()
                .hover(|s| s.bg(theme::panel_2()))
                .on_click(cx.listener(|this, _, _w, cx| this.set_view(ActiveView::Home, cx)))
                .child(assets::icon(
                    "home",
                    16.0,
                    if home_aktif {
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

    let stats_aktif = root.view == ActiveView::Stats;
    let settings_aktif = root.view == ActiveView::Settings;
    let kanan = div()
        .flex_none()
        .min_w(px(120.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
        .gap_1p5()
        .child(
            div()
                .id("top-stats-btn")
                .w(px(32.0))
                .h(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::r_micro())
                .bg(theme::panel())
                .border_1()
                .border_color(if stats_aktif {
                    theme::accent()
                } else {
                    theme::line()
                })
                .cursor_pointer()
                .hover(|s| s.bg(theme::panel_2()))
                .on_click(cx.listener(|this, _, _w, cx| this.set_view(ActiveView::Stats, cx)))
                .child(assets::icon(
                    "stats",
                    15.0,
                    if stats_aktif {
                        theme::accent_text()
                    } else {
                        theme::muted()
                    },
                )),
        )
        .child(
            div()
                .id("top-settings-btn")
                .w(px(32.0))
                .h(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::r_micro())
                .bg(theme::panel())
                .border_1()
                .border_color(if settings_aktif {
                    theme::accent()
                } else {
                    theme::line()
                })
                .cursor_pointer()
                .hover(|s| s.bg(theme::panel_2()))
                .on_click(cx.listener(|this, _, _w, cx| this.set_view(ActiveView::Settings, cx)))
                .child(assets::icon(
                    "settings",
                    15.0,
                    if settings_aktif {
                        theme::accent_text()
                    } else {
                        theme::muted()
                    },
                )),
        );

    div()
        .w_full()
        .h(px(54.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_3p5()
        .bg(theme::bg())
        .border_b_1()
        .border_color(theme::line())
        .child(kiri)
        .child(tengah)
        .child(kanan)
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
        .rounded(theme::r_micro())
        .cursor_pointer()
        .hover(|s| s.bg(theme::panel_2()))
        .on_click(cx.listener(move |this, _, _w, cx| aksi(this, cx)))
        .child(assets::icon(nama, 15.0, theme::muted()).flex_none())
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_sm()
                .font_family(theme::font_body())
                .text_color(theme::ink())
                .child(label),
        )
}

/// Tombol create popover di header sidebar (dipakai sidebar).
/// Isi dropdown profil; diposisikan oleh layer overlay di `Root::render`.
pub fn profile_menu(root: &Root, cx: &mut Context<Root>) -> Stateful<Div> {
    let gelap = theme::mode() == theme::Mode::Dark;
    let masuk = root.auth.masuk();
    let mut head = div()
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
                .child(if masuk {
                    "PROFIL // GOOGLE"
                } else {
                    "PROFIL // KASET"
                }),
        )
        .child(
            div()
                .text_sm()
                .font_family(theme::font_body())
                .text_color(theme::ink())
                .child(SharedString::from(root.auth.nama().to_string())),
        );
    if let Some(email) = root.auth.email() {
        head = head.child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .whitespace_nowrap()
                .overflow_hidden()
                .child(SharedString::from(email.to_string())),
        );
    }
    head = head.child(
        div()
            .text_xs()
            .font_family(theme::font_mono())
            .text_color(if let Some(e) = root.auth.error.as_deref() {
                let _ = e;
                theme::danger()
            } else {
                theme::muted()
            })
            .child(SharedString::from(if root.auth.syncing {
                "SINKRONISASI…".to_string()
            } else if let Some(t) = &root.auth.last_sync {
                format!("TERSINKRON {t}")
            } else if let Some(n) = &root.auth.notice {
                n.clone()
            } else {
                "BELUM SINKRON".to_string()
            })),
    );

    div()
        .id("profile-menu")
        .w(px(260.0))
        .flex()
        .flex_col()
        .p_1()
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .shadow_lg()
        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
        .child(head)
        .child(ui::divider())
        .child(if masuk {
            div()
                .flex()
                .flex_col()
                .child(baris(
                    "pm-sync",
                    "history",
                    "Sinkronkan Sekarang",
                    cx,
                    |this, cx| {
                        this.sinkron_sekarang(cx);
                    },
                ))
                .child(baris(
                    "pm-avatar-pick",
                    "user",
                    "Ganti Foto Profil",
                    cx,
                    |this, cx| {
                        this.profile_menu = false;
                        crate::files::pick_avatar(this.pick_queue.clone());
                        cx.notify();
                    },
                ))
                .child(baris(
                    "pm-avatar-reset",
                    "refresh",
                    "Pakai Foto Google",
                    cx,
                    |this, cx| {
                        this.profile_menu = false;
                        this.reset_avatar_google(cx);
                    },
                ))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .child(baris(
                    "pm-login",
                    "user",
                    "Masuk dengan Google",
                    cx,
                    |this, cx| {
                        this.mulai_login_google(cx);
                    },
                ))
                .child(baris(
                    "pm-otp",
                    "mail",
                    "Masuk dengan Email (OTP)",
                    cx,
                    |this, cx| {
                        cx.stop_propagation();
                        this.otp_buka(cx);
                    },
                ))
                .into_any_element()
        })
        .child(baris(
            "pm-profile",
            "user",
            "Profil & Border",
            cx,
            |this, cx| {
                this.profile_menu = false;
                this.set_view(ActiveView::Profile, cx);
            },
        ))
        .child(baris("pm-stats", "stats", "Statistik", cx, |this, cx| {
            this.profile_menu = false;
            this.set_view(ActiveView::Stats, cx);
        }))
        .child(baris(
            "pm-hist",
            "history",
            "Riwayat Putar",
            cx,
            |this, cx| {
                this.profile_menu = false;
                this.set_view(ActiveView::History, cx);
            },
        ))
        .child(baris(
            "pm-offline",
            "download",
            "Unduhan Offline",
            cx,
            |this, cx| {
                this.profile_menu = false;
                this.set_view(ActiveView::Offline, cx);
            },
        ))
        .child(baris("pm-set", "settings", "Pengaturan", cx, |this, cx| {
            this.profile_menu = false;
            this.set_view(ActiveView::Settings, cx);
        }))
        .child(ui::divider())
        .child(baris(
            "pm-tema",
            if gelap { "sun" } else { "moon" },
            if gelap {
                "Tema: Terminal Kertas"
            } else {
                "Tema: Terminal Malam"
            },
            cx,
            |this, cx| this.toggle_theme(cx),
        ))
        .when(masuk, |el| {
            el.child(baris(
                "pm-logout",
                "close",
                "Keluar Akun",
                cx,
                |this, cx| {
                    this.keluar_akun(cx);
                },
            ))
        })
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
        .child(
            div()
                .px_2()
                .py_2()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::accent_text())
                .child("BUAT // AKSI"),
        )
        .child(ui::divider())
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
        .rounded(theme::r_micro())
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
