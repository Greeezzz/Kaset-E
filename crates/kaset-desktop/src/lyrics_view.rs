//! Mode Lirik Stage Clean Modern: mengisi panel Main Stage edge-to-edge tanpa
//! gutter kosong kiri/kanan, rata kiri sejajar sampul, dengan fade lembut atas/bawah.

use gpui::{div, prelude::*, px, Context, Div, FontWeight, SharedString, Window};
use kaset_core::lyrics::translate::TranslationMode;

use crate::lyrics::LyricsState;
use crate::{assets, covers, lyrics, theme, ui, Root};

fn badge(label: &str, warna: gpui::Hsla, bg: gpui::Hsla, tebal: bool) -> Div {
    div()
        .flex_none()
        .px_2p5()
        .h(px(22.0))
        .flex()
        .items_center()
        .rounded(theme::r_pill())
        .bg(bg)
        .text_size(theme::ts_label())
        .font_family(theme::font_body())
        .font_weight(if tebal {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(warna)
        .child(SharedString::from(label.to_string()))
}

fn chip(id: &'static str, label: &str, on: bool) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .h(px(30.0))
        .px_3()
        .flex()
        .items_center()
        .rounded(theme::r_pill())
        .text_size(theme::ts_label())
        .font_family(theme::font_body())
        .font_weight(if on {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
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
        .hover(|s| {
            if on {
                s.opacity(0.88)
            } else {
                s.bg(theme::panel_3()).text_color(theme::ink())
            }
        })
        .child(SharedString::from(label.to_string()))
}

pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let (judul, artis) = root
        .selected_track
        .as_ref()
        .map(|t| (t.title.clone(), t.artist.clone()))
        .unwrap_or_else(|| {
            (
                root.bi("Belum ada lagu", "No track selected").into(),
                "-".into(),
            )
        });
    let (status, synced) = match &root.lyrics_state {
        LyricsState::Ready(p) if p.is_synced => (root.bi("Tersinkron", "Synced"), true),
        LyricsState::Ready(_) => (root.bi("Teks biasa", "Plain text"), false),
        LyricsState::Loading => (root.bi("Memuat", "Loading"), false),
        LyricsState::Empty(_) => (root.bi("Kosong", "Empty"), false),
        LyricsState::Idle => (root.bi("Siap", "Ready"), false),
    };
    let has_non_latin = match &root.lyrics_state {
        LyricsState::Ready(p) => lyrics::has_non_latin_script(p),
        _ => false,
    };
    let offset = root.lyrics_offset;

    let pal = theme::lirik_palette(false);
    let mut head = div()
        .w_full()
        .flex_shrink_0()
        .px(px(20.0))
        .py_3p5()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_3();

    if let Some(trk) = &root.selected_track {
        head = head.child(
            div()
                .flex_none()
                .rounded(theme::r_md())
                .overflow_hidden()
                .child(covers::art(46.0, &trk.video_id, &trk.title, &root.covers)),
        );
    }

    let status_teks = if synced {
        format!(
            "{status} · {}{} ms",
            if offset >= 0 { "+" } else { "" },
            offset
        )
    } else {
        status.to_string()
    };

    head = head
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .min_w(px(220.0))
                .flex_1()
                .child(
                    div()
                        .w_full()
                        .text_size(theme::ts_title())
                        .font_weight(FontWeight::BOLD)
                        .font_family(theme::font_display())
                        .text_color(pal.ink)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .line_clamp(1)
                        .child(SharedString::from(judul)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .min_w(px(0.0))
                        .child(
                            div()
                                .min_w(px(0.0))
                                .text_size(theme::ts_meta())
                                .font_family(theme::font_body())
                                .text_color(pal.ink_near)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(SharedString::from(artis)),
                        )
                        .child(badge(
                            &status_teks,
                            if synced {
                                theme::accent_text()
                            } else {
                                theme::muted()
                            },
                            if synced {
                                theme::accent_soft()
                            } else {
                                theme::panel_2()
                            },
                            synced,
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .flex_wrap()
                .justify_end()
                .ml_auto()
                .child(
                    chip(
                        "lyr-translate",
                        &root.label_tombol_terjemah(),
                        root.lyrics_trans_aktif(),
                    )
                    .tooltip(ui::tip(
                        root.bi(
                            "Siklus terjemahan: Auto → ID → EN → Mati",
                            "Cycle translation: Auto → ID → EN → Off",
                        ),
                        None,
                    ))
                    .on_click(cx.listener(|this, _, _w, cx| this.siklus_terjemahan(cx))),
                )
                .when(has_non_latin, |el| {
                    el.child(
                        chip(
                            "lyr-aksara",
                            root.bi("Aksara", "Original"),
                            root.lyrics_aksara,
                        )
                        .on_click(cx.listener(|this, _, _w, cx| this.toggle_aksara(cx))),
                    )
                    .child(
                        chip(
                            "lyr-roman",
                            root.bi("Latin", "Romanized"),
                            root.lyrics_roman,
                        )
                        .on_click(cx.listener(|this, _, _w, cx| this.toggle_roman(cx))),
                    )
                })
                .children([("S", 0usize), ("M", 1), ("L", 2)].map(|(l, i)| {
                    chip(
                        match i {
                            0 => "lyr-size-s",
                            1 => "lyr-size-m",
                            _ => "lyr-size-l",
                        },
                        l,
                        root.lyrics_fs_size == i,
                    )
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.set_lyrics_fs_size(i, cx);
                    }))
                }))
                .child(
                    chip(
                        "lyr-calib",
                        root.bi("Kalibrasi", "Calibrate"),
                        root.lyrics_tools,
                    )
                    .on_click(cx.listener(|this, _, _w, cx| {
                        this.lyrics_tools = !this.lyrics_tools;
                        cx.notify();
                    })),
                )
                .when(
                    matches!(&root.lyrics_state, LyricsState::Ready(p) if !p.lines.is_empty()),
                    |el| {
                        el.child(
                            chip("lyr-quote", root.bi("Stiker C-60", "C-60 Sticker"), false)
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.open_quote_dialog(cx);
                                })),
                        )
                    },
                )
                .child(
                    chip(
                        "lyr-queue-peek",
                        root.bi("Antrean", "Queue"),
                        root.panel_open,
                    )
                    .on_click(cx.listener(|this, _, _w, cx| {
                        this.toggle_queue_panel(cx);
                    })),
                )
                .child(
                    chip(
                        "lyr-fullscreen",
                        root.bi("Layar Penuh", "Fullscreen"),
                        false,
                    )
                    .tooltip(ui::tip(
                        root.bi("Lirik layar penuh", "Fullscreen lyrics"),
                        Some("F"),
                    ))
                    .on_click(cx.listener(|this, _, _w, cx| this.toggle_fullscreen_lyrics(cx))),
                )
                .child(
                    div()
                        .id("lyr-wide-close")
                        .w(px(30.0))
                        .h(px(30.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme::r_pill())
                        .bg(theme::panel_2())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::panel_3()))
                        .tooltip(ui::tip(root.bi("Tutup lirik", "Close lyrics"), Some("Esc")))
                        .on_click(cx.listener(|this, _, _w, cx| this.tutup_lirik_lebar(cx)))
                        .child(assets::icon("close", 14.0, theme::muted())),
                ),
        );

    let tint = if theme::mode() == theme::Mode::Dark {
        root.selected_track
            .as_ref()
            .and_then(|t| root.covers.ambient(&t.video_id))
            .map(|w| gpui::Hsla { a: 1.0, ..w })
            .unwrap_or(pal.tint)
    } else {
        pal.tint
    };

    let translucent = theme::wallpaper_active() || theme::ui_opacity() < 0.99;
    let tint_op = if translucent {
        if theme::mode() == theme::Mode::Dark {
            0.34
        } else {
            0.38
        }
    } else if theme::mode() == theme::Mode::Dark {
        0.85
    } else {
        0.90
    };

    let mut body = div()
        .id("wide-lyrics")
        .relative()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex()
        .flex_col()
        .bg(pal.bg)
        .child(
            div()
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .right(px(0.0))
                .bottom(px(0.0))
                .bg(gpui::linear_gradient(
                    180.0,
                    gpui::linear_color_stop(tint.opacity(tint_op), 0.0),
                    gpui::linear_color_stop(pal.bg.opacity(0.0), 0.48),
                )),
        )
        .child(head);

    if root.lyrics_tools {
        body = body.child(
            div()
                .w_full()
                .flex_shrink_0()
                .px(px(20.0))
                .py_2()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .flex_wrap()
                .bg(pal.panel.opacity(0.65))
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(pal.ink_far)
                        .child(SharedString::from(format!(
                            "Offset: {}",
                            lyrics::label_offset(root.lyrics_offset)
                        ))),
                )
                .child(
                    ui::ghost("lyr-off-m05", "-500ms")
                        .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(-500, cx))),
                )
                .child(
                    ui::ghost("lyr-off-m01", "-100ms")
                        .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(-100, cx))),
                )
                .child(
                    ui::ghost("lyr-off-0", "0ms")
                        .on_click(cx.listener(|this, _, _w, cx| this.reset_lyrics_offset(cx))),
                )
                .child(
                    ui::ghost("lyr-off-p01", "+100ms")
                        .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(100, cx))),
                )
                .child(
                    ui::ghost("lyr-off-p05", "+500ms")
                        .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(500, cx))),
                )
                .child(
                    div()
                        .pl_2()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .text_color(pal.ink_far)
                                .child(root.bi("Terjemah:", "Translate:")),
                        )
                        .children(
                            [
                                ("lyr-tr-auto", "Auto", TranslationMode::Auto),
                                ("lyr-tr-id", "ID", TranslationMode::Id),
                                ("lyr-tr-en", "EN", TranslationMode::En),
                                ("lyr-tr-off", root.bi("Mati", "Off"), TranslationMode::Off),
                            ]
                            .map(|(id, lbl, mode)| {
                                ui::pill(id, lbl, root.lyrics_trans_mode == mode).on_click(
                                    cx.listener(move |this, _, _w, cx| {
                                        this.set_lyrics_trans_mode(mode, cx);
                                    }),
                                )
                            }),
                        ),
                )
                .child(div().flex_1())
                .child(
                    ui::ghost("lyr-tools-search", root.bi("Cari LRCLIB", "Search LRCLIB"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.buka_cari_lirik(window, cx);
                        })),
                )
                .child(
                    ui::ghost("lyr-tools-import", root.bi("Impor .LRC", "Import .LRC"))
                        .on_click(cx.listener(|this, _, _w, cx| this.pick_lyrics_file(cx))),
                )
                .child(
                    ui::ghost(
                        "lyr-tools-kasetlyric",
                        ui::sentence_case(root.t(kaset_core::i18n::Kunci::KasetLyric)),
                    )
                    .on_click(cx.listener(|this, _, _w, cx| this.buka_kasetlyric(cx))),
                ),
        );
    }

    if root.lyrics_menu_open {
        body = body.child(
            div()
                .w_full()
                .px(px(20.0))
                .py_1p5()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .flex_wrap()
                .when(has_non_latin, |el| {
                    el.child(
                        ui::ghost("lyr-menu-roman", root.bi("Latin / Romaji", "Romanized"))
                            .on_click(cx.listener(|this, _, _w, cx| this.toggle_roman(cx))),
                    )
                })
                .child(
                    ui::ghost("lyr-menu-search", root.bi("Cari lirik", "Search lyrics")).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.buka_cari_lirik(window, cx);
                        }),
                    ),
                )
                .child(
                    ui::ghost("lyr-menu-import", root.bi("Impor .LRC", "Import .LRC"))
                        .on_click(cx.listener(|this, _, _w, cx| this.pick_lyrics_file(cx))),
                )
                .child(
                    ui::ghost(
                        "lyr-menu-reset",
                        root.bi("Atur ulang offset", "Reset offset"),
                    )
                    .on_click(cx.listener(|this, _, _w, cx| this.reset_lyrics_offset(cx))),
                )
                .child(
                    ui::danger_ghost("lyr-menu-delete", root.bi("Hapus lirik", "Delete lyrics"))
                        .on_click(cx.listener(|this, _, _w, cx| this.hapus_lirik(cx))),
                ),
        );
    }

    let fade_atas =
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(28.0))
            .bg(gpui::linear_gradient(
                180.0,
                gpui::linear_color_stop(pal.bg.opacity(if translucent { 0.35 } else { 0.65 }), 0.0),
                gpui::linear_color_stop(pal.bg.opacity(0.0), 1.0),
            ));
    let fade_bawah = div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .h(px(32.0))
        .bg(gpui::linear_gradient(
            180.0,
            gpui::linear_color_stop(pal.bg.opacity(0.0), 0.0),
            gpui::linear_color_stop(
                if translucent {
                    pal.bg.opacity(0.45)
                } else {
                    pal.bg
                },
                1.0,
            ),
        ));

    // Full-width edge-to-edge sejajar header sampul tanpa max_w pemotong;
    // scrollbar menempel rapi di tepi kanan panel stage.
    body.child(
        div()
            .relative()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_col()
                    .px(px(20.0))
                    .py_2()
                    .child(lyrics::render_lines(root, window, cx)),
            )
            .child(fade_atas)
            .child(fade_bawah),
    )
}
