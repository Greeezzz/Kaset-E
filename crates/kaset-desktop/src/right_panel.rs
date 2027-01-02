//! Floating Right Panel Clean Modern: `Diputar` & `Antrean`.
//!
//! Header memakai segmented pill tonal lembut (`Diputar` | `Antrean N`), tanpa
//! blok kuning keras dan tanpa garis batas kaku.

use gpui::{
    div, prelude::*, px, Animation, AnimationExt, AnyElement, Context, Div, FontWeight,
    SharedString, Window,
};

use crate::audio::PlaybackStatus;
use crate::model::format_duration;
use crate::{anim, assets, covers, theme, Root};

pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    if !root.panel_open || (root.dek_terlihat() && root.right_now_playing) {
        return div().w(px(0.0)).h_full();
    }
    let jumlah = root.queue_items.len() + root.user_queue_items.len();
    let np = root.right_now_playing;
    let is_queue = !np && root.panel_tab == crate::queue_panel::PanelTab::Queue;
    let is_debar = !np && root.panel_tab == crate::queue_panel::PanelTab::Debar;
    let debar_live = root.debar.room.is_some();
    let debar_count = root.debar.listener_count();
    let aktif_bg = if theme::mode() == theme::Mode::Dark {
        theme::panel_3()
    } else {
        theme::panel()
    };

    let tab_np = div()
        .id("np-tab-now")
        .flex_1()
        .cursor_pointer()
        .h(px(28.0))
        .px_2()
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme::r_pill())
        .font_family(theme::font_body())
        .text_size(theme::ts_label())
        .font_weight(if np {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .when(np, |el| el.bg(aktif_bg).text_color(theme::ink()))
        .when(!np, |el| {
            el.text_color(theme::muted())
                .hover(|s| s.text_color(theme::ink()))
        })
        .on_click(cx.listener(|this, _, _w, cx| {
            this.right_now_playing = true;
            cx.notify();
        }))
        .child(root.bi("Diputar", "Now"));

    let tab_queue = div()
        .id("np-tab-queue")
        .flex_1()
        .cursor_pointer()
        .h(px(28.0))
        .px_2()
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme::r_pill())
        .font_family(theme::font_body())
        .text_size(theme::ts_label())
        .font_weight(if is_queue {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .when(is_queue, |el| el.bg(aktif_bg).text_color(theme::ink()))
        .when(!is_queue, |el| {
            el.text_color(theme::muted())
                .hover(|s| s.text_color(theme::ink()))
        })
        .on_click(cx.listener(|this, _, _w, cx| {
            this.right_now_playing = false;
            this.panel_tab = crate::queue_panel::PanelTab::Queue;
            cx.notify();
        }))
        .child(if jumlah > 0 {
            SharedString::from(format!("{} {jumlah}", root.bi("Antrean", "Queue")))
        } else {
            SharedString::from(root.bi("Antrean", "Queue"))
        });

    let tab_debar = div()
        .id("np-tab-debar")
        .flex_1()
        .cursor_pointer()
        .h(px(28.0))
        .px_2()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1()
        .rounded(theme::r_pill())
        .font_family(theme::font_body())
        .text_size(theme::ts_label())
        .font_weight(if is_debar {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .when(is_debar, |el| el.bg(aktif_bg).text_color(theme::ink()))
        .when(!is_debar, |el| {
            el.text_color(if debar_live {
                theme::ok()
            } else {
                theme::muted()
            })
            .hover(|s| s.text_color(theme::ink()))
        })
        .on_click(cx.listener(|this, _, _w, cx| {
            this.right_now_playing = false;
            this.panel_tab = crate::queue_panel::PanelTab::Debar;
            if this.debar.sub_tab == crate::debar_state::DebarSubTab::Chat {
                this.debar.unread_count = 0;
            }
            cx.notify();
        }))
        .when(debar_live, |el| {
            el.child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(theme::ok()))
        })
        .child(if debar_live {
            SharedString::from(format!("Debar {debar_count}"))
        } else {
            SharedString::from("Debar")
        })
        .when(root.debar.unread_count > 0 && !is_debar, |el| {
            el.child(
                div()
                    .px_1()
                    .min_w(px(16.0))
                    .h(px(16.0))
                    .rounded_full()
                    .bg(theme::accent())
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.0))
                    .font_family(theme::font_mono())
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::accent_ink())
                    .child(SharedString::from(if root.debar.unread_count > 9 {
                        "9+".to_string()
                    } else {
                        root.debar.unread_count.to_string()
                    })),
            )
        });

    let header = div()
        .w_full()
        .flex_shrink_0()
        .px_3()
        .pt_3()
        .pb_2()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            div()
                .flex_1()
                .flex()
                .flex_row()
                .items_center()
                .p(px(3.0))
                .rounded(theme::r_pill())
                .bg(theme::panel_2())
                .child(tab_np)
                .child(tab_queue)
                .child(tab_debar),
        )
        .child(
            div()
                .id("np-close")
                .flex_none()
                .w(px(28.0))
                .h(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::r_md())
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
    } else if is_debar {
        crate::debar_view::render(root, window, cx).into_any_element()
    } else {
        crate::queue_panel::render_panel(root, window, cx).into_any_element()
    };

    div()
        .w(px(304.0))
        .h_full()
        .flex_shrink_0()
        .rounded(theme::r_panel())
        .bg(theme::panel())
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(header)
        .child(body)
}

