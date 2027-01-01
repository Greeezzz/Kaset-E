//! Detached Floating Bottom Player Bar (Clean Modern):
//! 3 zona — kiri info lagu + cover 48px, tengah transport + play bulat 40px + seekbar halus,
//! kanan kontrol ikon bersih dengan tooltip + volume slider.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    div, prelude::*, px, Bounds, Context, Div, FontWeight, MouseButton, Pixels, SharedString,
    Window,
};
use kaset_core::models::RepeatMode;

use crate::audio::PlaybackStatus;
use crate::{anim, assets, covers, theme, ui, PanelTab, Root};

pub fn bounds_slot() -> Rc<Cell<Bounds<Pixels>>> {
    Rc::new(Cell::new(Bounds::default()))
}

/// Fraksi horizontal 0..1 dari posisi kursor terhadap batas elemen.
pub fn frac_di(bounds: Bounds<Pixels>, pos: gpui::Point<Pixels>) -> f64 {
    let w = f32::from(bounds.size.width);
    if w <= 1.0 {
        return 0.0;
    }
    let x = f32::from(pos.x) - f32::from(bounds.origin.x);
    ((x / w) as f64).clamp(0.0, 1.0)
}

fn fmt(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// Tombol ikon 34×34 bersih di floating player bar.
#[allow(clippy::too_many_arguments)]
fn round_btn(
    id: &'static str,
    nama: &'static str,
    aktif: bool,
    warna: gpui::Hsla,
    tip: &'static str,
    kunci: Option<&'static str>,
    root: &Root,
    cx: &mut Context<Root>,
    aksi: fn(&mut Root, &mut Context<Root>),
) -> gpui::Stateful<Div> {
    let el = div()
        .id(id)
        .flex_none()
        .w(px(34.0))
        .h(px(34.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme::r_md())
        .cursor_pointer()
        .when(aktif, |el| el.bg(theme::accent_soft()))
        .hover(|s| s.bg(theme::panel_3()))
        .tooltip(ui::tip(tip, kunci))
        .child(assets::icon(
            nama,
            17.0,
            if aktif { theme::accent_text() } else { warna },
        ));
    ui::tombol_kb(
        el,
        root,
        ui::Lapisan::Dasar,
        ui::Ukur::Tetap,
        cx,
        move |this, _w, cx| aksi(this, cx),
    )
}

/// Tombol ikon zona kanan bersih (tanpa sub-label mono 9px yang ramai).
#[allow(clippy::too_many_arguments)]
fn tombol_alat(
    id: &'static str,
    ikon: &'static str,
    aktif: bool,
    tip: &'static str,
    kunci: Option<&'static str>,
    root: &Root,
    cx: &mut Context<Root>,
    aksi: fn(&mut Root, &mut Window, &mut Context<Root>),
) -> gpui::Stateful<Div> {
    let warna = if aktif {
        theme::accent_text()
    } else {
        theme::muted()
    };
    let el = div()
        .id(id)
        .flex_none()
        .w(px(34.0))
        .h(px(34.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme::r_md())
        .cursor_pointer()
        .when(aktif, |el| el.bg(theme::accent_soft()))
        .hover(|s| s.bg(theme::panel_3()))
        .tooltip(ui::tip(tip, kunci))
        .child(assets::icon(ikon, 17.0, warna));
    ui::tombol_kb(el, root, ui::Lapisan::Dasar, ui::Ukur::Tetap, cx, aksi)
}

pub fn render(root: &Root, _lebar_jendela: f32, cx: &mut Context<Root>) -> Div {
    let playing = matches!(root.audio_snap.status, PlaybackStatus::Playing);
    let resolving = root.resolving_track_id.is_some()
        || root.audio_snap.buffering
        || matches!(root.audio_snap.status, PlaybackStatus::Loading)
        || root.ulang.sedang_menunggu()
        || root.autoplay_loading;
    let dots = match root.pulse_tick % 3 {
        0 => "·  ",
        1 => "·· ",
        _ => "···",
    };
    let muted = root.audio_snap.volume <= 0.001;
    let total_ms = root
        .selected_track
        .as_ref()
        .and_then(|t| t.duration_ms)
        .unwrap_or(0);
    let pos_ms = match total_ms {
        0 => root.audio_snap.position_ms,
        t => root.audio_snap.position_ms.min(t),
    };
    let frac = if total_ms > 0 {
        (pos_ms as f64 / total_ms as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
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

    // ---------- ZONA KIRI ----------
    let fav = root
        .selected_track
        .as_ref()
        .map(|t| root.fav_ids.contains(&t.video_id))
        .unwrap_or(false);
    let tersimpan = root
        .selected_track
        .as_ref()
        .map(|t| root.saved_track_ids.contains(&t.video_id))
        .unwrap_or(false);

    let mut kiri = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .overflow_hidden();
    if let Some(trk) = &root.selected_track {
        kiri = kiri.child(
            div()
                .flex_none()
                .rounded(theme::r_md())
                .overflow_hidden()
                .child(covers::art(48.0, &trk.video_id, &trk.title, &root.covers)),
        );
    }
    kiri = kiri
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .min_w(px(0.0))
                .overflow_hidden()
                .child(
                    div()
                        .text_size(theme::ts_body())
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .line_clamp(1)
                        .child(SharedString::from(judul)),
                )
                .child(if root.selected_track.is_some() {
                    div()
                        .flex()
                        .flex_row()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .child(ui::tombol_kb(
                            div()
                                .id("pb-artis")
                                .cursor_pointer()
                                .min_w(px(0.0))
                                .rounded(theme::r_sm())
                                .text_size(theme::ts_meta())
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .hover(|s| s.text_color(theme::accent_text()))
                                .tooltip(ui::tip(
                                    root.bi("Lihat profil artis", "View artist profile"),
                                    None,
                                ))
                                .child(SharedString::from(artis)),
                            root,
                            ui::Lapisan::Dasar,
                            ui::Ukur::Pad {
                                x: 0.0,
                                y: 0.0,
                                border: 0.0,
                            },
                            cx,
                            |this, _w, cx| {
                                if let Some(t) = this.selected_track.clone() {
                                    this.buka_artis(&t.artist, cx);
                                }
                            },
                        ))
                        .into_any_element()
                } else {
                    div()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .line_clamp(1)
                        .child(SharedString::from(artis))
                        .into_any_element()
                }),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(ui::tombol_kb(
                    div()
                        .id("pb-fav")
                        .flex_none()
                        .w(px(34.0))
                        .h(px(34.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme::r_md())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::panel_3()))
                        .tooltip(ui::tip(
                            if fav {
                                root.bi("Hapus dari disukai", "Remove from liked")
                            } else {
                                root.bi("Sukai lagu", "Like track")
                            },
                            None,
                        ))
                        .child(anim::pop(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(assets::icon(
                                    if fav { "heart-filled" } else { "heart" },
                                    17.0,
                                    if fav { theme::heart() } else { theme::muted() },
                                )),
                            SharedString::from(format!("pb-fav-pop-{fav}")),
                            root.animations_enabled,
                        )),
                    root,
                    ui::Lapisan::Dasar,
                    ui::Ukur::Tetap,
                    cx,
                    |this, _w, cx| {
                        if let Some(t) = this.selected_track.clone() {
                            this.toggle_favorite(&t, cx);
                        }
                    },
                ))
                .child(ui::tombol_kb(
                    div()
                        .id("pb-saved")
                        .flex_none()
                        .w(px(34.0))
                        .h(px(34.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme::r_md())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::panel_3()))
                        .tooltip(ui::tip(
                            if tersimpan {
                                root.bi("Tersimpan · Atur playlist", "Saved · Manage playlists")
                            } else {
                                root.bi("Simpan ke playlist", "Save to playlist")
                            },
                            None,
                        ))
                        .child(assets::icon(
                            if tersimpan { "check" } else { "plus" },
                            17.0,
                            if tersimpan {
                                theme::ok()
                            } else {
                                theme::muted()
                            },
                        )),
                    root,
                    ui::Lapisan::Dasar,
                    ui::Ukur::Tetap,
                    cx,
                    |this, window, cx| {
                        if let Some(t) = this.selected_track.clone() {
                            this.open_picker(t, window, cx);
                        }
                    },
                )),
        );

    // ---------- ZONA TENGAH ----------
    let bounds = root.seek_bounds.clone();
    let hover_frac = root.seek_hover;
    let preview = root.seek_preview.unwrap_or(frac);
    let lebar = f32::from(bounds.get().size.width).max(1.0);

    let thumb = root.selected_track.as_ref().and_then(|_| {
        let besar = root.seek_drag || root.seek_hover.is_some();
        if !besar {
            return None;
        }
        let ts = 13.0;
        let left = (preview as f32 * lebar - ts / 2.0).clamp(0.0, (lebar - ts).max(0.0));
        Some(
            div()
                .absolute()
                .top(px((16.0 - ts) / 2.0))
                .left(px(left))
                .w(px(ts))
                .h(px(ts))
                .flex_shrink_0()
                .rounded_full()
                .bg(theme::seg_fill()),
        )
    });

    let track = div()
        .relative()
        .w_full()
        .h(px(16.0))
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
        .id("pb-seek")
        .on_mouse_down(
            MouseButton::Left,
            cx.listener({
                let slot = bounds.clone();
                move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                    let f = frac_di(slot.get(), ev.position);
                    this.seek_preview = Some(f);
                    this.seek_drag = true;
                    cx.notify();
                }
            }),
        )
        .on_hover(cx.listener(|this, hovered: &bool, _w, cx| {
            if !*hovered && !this.seek_drag && this.seek_hover.is_some() {
                this.seek_hover = None;
                cx.notify();
            }
        }))
        .on_mouse_move(cx.listener({
            let slot = bounds.clone();
            move |this, ev: &gpui::MouseMoveEvent, _w, cx| {
                let f = frac_di(slot.get(), ev.position);
                this.seek_hover = Some(f);
                if this.seek_drag {
                    this.seek_preview = Some(f);
                }
                cx.notify();
            }
        }))
        .child(
            div()
                .w_full()
                .h(px(if root.seek_drag || root.seek_hover.is_some() {
                    5.0
                } else {
                    4.0
                }))
                .rounded_full()
                .overflow_hidden()
                .bg(theme::seg_empty())
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(preview as f32))
                        .rounded_full()
                        .bg(theme::seg_fill()),
                ),
        )
        .when(resolving && root.animations_enabled, |el| {
            el.child(
                div()
                    .absolute()
                    .top(px(6.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .child(anim::tactical_scanner_bar(
                        root.anim_phase,
                        theme::seg_fill(),
                    )),
            )
        })
        .when_some(thumb, |el, t| el.child(t));

    let tooltip = hover_frac.map(|f| {
        div()
            .absolute()
            .bottom(px(18.0))
            .left(px((f as f32 * lebar - 20.0).max(0.0)))
            .px_1p5()
            .py(px(1.0))
            .rounded(theme::r_sm())
            .bg(theme::panel_3())
            .text_size(theme::ts_label())
            .font_family(theme::font_mono())
            .text_color(theme::ink())
            .child(SharedString::from(fmt((f * total_ms as f64) as u64)))
    });

    let rep_nama = match root.repeat_mode {
        RepeatMode::Off | RepeatMode::All => "repeat",
        RepeatMode::One => "repeat-one",
    };
    let rep_aktif = root.repeat_mode != RepeatMode::Off;

    let tengah = div()
        .flex_1()
        .min_w(px(0.0))
        .max_w(px(540.0))
        .flex()
        .flex_col()
        .items_center()
        .gap_0p5()
        .child(
            div()
                .relative()
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    div()
                        .relative()
                        .child(round_btn(
                            "pb-shuffle",
                            "shuffle",
                            root.shuffle_on,
                            theme::muted(),
                            if !root.shuffle_on {
                                root.bi("Acak: mati", "Shuffle: off")
                            } else if root.shuffle_pintar {
                                root.bi("Acak: pintar", "Shuffle: smart")
                            } else {
                                root.bi("Acak: nyala", "Shuffle: on")
                            },
                            Some("S"),
                            root,
                            cx,
                            |this, cx| this.toggle_shuffle(cx),
                        ))
                        .when(root.shuffle_on, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .bottom(px(1.0))
                                    .left(px(0.0))
                                    .right(px(0.0))
                                    .flex()
                                    .justify_center()
                                    .child(
                                        div()
                                            .w(px(4.0))
                                            .h(px(4.0))
                                            .rounded_full()
                                            .bg(theme::accent()),
                                    ),
                            )
                        })
                        .when(root.shuffle_pintar, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .top(px(0.0))
                                    .right(px(2.0))
                                    .text_size(px(9.0))
                                    .font_family(theme::font_mono())
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::accent_text())
                                    .child("S"),
                            )
                        }),
                )
                .child(round_btn(
                    "pb-prev",
                    "prev",
                    false,
                    theme::ink(),
                    root.bi("Sebelumnya", "Previous"),
                    Some("Shift+←"),
                    root,
                    cx,
                    |this, cx| this.tekan_prev(cx),
                ))
                .child(ui::tombol_kb(
                    div()
                        .id("pb-play")
                        .flex_none()
                        .w(px(40.0))
                        .h(px(40.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(theme::accent())
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.9))
                        .tooltip(ui::tip(
                            if playing {
                                root.bi("Jeda", "Pause")
                            } else {
                                root.bi("Putar", "Play")
                            },
                            Some(root.bi("Spasi", "Space")),
                        ))
                        .child(if resolving {
                            div()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_mono())
                                .text_color(theme::accent_ink())
                                .child(SharedString::from(dots))
                                .into_any_element()
                        } else {
                            assets::icon(
                                if playing { "pause" } else { "play" },
                                19.0,
                                theme::accent_ink(),
                            )
                            .into_any_element()
                        }),
                    root,
                    ui::Lapisan::Dasar,
                    ui::Ukur::Tetap,
                    cx,
                    |this, _w, cx| this.tekan_putar(cx),
                ))
                .child(round_btn(
                    "pb-next",
                    "next",
                    false,
                    theme::ink(),
                    root.bi("Berikutnya", "Next"),
                    Some("Shift+→"),
                    root,
                    cx,
                    |this, cx| this.tekan_next(cx),
                ))
                .child(
                    div()
                        .relative()
                        .child(round_btn(
                            "pb-repeat",
                            rep_nama,
                            rep_aktif,
                            theme::muted(),
                            match root.repeat_mode {
                                RepeatMode::Off => root.bi("Ulangi: mati", "Repeat: off"),
                                RepeatMode::All => root.bi("Ulangi: semua", "Repeat: all"),
                                RepeatMode::One => root.bi("Ulangi: satu lagu", "Repeat: one"),
                            },
                            Some("R"),
                            root,
                            cx,
                            |this, cx| this.cycle_repeat(cx),
                        ))
                        .when(rep_aktif, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .bottom(px(1.0))
                                    .left(px(0.0))
                                    .right(px(0.0))
                                    .flex()
                                    .justify_center()
                                    .child(
                                        div()
                                            .w(px(4.0))
                                            .h(px(4.0))
                                            .rounded_full()
                                            .bg(theme::accent()),
                                    ),
                            )
                        }),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(42.0))
                        .text_right()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(SharedString::from(fmt(if total_ms > 0 {
                            (preview * total_ms as f64) as u64
                        } else {
                            pos_ms
                        }))),
                )
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(track)
                        .when_some(tooltip, |el, t| el.child(t)),
                )
                .child(
                    div()
                        .w(px(42.0))
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(SharedString::from(if total_ms > 0 {
                            fmt(total_ms)
                        } else {
                            "--:--".into()
                        })),
                ),
        );

    // ---------- ZONA KANAN ----------
    let vol = root.audio_snap.volume.clamp(0.0, 1.0);
    let vbounds = root.vol_bounds.clone();
    let slider = div()
        .w(px(86.0))
        .h(px(16.0))
        .flex()
        .items_center()
        .cursor_pointer()
        .on_children_prepainted({
            let slot = vbounds.clone();
            move |b, _w, _cx| {
                if let Some(first) = b.first() {
                    slot.set(*first);
                }
            }
        })
        .id("pb-vol")
        .on_hover(cx.listener(|this, hovered: &bool, _w, cx| {
            if this.vol_hover != *hovered {
                this.vol_hover = *hovered;
                cx.notify();
            }
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener({
                let slot = vbounds.clone();
                move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                    let f = frac_di(slot.get(), ev.position) as f32;
                    this.vol_drag = true;
                    this.audio.set_volume(f);
                    this.audio_snap = this.audio.snapshot();
                    cx.notify();
                }
            }),
        )
        .on_scroll_wheel(cx.listener(|this, ev: &gpui::ScrollWheelEvent, _w, cx| {
            let delta = if f32::from(ev.delta.pixel_delta(px(1.0)).y) < 0.0 {
                0.05
            } else {
                -0.05
            };
            let v = (this.audio_snap.volume + delta).clamp(0.0, 1.0);
            this.audio.set_volume(v);
            this.audio_snap = this.audio.snapshot();
            cx.notify();
        }))
        .child(
            div()
                .w_full()
                .h(px(4.0))
                .rounded_full()
                .overflow_hidden()
                .bg(theme::seg_empty())
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(vol))
                        .rounded_full()
                        .bg(theme::seg_fill()),
                ),
        );

    let vol_label = (root.vol_hover || root.vol_drag).then(|| {
        let lebar_vol = 86.0_f32;
        let left = (vol * lebar_vol - 26.0).clamp(-8.0, lebar_vol - 44.0);
        div()
            .absolute()
            .bottom(px(18.0))
            .left(px(left))
            .px_1p5()
            .py(px(1.0))
            .rounded(theme::r_sm())
            .whitespace_nowrap()
            .bg(theme::panel_3())
            .text_size(theme::ts_label())
            .font_family(theme::font_mono())
            .text_color(theme::ink())
            .child(SharedString::from(format!(
                "{}% · ↑↓",
                (vol * 100.0).round() as u32
            )))
    });
    let slider = div()
        .relative()
        .flex_none()
        .child(slider)
        .when_some(vol_label, |el, l| el.child(l));

    let timer_aktif = root.sleep_deadline.is_some() || root.sleep_end_of_track;
    let sisa_timer = root.sleep_label();
    let timer_btn = if let Some(sisa) = sisa_timer {
        ui::tombol_kb(
            div()
                .id("pb-timer")
                .flex_none()
                .h(px(30.0))
                .px_2p5()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .rounded(theme::r_pill())
                .bg(theme::accent_soft())
                .cursor_pointer()
                .hover(|s| s.opacity(0.88))
                .tooltip(ui::tip(
                    root.bi("Timer tidur aktif", "Sleep timer active"),
                    None,
                ))
                .child(assets::icon("timer", 14.0, theme::accent_text()))
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::accent_text())
                        .child(SharedString::from(sisa)),
                ),
            root,
            ui::Lapisan::Dasar,
            ui::Ukur::Tetap,
            cx,
            |this, _w, cx| {
                this.sleep_menu_open = !this.sleep_menu_open;
                cx.notify();
            },
        )
    } else {
        tombol_alat(
            "pb-timer",
            "timer",
            timer_aktif,
            root.bi("Timer tidur", "Sleep timer"),
            None,
            root,
            cx,
            |this, _w, cx| {
                this.sleep_menu_open = !this.sleep_menu_open;
                cx.notify();
            },
        )
    };

    let kanan = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
        .gap_1()
        .child(tombol_alat(
            "pb-lyrics",
            "lyrics",
            root.lyrics_open,
            root.bi("Lirik", "Lyrics"),
            Some("L"),
            root,
            cx,
            |this, _w, cx| this.toggle_lyrics(cx),
        ))
        .child(tombol_alat(
            "pb-lyrics-fs",
            "expand",
            root.lyrics_fullscreen,
            root.bi("Lirik layar penuh", "Fullscreen lyrics"),
            Some("F"),
            root,
            cx,
            |this, _w, cx| this.toggle_fullscreen_lyrics(cx),
        ))
        .child(tombol_alat(
            "pb-queue",
            "queue",
            root.panel_open && root.panel_tab == PanelTab::Queue && !root.right_now_playing,
            root.bi("Antrean", "Queue"),
            Some("Q"),
            root,
            cx,
            |this, _w, cx| this.toggle_queue_panel(cx),
        ))
        .child(
            div()
                .relative()
                .child(tombol_alat(
                    "pb-eq",
                    "eq",
                    root.audio_panel_open,
                    root.bi("Suara & EQ", "Sound & EQ"),
                    None,
                    root,
                    cx,
                    |this, _w, cx| this.buka_panel_audio(cx),
                ))
                .when(root.audio_cfg.eq.mengubah_suara(), |el| {
                    el.child(
                        div()
                            .absolute()
                            .top(px(4.0))
                            .right(px(4.0))
                            .w(px(6.0))
                            .h(px(6.0))
                            .rounded_full()
                            .bg(theme::accent()),
                    )
                }),
        )
        .child(timer_btn)
        .child(tombol_alat(
            "pb-mini",
            "mini",
            false,
            root.bi("Mode mini", "Mini player"),
            Some("Ctrl+M"),
            root,
            cx,
            |this, window, cx| this.masuk_mini(window, cx),
        ))
        .child(round_btn(
            "pb-mute",
            if muted { "volume-mute" } else { "volume" },
            false,
            theme::muted(),
            if muted {
                root.bi("Bunyikan", "Unmute")
            } else {
                root.bi("Bisukan", "Mute")
            },
            Some("M"),
            root,
            cx,
            |this, cx| this.toggle_mute(cx),
        ))
        .child(slider);

    div()
        .w_full()
        .h(px(76.0))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .gap_4()
        .px_4()
        .rounded(theme::r_panel())
        .bg(theme::panel_2())
        .child(kiri)
        .child(tengah)
        .child(kanan)
}

/// Dipakai root handler mouse_up untuk menyelesaikan drag seek.
pub fn selesaikan_seek(root: &mut Root, cx: &mut Context<Root>) {
    if root.seek_drag {
        if let Some(f) = root.seek_preview.take() {
            root.seek_frac_commit(f, cx);
        }
        root.seek_drag = false;
    }
}
