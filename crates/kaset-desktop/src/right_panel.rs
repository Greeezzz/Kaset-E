//! Panel kanan: `NOW PLAYING` + drawer `ANTREAN`.
//!
//! Header memakai strip tab `NOW PLAYING` / `ANTREAN n`; isi tab antrean tetap
//! di `queue_panel.rs`. Semua warna memakai token tema supaya tetap terbaca di
//! `Terminal Kertas`.

use gpui::{
    div, prelude::*, px, Animation, AnimationExt, AnyElement, Context, Div, SharedString, Window,
};

use crate::audio::PlaybackStatus;
use crate::model::format_duration;
use crate::{anim, assets, covers, theme, ui, Root};

pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    // Di Dek Kaset, tab DIPUTAR hanya mengulang judul & cover yang sudah ada di
    // dek, jadi disembunyikan. Tab ANTREAN tetap bisa dibuka dari player bar.
    if !root.panel_open || (root.dek_terlihat() && root.right_now_playing) {
        return div().w(px(0.0)).h_full();
    }
    let jumlah = root.queue_items.len();
    let np = root.right_now_playing;

    // Strip tab: NOW PLAYING / ANTREAN n.
    let tab_np = div()
        .id("np-tab-now")
        .cursor_pointer()
        .px_2p5()
        .py_1()
        .rounded(theme::r_micro())
        .font_family(theme::font_mono())
        .text_size(theme::ts_label())
        .font_weight(gpui::FontWeight::BOLD)
        .when(np, |el| {
            el.bg(theme::accent()).text_color(theme::accent_ink())
        })
        .when(!np, |el| {
            el.text_color(theme::muted())
                .hover(|s| s.text_color(theme::ink()))
        })
        .on_click(cx.listener(|this, _, _w, cx| {
            this.right_now_playing = true;
            cx.notify();
        }))
        .child("DIPUTAR");

    let tab_queue = div()
        .id("np-tab-queue")
        .cursor_pointer()
        .px_2p5()
        .py_1()
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .rounded(theme::r_micro())
        .font_family(theme::font_mono())
        .text_size(theme::ts_label())
        .font_weight(gpui::FontWeight::BOLD)
        .when(!np, |el| {
            el.bg(theme::accent()).text_color(theme::accent_ink())
        })
        .when(np, |el| {
            el.text_color(theme::muted())
                .hover(|s| s.text_color(theme::ink()))
        })
        .on_click(cx.listener(|this, _, _w, cx| {
            this.right_now_playing = false;
            this.panel_tab = crate::queue_panel::PanelTab::Queue;
            cx.notify();
        }))
        .child(if jumlah > 0 {
            SharedString::from(format!("ANTREAN {jumlah}"))
        } else {
            SharedString::from("ANTREAN")
        });

    let header = div()
        .w_full()
        .flex_shrink_0()
        .px_3()
        .py_2()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .bg(theme::panel())
        .border_b_1()
        .border_color(theme::line())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .p(px(2.0))
                .rounded(theme::r_micro())
                .bg(theme::panel_2())
                .border_1()
                .border_color(theme::line())
                .child(tab_np)
                .child(tab_queue),
        )
        .child(div().flex_1())
        .child(
            div()
                .id("np-close")
                .flex_none()
                .w(px(24.0))
                .h(px(24.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::r_micro())
                .cursor_pointer()
                .hover(|s| s.bg(theme::panel_2()))
                .on_click(cx.listener(|this, _, _w, cx| {
                    this.panel_open = false;
                    cx.notify();
                }))
                .child(assets::icon("close", 13.0, theme::muted())),
        );

    let body: AnyElement = if np {
        now_playing(root, cx)
    } else {
        crate::queue_panel::render_panel(root, window, cx).into_any_element()
    };

    div()
        .w(px(308.0))
        .h_full()
        .flex()
        .flex_col()
        .bg(theme::panel())
        .border_l_1()
        .border_color(theme::line())
        .child(header)
        .child(body)
}

