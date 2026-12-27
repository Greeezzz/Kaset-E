//! Floating Top Bar Clean Modern: sidebar toggle & brand (kiri), search pill (tengah),
//! panel kanan + tema + profil pill (kanan).

use gpui::{div, prelude::*, px, Context, Div, FontWeight, SharedString, Stateful, Window};

use crate::model::{ActiveView, SidebarForm};
use crate::{anim, assets, theme, ui, Root};

/// Tombol ikon 34×34 tonal di Top Bar.
fn top_icon_btn(
    id: &'static str,
    aktif: bool,
    tip: &'static str,
    kunci: Option<&'static str>,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .w(px(34.0))
        .h(px(34.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme::r_md())
        .cursor_pointer()
        .when(aktif, |el| el.bg(theme::accent_soft()))
        .when(!aktif, |el| el.bg(theme::panel_2()))
        .hover(|s| s.bg(theme::panel_3()))
        .tooltip(ui::tip(tip, kunci))
}

pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    let gelap = theme::mode() == theme::Mode::Dark;

    let kiri = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2p5()
        .flex_none()
        .min_w(px(148.0))
        .child(
            top_icon_btn(
                "top-sidebar-toggle",
                root.sidebar_collapsed,
                if root.sidebar_collapsed {
                    root.bi("Perluas sidebar", "Expand sidebar")
                } else {
                    root.bi("Ringkas sidebar", "Collapse sidebar")
                },
                None,
            )
            .on_click(cx.listener(|this, _, _w, cx| this.toggle_sidebar_collapsed(cx)))
            .child(assets::icon(
                "panel-left",
                16.0,
                if root.sidebar_collapsed {
                    theme::accent_text()
                } else {
                    theme::muted()
                },
            )),
        )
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
                        .rounded(theme::r_sm())
                        .bg(theme::accent())
                        .text_color(theme::accent_ink())
                        .text_size(theme::ts_title())
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::BOLD)
                        .child("K"),
                )
                .child(
                    div()
                        .text_size(theme::ts_title())
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme::ink())
                        .child("Kaset"),
                ),
        );

    let tengah = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .child(
            div()
                .w_full()
                .max_w(px(480.0))
                .child(root.render_search(window, cx)),
        );

    let kanan = div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
        .gap_2()
        .child(
            top_icon_btn(
                "top-right-panel-btn",
                root.panel_open,
                if root.panel_open {
                    root.bi("Sembunyikan panel kanan", "Hide right panel")
                } else {
                    root.bi("Tampilkan panel kanan", "Show right panel")
                },
                None,
            )
            .on_click(cx.listener(|this, _, _w, cx| {
                this.panel_open = !this.panel_open;
                cx.notify();
            }))
            .child(assets::icon(
                "panel-right",
                16.0,
                if root.panel_open {
                    theme::accent_text()
                } else {
                    theme::muted()
                },
            )),
        )
        .child(
            top_icon_btn(
                "top-theme-btn",
                false,
                if gelap {
                    root.bi("Ganti ke Kertas (Terang)", "Switch to Light (Paper)")
                } else {
                    root.bi("Ganti ke Clean Dark", "Switch to Clean Dark")
                },
                None,
            )
            .on_click(cx.listener(|this, _, _w, cx| this.toggle_theme(cx)))
            .child(assets::icon(
                if gelap { "sun" } else { "moon" },
                15.0,
                theme::muted(),
            )),
        )
        .child(
            div()
                .id("profile-btn")
                .flex_none()
                .h(px(36.0))
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .pl(px(4.0))
                .pr(px(12.0))
                .rounded(theme::r_pill())
                .bg(if root.profile_menu {
                    theme::panel_3()
                } else {
                    theme::panel_2()
                })
                .cursor_pointer()
                .hover(|s| s.bg(theme::panel_3()))
                .on_click(cx.listener(|this, _, _w, cx| {
                    this.profile_menu = !this.profile_menu;
                    if this.profile_menu {
                        this.create_menu = false;
                        this.sort_menu_open = false;
                    }
                    cx.notify();
                }))
                .child({
                    let terpasang = crate::seasonal_ui::border_terpasang(root);
                    div()
                        .w(px(30.0))
                        .h(px(30.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(crate::seasonal_ui::avatar_with_border(
                            &crate::seasonal_ui::inisial(root.auth.nama()),
                            root.auth.avatar(),
                            terpasang.as_deref(),
                            30.0,
                            crate::seasonal_ui::border_anim(root),
                            false,
                        ))
                })
                .child(
                    div()
                        .max_w(px(110.0))
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::ink())
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(SharedString::from(root.auth.nama().to_string())),
                )
                .child(assets::icon(
                    "chevron-down",
                    12.0,
                    if root.profile_menu {
                        theme::accent_text()
                    } else {
                        theme::muted()
                    },
                ))
                .when(root.auth.syncing, |el| {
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

    div()
        .w_full()
        .h(px(54.0))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_3p5()
        .rounded(theme::r_panel())
        .bg(theme::panel())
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
        .gap_2p5()
        .px_2p5()
        .py_2()
        .rounded(theme::r_md())
        .cursor_pointer()
        .hover(|s| s.bg(theme::panel_3()))
        .on_click(cx.listener(move |this, _, _w, cx| aksi(this, cx)))
        .child(assets::icon(nama, 15.0, theme::muted()).flex_none())
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(theme::ts_body())
                .font_family(theme::font_body())
                .text_color(theme::ink())
                .child(label),
        )
}

/// Isi dropdown profil kanan atas; diposisikan oleh layer overlay di `Root::render`.
pub fn profile_menu(root: &Root, cx: &mut Context<Root>) -> Stateful<Div> {
    let gelap = theme::mode() == theme::Mode::Dark;
    let masuk = root.auth.masuk();
    let mut head = div()
        .px_2p5()
        .py_2()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::accent_text())
                .child(if masuk {
                    root.bi("Akun Google", "Google Account")
                } else {
                    root.bi("Profil lokal", "Local profile")
                }),
        )
        .child(
            div()
                .text_size(theme::ts_title())
                .font_family(theme::font_display())
                .font_weight(FontWeight::BOLD)
                .text_color(theme::ink())
                .child(SharedString::from(root.auth.nama().to_string())),
        );
    if let Some(email) = root.auth.email() {
        head = head.child(
            div()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .whitespace_nowrap()
                .overflow_hidden()
                .child(SharedString::from(email.to_string())),
        );
    }
    head = head.child(
        div()
            .text_size(theme::ts_label())
            .font_family(theme::font_body())
            .text_color(if root.auth.error.is_some() {
                theme::danger()
            } else {
                theme::dim()
            })
            .child(SharedString::from(if root.auth.syncing {
                root.bi("Menyinkronkan…", "Syncing…").to_string()
            } else if let Some(t) = &root.auth.last_sync {
                format!("{} · {t}", root.bi("Tersinkron", "Synced"))
            } else if let Some(n) = &root.auth.notice {
                n.clone()
            } else {
                root.bi("Belum tersinkron", "Not synced yet").to_string()
            })),
    );

    div()
        .id("profile-menu")
        .w(px(268.0))
        .flex()
        .flex_col()
        .gap_0p5()
        .p_2()
        .rounded(theme::r_panel())
        .bg(theme::panel_2())
        .border_1()
        .border_color(theme::line())
        .shadow_lg()
        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
        .child(head)
        .child(div().py_1().child(ui::divider()))
        .child(baris(
            "pm-profile",
            "user",
            root.bi("Buka Profil", "Open Profile"),
            cx,
            |this, cx| {
                this.profile_menu = false;
                this.set_view(ActiveView::Profile, cx);
            },
        ))
        .child(if masuk {
            div()
                .flex()
                .flex_col()
                .child(baris(
                    "pm-sync",
                    "history",
                    root.bi("Sinkron Sekarang", "Sync Now"),
                    cx,
                    |this, cx| {
                        this.sinkron_sekarang(cx);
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
                    root.bi("Masuk dengan Google", "Sign in with Google"),
                    cx,
                    |this, cx| {
                        this.mulai_login_google(cx);
                    },
                ))
                .child(baris(
                    "pm-otp",
                    "mail",
                    root.bi("Masuk dengan Email (OTP)", "Sign in with Email (OTP)"),
                    cx,
                    |this, cx| {
                        cx.stop_propagation();
                        this.otp_buka(cx);
                    },
                ))
                .into_any_element()
        })
        .child(baris(
            "pm-stats",
            "stats",
            root.bi("Statistik", "Statistics"),
            cx,
            |this, cx| {
                this.profile_menu = false;
                this.set_view(ActiveView::Stats, cx);
            },
        ))
        .child(baris(
            "pm-hist",
            "history",
            root.bi("Riwayat Putar", "Play History"),
            cx,
            |this, cx| {
                this.profile_menu = false;
                this.set_view(ActiveView::History, cx);
            },
        ))
        .child(baris(
            "pm-offline",
            "download",
            root.bi("Unduhan Offline", "Offline Downloads"),
            cx,
            |this, cx| {
                this.profile_menu = false;
                this.set_view(ActiveView::Offline, cx);
            },
        ))
        .child(baris(
            "pm-set",
            "settings",
            root.bi("Setelan", "Settings"),
            cx,
            |this, cx| {
                this.profile_menu = false;
                this.set_view(ActiveView::Settings, cx);
            },
        ))
        .child(div().py_1().child(ui::divider()))
        .child(baris(
            "pm-tema",
            if gelap { "sun" } else { "moon" },
            if gelap {
                root.bi("Ganti ke Kertas (Terang)", "Switch to Light (Paper)")
            } else {
                root.bi("Ganti ke Clean Dark", "Switch to Clean Dark")
            },
            cx,
            |this, cx| this.toggle_theme(cx),
        ))
        .when(masuk, |el| {
            el.child(baris(
                "pm-logout",
                "close",
                root.bi("Keluar Akun", "Sign Out"),
                cx,
                |this, cx| {
                    this.keluar_akun(cx);
                },
            ))
        })
}

pub fn menu_buat(root: &Root, cx: &mut Context<Root>) -> Stateful<Div> {
    div()
        .id("pl-create-menu")
        .w(px(228.0))
        .flex()
        .flex_col()
        .gap_0p5()
        .p_2()
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
        .border_1()
        .border_color(theme::line())
        .shadow_lg()
        .child(
            div()
                .px_2p5()
                .py_1p5()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::muted())
                .child(root.bi("Buat & impor", "Create & import")),
        )
        .child(aksi_buat(
            "pc-baru",
            root.bi("Buat Playlist Baru", "Create New Playlist"),
            cx,
            |this, cx| {
                this.create_menu = false;
                this.open_form(SidebarForm::NewPlaylist, cx);
            },
        ))
        .child(aksi_buat(
            "pc-mix",
            root.bi("Mix Playlist", "Mix Playlists"),
            cx,
            |this, cx| {
                this.create_menu = false;
                crate::mix_dialog::buka(this);
                cx.notify();
            },
        ))
        .child(aksi_buat(
            "pc-yt",
            root.bi("Impor Tautan YouTube", "Import YouTube Link"),
            cx,
            |this, cx| {
                this.create_menu = false;
                this.open_form(SidebarForm::ImportYt, cx);
            },
        ))
        .child(aksi_buat(
            "pc-csv",
            root.bi("Impor CSV / JSON", "Import CSV / JSON"),
            cx,
            |this, cx| {
                this.create_menu = false;
                this.pick_csv_file(cx);
            },
        ))
}

fn aksi_buat(
    id: &'static str,
    label: &'static str,
    cx: &mut Context<Root>,
    aksi: fn(&mut Root, &mut Context<Root>),
) -> Stateful<Div> {
    div()
        .id(id)
        .px_2p5()
        .py_2()
        .rounded(theme::r_md())
        .cursor_pointer()
        .hover(|s| s.bg(theme::panel_3()))
        .on_click(cx.listener(move |this, _, _w, cx| aksi(this, cx)))
        .child(
            div()
                .text_size(theme::ts_body())
                .font_family(theme::font_body())
                .text_color(theme::ink())
                .child(label),
        )
}
