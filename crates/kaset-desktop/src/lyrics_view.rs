//! Mode Lirik Lebar: mengambil alih area Sidebar + Area Tengah.
//! Header tipis satu baris, area baca lega, alat lipat.

use gpui::{div, prelude::*, px, Context, Div, SharedString, Window};

use crate::lyrics::LyricsState;
use crate::{assets, covers, lyrics, theme, ui, Root};

fn lang_chip(
    id: &'static str,
    label: &str,
    active: bool,
    lang: &'static str,
    cx: &mut Context<Root>,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .px_2()
        .py_1()
        .text_xs()
        .font_family(theme::font_mono())
        .when(active, |el| {
            el.bg(theme::accent()).text_color(theme::accent_ink())
        })
        .when(!active, |el| {
            el.text_color(theme::muted())
                .hover(|s| s.bg(theme::panel_2()).text_color(theme::ink()))
        })
        .on_click(cx.listener(move |this, _, _w, cx| this.set_lyrics_lang(lang, cx)))
        .child(SharedString::from(label.to_string()))
}

fn aksara_chip(
    id: &'static str,
    label: &'static str,
    active: bool,
    cx: &mut Context<Root>,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .px_2()
        .py(px(2.0))
        .text_size(px(10.0))
        .font_family(theme::font_mono())
        .when(active, |el| {
            el.bg(theme::accent()).text_color(theme::accent_ink())
        })
        .when(!active, |el| el.text_color(theme::muted()))
        .on_click(cx.listener(|this, _, _w, cx| this.toggle_aksara(cx)))
        .child(label)
}

fn badge(label: &str, warna: gpui::Hsla, tebal: bool) -> Div {
    div()
        .px_1()
        .py(px(1.0))
        .border_1()
        .border_color(warna)
        .text_size(px(9.5))
        .font_family(theme::font_mono())
        .text_color(warna)
        .when(tebal, |el| el.font_weight(gpui::FontWeight::BOLD))
        .child(SharedString::from(label.to_string()))
}

pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let _ = window;
    let (judul, artis) = root
        .selected_track
        .as_ref()
        .map(|t| (t.title.clone(), t.artist.clone()))
        .unwrap_or_else(|| ("Belum ada lagu".into(), "-".into()));
    let (status, sumber, badge_warna) = match &root.lyrics_state {
        LyricsState::Ready(p) if p.is_synced => ("SYNCED", "LRCLIB", theme::accent_text()),
        LyricsState::Ready(_) => ("PLAIN", "LRCLIB", theme::muted()),
        LyricsState::Loading => ("MEMUAT", "LRCLIB", theme::accent_text()),
        LyricsState::Empty(_) => ("KOSONG", "-", theme::muted()),
        LyricsState::Idle => ("STANDBY", "-", theme::muted()),
    };
    let mut head = div()
        .w_full()
        .px_4()
        .py_2()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .border_b_1()
        .border_color(theme::line());

    if let Some(trk) = &root.selected_track {
        head = head.child(covers::art(36.0, &trk.video_id, &trk.title, &root.covers));
    }
    let offset = root.lyrics_offset;
    let mixed = match &root.lyrics_state {
        LyricsState::Ready(p) => p
            .lines
            .iter()
            .any(|l| l.text.chars().any(|c| c as u32 > 0x7F)),
        _ => false,
    };
    head = head
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .min_w(px(0.0))
                .flex_1()
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .font_family(theme::font_body())
                        .text_color(theme::ink())
                        .whitespace_nowrap()
                        .overflow_hidden()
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
                                .text_size(px(11.0))
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(SharedString::from(artis)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .flex_none()
                                .child(badge(status, badge_warna, status == "SYNCED"))
                                .child(badge(sumber, theme::muted(), false))
                                .when(offset != 0, |el| {
                                    el.child(badge(
                                        &lyrics::label_offset(offset),
                                        theme::ink(),
                                        false,
                                    ))
                                }),
                        )
                        .when(mixed, |el| {
                            el.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .border_1()
                                    .border_color(theme::line())
                                    .child(aksara_chip(
                                        "lyr-aksara",
                                        "AKSARA",
                                        root.lyrics_aksara,
                                        cx,
                                    ))
                                    .child(aksara_chip(
                                        "lyr-latin",
                                        "LATIN",
                                        !root.lyrics_aksara,
                                        cx,
                                    )),
                            )
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .p_1()
                .border_1()
                .border_color(theme::line())
                .child(
                    div()
                        .id("lyr-translate")
                        .cursor_pointer()
                        .px_2()
                        .py_1()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .when(root.lyrics_trans, |el| {
                            el.bg(theme::accent()).text_color(theme::accent_ink())
                        })
                        .when(!root.lyrics_trans, |el| {
                            el.text_color(theme::muted())
                                .hover(|s| s.bg(theme::panel_2()))
                        })
                        .on_click(cx.listener(|this, _, _w, cx| this.toggle_terjemahan(cx)))
                        .child(if root.lyrics_trans_loading {
                            "MENERJEMAHKAN…"
                        } else {
                            "TRANSLATE"
                        }),
                )
                .child(lang_chip(
                    "lyr-lang-id",
                    "ID",
                    root.lyrics_lang == "id",
                    "id",
                    cx,
                ))
                .child(lang_chip(
                    "lyr-lang-en",
                    "EN",
                    root.lyrics_lang == "en",
                    "en",
                    cx,
                ))
                .child(
                    div()
                        .id("lyr-sync-tools")
                        .cursor_pointer()
                        .px_2()
                        .py_1()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .when(root.lyrics_tools, |el| el.bg(theme::panel_2()))
                        .text_color(theme::muted())
                        .hover(|s| s.bg(theme::panel_2()))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.lyrics_tools = !this.lyrics_tools;
                            cx.notify();
                        }))
                        .child("SYNC TOOLS"),
                )
                .child(
                    div()
                        .id("lyr-fullscreen")
                        .cursor_pointer()
                        .px_2()
                        .py_1()
                        .text_sm()
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .hover(|s| s.bg(theme::panel_2()).text_color(theme::ink()))
                        .on_click(cx.listener(|this, _, _w, cx| this.toggle_fullscreen_lyrics(cx)))
                        .child("↗↙"),
                )
                .child(
                    div()
                        .id("lyr-menu")
                        .cursor_pointer()
                        .px_2()
                        .py_1()
                        .text_sm()
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .hover(|s| s.bg(theme::panel_2()).text_color(theme::ink()))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.lyrics_menu_open = !this.lyrics_menu_open;
                            cx.notify();
                        }))
                        .child("⋯"),
                )
                .child(
                    div()
                        .id("lyr-wide-close")
                        .w(px(30.0))
                        .h(px(30.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::panel_2()))
                        .on_click(cx.listener(|this, _, _w, cx| this.tutup_lirik_lebar(cx)))
                        .child(assets::icon("close", 16.0, theme::muted())),
                ),
        );

    let mut body = div()
        .id("wide-lyrics")
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex()
        .flex_col()
        .bg(theme::bg())
        .child(head);

    // Laci offset tipis; tersembunyi default.
    if root.lyrics_tools {
        body = body.child(
            div()
                .w_full()
                .px_4()
                .py_1()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .bg(theme::panel_2())
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(SharedString::from(lyrics::label_offset(root.lyrics_offset))),
                )
                .child(
                    ui::ghost("lyr-off-m1", "-1s")
                        .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(-1000, cx))),
                )
                .child(
                    ui::ghost("lyr-off-m01", "-0.1s")
                        .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(-100, cx))),
                )
                .child(
                    ui::ghost("lyr-off-0", "0")
                        .on_click(cx.listener(|this, _, _w, cx| this.reset_lyrics_offset(cx))),
                )
                .child(
                    ui::ghost("lyr-off-p01", "+0.1s")
                        .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(100, cx))),
                )
                .child(
                    ui::ghost("lyr-off-p1", "+1s")
                        .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(1000, cx))),
                )
                .child(div().flex_1())
                .child(
                    ui::ghost(
                        "lyr-tools-kasetlyric",
                        root.t(kaset_core::i18n::Kunci::KasetLyric),
                    )
                    .on_click(cx.listener(|this, _, _w, cx| this.buka_kasetlyric(cx))),
                )
                .child(
                    ui::ghost("lyr-tools-import", "IMPOR .LRC")
                        .on_click(cx.listener(|this, _, _w, cx| this.pick_lyrics_file(cx))),
                )
                .child(
                    ui::ghost("lyr-tools-search", "CARI LRCLIB").on_click(cx.listener(
                        |this, _, _w, cx| {
                            this.lyrics_search_open = true;
                            if this.lyrics_search_input.is_empty() {
                                if let Some(t) = &this.selected_track {
                                    this.lyrics_search_input = format!("{} {}", t.title, t.artist);
                                }
                            }
                            cx.notify();
                        },
                    )),
                ),
        );
    }

    // Menu tambahan.
    if root.lyrics_menu_open {
        body = body.child(
            div()
                .w_full()
                .px_4()
                .py_1()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .border_b_1()
                .border_color(theme::line())
                .child(
                    ui::ghost("lyr-menu-reset", "RESET OFFSET (0ms)")
                        .on_click(cx.listener(|this, _, _w, cx| this.reset_lyrics_offset(cx))),
                )
                .child(
                    ui::ghost("lyr-menu-roman", "LATIN / ROMAJI")
                        .on_click(cx.listener(|this, _, _w, cx| this.toggle_roman(cx))),
                )
                .child(
                    ui::ghost("lyr-menu-search", "CARI LRCLIB").on_click(cx.listener(
                        |this, _, _w, cx| {
                            this.lyrics_search_open = true;
                            if this.lyrics_search_input.is_empty() {
                                if let Some(t) = &this.selected_track {
                                    this.lyrics_search_input = format!("{} {}", t.title, t.artist);
                                }
                            }
                            cx.notify();
                        },
                    )),
                )
                .child(
                    ui::ghost("lyr-menu-import", "IMPOR .LRC")
                        .on_click(cx.listener(|this, _, _w, cx| this.pick_lyrics_file(cx))),
                )
                .child(
                    ui::ghost("lyr-menu-delete", "HAPUS")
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
                    .max_w(px(980.0))
                    .flex_1()
                    .min_h(px(0.0))
                    .mx_auto()
                    .px_8()
                    .py_3()
                    .child(lyrics::render_lines(root, window, cx)),
            ),
    )
}
