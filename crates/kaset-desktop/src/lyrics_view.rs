//! Mode Lirik Lebar: mengambil alih area Sidebar + Area Tengah.
//! Header tipis satu baris, area baca lega, alat lipat.

use gpui::{div, prelude::*, px, Context, Div, SharedString, Window};

use crate::lyrics::LyricsState;
use crate::{assets, covers, lyrics, theme, ui, Root};

fn badge(label: &str, warna: gpui::Hsla, tebal: bool) -> Div {
    div()
        .px_2()
        .py(px(1.0))
        .rounded(theme::r_micro())
        .text_size(theme::ts_label())
        .font_family(theme::font_mono())
        .when(tebal, |el| el.font_weight(gpui::FontWeight::BOLD))
        .text_color(warna)
        .child(SharedString::from(label.to_string()))
}

fn chip(id: &'static str, label: &str, on: bool) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .h(px(26.0))
        .px_2p5()
        .flex()
        .items_center()
        .rounded(theme::r_micro())
        .text_size(theme::ts_label())
        .font_family(theme::font_mono())
        .font_weight(gpui::FontWeight::BOLD)
        .bg(if on { theme::accent() } else { theme::panel() })
        .border_1()
        .border_color(if on {
            theme::accent()
        } else {
            theme::line_strong()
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
                s.bg(theme::panel_2()).text_color(theme::ink())
            }
        })
        .child(SharedString::from(label.to_string()))
}

pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let _ = window;
    let (judul, artis) = root
        .selected_track
        .as_ref()
        .map(|t| (t.title.clone(), t.artist.clone()))
        .unwrap_or_else(|| ("Belum ada lagu".into(), "-".into()));
    let (status, sumber, synced) = match &root.lyrics_state {
        LyricsState::Ready(p) if p.is_synced => ("TERSINKRON", "LRCLIB", true),
        LyricsState::Ready(_) => ("TEKS BIASA", "LRCLIB", false),
        LyricsState::Loading => ("MEMUAT", "LRCLIB", false),
        LyricsState::Empty(_) => ("KOSONG", "-", false),
        LyricsState::Idle => ("SIAP", "-", false),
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
        .px_6()
        .py_3()
        .flex()
        .flex_row()
        // Jendela sempit: baris tombol turun ke bawah judul, bukan meremasnya.
        .flex_wrap()
        .items_center()
        .gap_3()
        .bg(pal.panel.opacity(0.88))
        .border_b_1()
        .border_color(pal.line);

    if let Some(trk) = &root.selected_track {
        head = head.child(covers::art(44.0, &trk.video_id, &trk.title, &root.covers));
    }

    head = head
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .min_w(px(240.0))
                .flex_1()
                // Judul sebaris sendiri supaya tidak kalah tempat dari lencana.
                .child(
                    div()
                        .w_full()
                        .text_size(theme::ts_title())
                        .font_weight(gpui::FontWeight::BOLD)
                        .font_family(theme::font_body())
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
                        .gap_1p5()
                        .min_w(px(0.0))
                        .child(
                            div()
                                .flex_none()
                                .bg(if synced {
                                    theme::accent_soft()
                                } else {
                                    theme::panel_2()
                                })
                                .child(badge(
                                    status,
                                    if synced {
                                        theme::accent_text()
                                    } else {
                                        theme::muted()
                                    },
                                    synced,
                                )),
                        )
                        // Sumber "-" tidak memberi tahu apa-apa.
                        .when(sumber != "-", |el| {
                            el.child(div().flex_none().bg(theme::panel_2()).child(badge(
                                sumber,
                                theme::muted(),
                                false,
                            )))
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(theme::ts_label())
                                .font_family(theme::font_mono())
                                .text_color(pal.ink_far)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(SharedString::from(format!(
                                    "{} · {}{} ms",
                                    artis,
                                    if offset >= 0 { "+" } else { "" },
                                    offset
                                ))),
                        ),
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
                        if root.lyrics_trans_loading {
                            "MENERJEMAHKAN…"
                        } else if root.lyrics_trans {
                            match root.lyrics_lang.as_str() {
                                "en" => "TERJEMAHAN: EN",
                                _ => "TERJEMAHAN: ID",
                            }
                        } else {
                            "TERJEMAHAN: MATI"
                        },
                        root.lyrics_trans,
                    )
                    .on_click(cx.listener(|this, _, _w, cx| this.toggle_terjemahan(cx))),
                )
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
                .when(has_non_latin, |el| {
                    el.child(
                        chip("lyr-aksara", "AKSARA", root.lyrics_aksara)
                            .on_click(cx.listener(|this, _, _w, cx| this.toggle_aksara(cx))),
                    )
                })
                .when(
                    matches!(&root.lyrics_state, LyricsState::Ready(p) if !p.lines.is_empty()),
                    |el| {
                        el.child(chip("lyr-quote", "KUTIP", false).on_click(cx.listener(
                            |this, _, _w, cx| {
                                this.open_quote_dialog(cx);
                            },
                        )))
                    },
                )
                .child(
                    chip("lyr-calib", "ATUR LIRIK", root.lyrics_tools).on_click(cx.listener(
                        |this, _, _w, cx| {
                            this.lyrics_tools = !this.lyrics_tools;
                            cx.notify();
                        },
                    )),
                )
                .child(
                    chip("lyr-fullscreen", "⤢ FULLSCREEN", false)
                        .tooltip(ui::tip("LIRIK FULLSCREEN", Some("F")))
                        .on_click(cx.listener(|this, _, _w, cx| this.toggle_fullscreen_lyrics(cx))),
                )
                .child(
                    div()
                        .id("lyr-wide-close")
                        .w(px(28.0))
                        .h(px(28.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme::r_micro())
                        .bg(theme::panel_2())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::panel_3()))
                        .on_click(cx.listener(|this, _, _w, cx| this.tutup_lirik_lebar(cx)))
                        .child(assets::icon("close", 14.0, theme::muted())),
                ),
        );

    // Tint atas lembut: mode gelap memakai warna dominan cover yang di-clamp,
    // mode terang (Terminal Kertas) memakai lembar kertas hangat agar kontras >= 5.3:1.
    let tint = if theme::mode() == theme::Mode::Dark {
        root.selected_track
            .as_ref()
            .and_then(|t| root.covers.ambient(&t.video_id))
            .map(|w| gpui::Hsla { a: 1.0, ..w })
            .unwrap_or(pal.tint)
    } else {
        pal.tint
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
                    gpui::linear_color_stop(
                        tint.opacity(if theme::mode() == theme::Mode::Dark {
                            0.85
                        } else {
                            0.92
                        }),
                        0.0,
                    ),
                    gpui::linear_color_stop(pal.bg.opacity(0.0), 0.45),
                )),
        )
        .child(head);

    // Laci kalibrasi: offset (-500/-100/0/+100/+500 ms), cari LRCLIB, impor .lrc.
    if root.lyrics_tools {
        body = body.child(
            div()
                .w_full()
                .flex_shrink_0()
                .px_6()
                .py_2p5()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .flex_wrap()
                .bg(pal.panel)
                .border_b_1()
                .border_color(pal.line)
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(pal.ink_far)
                        .child(SharedString::from(format!(
                            "OFFSET: {}",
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
                .child(div().flex_1())
                .child(
                    ui::ghost("lyr-tools-search", "CARI LIRIK").on_click(cx.listener(
                        |this, _, window, cx| {
                            this.buka_cari_lirik(window, cx);
                        },
                    )),
                )
                .child(
                    ui::ghost("lyr-tools-import", "IMPOR .LRC")
                        .on_click(cx.listener(|this, _, _w, cx| this.pick_lyrics_file(cx))),
                )
                .child(
                    ui::ghost(
                        "lyr-tools-kasetlyric",
                        root.t(kaset_core::i18n::Kunci::KasetLyric),
                    )
                    .on_click(cx.listener(|this, _, _w, cx| this.buka_kasetlyric(cx))),
                ),
        );
    }

    // Menu tambahan (romaji / hapus).
    if root.lyrics_menu_open {
        body = body.child(
            div()
                .w_full()
                .px_6()
                .py_1p5()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .flex_wrap()
                .border_b_1()
                .border_color(theme::line())
                .when(has_non_latin, |el| {
                    el.child(
                        ui::ghost("lyr-menu-roman", "LATIN / ROMAJI")
                            .on_click(cx.listener(|this, _, _w, cx| this.toggle_roman(cx))),
                    )
                })
                .child(
                    ui::ghost("lyr-menu-search", "CARI LIRIK").on_click(cx.listener(
                        |this, _, window, cx| {
                            this.buka_cari_lirik(window, cx);
                        },
                    )),
                )
                .child(
                    ui::ghost("lyr-menu-import", "IMPOR .LRC")
                        .on_click(cx.listener(|this, _, _w, cx| this.pick_lyrics_file(cx))),
                )
                .child(
                    ui::ghost("lyr-menu-reset", "ATUR ULANG OFFSET")
                        .on_click(cx.listener(|this, _, _w, cx| this.reset_lyrics_offset(cx))),
                )
                .child(
                    ui::ghost("lyr-menu-delete", "HAPUS LIRIK")
                        .on_click(cx.listener(|this, _, _w, cx| this.hapus_lirik(cx))),
                ),
        );
    }

    body.child(
        div()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .w_full()
                    .max_w(px(840.0))
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_col()
                    .mx_auto()
                    .px_6()
                    .py_3()
                    .child(lyrics::render_lines(root, window, cx)),
            ),
    )
}
