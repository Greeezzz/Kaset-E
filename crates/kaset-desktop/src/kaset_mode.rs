//! Mode Kaset: dek kaset visual penuh (adaptasi ringan `KasetMode.tsx`).
//! Tanpa SVG runtime — bodi, jendela pita, dan LCD disusun dari elemen GPUI.

use gpui::{div, prelude::*, px, Context, Div, SharedString};

use crate::audio::{AudioSnapshot, PlaybackStatus};
use crate::{theme, ui, Root};
use kaset_core::models::RepeatMode;

/// Kode seri generatif dari `video_id` (4 pasang heksadesimal).
fn kode_seri(video_id: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in video_id.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("KST-{:04X}-{:04X}", (h >> 32) as u16, h as u16)
}

fn mmss(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}", s / 60, s % 60)
}

fn reel(offset: u64, aktif: bool) -> Div {
    const FRAME: [&str; 8] = ["|", "/", "-", "\\", "|", "/", "-", "\\"];
    let mut kolom = div().flex().flex_col().items_center();
    for baris in 0..3 {
        let mut teks = String::new();
        for kol in 0..8 {
            let idx = ((kol + baris * 3 + offset as usize) % FRAME.len()) as usize;
            teks.push(FRAME[idx].chars().next().unwrap_or('.'));
        }
        kolom = kolom.child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(if aktif {
                    theme::accent_text()
                } else {
                    theme::muted()
                })
                .child(SharedString::from(teks)),
        );
    }
    div()
        .w(px(72.0))
        .h(px(72.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::panel_2())
        .border_1()
        .border_color(theme::line_strong())
        .child(kolom)
}

fn tombol_dek(id: impl Into<SharedString>, label: impl Into<SharedString>) -> gpui::Stateful<Div> {
    ui::ghost(id, label).px_4().py_2()
}