fn now_playing(root: &Root, cx: &mut Context<Root>) -> AnyElement {
    let (judul, artis) = root
        .selected_track
        .as_ref()
        .map(|t| (t.title.clone(), t.artist.clone()))
        .unwrap_or_else(|| {
            (
                root.bi("Belum ada lagu", "No track playing").into(),
                root.bi("Pilih lagu untuk mulai", "Pick a track to start")
                    .into(),
            )
        });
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
        format!("{}{dots}", root.bi("Memuat", "Loading"))
    } else {
        match root.audio_snap.status {
            PlaybackStatus::Playing => root.bi("Diputar", "Playing"),
            PlaybackStatus::Paused => root.bi("Dijeda", "Paused"),
            PlaybackStatus::Loading => root.bi("Memuat", "Loading"),
            PlaybackStatus::Error(_) => root.bi("Gagal", "Error"),
            PlaybackStatus::Idle => root.bi("Siap", "Ready"),
        }
        .to_string()
    };
    let aktif = root.audio_snap.status == PlaybackStatus::Playing || memuat;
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
            .h(px(236.0))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2p5()
            .bg(theme::panel_2())
            .rounded(theme::r_lg())
            .child(assets::icon("cassette", 44.0, theme::accent_text()))
            .child(
                div()
                    .text_size(theme::ts_body())
                    .font_family(theme::font_display())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::ink())
                    .child(root.bi("Siap memutar", "Ready to play")),
            )
            .child(
                div()
                    .px_4()
                    .text_size(theme::ts_label())
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .text_center()
                    .child(root.bi(
                        "Tekan Ctrl+K untuk cari lagu atau pilih dari koleksi",
                        "Press Ctrl+K to search or pick from your library",
                    )),
            )
    } else {
        let mut box_cover = div()
            .relative()
            .w_full()
            .h(px(236.0))
            .rounded(theme::r_lg())
            .overflow_hidden()
            .bg(theme::panel_2());
        if let Some(trk) = &root.selected_track {
            box_cover = box_cover.child(covers::art_fill(&trk.video_id, &trk.title, &root.covers));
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
                    .id("np-lyrics")
                    .flex_1()
                    .cursor_pointer()
                    .h(px(34.0))
                    .px_3()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .gap_1p5()
                    .rounded(theme::r_md())
                    .bg(theme::panel_2())
                    .text_size(theme::ts_meta())
                    .font_family(theme::font_body())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::ink())
                    .hover(|s| s.bg(theme::panel_3()))
                    .on_click(cx.listener(|this, _, _w, cx| this.buka_lirik_lebar(cx)))
                    .child(assets::icon("lyrics", 14.0, theme::accent_text()))
                    .child(root.bi("Lirik", "Lyrics")),
            )
            .child(
                div()
                    .id("np-kaset")
                    .flex_1()
                    .h(px(34.0))
                    .px_3()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .gap_1p5()
                    .rounded(theme::r_md())
                    .bg(theme::panel_2())
                    .text_size(theme::ts_meta())
                    .font_family(theme::font_body())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::ink())
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::panel_3()))
                    .on_click(cx.listener(|this, _, _w, cx| this.buka_kaset(cx)))
                    .child(assets::icon("cassette", 14.0, theme::accent_text()))
                    .child(root.bi("Dek Kaset", "Tape Deck")),
            )
            .child(
                div()
                    .id("np-fav")
                    .cursor_pointer()
                    .w(px(34.0))
                    .h(px(34.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(theme::r_md())
                    .bg(theme::panel_2())
                    .hover(|s| s.bg(theme::panel_3()))
                    .child(assets::icon(
                        if is_fav { "heart-filled" } else { "heart" },
                        15.0,
                        if is_fav {
                            theme::heart()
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
                    .w(px(34.0))
                    .h(px(34.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(theme::r_md())
                    .bg(theme::panel_2())
                    .hover(|s| s.bg(theme::panel_3()))
                    .child(assets::icon(
                        if sudah { "check" } else { "plus" },
                        15.0,
                        if sudah { theme::ok() } else { theme::muted() },
                    ))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.open_picker(t_add.clone(), w, cx);
                    })),
            );
    }

    let info_lagu = div()
        .flex()
        .flex_col()
        .gap_3()
        .child(cover)
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_size(theme::ts_title())
                                .line_height(px(21.0))
                                .font_family(theme::font_display())
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::ink())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .child(SharedString::from(judul)),
                        )
                        .child(
                            div()
                                .id("np-artist-link")
                                .cursor_pointer()
                                .text_size(theme::ts_meta())
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .hover(|s| s.text_color(theme::accent_text()))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    if let Some(t) = this.selected_track.clone() {
                                        this.buka_artis(&t.artist, cx);
                                    }
                                }))
                                .child(SharedString::from(artis)),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .px_2()
                        .h(px(22.0))
                        .rounded(theme::r_pill())
                        .bg(if aktif {
                            theme::accent_soft()
                        } else {
                            theme::panel_2()
                        })
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(if aktif {
                            theme::accent()
                        } else {
                            theme::dim()
                        }))
                        .child(
                            div()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if aktif {
                                    theme::accent_text()
                                } else {
                                    theme::muted()
                                })
                                .child(SharedString::from(status)),
                        ),
                ),
        )
        .when_some(
            match &root.audio_snap.status {
                PlaybackStatus::Error(galat) => Some(crate::init::pesan_gagal_putar(galat)),
                _ => None,
            },
            |el, pesan| {
                el.child(
                    div()
                        .px_2p5()
                        .py_2()
                        .rounded(theme::r_md())
                        .bg(theme::panel_2())
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::danger())
                        .child(pesan),
                )
            },
        )
        .child(aksi);

    div()
        .id("np-scroll")
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .px_3()
        .pb_3()
        .pt_1()
        .flex()
        .flex_col()
        .gap_3()
        .child(info_lagu)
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
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
        .hover(|s| s.bg(theme::panel_3()))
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
                        .font_family(theme::font_body())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::accent_text())
                        .child(root.bi("Lirik langsung", "Live lyrics")),
                )
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(root.bi("Buka →", "Open →")),
                ),
        );

    if let crate::lyrics::LyricsState::Ready(p) = &root.lyrics_state {
        if p.lines.is_empty() {
            return kartu.child(
                div()
                    .text_size(theme::ts_meta())
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child(root.bi("Belum ada lirik.", "No lyrics yet.")),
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
                0 => (theme::ink(), 13.5, true),
                _ => (theme::muted(), 12.0, false),
            };
            let mut baris_el = div()
                .flex_shrink_0()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .min_w(px(0.0))
                        .text_size(px(ukuran))
                        .line_height(px(ukuran * 1.38))
                        .font_family(if tebal {
                            theme::font_display()
                        } else {
                            theme::font_body()
                        })
                        .font_weight(if tebal {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(warna)
                        .child(SharedString::from(line.text.clone())),
                );
            if let Some(rom) = roman {
                let rom_size = (ukuran - 1.5).max(11.0);
                baris_el = baris_el.child(
                    div()
                        .min_w(px(0.0))
                        .text_size(px(rom_size))
                        .line_height(px(rom_size * 1.32))
                        .font_family(theme::font_body())
                        .text_color(theme::dim())
                        .child(SharedString::from(rom.clone())),
                );
            }
            kartu = kartu.child(baris_el);
        }
        return kartu;
    }

    kartu.child(
        div()
            .text_size(theme::ts_meta())
            .font_family(theme::font_body())
            .text_color(theme::muted())
            .child(root.bi("Klik untuk membuka lirik", "Click to open lyrics")),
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
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::muted())
                        .child(root.bi("Berikutnya", "Up next")),
                )
                .child(
                    div()
                        .id("np-open-queue")
                        .cursor_pointer()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::accent_text())
                        .hover(|s| s.opacity(0.8))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.right_now_playing = false;
                            this.panel_tab = crate::queue_panel::PanelTab::Queue;
                            cx.notify();
                        }))
                        .child(root.bi("Antrean →", "Queue →")),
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
                .gap_2p5()
                .p_1p5()
                .rounded(theme::r_md())
                .hover(|s| s.bg(theme::panel_3()))
                .on_click(cx.listener(move |this, _, _w, cx| this.queue_play(t_play, cx)))
                .child(
                    div()
                        .flex_none()
                        .rounded(theme::r_sm())
                        .overflow_hidden()
                        .child(covers::art(38.0, &trk.video_id, &trk.title, &root.covers)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_size(theme::ts_meta())
                                .font_family(theme::font_body())
                                .font_weight(FontWeight::MEDIUM)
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
                        .text_color(theme::dim())
                        .child(SharedString::from(format_duration(trk.duration_ms))),
                ),
        );
    }
    if root.queue_items.len() <= start {
        kartu = kartu.child(
            div()
                .text_size(theme::ts_meta())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(root.bi("Tidak ada lagu berikutnya.", "No upcoming tracks.")),
        );
    }
    kartu
}
