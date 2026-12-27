//! Halaman Beranda Clean Modern: sapaan hangat, kartu event musiman,
//! playlist terakhir diputar, lagu terakhir, dan saran untukmu.

use chrono::Timelike;
use gpui::{div, prelude::*, px, Context, Div, FontWeight, SharedString};

use crate::model::ActiveView;
use crate::{assets, covers, seasonal_ui, theme, ui, Root};

fn sapaan_waktu(bahasa: kaset_core::i18n::Bahasa) -> &'static str {
    match chrono::Local::now().hour() {
        4..=10 => ui::bi(bahasa, "Selamat pagi", "Good morning"),
        11..=14 => ui::bi(bahasa, "Selamat siang", "Good afternoon"),
        15..=17 => ui::bi(bahasa, "Selamat sore", "Good afternoon"),
        _ => ui::bi(bahasa, "Selamat malam", "Good evening"),
    }
}

fn judul_seksi(judul: &str) -> Div {
    div()
        .text_size(theme::ts_title())
        .font_family(theme::font_display())
        .font_weight(FontWeight::BOLD)
        .text_color(theme::ink())
        .child(SharedString::from(judul.to_string()))
}

fn cover_ids_playlist(_root: &Root, pl: &crate::model::PlaylistRow) -> Vec<String> {
    pl.cover_ids.clone()
}