/// Chip segmented untuk pemilih mode panel kanan.
fn mode_chip(id: &'static str, label: &'static str, on: bool) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .h(px(22.0))
        .px_3()
        .flex()
        .items_center()
        .rounded(theme::r_micro())
        .text_size(theme::ts_label())
        .font_family(theme::font_mono())
        .font_weight(gpui::FontWeight::BOLD)
        .when(on, |el| {
            el.bg(theme::panel_3()).text_color(theme::accent_text())
        })
        .when(!on, |el| {
            el.text_color(theme::muted())
                .hover(|s| s.text_color(theme::ink()))
        })
        .child(label)
}

fn now_playing(root: &Root, cx: &mut Context<Root>) -> AnyElement {
    let (judul, artis) = root
        .selected_track
        .as_ref()
        .map(|t| (t.title.clone(), t.artist.clone()))
        .unwrap_or_else(|| ("BELUM ADA LAGU".into(), "Pilih lagu untuk mulai".into()));
    let memuat = root
        .selected_track
        .as_ref()
        .map(|t| root.resolving_track_id.as_deref() == Some(t.video_id.as_str()))
        .unwrap_or(false);
    let dots = match root.pulse_tick % 3 {
        0 => "·  ",
        1 => "·· ",
        _ => "···",
    };
    let status: String = if memuat {
        format!("MEMUAT{dots}")
    } else {
        match root.audio_snap.status {
            PlaybackStatus::Playing => "DIPUTAR",
            PlaybackStatus::Paused => "DIJEDA",
            PlaybackStatus::Loading => "MEMUAT",
            PlaybackStatus::Error(_) => "GAGAL",
            PlaybackStatus::Idle => "SIAP",
        }
        .to_string()
    };
    let aktif = root.audio_snap.status == PlaybackStatus::Playing || memuat;
    let playing = root.audio_snap.status == PlaybackStatus::Playing;
    let is_fav = root
        .selected_track
        .as_ref()
        .map(|t| root.fav_ids.contains(&t.video_id))
        .unwrap_or(false);
    let sudah = root
        .selected_track
        .as_ref()
        .map(|t| root.saved_track_ids.contains(&t.video_id))
        .unwrap_or(false);

    let cover = if root.selected_track.is_none() {
        div()
            .w_full()
            .h(px(238.0))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .bg(theme::panel_2())
            .border_1()
            .border_color(theme::line())
            .rounded(theme::r_micro())
            .child(assets::icon("cassette", 46.0, theme::accent_text()))
            .child(
                div()
                    .text_size(theme::ts_label())
                    .font_family(theme::font_mono())
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(theme::accent_text())
                    .child("SIAP MEMUTAR"),
            )
            .child(
                div()
                    .px_4()
                    .text_size(theme::ts_label())
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .text_center()
                    .child("[CTRL+K] Cari lagu atau pilih dari koleksi"),
            )
    } else {
        let mut box_cover = div()
            .relative()
            .w_full()
            .h(px(238.0))
            .rounded(theme::r_micro())
            .overflow_hidden()
            .border_1()
            .border_color(theme::line())
            .bg(theme::panel_2());
        if let Some(trk) = &root.selected_track {
            box_cover = box_cover.child(covers::art_fill(&trk.video_id, &trk.title, &root.covers));
            if aktif && root.animations_enabled && root.accent_visual {
                box_cover = box_cover.child(anim::corner_brackets(theme::accent()));
            }
        }
        box_cover
    };

    let cover: AnyElement = if root.animations_enabled {
        let key = root
            .selected_track
            .as_ref()
            .map(|t| t.video_id.clone())
            .unwrap_or_else(|| "standby".into());
        cover
            .with_animation(
                SharedString::from(format!("np-cover-{key}")),
                Animation::new(std::time::Duration::from_millis(anim::TRANSITION_MS))
                    .with_easing(anim::ease_out_cubic),
                |el, t| el.opacity(t).mt(px(6.0 * (1.0 - t))),
            )
            .into_any_element()
    } else {
        cover.into_any_element()
    };

    let mut aksi = div().w_full().flex().flex_row().items_center().gap_2();
    if let Some(trk) = root.selected_track.clone() {
        let t_fav = trk.clone();
        let t_add = trk.clone();
        aksi = aksi
            .child(
                div()
                    .id("np-fav")
                    .cursor_pointer()
                    .w(px(30.0))
                    .h(px(30.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(theme::r_micro())
                    .border_1()
                    .border_color(theme::line())
                    .hover(|s| s.bg(theme::panel_3()))
                    .child(assets::icon(
                        if is_fav { "heart-filled" } else { "heart" },
                        15.0,
                        if is_fav {
                            theme::accent_text()
                        } else {
                            theme::muted()
                        },
                    ))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.toggle_favorite(&t_fav, cx);
                    })),
            )
            .child(
                div()
                    .id("np-add")
                    .cursor_pointer()
                    .w(px(30.0))
                    .h(px(30.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(theme::r_micro())
                    .border_1()
                    .border_color(theme::line())
                    .hover(|s| s.bg(theme::panel_3()))
                    .child(assets::icon(
                        if sudah { "check" } else { "plus" },
                        15.0,
                        if sudah {
                            theme::accent_text()
                        } else {
                            theme::muted()
                        },
                    ))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.open_picker(t_add.clone(), w, cx);
                    })),
            )
            .child(
                div()
                    .id("np-lyrics")
                    .cursor_pointer()
                    .h(px(30.0))
                    .px_3()
                    .flex()
                    .items_center()
                    .rounded(theme::r_micro())
                    .border_1()
                    .border_color(theme::line())
                    .text_size(theme::ts_label())
                    .font_family(theme::font_mono())
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(theme::accent_text())
                    .hover(|s| s.bg(theme::panel_3()).text_color(theme::ink()))
                    .on_click(cx.listener(|this, _, _w, cx| this.buka_lirik_lebar(cx)))
                    .child("LIRIK"),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("np-kaset")
                    .w(px(30.0))
                    .h(px(30.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(theme::r_micro())
                    .border_1()
                    .border_color(theme::line())
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::panel_3()))
                    .on_click(cx.listener(|this, _, _w, cx| this.buka_kaset(cx)))
                    .child(assets::icon("cassette", 15.0, theme::accent_text())),
            );
    }

    let kartu = ui::surface_card()
        .gap_3()
        .child(cover)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(theme::ts_title())
                        .line_height(px(19.0))
                        .font_family(theme::font_display())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::ink())
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .line_clamp(1)
                        .child(SharedString::from(judul)),
                )
                .child(
                    div()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .line_clamp(1)
                        .child(SharedString::from(artis)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::muted())
                        .child("STATUS"),
                )
                .child(div().flex_1().h(px(1.0)).bg(theme::line()))
                .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(if aktif {
                    theme::accent()
                } else {
                    theme::muted()
                }))
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(if aktif {
                            theme::accent_text()
                        } else {
                            theme::muted()
                        })
                        .child(SharedString::from(status)),
                ),
        )
        // Gagal: jelaskan apa yang bisa dilakukan, tidak hanya "GAGAL".
        .when_some(
            match &root.audio_snap.status {
                PlaybackStatus::Error(galat) => Some(crate::init::pesan_gagal_putar(galat)),
                _ => None,
            },
            |el, pesan| {
                el.child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(pesan),
                )
            },
        )
        .when(aktif && root.animations_enabled, |el| {
            el.child(anim::cassette_telemetry_strip(root.anim_phase, playing))
        })
        .child(ui::card_rule())
        .child(aksi);

    div()
        .id("np-scroll")
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .p_3()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div().flex().justify_center().child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .p(px(2.0))
                    .rounded(theme::r_micro())
                    .bg(theme::panel_2())
                    .border_1()
                    .border_color(theme::line())
                    .child(mode_chip("np-mode-cover", "COVER", true))
                    .child(
                        mode_chip("np-mode-deck", "DEK KASET", false)
                            .on_click(cx.listener(|this, _, _w, cx| this.buka_kaset(cx))),
                    ),
            ),
        )
        .child(kartu)
        .child(live_lyrics_card(root, cx))
        .child(up_next_card(root, cx))
        .into_any_element()
}

