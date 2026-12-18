//! Mode lirik layar penuh.
//!
//! Overlay penuh di atas seluruh shell. State lirik tetap milik `Root`; modul
//! ini hanya mengatur tata letak sinematik, ukuran teks, dan kontrol transport.
//! Semua warna memakai token tema supaya tetap terbaca di `Terminal Kertas`.

use gpui::{div, prelude::*, px, Context, Div, MouseButton, SharedString, Window};

use crate::audio::PlaybackStatus;
use crate::{assets, lyrics, player_bar, scrollbar, theme, ui, Root};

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
        .rounded(theme::r_micro())
        .font_family(theme::font_mono())
        .text_size(theme::ts_label())
        .font_weight(gpui::FontWeight::BOLD)
        .bg(if on {
            theme::lirik_aksen()
        } else {
            theme::lirik_garis(0.07)
        })
        .text_color(if on {
            theme::lirik_dasar()
        } else if accent {
            theme::lirik_aksen()
        } else {
            theme::lirik_redup()
        })
        .hover(|s| {
            if on {
                s.opacity(0.88)
            } else {
                s.bg(theme::lirik_garis(0.11))
                    .text_color(theme::lirik_putih())
            }
        })
        .child(SharedString::from(label.to_string()))
}

pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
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
    let pos = match total {
        0 => root.audio_snap.position_ms,
        t => root.audio_snap.position_ms.min(t),
    };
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
        .relative()
        .occlude()
        .bg(theme::lirik_dasar())
        .text_color(theme::lirik_putih());

    // Gradasi tint cover yang sudah di-clamp `kaset_core::warna_cover`:
    // memudar ke dasar gelap di tengah, tidak ada gambar blur (warna saja).
    let tint = if video_id.is_empty() {
        theme::lirik_dasar()
    } else {
        root.covers
            .ambient(&video_id)
            .map(|w| gpui::Hsla { a: 1.0, ..w })
            .unwrap_or_else(theme::lirik_dasar)
    };
    body = body.child(
        div()
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .right(px(0.0))
            .bottom(px(0.0))
            .bg(gpui::linear_gradient(
                180.0,
                gpui::linear_color_stop(tint.opacity(if dim { 0.80 } else { 0.95 }), 0.0),
                gpui::linear_color_stop(tint.opacity(0.0), 0.62),
            )),
    );
    {
        let grid = theme::lirik_garis(0.03);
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

    // Header ringkas: tutup (chevron), judul + status, pil KALIBRASI.
    let (status, synced) = match &root.lyrics_state {
        lyrics::LyricsState::Ready(p) if p.is_synced => ("TERSINKRON", true),
        lyrics::LyricsState::Ready(_) => ("TEKS BIASA", false),
        lyrics::LyricsState::Loading => ("MEMUAT", false),
        lyrics::LyricsState::Empty(_) => ("KOSONG", false),
        lyrics::LyricsState::Idle => ("SIAP", false),
    };
    body = body
        .child(
            div()
                .w_full()
                .flex_shrink_0()
                .px_6()
                .pt(px(14.0))
                .pb(px(12.0))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .id("fs-tutup")
                        .tooltip(ui::tip("TUTUP LIRIK FULLSCREEN", Some("F / ESC")))
                        .cursor_pointer()
                        .w(px(30.0))
                        .h(px(30.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme::r_micro())
                        .hover(|s| s.bg(theme::lirik_garis(0.06)))
                        .on_click(cx.listener(|this, _, _w, cx| this.toggle_fullscreen_lyrics(cx)))
                        .child(
                            div()
                                .text_size(theme::ts_title())
                                .font_family(theme::font_mono())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::lirik_putih())
                                .child("⌄"),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(17.0))
                                .line_height(px(21.0))
                                .font_family(theme::font_body())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::lirik_putih())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .child(SharedString::from(title)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(div().w(px(5.0)).h(px(5.0)).rounded_full().bg(if synced {
                                    theme::lirik_aksen()
                                } else {
                                    theme::lirik_redup().opacity(0.6)
                                }))
                                .child(
                                    div()
                                        .text_size(theme::ts_label())
                                        .font_family(theme::font_mono())
                                        .text_color(theme::lirik_aksen())
                                        .child(SharedString::from(status)),
                                )
                                .child(
                                    div()
                                        .text_size(theme::ts_label())
                                        .font_family(theme::font_mono())
                                        .text_color(theme::lirik_redup())
                                        .child(SharedString::from(format!(
                                            "· {} · {}",
                                            artist,
                                            lyrics::label_offset(root.lyrics_offset)
                                        ))),
                                ),
                        ),
                )
                .child(
                    div()
                        .id("fs-calib")
                        .cursor_pointer()
                        .h(px(30.0))
                        .px_3()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .rounded(theme::r_micro())
                        .bg(if root.lyrics_tools {
                            theme::lirik_aksen()
                        } else {
                            theme::lirik_garis(0.07)
                        })
                        .border_1()
                        .border_color(if root.lyrics_tools {
                            theme::lirik_aksen()
                        } else {
                            theme::lirik_garis(0.10)
                        })
                        .hover(|s| s.bg(theme::lirik_garis(0.11)))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.lyrics_tools = !this.lyrics_tools;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_mono())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(if root.lyrics_tools {
                                    theme::lirik_dasar()
                                } else {
                                    theme::lirik_putih()
                                })
                                .child("≡ ATUR LIRIK"),
                        ),
                ),
        )
        .child(div().w_full().h(px(1.0)).bg(theme::lirik_garis(0.06)));

    // Laci kalibrasi: semua kontrol sekunder, layar utama tetap bersih.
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
                .bg(theme::lirik_dasar().opacity(0.55))
                .border_b_1()
                .border_color(theme::lirik_garis(0.07))
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(theme::lirik_redup())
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
                    ui::ghost("fs-off-0", "NOL")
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
                .child(div().w(px(12.0)))
                .child(
                    chip(
                        "fs-trans",
                        match root.lyrics_lang.as_str() {
                            "en" => "TERJEMAH: EN",
                            _ => "TERJEMAH: ID",
                        },
                        root.lyrics_trans,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _w, cx| {
                        // OFF → ID → EN → OFF
                        if !this.lyrics_trans {
                            this.toggle_terjemahan(cx);
                        } else if this.lyrics_lang == "id" {
                            this.set_lyrics_lang("en", cx);
                        } else {
                            this.toggle_terjemahan(cx);
                        }
                    })),
                )
                .child(
                    chip("fs-roman", "LATIN", root.lyrics_roman, false)
                        .on_click(cx.listener(|this, _, _w, cx| this.toggle_roman(cx))),
                )
                .when(mixed, |el| {
                    el.child(
                        chip("fs-aksara", "AKSARA", root.lyrics_aksara, false)
                            .on_click(cx.listener(|this, _, _w, cx| this.toggle_aksara(cx))),
                    )
                })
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
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.set_lyrics_fs_size(i, cx);
                    }))
                }))
                .child(
                    chip("fs-dim", "DIM", root.lyrics_dim, false).on_click(cx.listener(
                        |this, _, _w, cx| {
                            this.lyrics_dim = !this.lyrics_dim;
                            cx.notify();
                        },
                    )),
                )
                .child(div().flex_1())
                .child(ui::ghost("fs-cari", "CARI LIRIK").on_click(cx.listener(
                    |this, _, window, cx| {
                        this.buka_cari_lirik(window, cx);
                    },
                )))
                .child(
                    ui::ghost("fs-impor", "IMPOR .LRC")
                        .on_click(cx.listener(|this, _, _w, cx| this.pick_lyrics_file(cx))),
                )
                .child(
                    ui::ghost("fs-hapus", "HAPUS")
                        .on_click(cx.listener(|this, _, _w, cx| this.hapus_lirik(cx))),
                ),
        );
    }

    // Panel cari LRCLIB; lapisan normal tertutup, jadi digambar di sini.
    let panel_cari = root.lyrics_search_open.then(|| {
        div()
            .absolute()
            .top(px(168.0))
            .left(px(0.0))
            .right(px(0.0))
            .flex()
            .justify_center()
            .child(
                div()
                    .id("fs-cari-panel")
                    .occlude()
                    .w(px(520.0))
                    .max_h(px(420.0))
                    .overflow_y_scroll()
                    .rounded(theme::r_micro())
                    .bg(theme::panel())
                    .border_1()
                    .border_color(theme::line())
                    .child(lyrics::render_search(root, window, cx)),
            )
    });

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
                            .rounded(theme::r_micro())
                            .bg(theme::lirik_dasar().opacity(0.85))
                            .border_1()
                            .border_color(theme::lirik_aksen())
                            .text_size(theme::ts_label())
                            .font_family(theme::font_mono())
                            .text_color(theme::lirik_putih())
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
                    .text_color(theme::lirik_redup())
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
                    .text_color(theme::lirik_aksen())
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

            // Indikator intro ikut alur layout (bukan overlay) supaya tidak
            // pernah menimpa baris pertama.
            if root.lyrics_active.is_none()
                && parsed
                    .lines
                    .first()
                    .map(|l| (pos as i64) + 400 < l.time_ms)
                    .unwrap_or(false)
            {
                let denyut = |fase: f32| {
                    if !root.animations_enabled {
                        0.7
                    } else {
                        0.25 + 0.75
                            * (std::f32::consts::TAU * (root.anim_phase + fase))
                                .sin()
                                .abs()
                    }
                };
                list = list.child(
                    div()
                        .w_full()
                        .max_w(px(700.0))
                        .mx_auto()
                        .px(px(10.0))
                        .py(px(7.0))
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .children((0..3).map(|i| {
                            div()
                                .w(px(6.0))
                                .h(px(6.0))
                                .rounded_full()
                                .bg(theme::lirik_aksen().opacity(denyut(i as f32 * 0.16)))
                        })),
                );
            }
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

                // Baris bersih: tanpa kotak timestamp/garis tepi. Titik kuning
                // kecil sejajar baris pertama hanya muncul saat baris aktif.
                let mut item = div()
                    .id(SharedString::from(format!("fs-lyr-{idx}")))
                    .w_full()
                    .max_w(px(700.0))
                    .mx_auto()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(theme::r_micro())
                    .when(!aktif, |el| {
                        el.opacity(if dim { 0.30 } else { 0.55 })
                            .hover(|s| s.opacity(1.0).bg(theme::lirik_garis(0.03)))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_start()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(5.0))
                                    .h(px(5.0))
                                    .mt(px(lh * 0.42))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(if aktif {
                                        theme::lirik_aksen()
                                    } else {
                                        theme::lirik_dasar().opacity(0.0)
                                    }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .text_size(px(fs))
                                    .line_height(px(lh))
                                    .font_family(theme::font_body())
                                    .font_weight(if aktif {
                                        gpui::FontWeight::BOLD
                                    } else {
                                        gpui::FontWeight::MEDIUM
                                    })
                                    .text_color(if aktif {
                                        theme::lirik_putih()
                                    } else {
                                        theme::lirik_redup()
                                    })
                                    .child(SharedString::from(teks_utama)),
                            ),
                    );

                if root.lyrics_aksara {
                    if let Some(r) = roman {
                        item = item.child(
                            div()
                                .pl(px(13.0))
                                .text_size(px(fs_roman))
                                .font_family(theme::font_mono())
                                .line_height(px(fs_roman * 1.3))
                                .text_color(theme::lirik_redup())
                                .opacity(if aktif { 0.85 } else { 0.5 })
                                .child(SharedString::from(r)),
                        );
                    }
                }
                if let Some(t) = terjemah {
                    item = item.child(
                        div()
                            .pl(px(13.0))
                            .text_size(px(fs * 0.65))
                            .line_height(px(fs * 0.9))
                            .font_family(theme::font_body())
                            .text_color(if aktif {
                                theme::lirik_putih().opacity(0.85)
                            } else {
                                theme::lirik_redup()
                            })
                            .opacity(if aktif { 0.95 } else { 0.6 })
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
                            gpui::linear_color_stop(theme::lirik_dasar(), 0.0),
                            gpui::linear_color_stop(theme::lirik_dasar().opacity(0.0), 1.0),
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
                            gpui::linear_color_stop(theme::lirik_dasar(), 0.0),
                            gpui::linear_color_stop(theme::lirik_dasar().opacity(0.0), 1.0),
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
                                    .gap_2()
                                    .rounded(theme::r_micro())
                                    .bg(theme::lirik_dasar().opacity(0.92))
                                    .border_1()
                                    .border_color(theme::lirik_garis(0.16))
                                    .shadow_lg()
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_mono())
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme::lirik_putih())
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
                                    .child(
                                        div()
                                            .w(px(6.0))
                                            .h(px(6.0))
                                            .rounded_full()
                                            .bg(theme::lirik_aksen()),
                                    )
                                    .child("IKUTI LIRIK"),
                            ),
                    )
                });
            body = body.child(stage);
        }
    }

    // Mini transport: play kotak kuning, seek tipis, timestamp kanan.
    let bounds = root.fs_seek_bounds.clone();
    let seek = div()
        .relative()
        .flex_1()
        .min_w(px(0.0))
        .h(px(20.0))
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
                .h(px(3.0))
                .rounded(theme::r_micro())
                .bg(theme::lirik_garis(0.12))
                .child(
                    div()
                        .h_full()
                        .rounded(theme::r_micro())
                        .w(gpui::relative(frac as f32))
                        .bg(theme::lirik_aksen()),
                ),
        );

    body.child(
        div()
            .flex_shrink_0()
            .w_full()
            .bg(theme::lirik_dasar().opacity(0.55))
            .border_t_1()
            .border_color(theme::lirik_garis(0.06))
            .child(
                div()
                    .w_full()
                    .max_w(px(700.0))
                    .mx_auto()
                    .px_6()
                    .py_3()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .id("fs-play")
                            .cursor_pointer()
                            .w(px(40.0))
                            .h(px(40.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(theme::r_micro())
                            .bg(theme::lirik_aksen())
                            .hover(|s| s.opacity(0.86))
                            .on_click(cx.listener(|this, _, _w, cx| this.tekan_putar(cx)))
                            .child(assets::icon(
                                if playing { "pause" } else { "play" },
                                17.0,
                                theme::lirik_dasar(),
                            )),
                    )
                    .child(seek)
                    .child(
                        div()
                            .flex_none()
                            .text_size(theme::ts_label())
                            .font_family(theme::font_mono())
                            .text_color(theme::lirik_redup())
                            .child(fmt(pos)),
                    ),
            ),
    )
    .child(
        div()
            .w_full()
            .h(px(2.0))
            .bg(theme::lirik_garis(0.06))
            .child(
                div()
                    .h_full()
                    .w(gpui::relative(frac as f32))
                    .bg(theme::lirik_aksen().opacity(if dim { 0.35 } else { 0.85 })),
            ),
    )
    // Terakhir supaya berada di atas lirik dan bar bawah.
    .children(panel_cari)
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