fn skeleton_card(root: &Root) -> Div {
    let alpha = if root.pulse_tick % 2 == 0 { 0.55 } else { 0.9 };
    div()
        .w(px(0.0))
        .min_w(px(220.0))
        .flex_grow()
        .flex()
        .flex_row()
        .items_center()
        .gap_2p5()
        .p_2p5()
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
        .opacity(alpha)
        .child(
            div()
                .size(px(44.0))
                .flex_none()
                .rounded(theme::r_sm())
                .bg(theme::panel_3()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .flex_1()
                .min_w(px(0.0))
                .child(
                    div()
                        .h(px(10.0))
                        .w(gpui::relative(0.7))
                        .rounded_full()
                        .bg(theme::panel_3()),
                )
                .child(
                    div()
                        .h(px(8.0))
                        .w(gpui::relative(0.45))
                        .rounded_full()
                        .bg(theme::panel_3()),
                ),
        )
}

fn skeleton_saran(root: &Root) -> Div {
    let mut grid = div().flex().flex_row().flex_wrap().gap_2();
    for _ in 0..6 {
        grid = grid.child(skeleton_card(root));
    }
    grid
}

pub fn render(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    // ---- Playlist terakhir diputar (maks 4) ----
    let mut urut: Vec<_> = root.load.playlists.to_vec();
    if !root.last_played.is_empty() {
        urut.sort_by(|a, b| {
            let la = root.last_played.get(&a.id).copied().unwrap_or(0);
            let lb = root.last_played.get(&b.id).copied().unwrap_or(0);
            lb.cmp(&la).then_with(|| b.id.cmp(&a.id))
        });
    }
    urut.truncate(4);

    let mut kartu = div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_3();
    for pl in urut {
        let pc = pl.clone();
        let pp = pl.clone();
        let ids = cover_ids_playlist(root, &pl);
        let nama_cover = pl.name.clone();
        let cover = div()
            .w_full()
            .rounded(theme::r_md())
            .overflow_hidden()
            .child(covers::playlist_cover_fill(
                pl.id,
                &nama_cover,
                pl.cover_path.as_deref(),
                &ids,
                &pl.cover_mode,
                &root.covers,
            ));
        kartu = kartu.child(
            div()
                .id(SharedString::from(format!("home-pl-{}", pl.id)))
                .flex_1()
                .min_w(px(170.0))
                .max_w(px(260.0))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap_2p5()
                .p_3()
                .rounded(theme::r_lg())
                .bg(theme::panel_2())
                .cursor_pointer()
                .hover(|s| s.bg(theme::panel_3()))
                .on_click(cx.listener(move |this, _, _w, cx| this.select_playlist(pc.clone(), cx)))
                .child(cover)
                .child(
                    div()
                        .w_full()
                        .min_w(px(0.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .w_full()
                                        .text_size(theme::ts_body())
                                        .font_family(theme::font_display())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::ink())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .line_clamp(1)
                                        .child(SharedString::from(pl.name.clone())),
                                )
                                .child(
                                    div()
                                        .text_size(theme::ts_label())
                                        .font_family(theme::font_body())
                                        .text_color(theme::muted())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .line_clamp(1)
                                        .child(SharedString::from(format!(
                                            "{} {}",
                                            pl.track_count,
                                            root.bi("lagu", "tracks")
                                        ))),
                                ),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("home-play-{}", pl.id)))
                                .w(px(36.0))
                                .h(px(36.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(theme::accent())
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.88))
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    cx.stop_propagation();
                                    this.play_playlist(pp.clone(), cx);
                                }))
                                .child(assets::icon("play", 15.0, theme::accent_ink())),
                        ),
                ),
        );
    }

    // ---- Lagu terakhir diputar ----
    let terakhir = &root.home_recent;

    let mut grid_hist = div().flex().flex_row().flex_wrap().gap_2p5();
    for trk in terakhir {
        let t_play = trk.clone();
        let t_menu = trk.clone();
        let durasi = trk
            .duration_ms
            .map(|d| format!("{:02}:{:02}", d / 60000, (d / 1000) % 60))
            .unwrap_or_else(|| "--:--".into());
        grid_hist = grid_hist.child(
            div()
                .id(SharedString::from(format!("home-tr-{}", trk.video_id)))
                .w(px(0.0))
                .min_w(px(260.0))
                .flex_grow()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .p_2p5()
                .rounded(theme::r_lg())
                .bg(theme::panel_2())
                .cursor_pointer()
                .hover(|s| s.bg(theme::panel_3()))
                .on_click(
                    cx.listener(move |this, _, _w, cx| this.play_search_track(t_play.clone(), cx)),
                )
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                        let pos = (f32::from(ev.position.x), f32::from(ev.position.y));
                        this.open_track_menu_at(&t_menu, None, pos, cx);
                    }),
                )
                .child(
                    div()
                        .flex_none()
                        .rounded(theme::r_sm())
                        .overflow_hidden()
                        .child(covers::art(46.0, &trk.video_id, &trk.title, &root.covers)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .min_w(px(0.0))
                        .flex_1()
                        .child(
                            div()
                                .text_size(theme::ts_body())
                                .font_family(theme::font_body())
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::ink())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .child(SharedString::from(trk.title.clone())),
                        )
                        .child(
                            div()
                                .text_size(theme::ts_meta())
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .child(root.artis_dengan_penanda(trk)),
                        ),
                )
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(theme::dim())
                        .child(SharedString::from(durasi)),
                ),
        );
    }

    // ---- Saran untukmu ----
    let mut saran_list = div().flex().flex_col().gap_1();
    for trk in &root.home_recs {
        let t_play = trk.clone();
        let t_add = trk.clone();
        let t_menu = trk.clone();
        saran_list = saran_list.child(
            div()
                .id(SharedString::from(format!("home-rec-{}", trk.video_id)))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .p_2()
                .rounded(theme::r_md())
                .cursor_pointer()
                .hover(|s| s.bg(theme::panel_2()))
                .on_click(
                    cx.listener(move |this, _, _w, cx| this.play_search_track(t_play.clone(), cx)),
                )
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                        let pos = (f32::from(ev.position.x), f32::from(ev.position.y));
                        this.open_track_menu_at(&t_menu, None, pos, cx);
                    }),
                )
                .child(
                    div()
                        .flex_none()
                        .rounded(theme::r_sm())
                        .overflow_hidden()
                        .child(covers::art(40.0, &trk.video_id, &trk.title, &root.covers)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .min_w(px(0.0))
                        .flex_1()
                        .child(
                            div()
                                .text_size(theme::ts_body())
                                .font_family(theme::font_body())
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::ink())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .child(SharedString::from(trk.title.clone())),
                        )
                        .child(
                            div()
                                .text_size(theme::ts_meta())
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .child(root.artis_dengan_penanda(trk)),
                        ),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("home-add-{}", trk.video_id)))
                        .w(px(30.0))
                        .h(px(30.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme::r_md())
                        .hover(|s| s.bg(theme::panel_3()))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.open_picker(t_add.clone(), window, cx);
                        }))
                        .child(assets::icon(
                            if root.saved_track_ids.contains(&trk.video_id) {
                                "check"
                            } else {
                                "plus"
                            },
                            15.0,
                            theme::accent_text(),
                        )),
                ),
        );
    }
    if root.home_recs_loading {
        saran_list = skeleton_saran(root);
    }
    if root.home_recs.is_empty() && !root.home_recs_loading {
        saran_list = saran_list.child(
            div()
                .text_size(theme::ts_meta())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(root.bi(
                    "Belum ada saran. Putar beberapa lagu lalu muat ulang.",
                    "No recommendations yet. Play a few tracks and refresh.",
                )),
        );
    }

    let baru = root.load.playlists.is_empty() && root.home_recent.is_empty();
    let mulai = baru.then(|| {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .p_5()
            .rounded(theme::r_panel())
            .bg(theme::panel_2())
            .child(judul_seksi(root.bi("Mulai mendengarkan", "Start listening")))
            .child(
                div()
                    .text_size(theme::ts_body())
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child(root.bi(
                        "Cari lagu atau artis favoritmu, atau impor playlist dari YouTube.",
                        "Search for your favorite tracks or artists, or import a playlist from YouTube.",
                    )),
            )
            .child(
                ui::primary("home-cari", root.bi("Cari lagu", "Search tracks"))
                    .on_click(cx.listener(|this, _, window, cx| this.fokus_cari(window, cx))),
            )
    });

    div()
        .id("home-view")
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .p_2()
        .pb_8()
        .flex()
        .flex_col()
        .gap_6()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(theme::ts_display())
                        .line_height(px(34.0))
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme::ink())
                        .child(SharedString::from(format!(
                            "{}, {}",
                            sapaan_waktu(root.bahasa_aktif()),
                            root.auth.nama()
                        ))),
                )
                .child(
                    div()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(root.bi(
                            "Lanjutkan mendengarkan musikmu hari ini",
                            "Pick up your music where you left off",
                        )),
                ),
        )
        .children(mulai)
        .children(
            seasonal_ui::event_aktif_cached(&root.state.db)
                .map(|ev| seasonal_ui::seasonal_event_card(&ev, root.bahasa_aktif(), cx)),
        )
        .when(!baru, |el| {
            el.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(judul_seksi(
                        root.bi("Lanjutkan mendengarkan", "Jump back in"),
                    ))
                    .child(if root.load.playlists.is_empty() {
                        ui::empty_state(
                            root.bi("Belum ada playlist", "No playlists yet"),
                            root.bi(
                                "Buat playlist dari tombol + Baru di sidebar.",
                                "Create a playlist using + New in the sidebar.",
                            ),
                        )
                    } else {
                        kartu
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(judul_seksi(root.bi("Terakhir diputar", "Recently played")))
                            .child(
                                div()
                                    .id("home-lihat-semua")
                                    .cursor_pointer()
                                    .text_size(theme::ts_meta())
                                    .font_family(theme::font_body())
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::accent_text())
                                    .hover(|s| s.opacity(0.8))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.set_view(ActiveView::History, cx)
                                    }))
                                    .child(root.bi("Lihat semua →", "View all →")),
                            ),
                    )
                    .child(if !root.home_recent.is_empty() {
                        grid_hist
                    } else {
                        ui::empty_state(
                            root.bi("Belum ada riwayat", "No history yet"),
                            root.bi(
                                "Lagu yang kamu putar akan muncul di sini.",
                                "Tracks you play will appear here.",
                            ),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(judul_seksi(root.bi("Saran untukmu", "Recommended for you")))
                            .child(
                                div()
                                    .id("home-reload")
                                    .w(px(30.0))
                                    .h(px(30.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(theme::r_md())
                                    .bg(theme::panel_2())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(theme::panel_3()))
                                    .tooltip(ui::tip(
                                        root.bi("Muat ulang saran", "Refresh recommendations"),
                                        None,
                                    ))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.home_recs_muat(true);
                                        cx.notify();
                                    }))
                                    .child(assets::icon("repeat", 14.0, theme::muted())),
                            ),
                    )
                    .child(saran_list),
            )
        })
}
