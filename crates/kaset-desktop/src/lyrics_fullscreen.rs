//! Mode lirik layar penuh (Tahap 5C).
//!
//! Overlay penuh di atas seluruh jendela `Root`. Membaca state lirik yang sama
//! dengan panel kanan (offset, romanisasi, terjemahan, baris aktif), jadi tidak
//! ada pemuatan atau state paralel — hanya tata letak yang berbeda.

use gpui::{div, prelude::*, px, Context, Div, SharedString};

use crate::theme;
use crate::ui;
use crate::{covers, lyrics, Root};

pub fn render(root: &Root, cx: &mut Context<Root>) -> Div {
    let (title, artist, video_id) = match &root.selected_track {
        Some(t) => (t.title.clone(), t.artist.clone(), t.video_id.clone()),
        None => ("Belum ada lagu".into(), String::new(), String::new()),
    };

    let play_label = match root.audio_snap.status {
        crate::audio::PlaybackStatus::Playing => "PAUSE",
        _ => "PLAY",
    };

    let mut body = div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        .flex()
        .flex_col()
        .bg(theme::bg())
        .text_color(theme::ink());

    // Header: cover + judul + tutup.
    body =
        body.child(
            div()
                .w_full()
                .px_8()
                .py_5()
                .flex()
                .flex_row()
                .items_center()
                .gap_4()
                .border_b_1()
                .border_color(theme::line())
                .child(if video_id.is_empty() {
                    covers::placeholder(72.0, &title)
                } else {
                    covers::art(72.0, &video_id, &title, &root.covers)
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
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::accent_text())
                                .child("LIRIK // LAYAR PENUH"),
                        )
                        .child(
                            div()
                                .text_2xl()
                                .font_family(theme::font_display())
                                .text_color(theme::ink())
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(SharedString::from(title.clone())),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .child(SharedString::from(artist.clone())),
                        ),
                )
                .child(ui::ghost("fs-close", "TUTUP  [ESC]").on_click(
                    cx.listener(|this, _, _window, cx| this.toggle_fullscreen_lyrics(cx)),
                )),
        );

    // Isi lirik besar.
    match &root.lyrics_state {
        lyrics::LyricsState::Idle => {
            body = body.child(center_text(
                "Putar lagu untuk melihat lirik.",
                theme::muted(),
            ));
        }
        lyrics::LyricsState::Loading => {
            body = body.child(center_text("Memuat lirik…", theme::accent_text()));
        }
        lyrics::LyricsState::Empty(pesan) => {
            body = body.child(center_text(pesan, theme::muted()));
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
                .gap_3()
                .px_8()
                .py_8();

            for (idx, line) in parsed.lines.iter().enumerate() {
                let is_active = root.lyrics_active == Some(idx);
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

                let mut item = div()
                    .id(SharedString::from(format!("fs-lyr-{idx}")))
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(if is_active { 34.0 } else { 24.0 }))
                            .font_family(theme::font_display())
                            .line_height(px(if is_active { 44.0 } else { 34.0 }))
                            .text_color(if is_active {
                                theme::accent_text()
                            } else {
                                theme::muted()
                            })
                            .child(SharedString::from(line.text.clone())),
                    );

                if let Some(r) = roman {
                    item = item.child(
                        div()
                            .text_size(px(18.0))
                            .font_family(theme::font_body())
                            .text_color(if is_active {
                                theme::ink()
                            } else {
                                theme::line_strong()
                            })
                            .child(SharedString::from(r)),
                    );
                }
                if let Some(t) = terjemah {
                    item = item.child(
                        div()
                            .text_size(px(18.0))
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .child(SharedString::from(t)),
                    );
                }

                if parsed.is_synced {
                    item =
                        item.cursor_pointer()
                            .on_click(cx.listener(move |this, _, _window, cx| {
                                this.seek_to_ms(ts, cx);
                            }));
                }

                list = list.child(item);
            }

            body = body.child(list);
        }
    }

    // Kontrol bawah.
    body.child(
        div()
            .w_full()
            .px_8()
            .py_4()
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap_3()
            .border_t_1()
            .border_color(theme::line())
            .child(
                ui::ghost("fs-prev", "PREV")
                    .on_click(cx.listener(|this, _, _w, cx| this.play_prev(cx))),
            )
            .child(
                div()
                    .id("fs-play")
                    .cursor_pointer()
                    .px_6()
                    .py_2()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .bg(theme::accent())
                    .text_color(theme::accent_ink())
                    .hover(|s| s.opacity(0.85))
                    .on_click(cx.listener(|this, _, _w, cx| this.toggle_pause(cx)))
                    .child(play_label),
            )
            .child(
                ui::ghost("fs-next", "NEXT")
                    .on_click(cx.listener(|this, _, _w, cx| this.play_next(cx))),
            )
            .child(
                ui::ghost("fs-m1", "-1s")
                    .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(-1000, cx))),
            )
            .child(
                ui::ghost("fs-m01", "-.1")
                    .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(-100, cx))),
            )
            .child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::accent_text())
                    .child(SharedString::from(lyrics::label_offset(root.lyrics_offset))),
            )
            .child(
                ui::ghost("fs-p01", "+.1")
                    .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(100, cx))),
            )
            .child(
                ui::ghost("fs-p1", "+1s")
                    .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(1000, cx))),
            ),
    )
}

fn center_text(text: &str, color: gpui::Hsla) -> Div {
    div()
        .flex_1()
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .text_lg()
        .text_color(color)
        .child(SharedString::from(text.to_string()))
}
