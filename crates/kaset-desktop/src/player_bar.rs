//! Bottom bar 3 zona: kiri info lagu, tengah transport + seek kontinu,
//! kanan timer/lirik/queue/volume.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{div, prelude::*, px, Bounds, Context, Div, MouseButton, Pixels, SharedString, Window};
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

/// Tombol ikon 32×32 player bar. `tip` + `kunci` jadi tooltip taktis
/// (mis. `ACAK` + `S`) supaya fungsi & shortcut-nya bisa ditemukan.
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
        .w(px(32.0))
        .h(px(32.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme::r_micro())
        .cursor_pointer()
        .when(aktif, |el| el.bg(theme::accent_soft()))
        .hover(|s| s.bg(theme::panel_2()))
        .tooltip(ui::tip(tip, kunci))
        .child(assets::icon(
            nama,
            17.0,
            if aktif { theme::accent_text() } else { warna },
        ));
    // B6: Tab/Shift+Tab + Enter/Spasi, cincin fokus saat navigasi keyboard.
    ui::tombol_kb(
        el,
        root,
        ui::Lapisan::Dasar,
        ui::Ukur::Tetap,
        cx,
        move |this, _w, cx| aksi(this, cx),
    )
}

/// Jendela selebar ini ke atas: ikon zona kanan diberi nama di bawahnya.
/// Lebih sempit dari itu labelnya tidak muat (nama tetap ada di tooltip).
const LEBAR_BERLABEL: f32 = 1080.0;

/// Tombol ikon zona kanan dengan nama kecil di bawahnya.
#[allow(clippy::too_many_arguments)]
fn tombol_alat(
    id: &'static str,
    ikon: &'static str,
    label: Option<SharedString>,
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
        .min_w(px(32.0))
        .h(px(if label.is_some() { 40.0 } else { 32.0 }))
        .px_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_0p5()
        .rounded(theme::r_micro())
        .cursor_pointer()
        .when(aktif, |el| el.bg(theme::accent_soft()))
        .hover(|s| s.bg(theme::panel_2()))
        .tooltip(ui::tip(tip, kunci))
        .child(assets::icon(ikon, 17.0, warna))
        .when_some(label, |el, teks| {
            el.child(
                div()
                    .text_size(px(9.0))
                    .line_height(px(11.0))
                    .font_family(theme::font_mono())
                    .whitespace_nowrap()
                    .text_color(warna)
                    .child(teks),
            )
        });
    ui::tombol_kb(el, root, ui::Lapisan::Dasar, ui::Ukur::Tetap, cx, aksi)
}