fn live_lyrics_card(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let mut kartu = div()
        .id("np-live-lyrics")
        .cursor_pointer()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded(theme::r_micro())
        .bg(theme::panel_2())
        .border_1()
        .border_color(theme::line())
        .hover(|s| s.border_color(theme::accent()))
        .on_click(cx.listener(|this, _, _w, cx| this.buka_lirik_lebar(cx)))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::accent_text())
                        .child("LIRIK LANGSUNG"),
                )
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child("BUKA →"),
                ),
        );

    if let crate::lyrics::LyricsState::Ready(p) = &root.lyrics_state {
        if p.lines.is_empty() {
            return kartu.child(
                div()
                    .text_size(theme::ts_label())
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child("Belum ada lirik."),
            );
        }
        let aktif = root.lyrics_active.unwrap_or(0).min(p.lines.len() - 1);
        for offset in -1i32..=1 {
            let idx = aktif as i32 + offset;
            if idx < 0 || idx as usize >= p.lines.len() {
                continue;
            }
            let i = idx as usize;
            let line = &p.lines[i];
            let roman = if root.lyrics_roman {
                root.lyrics_roman_lines.get(i).and_then(|r| r.as_ref())
            } else {
                None
            };
            let (warna, ukuran, tebal) = match offset {
                -1 => (theme::muted().opacity(0.55), 11.5, false),
                0 => (theme::ink(), 13.5, true),
                _ => (theme::muted().opacity(0.8), 11.5, false),
            };
            let mut baris_el = div().flex().flex_col().gap(px(2.0)).child(
                div()
                    .text_size(px(ukuran))
                    .line_height(px(ukuran * 1.35))
                    .font_family(theme::font_body())
                    .font_weight(if tebal {
                        gpui::FontWeight::SEMIBOLD
                    } else {
                        gpui::FontWeight::NORMAL
                    })
                    .text_color(warna)
                    .child(SharedString::from(line.text.clone())),
            );
            if let Some(rom) = roman {
                let rom_size = (ukuran - 1.5).max(10.0);
                baris_el = baris_el.child(
                    div()
                        .text_size(px(rom_size))
                        .line_height(px(rom_size * 1.3))
                        .font_family(theme::font_mono())
                        .text_color(if offset == 0 {
                            theme::muted()
                        } else {
                            theme::muted().opacity(0.55)
                        })
                        .child(SharedString::from(rom.clone())),
                );
            }
            kartu = kartu.child(baris_el);
        }
        return kartu;
    }

    kartu.child(
        div()
            .text_size(theme::ts_label())
            .font_family(theme::font_body())
            .text_color(theme::muted())
            .child("CARI LIRIK"),
    )
}

