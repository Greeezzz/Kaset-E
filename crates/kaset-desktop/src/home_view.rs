//! Halaman Home: baru diputar, lagu terakhir, dan saran berbasis artis.

use gpui::{div, prelude::*, px, Context, Div, SharedString};

use crate::model::ActiveView;
use crate::{assets, covers, seasonal_ui, theme, ui, Root};

fn judul_seksi(kode: &str, judul: &str) -> Div {
    let mut row = div().flex().flex_row().items_baseline().gap_2().child(
        div()
            .text_size(theme::ts_label())
            .font_family(theme::font_mono())
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(theme::accent_text())
            .child(SharedString::from(kode.to_string())),
    );
    if !judul.is_empty() {
        row = row.child(
            div()
                .text_size(theme::ts_title())
                .font_family(theme::font_display())
                .text_color(theme::ink())
                .child(SharedString::from(judul.to_string())),
        );
    }
    row
}

/// Maksimal 4 cover lagu berbeda dari isi playlist lokal (dihitung saat load).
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
        .gap_2()
        .p_2()
        .rounded(theme::r_micro())
        .bg(theme::panel_2())
        .opacity(alpha)
        .child(
            div()
                .size(px(44.0))
                .flex_none()
                .rounded(theme::r_micro())
                .bg(theme::panel()),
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
                        .rounded(theme::r_micro())
                        .bg(theme::panel()),
                )
                .child(
                    div()
                        .h(px(8.0))
                        .w(gpui::relative(0.45))
                        .rounded(theme::r_micro())
                        .bg(theme::panel()),
                ),
        )
        .child(
            div()
                .size(px(24.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::r_micro())
                .bg(theme::panel())
                .child(assets::icon("plus", 12.0, theme::accent_text())),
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
    // ---- 01: playlist terakhir diputar ----
    let mut urut: Vec<_> = root.load.playlists.to_vec();
    if !root.last_played.is_empty() {
        urut.sort_by(|a, b| {
            let la = root.last_played.get(&a.id).copied().unwrap_or(0);
            let lb = root.last_played.get(&b.id).copied().unwrap_or(0);
            lb.cmp(&la).then_with(|| b.id.cmp(&a.id))
        });
    }
    urut.truncate(3);

    let mut kartu = div().w_full().min_w(px(0.0)).flex().flex_row().gap_3();
    for pl in urut {
        let pc = pl.clone();
        let pp = pl.clone();
        let ids = cover_ids_playlist(root, &pl);
        let nama_cover = pl.name.clone();
        let cover = covers::playlist_cover_fill(
            pl.id,
            &nama_cover,
            pl.cover_path.as_deref(),
            &ids,
            &pl.cover_mode,
            &root.covers,
        );
        kartu = kartu.child(
            div()
                .id(SharedString::from(format!("home-pl-{}", pl.id)))
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap_2p5()
                .p_3()
                .rounded(theme::r_micro())
                .bg(theme::panel())
                .border_1()
                .border_color(theme::line())
                .cursor_pointer()
                .hover(|s| s.border_color(theme::line_strong()).bg(theme::panel_2()))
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
                                .child(
                                    div()
                                        .w_full()
                                        .text_sm()
                                        .font_family(theme::font_body())
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(theme::ink())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .line_clamp(1)
                                        .child(SharedString::from(pl.name.clone())),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme::font_mono())
                                        .text_color(theme::muted())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .line_clamp(1)
                                        .child(SharedString::from(format!(
                                            "{} LAGU",
                                            pl.track_count
                                        ))),
                                ),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("home-play-{}", pl.id)))
                                .w(px(34.0))
                                .h(px(34.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(theme::r_micro())
                                .bg(theme::accent())
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.88))
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    cx.stop_propagation();
                                    this.play_playlist(pp.clone(), cx);
                                }))
                                .child(assets::icon("play", 14.0, theme::accent_ink())),
                        ),
                ),
        );
    }

    // ---- 02: lagu terakhir diputar (maks 6, dedupe; cache dari Root) ----
    let terakhir = &root.home_recent;

    let mut grid_hist = div().flex().flex_row().flex_wrap().gap_2();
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
                .rounded(theme::r_micro())
                .bg(theme::panel())
                .border_1()
                .border_color(theme::line())
                .cursor_pointer()
                .hover(|s| s.border_color(theme::line_strong()).bg(theme::panel_2()))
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
                .child(covers::art(44.0, &trk.video_id, &trk.title, &root.covers))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w(px(0.0))
                        .flex_1()
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme::font_body())
                                .text_color(theme::ink())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .child(SharedString::from(trk.title.clone())),
                        )
                        .child(
                            div()
                                .text_xs()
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
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(SharedString::from(durasi)),
                ),
        );
    }

    // ---- 03: saran ----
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
                .gap_2()
                .p_2()
                .rounded(theme::r_micro())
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
                .child(covers::art(36.0, &trk.video_id, &trk.title, &root.covers))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w(px(0.0))
                        .flex_1()
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme::font_body())
                                .text_color(theme::ink())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .child(SharedString::from(trk.title.clone())),
                        )
                        .child(
                            div()
                                .text_xs()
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
                        .w(px(26.0))
                        .h(px(26.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme::r_micro())
                        .hover(|s| s.bg(theme::panel_2()))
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
                            14.0,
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
                .text_xs()
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child("Belum ada saran. Putar beberapa lagu lalu muat ulang."),
        );
    }

    // Pemakai baru (belum punya apa-apa): satu ajakan jelas menggantikan
    // deretan kotak kosong.
    let baru = root.load.playlists.is_empty() && root.home_recent.is_empty();
    let mulai = baru.then(|| {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .p_5()
            .rounded(theme::r_micro())
            .bg(theme::panel())
            .border_1()
            .border_color(theme::line())
            .child(judul_seksi("01 // MULAI DI SINI", ""))
            .child(
                div()
                    .text_sm()
                    .font_family(theme::font_body())
                    .text_color(theme::ink())
                    .child("Cari lagu atau artis, lalu klik lagunya untuk memutar."),
            )
            .child(
                ui::primary("home-cari", "CARI LAGU")
                    .on_click(cx.listener(|this, _, window, cx| this.fokus_cari(window, cx))),
            )
            .child(
                div()
                    .text_xs()
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child("Punya playlist di YouTube? Impor lewat tombol + di kiri."),
            )
    });

    div()
        .id("home-view")
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .px_7()
        .py_6()
        .flex()
        .flex_col()
        .gap_6()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .when(root.accent_lines, |el| el.child(ui::hairline()))
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::accent_text())
                        .child("00 // BERANDA"),
                )
                .child(
                    div()
                        .text_3xl()
                        .font_family(theme::font_display())
                        .text_color(theme::ink())
                        .child("SELAMAT DATANG"),
                ),
        )
        .children(mulai)
        .children({
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            let tz_min = chrono::Local::now().offset().local_minus_utc() / 60;
            kaset_core::seasonal_event::evaluate_seasonal_events(
                &root.state.db,
                now_ms,
                tz_min,
                "id",
            )
            .ok()
            .and_then(|res| res.active_events.into_iter().next())
            .map(|ev| seasonal_ui::seasonal_event_card(&ev, cx))
        })
        .when(!baru, |el| {
            el.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(judul_seksi("01 // LANJUTKAN", ""))
                    .child(if root.load.playlists.is_empty() {
                        ui::empty_state(
                            "BELUM ADA PLAYLIST",
                            "Buat playlist dari tombol + di sidebar.",
                        )
                    } else {
                        kartu
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(judul_seksi("02 // TERAKHIR DIPUTAR", ""))
                            .child(
                                div()
                                    .id("home-lihat-semua")
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .text_color(theme::accent_text())
                                    .hover(|s| s.text_color(theme::ink()))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.set_view(ActiveView::History, cx)
                                    }))
                                    .child("LIHAT SEMUA →"),
                            ),
                    )
                    .child(if !root.home_recent.is_empty() {
                        grid_hist
                    } else {
                        ui::empty_state(
                            "BELUM ADA RIWAYAT",
                            "Lagu yang diputar akan muncul di sini.",
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(judul_seksi("03 // SARAN UNTUKMU", ""))
                            .child(
                                div()
                                    .id("home-reload")
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(theme::r_micro())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(theme::panel_2()))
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
