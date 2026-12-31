//! Mode Kaset: halaman DEK KASET — bodi C-60 ([`crate::kaset_deck`]) dengan
//! toggle `LABEL: COVER` (full-bleed) / `LABEL: PITA` (matte klasik), LCD
//! status, dan seek bersegmen.

use gpui::{div, prelude::*, px, Context, Div, SharedString};
use kaset_core::audio_dsp::{AudioSettings, KODE_TAPE_WARMTH};
use kaset_core::audio_transisi::ModeTransisi;
use kaset_core::models::RepeatMode;

use crate::audio::{AudioSnapshot, PlaybackStatus};
use crate::kaset_deck::{self, DataDek};
use crate::{theme, ui, Root};

impl Root {
    /// Simpan pilihan stiker label Dek Kaset (`true` = COVER full-bleed, `false` = PITA).
    pub(crate) fn set_kaset_label_cover(&mut self, pakai_cover: bool, cx: &mut Context<Self>) {
        if self.kaset_label_cover == pakai_cover {
            return;
        }
        self.kaset_label_cover = pakai_cover;
        let nilai = if pakai_cover { "1" } else { "0" };
        if let Err(e) = kaset_core::db::set_setting(&self.state.db, "kaset.label_cover", nilai) {
            tracing::warn!(error = %e, "gagal menyimpan preferensi label dek kaset");
        }
        cx.notify();
    }
}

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

/// Chip status untuk label kaset, dari preferensi Audio Engine.
fn indikator(cfg: &AudioSettings) -> Vec<SharedString> {
    let mut chip = Vec::new();
    if cfg.eq.mengubah_suara() {
        chip.push(if cfg.eq.preset == KODE_TAPE_WARMTH {
            "TAPE WARMTH".into()
        } else {
            "EQ".into()
        });
    }
    if cfg.normalisasi {
        chip.push("-14 LUFS".into());
    }
    match cfg.transisi {
        ModeTransisi::Gapless => chip.push("GAPLESS".into()),
        ModeTransisi::Crossfade => chip.push(format!("XFADE {}s", cfg.crossfade_dtk).into()),
        ModeTransisi::Mati => {}
    }
    chip
}

fn label_btn(id: &'static str, label: &'static str, aktif: bool) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .h(px(30.0))
        .px_3p5()
        .flex()
        .items_center()
        .rounded(theme::r_pill())
        .font_family(theme::font_body())
        .text_size(theme::ts_meta())
        .font_weight(if aktif {
            gpui::FontWeight::SEMIBOLD
        } else {
            gpui::FontWeight::MEDIUM
        })
        .bg(if aktif {
            theme::accent()
        } else {
            theme::panel_2()
        })
        .text_color(if aktif {
            theme::accent_ink()
        } else {
            theme::muted()
        })
        .hover(|s| {
            if aktif {
                s.opacity(0.9)
            } else {
                s.bg(theme::panel_3()).text_color(theme::ink())
            }
        })
        .child(label)
}

/// Satu kanal VU meter LED 24-segmen dengan indikator peak-hold mengambang.
fn render_vu_bar(kanal: &'static str, level: f32, peak: f32) -> Div {
    const SEGMEN: usize = 24;
    let aktif = ((level.clamp(0.0, 1.0) * SEGMEN as f32).round() as usize).min(SEGMEN);
    let peak_idx = if peak > 0.03 {
        Some(((peak.clamp(0.0, 1.0) * (SEGMEN - 1) as f32).round() as usize).min(SEGMEN - 1))
    } else {
        None
    };

    let mut baris = div()
        .flex_1()
        .h(px(7.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(2.0));

    for i in 0..SEGMEN {
        let warna_nyala = if i >= 20 {
            theme::danger()
        } else if i >= 15 {
            theme::accent()
        } else {
            theme::lcd_ink()
        };
        let is_peak = peak_idx == Some(i) && i >= aktif;
        let warna = if i < aktif {
            warna_nyala
        } else if is_peak {
            warna_nyala.opacity(0.92)
        } else {
            theme::seg_empty().opacity(0.28)
        };
        baris = baris.child(div().flex_1().h_full().rounded(px(1.5)).bg(warna));
    }

    div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            div()
                .w(px(12.0))
                .flex_none()
                .text_size(px(10.0))
                .font_family(theme::font_mono())
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme::lcd_ink().opacity(0.85))
                .child(kanal),
        )
        .child(baris)
}