fn up_next_card(root: &Root, cx: &mut Context<Root>) -> Div {
    let start = root
        .queue_active
        .map(|c| c + 1)
        .unwrap_or(0)
        .min(root.queue_items.len());
    let mut kartu = div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded(theme::r_micro())
        .bg(theme::panel_2())
        .border_1()
        .border_color(theme::line())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::accent_text())
                        .child("BERIKUTNYA"),
                )
                .child(
                    div()
                        .id("np-open-queue")
                        .cursor_pointer()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .hover(|s| s.text_color(theme::accent_text()))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.right_now_playing = false;
                            this.panel_tab = crate::queue_panel::PanelTab::Queue;
                            cx.notify();
                        }))
                        .child("ANTREAN →"),
                ),
        );

    for pos in start..(start + 2).min(root.queue_items.len()) {
        let Some(trk) = root.queue_items.get(pos) else {
            continue;
        };
        let t_play = pos;
        kartu = kartu.child(
            div()
                .id(SharedString::from(format!("np-next-{pos}")))
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .py_1()
                .rounded(theme::r_micro())
                .hover(|s| s.bg(theme::panel_3()))
                .on_click(cx.listener(move |this, _, _w, cx| this.queue_play(t_play, cx)))
                .child(covers::art(38.0, &trk.video_id, &trk.title, &root.covers))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(theme::ts_body())
                                .font_family(theme::font_body())
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme::ink())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .child(SharedString::from(trk.title.clone())),
                        )
                        .child(
                            div()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .child(SharedString::from(trk.artist.clone())),
                        ),
                )
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(SharedString::from(format_duration(trk.duration_ms))),
                ),
        );
    }
    if root.queue_items.len() <= start {
        kartu = kartu.child(
            div()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child("Tidak ada lagu berikutnya."),
        );
    }
    kartu
}
