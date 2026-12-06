//! Mode lirik layar penuh.
//!
//! Overlay penuh di atas seluruh shell. State lirik tetap milik `Root`; modul
//! ini hanya mengatur tata letak sinematik, ukuran teks, dan kontrol transport.
//! Semua warna memakai token tema supaya tetap terbaca di `Terminal Kertas`.

use gpui::{div, prelude::*, px, Context, Div, MouseButton, SharedString};

use crate::audio::PlaybackStatus;
use crate::{assets, covers, lyrics, player_bar, scrollbar, theme, ui, Root};

fn fmt(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

fn size_px(idx: usize) -> (f32, f32, f32, f32) {
    match idx {
        0 => (20.0, 27.0, 13.0, 14.0),
        2 => (36.0, 49.0, 19.0, 28.0),
        _ => (28.0, 38.0, 16.0, 20.0),
    }
}

/// Chip kecil untuk grup kontrol header.
fn chip(id: &'static str, label: &str, on: bool, accent: bool) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .h(px(24.0))
        .px_2()
        .flex()
        .items_center()
        .rounded(px(7.0))
        .font_family(theme::font_mono())
        .text_size(px(10.0))
        .font_weight(gpui::FontWeight::BOLD)
        .bg(if on {
            theme::accent()
        } else {
            theme::panel_2()
        })
        .text_color(if on {
            theme::accent_ink()
        } else if accent {
            theme::accent_text()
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
    let (fs, lh, fs_roman, fs_gap) = size_px(root.lyrics_fs_size);
    let dim = root.lyrics_dim;
    let mixed = match &root.lyrics_state {
        lyrics::LyricsState::Ready(p) => p
            .lines
            .iter()
            .any(|l| l.text.chars().any(|c| c as u32 > 0x7F)),
        _ => false,
    };

    let mut body = div()
        .w_full()
        .h_full()
        .flex()
        .flex_col()
        .occlude()
        .bg(theme::bg())
        .text_color(theme::ink());

    // Ambient cover + grid halus 24px di belakang konten.
    if !video_id.is_empty() {
        if let Some(warna) = root.covers.ambient(&video_id) {
            body = body.child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .bottom(px(0.0))
                    .bg(covers::ambient_bg(theme::bg(), Some(warna)))
                    .opacity(if dim { 0.10 } else { 0.16 }),
            );
        }
        if let Some(path) = root.covers.blur_path(&video_id) {
            body = body.child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .bottom(px(0.0))
                    .opacity(if dim { 0.04 } else { 0.08 })
                    .child(
                        gpui::img(path)
                            .w_full()
                            .h_full()
                            .object_fit(gpui::ObjectFit::Cover),
                    ),
            );
        }
    }
    {
        let grid = theme::grid_line().opacity(if dim { 0.5 } else { 1.0 });
        let mut lapis = div()
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .right(px(0.0))
            .bottom(px(0.0))
            .flex()
            .flex_col();
        for _ in 0..40 {
            lapis = lapis.child(div().w_full().h(px(24.0)).border_b_1().border_color(grid));
        }
        body = body.child(lapis);
    }

    // Header.
    body = body.child(
        div()
            .w_full()
            .flex_shrink_0()
            .px_6()
            .h(px(64.0))
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .bg(theme::panel().opacity(0.72))
            .border_b_1()
            .border_color(theme::line())
            .child(if video_id.is_empty() {
                covers::placeholder(40.0, &title)
            } else {
                covers::art(40.0, &video_id, &title, &root.covers)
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
                            .text_size(px(14.0))
                            .line_height(px(18.0))
                            .font_family(theme::font_body())
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme::ink())
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .child(SharedString::from(title)),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .child(SharedString::from(artist)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .justify_end()
                    // TRANSLATE OFF / ID / EN
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .p_1()
                            .rounded_full()
                            .bg(theme::panel())
                            .border_1()
                            .border_color(theme::line())
                            .child(
                                div()
                                    .px_1p5()
                                    .text_size(px(9.5))
                                    .font_family(theme::font_mono())
                                    .text_color(theme::dim())
                                    .child("TRANSLATE"),
                            )
                            .child(
                                chip("fs-trans-off", "OFF", !root.lyrics_trans, false).on_click(
                                    cx.listener(|this, _, _w, cx| {
                                        if this.lyrics_trans {
                                            this.toggle_terjemahan(cx);
                                        } else {
                                            cx.notify();
                                        }
                                    }),
                                ),
                            )
                            .child(
                                chip(
                                    "fs-trans-id",
                                    "ID",
                                    root.lyrics_trans && root.lyrics_lang == "id",
                                    false,
                                )
                                .on_click(cx.listener(
                                    |this, _, _w, cx| {
                                        this.set_lyrics_lang("id", cx);
                                        if !this.lyrics_trans {
                                            this.toggle_terjemahan(cx);
                                        }
                                    },
                                )),
                            )
                            .child(
                                chip(
                                    "fs-trans-en",
                                    "EN",
                                    root.lyrics_trans && root.lyrics_lang == "en",
                                    false,
                                )
                                .on_click(cx.listener(
                                    |this, _, _w, cx| {
                                        this.set_lyrics_lang("en", cx);
                                        if !this.lyrics_trans {
                                            this.toggle_terjemahan(cx);
                                        }
                                    },
                                )),
                            ),
                    )
                    // S / M / L
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .p_1()
                            .rounded_full()
                            .bg(theme::panel())
                            .border_1()
                            .border_color(theme::line())
                            .children([("S", 0usize), ("M", 1), ("L", 2)].map(|(l, i)| {
                                chip(
                                    match i {
                                        0 => "fs-size-s",
                                        1 => "fs-size-m",
                                        _ => "fs-size-l",
                                    },
                                    l,
                                    root.lyrics_fs_size == i,
                                    false,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _w, cx| {
                                        this.set_lyrics_fs_size(i, cx);
                                    },
                                ))
                            })),
                    )
                    .when(mixed, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .p_1()
                                .rounded_full()
                                .bg(theme::panel())
                                .border_1()
                                .border_color(theme::line())
                                .child(
                                    chip("fs-aksara", "AKSARA", root.lyrics_aksara, false)
                                        .on_click(
                                            cx.listener(|this, _, _w, cx| this.toggle_aksara(cx)),
                                        ),
                                )
                                .child(
                                    chip("fs-latin", "LATIN", !root.lyrics_aksara, false).on_click(
                                        cx.listener(|this, _, _w, cx| this.toggle_aksara(cx)),
                                    ),
                                ),
                        )
                    })
                    .child(
                        chip("fs-calib", "KALIBRASI", root.lyrics_tools, true).on_click(
                            cx.listener(|this, _, _w, cx| {
                                this.lyrics_tools = !this.lyrics_tools;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(chip("fs-dim", "DIM MODE", root.lyrics_dim, false).on_click(
                        cx.listener(|this, _, _w, cx| {
                            this.lyrics_dim = !this.lyrics_dim;
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .id("fs-close")
                            .cursor_pointer()
                            .h(px(28.0))
                            .px_3()
                            .flex()
                            .items_center()
                            .gap_1()
                            .rounded_full()
                            .bg(theme::panel_2())
                            .border_1()
                            .border_color(theme::line_strong())
                            .hover(|s| s.bg(theme::panel_3()))
                            .on_click(
                                cx.listener(|this, _, _w, cx| this.toggle_fullscreen_lyrics(cx)),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .font_family(theme::font_mono())
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme::ink())
                                    .child("ESC ✕"),
                            ),
                    ),
            ),
    );

    // Laci kalibrasi.
    if root.lyrics_tools {
        body = body.child(
            div()
                .w_full()
                .flex_shrink_0()
                .px_6()
                .py_2()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .flex_wrap()
                .bg(theme::panel())
                .border_b_1()
                .border_color(theme::line())
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(SharedString::from(format!(
                            "OFFSET: {}",
                            lyrics::label_offset(root.lyrics_offset)
                        ))),
                )
                .child(
                    ui::ghost("fs-off-m1", "-1 dtk")
                        .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(-1000, cx))),
                )
                .child(
                    ui::ghost("fs-off-m01", "-100ms")
                        .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(-100, cx))),
                )
                .child(
                    ui::ghost("fs-off-0", "RESET")
                        .on_click(cx.listener(|this, _, _w, cx| this.reset_lyrics_offset(cx))),
                )
                .child(
                    ui::ghost("fs-off-p01", "+100ms")
                        .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(100, cx))),
                )
                .child(
                    ui::ghost("fs-off-p1", "+1 dtk")
                        .on_click(cx.listener(|this, _, _w, cx| this.set_lyrics_offset(1000, cx))),
                )
                .child(div().flex_1())
                .child(ui::ghost("fs-cari", "CARI LRCLIB").on_click(cx.listener(
                    |this, _, _w, cx| {
                        this.lyrics_search_open = true;
                        if this.lyrics_search_input.is_empty() {
                            if let Some(t) = &this.selected_track {
                                this.lyrics_search_input = format!("{} {}", t.title, t.artist);
                            }
                        }
                        cx.notify();
                    },
                )))
                .child(
                    ui::ghost("fs-impor", "IMPOR .LRC")
                        .on_click(cx.listener(|this, _, _w, cx| this.pick_lyrics_file(cx))),
                ),
        );
    }

    // Toast sementara (translation/error), bukan pill permanen.
    if let Some((pesan, at)) = &root.lyrics_fs_toast {
        if at.elapsed() < std::time::Duration::from_millis(3500) {
            body = body.child(
                div()
                    .absolute()
                    .top(px(84.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px_4()
                            .py_2()
                            .rounded(px(10.0))
                            .bg(theme::panel_2())
                            .border_1()
                            .border_color(theme::accent())
                            .text_size(px(11.0))
                            .font_family(theme::font_mono())
                            .text_color(theme::ink())
                            .child(SharedString::from(pesan.clone())),
                    ),
            );
        }
    }

    // Isi lirik.
    match &root.lyrics_state {
        lyrics::LyricsState::Idle | lyrics::LyricsState::Empty(_) => {
            body = body.child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_hidden()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(16.0))
                    .text_color(theme::muted())
                    .child("Putar lagu untuk melihat lirik."),
            );
        }
        lyrics::LyricsState::Loading => {
            body = body.child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_hidden()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(16.0))
                    .text_color(theme::accent_text())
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
                .gap(px(fs_gap))
                .px(px(28.0))
                .pr(px(36.0))
                .pt(px(96.0))
                .pb(px(96.0))
                .on_scroll_wheel(cx.listener(|this, ev: &gpui::ScrollWheelEvent, _w, cx| {
                    let d = f32::from(ev.delta.pixel_delta(px(1.0)).y);
                    if d.abs() > 0.5 {
                        this.lyrics_user_scrolled = true;
                        this.lyrics_anim = None;
                        cx.notify();
                    }
                }));

            for (idx, line) in parsed.lines.iter().enumerate() {
                let aktif = root.lyrics_active == Some(idx);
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
                let teks_utama = if !root.lyrics_aksara {
                    roman.clone().unwrap_or_else(|| line.text.clone())
                } else {
                    line.text.clone()
                };

                let mut item = div()
                    .id(SharedString::from(format!("fs-lyr-{idx}")))
                    .w_full()
                    .max_w(px(780.0))
                    .mx_auto()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .pl(px(18.0))
                    .pr(px(8.0))
                    .py_2()
                    .rounded(px(6.0))
                    .border_l(px(3.0))
                    .border_color(if aktif {
                        theme::accent()
                    } else {
                        theme::line()
                    })
                    .when(!aktif, |el| el.opacity(if dim { 0.34 } else { 0.58 }))
                    .child(
                        div()
                            .text_size(px(fs))
                            .line_height(px(lh))
                            .font_family(theme::font_body())
                            .font_weight(if aktif {
                                gpui::FontWeight::BOLD
                            } else {
                                gpui::FontWeight::MEDIUM
                            })
                            .text_color(if aktif { theme::ink() } else { theme::muted() })
                            .child(SharedString::from(teks_utama)),
                    );

                if root.lyrics_aksara {
                    if let Some(r) = roman {
                        item = item.child(
                            div()
                                .text_size(px(fs_roman))
                                .font_family(theme::font_mono())
                                .line_height(px(fs_roman * 1.3))
                                .text_color(theme::dim())
                                .opacity(if aktif { 0.9 } else { 0.6 })
                                .child(SharedString::from(r)),
                        );
                    }
                }
                if let Some(t) = terjemah {
                    item = item.child(
                        div()
                            .text_size(px(fs * 0.65))
                            .line_height(px(fs * 0.9))
                            .font_family(theme::font_body())
                            .text_color(if aktif {
                                theme::accent_text()
                            } else {
                                theme::dim()
                            })
                            .opacity(if aktif { 0.92 } else { 0.66 })
                            .child(SharedString::from(t)),
                    );
                }

                if parsed.is_synced {
                    item = item
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _w, cx| {
                            this.lyrics_user_scrolled = false;
                            this.seek_to_ms(target, cx);
                        }));
                }
                list = list.child(item);
            }
            let stage = div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .overflow_hidden()
                .child(list)
                .child(scrollbar::render_free(
                    &root.lirik_fs_scroll_model,
                    &root.lyrics_fullscreen_scroll,
                    cx,
                ))
                .child(
                    div()
                        .absolute()
                        .top(px(0.0))
                        .left(px(0.0))
                        .right(px(0.0))
                        .h(px(64.0))
                        .bg(gpui::linear_gradient(
                            180.0,
                            gpui::linear_color_stop(theme::bg(), 0.0),
                            gpui::linear_color_stop(theme::bg().opacity(0.0), 1.0),
                        )),
                )
                .child(
                    div()
                        .absolute()
                        .bottom(px(0.0))
                        .left(px(0.0))
                        .right(px(0.0))
                        .h(px(64.0))
                        .bg(gpui::linear_gradient(
                            0.0,
                            gpui::linear_color_stop(theme::bg(), 0.0),
                            gpui::linear_color_stop(theme::bg().opacity(0.0), 1.0),
                        )),
                )
                .when(root.lyrics_user_scrolled, |el| {
                    el.child(
                        div()
                            .absolute()
                            .bottom(px(18.0))
                            .left(px(0.0))
                            .right(px(0.0))
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .id("fs-kembali")
                                    .occlude()
                                    .cursor_pointer()
                                    .h(px(34.0))
                                    .px_5()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .rounded(px(3.0))
                                    .bg(theme::accent())
                                    .shadow_lg()
                                    .text_size(px(11.0))
                                    .font_family(theme::font_mono())
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme::accent_ink())
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_mouse_up(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        cx.stop_propagation();
                                        this.kembali_ke_baris_aktif(cx)
                                    }))
                                    .child("↑ KEMBALI KE BARIS AKTIF"),
                            ),
                    )
                });
            body = body.child(stage);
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
            div()
                .w_full()
                .h(px(4.0))
                .rounded_full()
                .bg(theme::panel_3())
                .child(
                    div()
                        .h_full()
                        .rounded_full()
                        .w(gpui::relative(frac as f32))
                        .bg(theme::accent()),
                ),
        );

    body.child(
        div()
            .flex_shrink_0()
            .w_full()
            .bg(theme::panel().opacity(0.92))
            .border_t_1()
            .border_color(theme::line())
            .child(
                div()
                    .w_full()
                    .max_w(px(640.0))
                    .mx_auto()
                    .px_6()
                    .py_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_family(theme::font_mono())
                                    .text_color(theme::dim())
                                    .child(fmt(pos)),
                            )
                            .child(div().flex_1().child(seek))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_family(theme::font_mono())
                                    .text_color(theme::dim())
                                    .child(fmt(total)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .gap_4()
                            .child(
                                div()
                                    .id("fs-prev")
                                    .cursor_pointer()
                                    .w(px(38.0))
                                    .h(px(38.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(11.0))
                                    .bg(theme::panel_2())
                                    .border_1()
                                    .border_color(theme::line())
                                    .hover(|s| s.bg(theme::panel_3()))
                                    .on_click(cx.listener(|this, _, _w, cx| this.play_prev(cx)))
                                    .child(assets::icon("prev", 16.0, theme::ink())),
                            )
                            .child(
                                div()
                                    .id("fs-play")
                                    .cursor_pointer()
                                    .w(px(48.0))
                                    .h(px(48.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(3.0))
                                    .bg(theme::accent())
                                    .hover(|s| s.opacity(0.86))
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
                                    .w(px(38.0))
                                    .h(px(38.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(11.0))
                                    .bg(theme::panel_2())
                                    .border_1()
                                    .border_color(theme::line())
                                    .hover(|s| s.bg(theme::panel_3()))
                                    .on_click(cx.listener(|this, _, _w, cx| this.play_next(cx)))
                                    .child(assets::icon("next", 16.0, theme::ink())),
                            ),
                    ),
            ),
    )
    .child({
        let denyut = if playing && root.animations_enabled {
            0.45 + 0.55 * (std::f32::consts::TAU * root.anim_phase).sin().abs()
        } else {
            1.0
        };
        div().w_full().h(px(2.0)).bg(theme::panel_3()).child(
            div()
                .h_full()
                .w(gpui::relative(frac as f32))
                .bg(theme::accent().opacity(if dim { 0.35 } else { 0.85 * denyut })),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ukuran_font_s_m_l_sesuai_referensi() {
        assert_eq!(size_px(0), (20.0, 27.0, 13.0, 14.0));
        assert_eq!(size_px(1), (28.0, 38.0, 16.0, 20.0));
        assert_eq!(size_px(2), (36.0, 49.0, 19.0, 28.0));
    }
}