pub fn render(
    root: &Root,
    jendela: gpui::Size<gpui::Pixels>,
    cx: &mut Context<Root>,
) -> gpui::Stateful<Div> {
    let snap: &AudioSnapshot = &root.audio_snap;
    let trk = root.selected_track.clone();
    let durasi = trk.as_ref().and_then(|t| t.duration_ms).unwrap_or(0);
    let pos = match durasi {
        0 => snap.position_ms,
        d => snap.position_ms.min(d),
    };
    let frac = if durasi > 0 {
        pos as f32 / durasi as f32
    } else {
        0.0
    };
    let playing = matches!(snap.status, PlaybackStatus::Playing);
    let paused = matches!(snap.status, PlaybackStatus::Paused);

    let judul = trk
        .as_ref()
        .map(|t| t.title.clone())
        .unwrap_or_else(|| root.bi("BELUM ADA KASET", "NO TAPE LOADED").into());
    let artis = trk
        .as_ref()
        .map(|t| t.artist.clone())
        .unwrap_or_else(|| root.bi("BELUM ADA LAGU", "NO TRACK SELECTED").into());
    let seri = trk
        .as_ref()
        .map(|t| kode_seri(&t.video_id))
        .unwrap_or_else(|| "KST-0000-0000".into());
    let cover_path = trk
        .as_ref()
        .and_then(|t| root.covers.path(&t.video_id).map(|p| p.to_path_buf()));

    let (led, led_warna) = if playing {
        (root.bi("PUTAR", "PLAY"), theme::lcd_ink())
    } else if paused {
        (root.bi("JEDA", "PAUSE"), gpui::rgb(0xF2C900).into())
    } else {
        ("STOP", gpui::rgb(0x949BA6).into())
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

    let sisi = match (root.queue_active, root.queue_items.len()) {
        (Some(i), total) if total > 1 && i >= total.div_ceil(2) => root.bi("SISI B", "SIDE B"),
        _ => root.bi("SISI A", "SIDE A"),
    };

    let (nomor, total) = (root.queue_active, root.queue_items.len());
    let pakai_cover = root.kaset_label_cover;
    let data = DataDek {
        judul: judul.into(),
        artis: artis.into(),
        kode: seri.into(),
        sisi,
        nomor: match nomor {
            Some(i) if total > 0 => format!("T{:02}/{total:02}", i + 1).into(),
            _ => "T--/--".into(),
        },
        durasi: if durasi > 0 {
            mmss(durasi).into()
        } else {
            "--:--".into()
        },
        indikator: indikator(&root.audio_cfg),
        progres: frac,
        sudut: root.reel.sudut,
        cover_path,
        pakai_cover,
    };

    // Hitung lebar bodi aman terhadap padding panel melayang, LCD, seek, dan tombol label.
    let lebar_ruang = f32::from(jendela.width) - 380.0;
    let tinggi_ruang = (f32::from(jendela.height) - 110.0).max(320.0);
    let lebar_bodi = kaset_deck::lebar_muat_dalam(lebar_ruang, tinggi_ruang);

    // Panel LCD Clean Modern (sudut lembut, kontras fosfor tinggi) + Live Stereo VU Meter.
    let vu = root.vu_levels;
    let skala_db = div()
        .w_full()
        .pl(px(20.0))
        .flex()
        .flex_row()
        .justify_between()
        .text_size(px(9.0))
        .font_family(theme::font_mono())
        .text_color(theme::lcd_ink().opacity(0.55))
        .child("-40")
        .child("-24")
        .child("-12")
        .child("-6")
        .child("-3")
        .child("0 dB");

    let vu_panel = div()
        .w_full()
        .pt_1p5()
        .border_t_1()
        .border_color(theme::lcd_ink().opacity(0.14))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(render_vu_bar("L", vu.left, vu.peak_l))
        .child(render_vu_bar("R", vu.right, vu.peak_r))
        .child(skala_db);

    let lcd = div()
        .w_full()
        .px_4()
        .py_3()
        .rounded(theme::r_lg())
        .flex()
        .flex_col()
        .gap_2()
        .bg(theme::lcd_bg())
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_2()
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
                            if durasi > 0 {
                                mmss(durasi)
                            } else {
                                "--:--".into()
                            }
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
        .child(vu_panel);

    // Seek bersegmen (klik = lompat).
    let mut seek = div().w_full().h(px(10.0)).flex().flex_row().gap(px(2.0));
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

    let toggle_label = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            label_btn(
                "kaset-label-cover",
                root.bi("Label Cover", "Cover Label"),
                pakai_cover,
            )
            .on_click(cx.listener(|this, _, _w, cx| this.set_kaset_label_cover(true, cx))),
        )
        .child(
            label_btn(
                "kaset-label-pita",
                root.bi("Label Pita", "Tape Label"),
                !pakai_cover,
            )
            .on_click(cx.listener(|this, _, _w, cx| this.set_kaset_label_cover(false, cx))),
        );

    let panel = div()
        .w_full()
        .max_w(px(lebar_bodi))
        .flex_none()
        .flex()
        .flex_col()
        .gap_3()
        .child(lcd)
        .child(seek)
        .child(toggle_label);

    div()
        .id("kaset-mode")
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_none()
                .px_4()
                .py_2()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(theme::ts_head())
                        .font_family(theme::font_display())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::ink())
                        .child(root.bi("Dek Kaset", "Tape Deck")),
                )
                .child(
                    ui::ghost("kaset-tutup", root.bi("Tutup", "Close"))
                        .on_click(cx.listener(|this, _, _w, cx| this.tutup_kaset(cx))),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap_3p5()
                .px_6()
                .pt_2()
                .pb_6()
                .child(kaset_deck::kaset(data, lebar_bodi))
                .child(panel),
        )
}