pub fn render(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let snap: &AudioSnapshot = &root.audio_snap;
    let trk = root.selected_track.clone();
    let durasi = trk.as_ref().and_then(|t| t.duration_ms).unwrap_or(0).max(1);
    let pos = snap.position_ms.min(durasi);
    let frac = pos as f32 / durasi as f32;
    let playing = matches!(snap.status, PlaybackStatus::Playing);
    let paused = matches!(snap.status, PlaybackStatus::Paused);

    let judul = trk
        .as_ref()
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "NO CASSETTE".into());
    let artis = trk
        .as_ref()
        .map(|t| t.artist.clone())
        .unwrap_or_else(|| "STANDBY".into());
    let seri = trk
        .as_ref()
        .map(|t| kode_seri(&t.video_id))
        .unwrap_or_else(|| "KST-0000-0000".into());

    // LED status.
    let (led, led_warna) = if playing {
        ("PLAY", theme::ok())
    } else if paused {
        ("PAUSE", theme::accent())
    } else {
        ("STOP", theme::muted())
    };
    let mode_badge = if root.shuffle_pintar {
        "SMART"
    } else if root.shuffle_on {
        "SHUF"
    } else if root.repeat_mode != RepeatMode::Off {
        "REP"
    } else {
        "SEQ"
    };

    let offset = if playing { snap.position_ms / 200 } else { 0 };

    // Strip label atas.
    let label = div()
        .w_full()
        .px_3()
        .py_2()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .bg(theme::panel_2())
        .border_b_1()
        .border_color(theme::line())
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_family(theme::font_display())
                        .text_color(theme::ink())
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(SharedString::from(judul.clone())),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::accent_text())
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(SharedString::from(artis.clone())),
                ),
        )
        .child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .child(SharedString::from(seri.clone())),
        );

    // Jendela pita: dua reel + pita progres di tengah.
    let mut pita = div()
        .w_full()
        .h(px(4.0))
        .flex()
        .flex_row()
        .bg(theme::seg_empty());
    let segmen = 40usize;
    let isi = ((frac * segmen as f32).round() as usize).min(segmen);
    for i in 0..segmen {
        pita = pita.child(div().flex_1().when(i < isi, |el| el.bg(theme::seg_fill())));
    }
    let tape = div()
        .w_full()
        .px_6()
        .py_4()
        .flex()
        .flex_row()
        .items_center()
        .gap_4()
        .bg(theme::bg())
        .border_1()
        .border_color(theme::line())
        .child(reel(offset, playing))
        .child(div().flex_1().flex().flex_col().gap_2().child(pita))
        .child(reel(offset + 4, playing));

    // Panel LCD.
    let lcd = div()
        .w_full()
        .px_4()
        .py_3()
        .flex()
        .flex_col()
        .gap_2()
        .bg(theme::lcd_bg())
        .border_1()
        .border_color(theme::line_strong())
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_sm()
                        .font_family(theme::font_mono())
                        .text_color(theme::lcd_ink())
                        .child(SharedString::from(format!(
                            "{} / {}",
                            mmss(pos),
                            mmss(durasi)
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(led_warna))
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(led_warna)
                                .child(SharedString::from(led)),
                        )
                        .child(
                            div()
                                .px_2()
                                .bg(theme::accent())
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::accent_ink())
                                .child(SharedString::from(mode_badge)),
                        ),
                ),
        )
        .child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::lcd_ink())
                .whitespace_nowrap()
                .overflow_hidden()
                .child(SharedString::from(format!("{judul} — {artis}"))),
        );

    // Seek bersegmen (klik = lompat).
    let mut seek = div().w_full().h(px(8.0)).flex().flex_row();
    let sseg = 48usize;
    let sfill = ((frac * sseg as f32).round() as usize).min(sseg);
    for i in 0..sseg {
        let t = (i as f32 + 0.5) / sseg as f32;
        seek = seek.child(
            div()
                .id(SharedString::from(format!("kaset-seg-{i}")))
                .flex_1()
                .cursor_pointer()
                .when(i < sfill, |el| el.bg(theme::seg_fill()))
                .when(i >= sfill, |el| el.bg(theme::seg_empty()))
                .on_click(cx.listener(move |this, _, _w, cx| this.seek_fraction(t as f64, cx))),
        );
    }

    // Kontrol taktil.
    let controls = div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            tombol_dek("kaset-prev", "PREV")
                .on_click(cx.listener(|this, _, _w, cx| this.play_prev(cx))),
        )
        .child(
            ui::primary("kaset-play", if playing { "PAUSE" } else { "PLAY" })
                .px_6()
                .py_2()
                .on_click(cx.listener(|this, _, _w, cx| this.toggle_pause(cx))),
        )
        .child(
            tombol_dek("kaset-next", "NEXT")
                .on_click(cx.listener(|this, _, _w, cx| this.play_next(cx))),
        )
        .child(
            tombol_dek("kaset-shuf", "SHUF")
                .on_click(cx.listener(|this, _, _w, cx| this.toggle_shuffle(cx))),
        )
        .child(
            tombol_dek("kaset-rep", "REP")
                .on_click(cx.listener(|this, _, _w, cx| this.cycle_repeat(cx))),
        )
        .child(
            tombol_dek("kaset-lirik", "LIRIK")
                .on_click(cx.listener(|this, _, _w, cx| this.buka_lirik_dari_kaset(cx))),
        );

    let dek = div()
        .w(px(560.0))
        .flex()
        .flex_col()
        .bg(theme::panel())
        .border_1()
        .border_color(theme::accent())
        .child(label)
        .child(
            div()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(tape)
                .child(lcd)
                .child(seek)
                .child(controls),
        );

    div()
        .id("kaset-mode")
        .flex_1()
        .flex()
        .flex_col()
        .child(
            div()
                .px_6()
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
                        .child("03 // DEK KASET"),
                )
                .child(
                    ui::ghost("kaset-tutup", "×  TUTUP")
                        .on_click(cx.listener(|this, _, _w, cx| this.tutup_kaset(cx))),
                ),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(dek),
        )
}
