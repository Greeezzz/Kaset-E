//! Mode lirik layar penuh Endfield.
//!
//! Overlay penuh di atas seluruh shell. State lirik tetap milik `Root`; modul
//! ini hanya mengatur tata letak sinematik, ukuran teks, dan kontrol transport.

use gpui::{div, prelude::*, px, Context, Div, MouseButton, SharedString};

use crate::audio::PlaybackStatus;
use crate::{assets, covers, lyrics, player_bar, theme, Root};

fn c(hex: u32) -> gpui::Hsla {
    gpui::rgb(hex).into()
}

fn fmt(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

fn size_px(idx: usize) -> (f32, f32, f32) {
    match idx {
        0 => (22.0, 30.0, 12.0),
        2 => (38.0, 50.0, 20.0),
        _ => (30.0, 40.0, 16.0),
    }
}

pub fn render(root: &Root, cx: &mut Context<Root>) -> Div {
    let (title, artist, video_id) = match &root.selected_track {
        Some(t) => (t.title.clone(), t.artist.clone(), t.video_id.clone()),
        None => ("Belum ada lagu".into(), String::new(), String::new()),
    };
    let playing = matches!(root.audio_snap.status, PlaybackStatus::Playing);
    let total = root
        .selected_track
        .as_ref()
        .and_then(|t| t.duration_ms)
        .unwrap_or(0);
    let pos = root.audio_snap.position_ms.min(total.max(1));
    let frac = if total > 0 {
        (pos as f64 / total as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (fs, lh, fs_roman) = size_px(root.lyrics_fs_size);
    let dim = root.lyrics_dim;

    let mut body = div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        .flex()
        .flex_col()
        .bg(c(0x0B0F14))
        .text_color(c(0xE9E5DC));

    // Header.
    body =
        body.child(
            div()
                .w_full()
                .px_8()
                .py_4()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .border_b_1()
                .border_color(c(0x26303B))
                .child(if video_id.is_empty() {
                    covers::placeholder(44.0, &title)
                } else {
                    covers::art(44.0, &video_id, &title, &root.covers)
                })
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme::font_display())
                                .text_color(c(0xE9E5DC))
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(SharedString::from(title.to_uppercase())),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_body())
                                .text_color(c(0x8494A6))
                                .child(SharedString::from(artist)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .id("fs-translate")
                                .cursor_pointer()
                                .px_2()
                                .py_1()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .when(root.lyrics_trans, |el| {
                                    el.bg(theme::accent()).text_color(theme::accent_ink())
                                })
                                .when(!root.lyrics_trans, |el| {
                                    el.text_color(c(0xA7B4C2)).hover(|s| s.bg(theme::panel_2()))
                                })
                                .on_click(cx.listener(|this, _, _w, cx| this.toggle_terjemahan(cx)))
                                .child(if root.lyrics_trans_loading {
                                    "MENERJEMAHKAN…"
                                } else {
                                    "TRANSLATE"
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .border_1()
                                .border_color(c(0x34414F))
                                .child(
                                    div()
                                        .id("fs-lang-id")
                                        .cursor_pointer()
                                        .px_2()
                                        .py_1()
                                        .text_xs()
                                        .font_family(theme::font_mono())
                                        .when(root.lyrics_lang == "id", |el| {
                                            el.bg(theme::accent()).text_color(theme::accent_ink())
                                        })
                                        .on_click(cx.listener(|this, _, _w, cx| {
                                            this.set_lyrics_lang("id", cx)
                                        }))
                                        .child("ID"),
                                )
                                .child(
                                    div()
                                        .id("fs-lang-en")
                                        .cursor_pointer()
                                        .px_2()
                                        .py_1()
                                        .text_xs()
                                        .font_family(theme::font_mono())
                                        .when(root.lyrics_lang == "en", |el| {
                                            el.bg(theme::accent()).text_color(theme::accent_ink())
                                        })
                                        .on_click(cx.listener(|this, _, _w, cx| {
                                            this.set_lyrics_lang("en", cx)
                                        }))
                                        .child("EN"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .border_1()
                                .border_color(c(0x34414F))
                                .children([("S", 0usize), ("M", 1), ("L", 2)].map(|(l, i)| {
                                    div()
                                        .id(SharedString::from(format!("fs-size-{i}")))
                                        .cursor_pointer()
                                        .px_2()
                                        .py_1()
                                        .text_xs()
                                        .font_family(theme::font_mono())
                                        .when(root.lyrics_fs_size == i, |el| {
                                            el.bg(theme::accent()).text_color(theme::accent_ink())
                                        })
                                        .on_click(cx.listener(move |this, _, _w, cx| {
                                            this.lyrics_fs_size = i;
                                            cx.notify();
                                        }))
                                        .child(l)
                                })),
                        )
                        .child(
                            div()
                                .id("fs-dim")
                                .cursor_pointer()
                                .px_2()
                                .py_1()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .when(root.lyrics_dim, |el| {
                                    el.bg(theme::accent()).text_color(theme::accent_ink())
                                })
                                .when(!root.lyrics_dim, |el| el.text_color(c(0xA7B4C2)))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.lyrics_dim = !this.lyrics_dim;
                                    cx.notify();
                                }))
                                .child("DIM MODE"),
                        )
                        .child(
                            div()
                                .id("fs-close")
                                .cursor_pointer()
                                .px_3()
                                .py_2()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .border_1()
                                .border_color(c(0x34414F))
                                .hover(|s| s.bg(c(0x1B2430)))
                                .on_click(
                                    cx.listener(|this, _, _w, cx| {
                                        this.toggle_fullscreen_lyrics(cx)
                                    }),
                                )
                                .child("ESC"),
                        ),
                ),
        );

    // Pill status.
    let pill = match &root.lyrics_state {
        lyrics::LyricsState::Ready(p) if p.is_synced => "LIRIK TERSINKRON",
        lyrics::LyricsState::Ready(_) => "LIRIK PLAIN",
        lyrics::LyricsState::Loading => "MEMUAT LIRIK…",
        _ => "BELUM ADA LIRIK",
    };
    body = body.child(
        div().w_full().flex().justify_center().pt_2().child(
            div()
                .px_3()
                .py_1()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(c(0xA7B4C2))
                .border_1()
                .border_color(c(0x26303B))
                .child(if root.lyrics_trans {
                    SharedString::from(format!(
                        "LIRIK // TERJEMAHAN {}",
                        root.lyrics_lang.to_uppercase()
                    ))
                } else {
                    SharedString::from(pill)
                }),
        ),
    );

    // Isi lirik.
    match &root.lyrics_state {
        lyrics::LyricsState::Idle | lyrics::LyricsState::Empty(_) => {
            body = body.child(
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_lg()
                    .text_color(c(0x8494A6))
                    .child("Putar lagu untuk melihat lirik."),
            );
        }
        lyrics::LyricsState::Loading => {
            body = body.child(
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_lg()
                    .text_color(theme::accent())
                    .child("Memuat lirik…"),
            );
        }
        lyrics::LyricsState::Ready(parsed) => {
            let scroll = root.lyrics_fullscreen_scroll.clone();
            let mut list = div()
                .id("lyrics-fullscreen")
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .flex()
                .flex_col()
                .gap(px(10.0))
                .px_10()
                .py_10();

            for (idx, line) in parsed.lines.iter().enumerate() {
                let active = root.lyrics_active == Some(idx);
                let roman = if root.lyrics_roman {
                    root.lyrics_roman_lines.get(idx).cloned().flatten()
                } else {
                    None
                };
                let terjemah = if root.lyrics_trans {
                    root.lyrics_trans_lines.get(idx).cloned().flatten()
                } else {
                    None
                };
                let ts = line.time_ms;
                let target = (ts - root.lyrics_offset).max(0);

                let mut item = div()
                    .id(SharedString::from(format!("fs-lyr-{idx}")))
                    .w_full()
                    .max_w(px(1040.0))
                    .mx_auto()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_4()
                    .py_2()
                    .border_l(px(3.0))
                    .border_color(if active { theme::accent() } else { c(0x0B0F14) })
                    .when(active, |el| el.bg(c(0x141C26)))
                    .when(!active && dim, |el| el.opacity(0.32))
                    .child(
                        div()
                            .text_size(px(if active { fs + 2.0 } else { fs }))
                            .line_height(px(if active { lh + 4.0 } else { lh }))
                            .font_family(theme::font_display())
                            .text_color(if active { theme::accent() } else { c(0xE9E5DC) })
                            .child(SharedString::from(line.text.clone())),
                    );

                if let Some(r) = roman {
                    item = item.child(
                        div()
                            .text_size(px(fs_roman))
                            .font_family(theme::font_body())
                            .text_color(c(0xA7B4C2))
                            .child(SharedString::from(r)),
                    );
                }
                if let Some(t) = terjemah {
                    item = item.child(
                        div()
                            .text_size(px(fs_roman + 1.0))
                            .font_family(theme::font_body())
                            .text_color(if active { c(0xD8DEE8) } else { c(0x8494A6) })
                            .child(SharedString::from(t)),
                    );
                }

                if parsed.is_synced {
                    item = item
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _w, cx| this.seek_to_ms(target, cx)));
                }
                list = list.child(item);
            }
            body = body.child(list);
        }
    }

    // Footer: seek + transport.
    let bounds = root.fs_seek_bounds.clone();
    let seek = div()
        .relative()
        .w_full()
        .h(px(18.0))
        .flex()
        .items_center()
        .cursor_pointer()
        .on_children_prepainted({
            let slot = bounds.clone();
            move |b, _w, _cx| {
                if let Some(first) = b.first() {
                    slot.set(*first);
                }
            }
        })
        .id("fs-seek")
        .on_mouse_down(
            MouseButton::Left,
            cx.listener({
                let slot = bounds.clone();
                move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                    let f = player_bar::frac_di(slot.get(), ev.position);
                    this.seek_frac_commit(f, cx);
                }
            }),
        )
        .child(
            div().w_full().h(px(4.0)).bg(c(0x26303B)).child(
                div()
                    .h_full()
                    .w(gpui::relative(frac as f32))
                    .bg(theme::accent()),
            ),
        );

    body.child(
        div()
            .w_full()
            .px_10()
            .py_4()
            .flex()
            .flex_col()
            .gap_3()
            .border_t_1()
            .border_color(c(0x26303B))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme::font_mono())
                            .text_color(c(0xA7B4C2))
                            .child(fmt(pos)),
                    )
                    .child(div().flex_1().child(seek))
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme::font_mono())
                            .text_color(c(0xA7B4C2))
                            .child(fmt(total)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(
                        div()
                            .id("fs-prev")
                            .cursor_pointer()
                            .w(px(42.0))
                            .h(px(34.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .border_1()
                            .border_color(c(0x34414F))
                            .hover(|s| s.bg(c(0x1B2430)))
                            .on_click(cx.listener(|this, _, _w, cx| this.play_prev(cx)))
                            .child(assets::icon("prev", 16.0, c(0xE9E5DC))),
                    )
                    .child(
                        div()
                            .id("fs-play")
                            .cursor_pointer()
                            .w(px(52.0))
                            .h(px(36.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(theme::accent())
                            .hover(|s| s.opacity(0.85))
                            .on_click(cx.listener(|this, _, _w, cx| this.toggle_pause(cx)))
                            .child(assets::icon(
                                if playing { "pause" } else { "play" },
                                18.0,
                                theme::accent_ink(),
                            )),
                    )
                    .child(
                        div()
                            .id("fs-next")
                            .cursor_pointer()
                            .w(px(42.0))
                            .h(px(34.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .border_1()
                            .border_color(c(0x34414F))
                            .hover(|s| s.bg(c(0x1B2430)))
                            .on_click(cx.listener(|this, _, _w, cx| this.play_next(cx)))
                            .child(assets::icon("next", 16.0, c(0xE9E5DC))),
                    ),
            ),
    )
    .child({
        let denyut = if playing && root.animations_enabled {
            0.45 + 0.55 * (std::f32::consts::TAU * root.anim_phase).sin().abs()
        } else {
            1.0
        };
        div().w_full().h(px(2.0)).bg(c(0x26303B)).child(
            div()
                .h_full()
                .w(gpui::relative(frac as f32))
                .bg(theme::accent().opacity(if dim { 0.35 } else { 0.85 * denyut })),
        )
    })
}
