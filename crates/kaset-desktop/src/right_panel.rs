//! Panel kanan serbaguna: `NOW PLAYING` (default) atau Antrean/Lirik.

use gpui::{
    div, prelude::*, px, Animation, AnimationExt, AnyElement, Context, Div, SharedString, Window,
};

use crate::audio::PlaybackStatus;
use crate::{anim, assets, covers, theme, Root};

pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    if !root.panel_open {
        return div().w(px(0.0)).h_full();
    }
    if root.right_now_playing {
        now_playing(root, cx)
    } else {
        crate::queue_panel::render_panel(root, window, cx)
    }
}

fn now_playing(root: &Root, cx: &mut Context<Root>) -> Div {
    let (judul, artis) = root
        .selected_track
        .as_ref()
        .map(|t| (t.title.clone(), t.artist.clone()))
        .unwrap_or_else(|| ("STANDBY".into(), "Belum ada lagu diputar".into()));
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
            PlaybackStatus::Playing => "PLAYING",
            PlaybackStatus::Paused => "PAUSED",
            PlaybackStatus::Loading => "LOADING",
            PlaybackStatus::Error(_) => "ERROR",
            PlaybackStatus::Idle => "STANDBY",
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
            .h(px(272.0))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .bg(theme::panel())
            .border_1()
            .border_color(theme::line())
            .rounded_md()
            .child(assets::icon("cassette", 46.0, theme::accent_text()))
            .child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::accent_text())
                    .child("STANDBY // SIAP MEMUTAR"),
            )
            .child(
                div()
                    .px_4()
                    .text_xs()
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .text_center()
                    .child("[CTRL+K] Cari lagu atau pilih dari koleksi"),
            )
    } else {
        let mut box_cover = div()
            .relative()
            .w_full()
            .h(px(272.0))
            .overflow_hidden()
            .border_1()
            .border_color(theme::line())
            .bg(theme::panel_2());
        if let Some(trk) = &root.selected_track {
            box_cover = box_cover.child(covers::art_fill(&trk.video_id, &trk.title, &root.covers));
            if aktif && root.animations_enabled {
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
                    .p_1()
                    .child(assets::icon(
                        if is_fav { "heart-filled" } else { "heart" },
                        16.0,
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
                    .p_1()
                    .child(assets::icon(
                        if sudah { "check" } else { "plus" },
                        16.0,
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
                    .px_2()
                    .py_1()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::accent_text())
                    .hover(|s| s.text_color(theme::ink()))
                    .on_click(cx.listener(|this, _, _w, cx| this.buka_lirik_lebar(cx)))
                    .child("LIRIK"),
            );
    }

    div()
        .w(px(336.0))
        .h_full()
        .flex()
        .flex_col()
        .bg(theme::panel())
        .border_l_1()
        .border_color(theme::line())
        .child(
            div()
                .px_3()
                .py_3()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(theme::line())
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::accent_text())
                        .child("NOW PLAYING"),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .when(root.selected_track.is_some(), |el| {
                            el.child(
                                div()
                                    .id("np-kaset")
                                    .w(px(26.0))
                                    .h(px(26.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(theme::panel_2()))
                                    .on_click(cx.listener(|this, _, _w, cx| this.buka_kaset(cx)))
                                    .child(assets::icon("cassette", 15.0, theme::accent_text())),
                            )
                        })
                        .child(
                            div()
                                .id("np-close")
                                .w(px(26.0))
                                .h(px(26.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_md()
                                .cursor_pointer()
                                .hover(|s| s.bg(theme::panel_2()))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.panel_open = false;
                                    cx.notify();
                                }))
                                .child(assets::icon("close", 14.0, theme::muted())),
                        ),
                ),
        )
        .child(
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
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_2()
                        .bg(theme::panel_2())
                        .border_1()
                        .border_color(theme::line())
                        .child(cover)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .px_1()
                                .child(
                                    div()
                                        .text_lg()
                                        .font_family(theme::font_display())
                                        .text_color(theme::ink())
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .child(SharedString::from(judul)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme::font_body())
                                        .text_color(theme::muted())
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .child(SharedString::from(artis)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .px_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme::font_mono())
                                        .text_color(theme::muted())
                                        .child("TAPE //"),
                                )
                                .child(div().flex_1().h(px(1.0)).bg(theme::line()))
                                .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(if aktif {
                                    theme::accent()
                                } else {
                                    theme::muted()
                                }))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme::font_mono())
                                        .text_color(if aktif {
                                            theme::accent_text()
                                        } else {
                                            theme::muted()
                                        })
                                        .child(SharedString::from(status)),
                                ),
                        )
                        .when(aktif && root.animations_enabled, |el| {
                            el.child(anim::cassette_telemetry_strip(root.anim_phase, playing))
                        })
                        .child(aksi),
                )
                .child(live_lyrics_card(root, cx))
                .child(up_next_card(root, cx)),
        )
}

fn live_lyrics_card(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let mut kartu = div()
        .id("np-live-lyrics")
        .cursor_pointer()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .bg(theme::panel_2())
        .border_1()
        .border_color(theme::line())
        .hover(|s| s.border_color(theme::accent()))
        .on_click(cx.listener(|this, _, _w, cx| this.buka_lirik_lebar(cx)))
        .child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::accent_text())
                .child("LIRIK LANGSUNG"),
        );

    if let crate::lyrics::LyricsState::Ready(p) = &root.lyrics_state {
        if p.lines.is_empty() {
            return kartu.child(
                div()
                    .text_xs()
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
            let line = &p.lines[idx as usize];
            let (warna, ukuran) = match offset {
                -1 => (theme::muted().opacity(0.55), 12.0),
                0 => (theme::ink(), 14.0),
                _ => (theme::muted().opacity(0.8), 12.0),
            };
            kartu = kartu.child(
                div()
                    .text_size(px(ukuran))
                    .font_family(theme::font_body())
                    .text_color(warna)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .child(SharedString::from(line.text.clone())),
            );
        }
        return kartu;
    }

    kartu.child(
        div()
            .text_xs()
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
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::accent_text())
                        .child("BERIKUTNYA"),
                )
                .child(
                    div()
                        .id("np-open-queue")
                        .cursor_pointer()
                        .text_xs()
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
                .on_click(cx.listener(move |this, _, _w, cx| this.queue_play(t_play, cx)))
                .child(covers::art(40.0, &trk.video_id, &trk.title, &root.covers))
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
                                .font_family(theme::font_body())
                                .text_color(theme::ink())
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(SharedString::from(trk.title.clone())),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(SharedString::from(trk.artist.clone())),
                        ),
                ),
        );
    }
    if root.queue_items.len() <= start {
        kartu = kartu.child(
            div()
                .text_xs()
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child("Tidak ada lagu berikutnya."),
        );
    }
    kartu
}