pub fn render(root: &Root, lebar_jendela: f32, cx: &mut Context<Root>) -> Div {
    let playing = matches!(root.audio_snap.status, PlaybackStatus::Playing);
    let resolving = root.resolving_track_id.is_some();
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
    // Durasi belum diketahui: waktu berjalan tetap tampil apa adanya.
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
        .unwrap_or_else(|| ("Belum ada lagu".into(), "Pilih lagu untuk mulai".into()));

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
        .gap_2()
        .overflow_hidden();
    if let Some(trk) = &root.selected_track {
        kiri = kiri.child(
            div()
                .flex_none()
                .rounded(theme::r_micro())
                .overflow_hidden()
                .border_1()
                .border_color(theme::line_strong())
                .child(covers::art(44.0, &trk.video_id, &trk.title, &root.covers)),
        );
    }
    kiri = kiri
        .child(
            div()
                .flex()
                .flex_col()
                .min_w(px(0.0))
                .overflow_hidden()
                .child(
                    div()
                        .text_sm()
                        .font_family(theme::font_body())
                        .text_color(theme::ink())
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .line_clamp(1)
                        .child(SharedString::from(judul)),
                )
                .child(if root.selected_track.is_some() {
                    // Nama artis = tautan ke halaman artis (bisa lewat keyboard, B6).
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
                                .rounded(theme::r_micro())
                                .text_xs()
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .hover(|s| s.text_color(theme::accent_text()))
                                .tooltip(ui::tip("LIHAT PROFIL ARTIS", None))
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
                        .text_xs()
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
            // Fav & simpan: 32×32 (sama dengan tombol transport), jarak 4 px.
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
                        .w(px(32.0))
                        .h(px(32.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme::r_micro())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::panel_2()))
                        .tooltip(ui::tip(
                            if fav {
                                "HAPUS DARI FAVORIT"
                            } else {
                                "FAVORITKAN"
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
                        .w(px(32.0))
                        .h(px(32.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme::r_micro())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::panel_2()))
                        .tooltip(ui::tip(
                            if tersimpan {
                                "TERSIMPAN · ATUR PLAYLIST"
                            } else {
                                "SIMPAN KE PLAYLIST"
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

    let thumb = root.selected_track.as_ref().map(|_| {
        let besar = root.seek_drag || root.seek_hover.is_some();
        let ts = if besar { 14.0 } else { 10.0 };
        let left = (preview as f32 * lebar - ts / 2.0).clamp(0.0, (lebar - ts).max(0.0));
        div()
            .absolute()
            .top(px((16.0 - ts) / 2.0))
            .left(px(left))
            .w(px(ts))
            .h(px(ts))
            .flex_shrink_0()
            .rounded_full()
            // `seg_fill`: kuning di Terminal Malam, tinta di Terminal Kertas
            // (kuning di atas kertas hanya ~1.8:1, di bawah minimum 3:1).
            .bg(theme::seg_fill())
            .border_1()
            .border_color(theme::seg_fill().opacity(if besar { 0.38 } else { 0.0 }))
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
                .h(px(if root.seek_drag { 6.0 } else { 4.0 }))
                .bg(theme::seg_empty())
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(preview as f32))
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
            .px_1()
            .bg(theme::panel_2())
            .border_1()
            .border_color(theme::line())
            .text_xs()
            .font_family(theme::font_mono())
            .text_color(theme::accent_text())
            .child(SharedString::from(fmt((f * total_ms as f64) as u64)))
    });

    let rep_nama = match root.repeat_mode {
        RepeatMode::Off => "repeat",
        RepeatMode::All => "repeat",
        RepeatMode::One => "repeat-one",
    };
    let rep_aktif = root.repeat_mode != RepeatMode::Off;

    let tengah = div()
        .flex_1()
        .min_w(px(0.0))
        .max_w(px(560.0))
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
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
                                "ACAK: MATI"
                            } else if root.shuffle_pintar {
                                "ACAK: PINTAR"
                            } else {
                                "ACAK: NYALA"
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
                                    .bottom(px(0.0))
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
                                    .right(px(1.0))
                                    .text_xs()
                                    .font_family(theme::font_mono())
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
                    "SEBELUMNYA",
                    Some("SHIFT+←"),
                    root,
                    cx,
                    |this, cx| this.tekan_prev(cx),
                ))
                .child(ui::tombol_kb(
                    div()
                        .id("pb-play")
                        .flex_none()
                        .w(px(38.0))
                        .h(px(38.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(theme::r_micro())
                        .bg(theme::accent())
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.9))
                        .tooltip(ui::tip(
                            if playing { "JEDA" } else { "PUTAR" },
                            Some("SPASI"),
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
                    "BERIKUTNYA",
                    Some("SHIFT+→"),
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
                                RepeatMode::Off => "ULANG: MATI",
                                RepeatMode::All => "ULANG: SEMUA",
                                RepeatMode::One => "ULANG: SATU LAGU",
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
                                    .bottom(px(0.0))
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
                // Dek Kaset punya seek bar sendiri yang lebih besar.
                .when(root.dek_terlihat(), |el| el.invisible())
                .child(
                    div()
                        .w(px(42.0))
                        .text_right()
                        .text_xs()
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
                        .text_xs()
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
                .bg(theme::seg_empty())
                .child(div().h_full().w(gpui::relative(vol)).bg(theme::seg_fill())),
        );

    // Label persen saat hover/drag, plus hint shortcut ↑/↓.
    let vol_label = (root.vol_hover || root.vol_drag).then(|| {
        let lebar_vol = 86.0_f32;
        let left = (vol * lebar_vol - 26.0).clamp(-8.0, lebar_vol - 44.0);
        div()
            .absolute()
            .bottom(px(18.0))
            .left(px(left))
            .px_1()
            .whitespace_nowrap()
            .bg(theme::panel_2())
            .border_1()
            .border_color(theme::line())
            .text_xs()
            .font_family(theme::font_mono())
            .text_color(theme::accent_text())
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
    let berlabel = lebar_jendela >= LEBAR_BERLABEL;
    let nama = |teks: &str| berlabel.then(|| SharedString::from(teks.to_string()));
    let sisa_timer = root.sleep_label();
    let mut kanan = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
        .gap_0p5()
        .child(tombol_alat(
            "pb-timer",
            "timer",
            // Timer jalan: sisa waktunya menggantikan nama tombol.
            sisa_timer
                .clone()
                .map(SharedString::from)
                .or_else(|| nama("TIMER")),
            timer_aktif,
            "TIMER TIDUR",
            None,
            root,
            cx,
            |this, _w, cx| {
                this.sleep_menu_open = !this.sleep_menu_open;
                cx.notify();
            },
        ));
    kanan = kanan
        .child(tombol_alat(
            "pb-lyrics",
            "lyrics",
            nama("LIRIK"),
            root.panel_open && root.panel_tab == PanelTab::Lyrics && !root.right_now_playing,
            "LIRIK",
            Some("L"),
            root,
            cx,
            |this, _w, cx| this.toggle_lyrics(cx),
        ))
        .child(tombol_alat(
            "pb-queue",
            "queue",
            nama("ANTREAN"),
            root.panel_open && root.panel_tab == PanelTab::Queue && !root.right_now_playing,
            "ANTREAN",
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
                    nama("SUARA"),
                    root.audio_panel_open,
                    "SUARA & EQ",
                    None,
                    root,
                    cx,
                    |this, _w, cx| this.buka_panel_audio(cx),
                ))
                // Titik aktif: EQ sedang mengubah suara.
                .when(root.audio_cfg.eq.mengubah_suara(), |el| {
                    el.child(
                        div()
                            .absolute()
                            .top(px(3.0))
                            .right(px(3.0))
                            .w(px(5.0))
                            .h(px(5.0))
                            .bg(theme::accent()),
                    )
                }),
        )
        .child(tombol_alat(
            "pb-mini",
            "mini",
            nama("MINI"),
            false,
            "MODE MINI",
            Some("CTRL+M"),
            root,
            cx,
            |this, window, cx| this.masuk_mini(window, cx),
        ))
        .child(round_btn(
            "pb-mute",
            if muted { "volume-mute" } else { "volume" },
            false,
            theme::muted(),
            if muted { "BUNYIKAN" } else { "BISUKAN" },
            Some("M"),
            root,
            cx,
            |this, cx| this.toggle_mute(cx),
        ))
        .child(slider);

    div()
        .w_full()
        .h(px(76.0))
        .flex()
        .flex_row()
        .items_center()
        .gap_4()
        .px_4()
        .bg(theme::panel())
        .border_t_1()
        .border_color(theme::line())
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
