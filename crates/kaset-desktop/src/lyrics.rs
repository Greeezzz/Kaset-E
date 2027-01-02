//! Panel lirik (Tahap 4 + Tahap 5C: offset, romanisasi, terjemahan, cari
//! manual, impor `.lrc`, mode layar penuh).
//!
//! State lirik hidup di `Root`; modul ini memuat, mengolah, dan merender.
//! Pemuatan LRCLIB/terjemahan berjalan di runtime tokio dan hasilnya dipoll
//! loop UI 250 ms (`lyrics_result`, `trans_result`, `lyrics_search_result`)
//! dengan generation counter agar hasil lagu lama tidak menimpa lagu aktif.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, Context, Div, MouseButton, ScrollHandle, SharedString, Window};

use kaset_core::db::lyrics as db_lyrics;
use kaset_core::lyrics::lrc::{parse_lrc, ParsedLyrics};
use kaset_core::lyrics::lrclib::{cari_lrclib, fetch_lrclib, KandidatLirik};
use kaset_core::lyrics::romanize::{detect_script, romanize_line};
use kaset_core::lyrics::translate::{
    calculate_lyrics_hash, get_cached_translation, save_cached_translation, save_translation_mode,
    translate_lyrics_lines, TranslationMode, TranslationResult,
};
use kaset_core::state::AppState;

use crate::theme;
use crate::ui;
use crate::{anim, covers, scrollbar, Root};

/// Status panel lirik untuk satu lagu.
#[derive(Default)]
pub enum LyricsState {
    /// Belum ada lagu, atau panel belum pernah memuat.
    #[default]
    Idle,
    Loading,
    Ready(ParsedLyrics),
    /// Lirik tidak ada / gagal diambil. String = pesan untuk pengguna.
    Empty(String),
}

/// Gulir halus ke baris aktif: interpolasi offset piksel dengan cubic-out.
#[derive(Clone)]
pub(crate) struct LyricScrollAnim {
    pub id: u64,
    pub mulai: Instant,
    pub dari: f32,
    pub ke: f32,
    pub durasi_ms: u64,
    pub fullscreen: bool,
    /// Setelah selesai, auto-follow dinyalakan kembali.
    pub reengage: bool,
}

/// Ambil lirik: cache SQLite dulu, baru LRCLIB (sekalian simpan ke cache).
pub async fn muat(
    state: &Arc<AppState>,
    video_id: &str,
    title: &str,
    artist: &str,
    durasi_secs: Option<f64>,
    bahasa: kaset_core::i18n::Bahasa,
) -> LyricsState {
    if let Ok(Some(item)) = db_lyrics::get_lyrics(&state.db, video_id) {
        let parsed = parse_lrc(&item.lrc);
        if !parsed.lines.is_empty() {
            return LyricsState::Ready(parsed);
        }
    }

    match fetch_lrclib(title, artist, durasi_secs).await {
        Ok(Some(teks)) => {
            let parsed = parse_lrc(&teks);
            if parsed.lines.is_empty() {
                return LyricsState::Empty(
                    ui::bi(
                        bahasa,
                        "Lirik ditemukan tapi kosong.",
                        "Lyrics found but empty.",
                    )
                    .into(),
                );
            }
            if let Err(e) = db_lyrics::set_lyrics_text(&state.db, video_id, &teks, "lrclib", None) {
                tracing::warn!(error = %e, "gagal menyimpan lirik ke cache");
            }
            tracing::info!(
                video_id,
                synced = parsed.is_synced,
                baris = parsed.lines.len(),
                "lirik dimuat"
            );
            LyricsState::Ready(parsed)
        }
        Ok(None) => LyricsState::Empty(
            ui::bi(
                bahasa,
                "Lirik tidak ditemukan di LRCLIB.",
                "No lyrics found on LRCLIB.",
            )
            .into(),
        ),
        Err(e) => {
            tracing::warn!(error = %e, "LRCLIB gagal");
            LyricsState::Empty(format!(
                "{}: {e}",
                ui::bi(bahasa, "Gagal mengambil lirik", "Failed to fetch lyrics")
            ))
        }
    }
}

/// Romanisasi seluruh baris (di-cache di `Root` selama lagu tidak berubah).
pub fn hitung_roman(parsed: &ParsedLyrics) -> Vec<Option<String>> {
    let gabung = parsed
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let script = detect_script(&gabung);
    parsed
        .lines
        .iter()
        .map(|l| romanize_line(&l.text, script))
        .collect()
}

pub fn label_offset(ms: i64) -> String {
    format!("{ms:+} ms")
}

/// Hitung progres baris aktif `0.0..=1.0` berdasarkan selisih waktu ke baris berikutnya.
pub(crate) fn line_progress(pos_ms: i64, start_ms: i64, end_ms: i64) -> f32 {
    let dur = (end_ms - start_ms).max(1200) as f32;
    ((pos_ms - start_ms) as f32 / dur).clamp(0.0, 1.0)
}

/// Deteksi jeda instrumental (intro sebelum baris pertama, atau celah `>= 8.5 dtk` di tengah lagu).
/// Mengembalikan `(sisa_detik, segmen_menyala_1_sd_4)`.
pub(crate) fn interlude_state(
    pos_ms: i64,
    start_ms: i64,
    next_ms: i64,
    is_intro: bool,
) -> Option<(f32, usize)> {
    if is_intro {
        if next_ms > 0 && pos_ms + 400 < next_ms {
            let remain = ((next_ms - pos_ms).max(0) as f32) / 1000.0;
            let ratio = (pos_ms.max(0) as f32 / next_ms as f32).clamp(0.0, 1.0);
            let lit = ((ratio * 4.0).ceil() as usize).clamp(1, 4);
            return Some((remain, lit));
        }
        return None;
    }

    const MIN_GAP_MS: i64 = 8_500;
    const LEAD_AFTER_LINE_MS: i64 = 4_000;
    if next_ms - start_ms >= MIN_GAP_MS
        && pos_ms >= start_ms + LEAD_AFTER_LINE_MS
        && pos_ms < next_ms
    {
        let gap_start = start_ms + LEAD_AFTER_LINE_MS;
        let remain = ((next_ms - pos_ms).max(0) as f32) / 1000.0;
        let ratio =
            ((pos_ms - gap_start) as f32 / (next_ms - gap_start).max(1) as f32).clamp(0.0, 1.0);
        let lit = ((ratio * 4.0).ceil() as usize).clamp(1, 4);
        return Some((remain, lit));
    }
    None
}

/// Format timestamp ringkas `m:ss` untuk timecode hover tipis.
pub(crate) fn fmt_ts(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Deteksi apakah lirik mengandung aksara CJK/Hangul (bukan sekadar tanda baca/aksen Latin).
pub(crate) fn has_non_latin_script(parsed: &ParsedLyrics) -> bool {
    parsed
        .lines
        .iter()
        .any(|l| l.text.chars().any(kaset_core::lyrics::romanize::is_cjk))
}

/// Banner jeda instrumental tinggi tetap (`34px`) agar tidak memicu lompatan scroll.
pub(crate) fn render_interlude_banner(
    bahasa: kaset_core::i18n::Bahasa,
    pal: theme::LirikPalette,
    is_intro: bool,
    remain_secs: f32,
    lit: usize,
) -> Div {
    let unit = ui::bi(bahasa, "dtk", "s");
    let label = if is_intro {
        format!(
            "{} · {} {remain_secs:.1} {unit}",
            ui::bi(bahasa, "Intro instrumental", "Instrumental intro"),
            ui::bi(bahasa, "masuk", "starts in")
        )
    } else {
        format!(
            "{} · {} {remain_secs:.1} {unit}",
            ui::bi(bahasa, "Jeda instrumental", "Instrumental break"),
            ui::bi(bahasa, "masuk", "resumes in")
        )
    };
    div()
        .w_full()
        .h(px(34.0))
        .flex_none()
        .px_3()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .bg(pal.panel)
        .border_l(px(3.0))
        .border_color(pal.accent_text)
        .child(
            div()
                .text_size(theme::ts_label())
                .font_family(theme::font_mono())
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(pal.accent_text)
                .whitespace_nowrap()
                .overflow_hidden()
                .child(SharedString::from(label)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(5.0))
                .flex_none()
                .children((1..=4usize).map(|seg| {
                    div().w(px(14.0)).h(px(7.0)).bg(if seg <= lit {
                        pal.seg_fill
                    } else {
                        pal.seg_empty
                    })
                })),
        )
}

/// Isi lirik saja (tanpa strip alat) — dipakai Mode Lirik Lebar.
pub fn render_lines(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    let pal = theme::lirik_palette(false);
    let mut body = div().flex_1().min_h(px(0.0)).w_full().flex().flex_col();
    // Di lirik fullscreen panelnya digambar lapisan fullscreen sendiri.
    if root.lyrics_search_open && !root.lyrics_fullscreen {
        body = body.child(render_search(root, window, cx));
    }

    match &root.lyrics_state {
        LyricsState::Idle => {
            body.child(div().p_3().text_sm().text_color(pal.ink_far).child(root.bi(
                "Putar lagu untuk melihat lirik.",
                "Play a track to view lyrics.",
            )))
        }
        LyricsState::Loading => body.child(
            div()
                .p_3()
                .text_sm()
                .text_color(pal.accent_text)
                .child(root.bi("Memuat lirik…", "Loading lyrics…")),
        ),
        LyricsState::Empty(pesan) => {
            let mut kartu = div()
                .mx_auto()
                .my_auto()
                .w_full()
                .max_w(px(440.0))
                .p_5()
                .rounded(theme::r_lg())
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .bg(theme::panel_2())
                .text_center();
            if let Some(trk) = &root.selected_track {
                kartu = kartu
                    .child(
                        div()
                            .rounded(theme::r_md())
                            .overflow_hidden()
                            .child(covers::art(48.0, &trk.video_id, &trk.title, &root.covers)),
                    )
                    .child(
                        div()
                            .text_size(theme::ts_body())
                            .font_family(theme::font_display())
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(pal.ink)
                            .child(SharedString::from(trk.title.clone())),
                    );
            }
            body.child(
                kartu
                    .child(
                        div()
                            .text_size(theme::ts_title())
                            .font_family(theme::font_display())
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(pal.ink)
                            .child(root.bi("Lirik belum tersedia", "Lyrics unavailable")),
                    )
                    .child(
                        div()
                            .text_size(theme::ts_meta())
                            .font_family(theme::font_body())
                            .text_color(pal.ink_far)
                            .child(SharedString::from(pesan.clone())),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .child(
                                ui::primary(
                                    "lyr-open-search",
                                    root.bi("Cari LRCLIB", "Search LRCLIB"),
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| this.buka_cari_lirik(window, cx),
                                )),
                            )
                            .child(
                                ui::ghost("lyr-open-import", root.bi("Impor .LRC", "Import .LRC"))
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.pick_lyrics_file(cx)
                                    })),
                            ),
                    ),
            )
        }
        LyricsState::Ready(parsed) if !parsed.is_synced => {
            // Lirik polos: tanpa timestamp, jadi tidak ada seek per baris.
            let scroll = root.lyrics_scroll.clone();
            let mut list = div()
                .id("lyrics-plain")
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .flex()
                .flex_col()
                .gap_1()
                .p_3()
                .on_scroll_wheel(cx.listener(|this, ev: &gpui::ScrollWheelEvent, _w, cx| {
                    let d = f32::from(ev.delta.pixel_delta(px(1.0)).y);
                    if d.abs() > 0.5 {
                        this.lyrics_user_scrolled = true;
                        this.lyrics_anim = None;
                        cx.notify();
                    }
                }));
            for (idx, line) in parsed.lines.iter().enumerate() {
                list = list.child(render_line(
                    root,
                    pal,
                    cx,
                    idx,
                    line.text.clone(),
                    false,
                    Some(1),
                    0.0,
                    None,
                ));
            }
            let stage = div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .child(list)
                .child(scrollbar::render_free(
                    &root.lirik_scroll_model,
                    &root.lyrics_scroll,
                    cx,
                ));
            body.child(stage)
        }
        LyricsState::Ready(parsed) => {
            // Baris lirik wrap 2-3 baris, jadi tinggi tiap baris TIDAK seragam.
            let active = root.lyrics_active;
            let eff_pos =
                root.audio_snap.position_ms as i64 + parsed.file_offset_ms + root.lyrics_offset;
            let total_ms = root
                .selected_track
                .as_ref()
                .and_then(|t| t.duration_ms)
                .unwrap_or(0) as i64;
            let scroll = root.lyrics_scroll.clone();

            let mut list = div()
                .id("lyrics-synced")
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .flex()
                .flex_col()
                .gap_1p5()
                .px_2()
                .pr_4()
                .py_3()
                .on_scroll_wheel(cx.listener(|this, ev: &gpui::ScrollWheelEvent, _w, cx| {
                    let d = f32::from(ev.delta.pixel_delta(px(1.0)).y);
                    if d.abs() > 0.5 {
                        this.lyrics_user_scrolled = true;
                        this.lyrics_anim = None;
                        cx.notify();
                    }
                }));

            if let Some(first) = parsed.lines.first() {
                if active.is_none() {
                    if let Some((remain, lit)) = interlude_state(eff_pos, 0, first.time_ms, true) {
                        list = list.child(render_interlude_banner(
                            root.bahasa_aktif(),
                            pal,
                            true,
                            remain,
                            lit,
                        ));
                    }
                }
            }

            for (idx, line) in parsed.lines.iter().enumerate() {
                let roman = if root.lyrics_roman {
                    root.lyrics_roman_lines.get(idx).cloned().flatten()
                } else {
                    None
                };
                let terjemah = if root.lyrics_trans_aktif() {
                    root.lyrics_trans_lines.get(idx).cloned().flatten()
                } else {
                    None
                };
                let is_active = active == Some(idx);
                let dist = active.map(|a| idx.abs_diff(a));
                let next_ms = parsed
                    .lines
                    .get(idx + 1)
                    .map(|l| l.time_ms)
                    .unwrap_or_else(|| total_ms.max(line.time_ms + 4_000));
                let progress = if is_active {
                    line_progress(eff_pos, line.time_ms, next_ms)
                } else if active.is_some_and(|a| idx < a) {
                    1.0
                } else {
                    0.0
                };
                list = list.child(render_line(
                    root,
                    pal,
                    cx,
                    idx,
                    line.text.clone(),
                    is_active,
                    dist,
                    progress,
                    Some((line.time_ms, roman, terjemah)),
                ));

                if is_active {
                    if let Some(next_line) = parsed.lines.get(idx + 1) {
                        if let Some((remain, lit)) =
                            interlude_state(eff_pos, line.time_ms, next_line.time_ms, false)
                        {
                            list = list.child(render_interlude_banner(
                                root.bahasa_aktif(),
                                pal,
                                false,
                                remain,
                                lit,
                            ));
                        }
                    }
                }
            }

            let stage = div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .child(list)
                .child(scrollbar::render_free(
                    &root.lirik_scroll_model,
                    &root.lyrics_scroll,
                    cx,
                ))
                .when(root.lyrics_user_scrolled, |el| {
                    el.child(
                        div()
                            .absolute()
                            .bottom(px(14.0))
                            .left(px(0.0))
                            .right(px(0.0))
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .id("lyr-kembali")
                                    // `.occlude()` di pill, bukan wrapper lebar: klik di
                                    // sekitar pill tetap bisa menggulir daftar.
                                    .occlude()
                                    .cursor_pointer()
                                    .h(px(34.0))
                                    .px_4()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .rounded(theme::r_pill())
                                    .bg(pal.accent)
                                    .text_size(theme::ts_meta())
                                    .font_family(theme::font_body())
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(pal.accent_ink)
                                    .shadow_lg()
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
                                            .bg(pal.accent_ink),
                                    )
                                    .child(root.bi("Ikuti lirik", "Follow lyrics")),
                            ),
                    )
                });
            body.child(stage)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_line(
    root: &Root,
    pal: theme::LirikPalette,
    cx: &mut Context<Root>,
    idx: usize,
    text: String,
    is_active: bool,
    dist: Option<usize>,
    progress: f32,
    synced: Option<(i64, Option<String>, Option<String>)>,
) -> gpui::Stateful<Div> {
    let (ts, roman, terjemah) = match synced {
        Some((ts, r, t)) => (Some(ts), r, t),
        None => (None, None, None),
    };

    let aksara = root.lyrics_aksara;
    let fs = match (root.lyrics_fs_size, is_active) {
        (0, true) => 20.0,
        (0, false) => 16.0,
        (2, true) => 28.0,
        (2, false) => 22.0,
        (_, true) => 24.0,
        (_, false) => 19.0,
    };
    let teks_utama = if !aksara {
        roman.clone().unwrap_or_else(|| text.clone())
    } else {
        text.clone()
    };

    // Hierarki fokus 3-tingkat dengan warna solid (WCAG AA >= 5.3:1).
    // Saat user scroll manual, baris non-aktif dipertajam ke `ink_near`.
    let primary_color = if is_active {
        pal.ink
    } else if root.lyrics_user_scrolled || dist == Some(1) {
        pal.ink_near
    } else {
        pal.ink_far
    };
    let primary_weight = if is_active {
        gpui::FontWeight::BOLD
    } else if dist == Some(1) {
        gpui::FontWeight::SEMIBOLD
    } else {
        gpui::FontWeight::MEDIUM
    };
    let rom_color = if is_active || dist == Some(1) || root.lyrics_user_scrolled {
        pal.ink_near
    } else {
        pal.ink_far
    };
    let tr_color = if is_active {
        pal.ink
    } else if dist == Some(1) || root.lyrics_user_scrolled {
        pal.ink_near
    } else {
        pal.ink_far
    };

    let mut content = div()
        .flex_1()
        .min_w(px(0.0))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_1()
        .text_size(px(fs))
        .font_family(if is_active {
            theme::font_display()
        } else {
            theme::font_body()
        })
        .font_weight(primary_weight)
        .line_height(px(fs * 1.42))
        .text_color(primary_color)
        .when(!is_active, |el| el.hover(|s| s.text_color(pal.ink)))
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .flex_shrink_0()
                .child(SharedString::from(teks_utama)),
        );

    if aksara {
        if let Some(r) = roman {
            content = content.child(
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .flex_shrink_0()
                    .text_size(theme::ts_meta())
                    .font_family(theme::font_mono())
                    .line_height(px(16.5))
                    .text_color(rom_color)
                    .child(SharedString::from(r)),
            );
        }
    }
    if let Some(t) = terjemah {
        content = content.child(
            div()
                .w_full()
                .min_w(px(0.0))
                .flex_shrink_0()
                .mt(px(2.0))
                .pl(px(8.0))
                .border_l(px(2.0))
                .border_color(if is_active { pal.accent_text } else { pal.line })
                .text_size(theme::ts_body())
                .font_family(theme::font_body())
                .line_height(px(18.5))
                .text_color(tr_color)
                .child(SharedString::from(t)),
        );
    }

    let grp = SharedString::from(format!("lyr-grp-{idx}"));

    // Baris bersih tanpa border 4 sisi: bilah progres kiri 3px bulat, wash latar
    // lembut saat aktif, dan sudut rounded 12px. `flex_shrink_0()` mencegah overlap.
    let mut row = div()
        .id(SharedString::from(format!("lyr-{idx}")))
        .group(grp.clone())
        .relative()
        .w_full()
        .min_h(px(fs * 1.42 + 20.0))
        .flex_shrink_0()
        .rounded(px(12.0))
        .overflow_hidden()
        .flex()
        .flex_row()
        .items_start()
        .gap_3()
        .pl(px(18.0))
        .pr(px(12.0))
        .py(px(10.0))
        .when(is_active, |el| el.bg(pal.line_active_bg))
        .when(!is_active, |el| {
            el.bg(pal.line_scrim).hover(|s| s.bg(pal.hover))
        });

    if let Some(ts) = ts {
        let target = (ts - root.lyrics_offset).max(0);
        row = row
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _window, cx| {
                this.lyrics_user_scrolled = false;
                this.seek_to_ms(target, cx);
            }));
    }

    let rail = div()
        .absolute()
        .top(px(8.0))
        .left(px(0.0))
        .bottom(px(8.0))
        .w(px(3.0))
        .rounded(theme::r_pill())
        .overflow_hidden()
        .bg(if is_active {
            pal.seg_empty
        } else {
            gpui::rgba(0x00000000).into()
        })
        .when(is_active && progress > 0.0, |el| {
            el.child(
                div()
                    .w_full()
                    .h(gpui::relative(progress.clamp(0.0, 1.0)))
                    .bg(if is_active {
                        pal.seg_fill
                    } else {
                        pal.ink_far.opacity(0.45)
                    }),
            )
        });

    row = row.child(rail).child(if is_active {
        anim::enter(
            content,
            SharedString::from(format!("lyr-act-{idx}")),
            root.animations_enabled,
            anim::TRANSITION_MS,
            0.0,
        )
        .into_any_element()
    } else {
        content.into_any_element()
    });

    if let Some(ts) = ts {
        row = row.child(
            div()
                .flex_none()
                .pt(px(3.0))
                .text_size(theme::ts_label())
                .font_family(theme::font_mono())
                .text_color(if is_active { pal.ink_near } else { pal.ink_far })
                .opacity(if is_active { 0.85 } else { 0.0 })
                .group_hover(grp, |s| s.opacity(0.85))
                .child(SharedString::from(fmt_ts(ts))),
        );
    }

    row
}

/// Input + hasil pencarian manual LRCLIB.
pub(crate) fn render_search(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    let focused = root.lyrics_search_focus.is_focused(window);

    let mut panel = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .border_b_1()
        .border_color(theme::line());

    panel = panel.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id("lyr-search-input")
                    .track_focus(&root.lyrics_search_focus)
                    .flex_1()
                    .min_w(px(0.0))
                    .h(px(30.0))
                    .flex()
                    .items_center()
                    .px_2()
                    .text_xs()
                    .cursor_text()
                    .bg(theme::bg())
                    .border_1()
                    .border_color(if focused {
                        theme::accent()
                    } else {
                        theme::line()
                    })
                    .overflow_hidden()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.lyrics_search_focus.focus(window);
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, window, cx| {
                        // Tab diteruskan ke handler root (pindah fokus).
                        if ev.keystroke.key == "tab" {
                            return;
                        }
                        cx.stop_propagation();
                        match crate::bidang_teks::ketik(
                            &mut this.lyrics_search_input,
                            &mut this.lyrics_search_caret,
                            &ev.keystroke,
                            200,
                            cx,
                        ) {
                            crate::bidang_teks::Hasil::Kirim => this.jalankan_cari_lirik(cx),
                            crate::bidang_teks::Hasil::Batal => this.tutup_cari_lirik(window, cx),
                            crate::bidang_teks::Hasil::Lanjut => cx.notify(),
                        }
                    }))
                    .child(crate::bidang_teks::isi(
                        cx.entity(),
                        &root.lyrics_search_input,
                        root.lyrics_search_caret,
                        focused,
                        root.lyrics_search_tampil.clone(),
                        root.bi(
                            "Judul / artis untuk dicari di LRCLIB",
                            "Track title / artist to search on LRCLIB",
                        ),
                        |r| Some((&mut r.lyrics_search_input, &mut r.lyrics_search_caret)),
                    )),
            )
            .child(
                ui::primary("lyr-search-run", root.bi("Cari", "Search"))
                    .on_click(cx.listener(|this, _, _w, cx| this.jalankan_cari_lirik(cx))),
            )
            .child(ui::ghost("lyr-search-close", "×").on_click(cx.listener(
                |this, _, window, cx| {
                    this.tutup_cari_lirik(window, cx);
                },
            ))),
    );

    if root.lyrics_search_loading {
        panel = panel.child(
            div()
                .text_xs()
                .text_color(theme::accent_text())
                .child(root.bi("Mencari kandidat…", "Searching candidates…")),
        );
    }
    if let Some(msg) = &root.lyrics_search_msg {
        panel = panel.child(
            div()
                .text_xs()
                .text_color(theme::muted())
                .child(SharedString::from(msg.clone())),
        );
    }

    for (i, k) in root.lyrics_search_results.iter().enumerate() {
        let lrc = k.lrc.clone();
        let durasi = k
            .duration
            .map(|d| format!("{}:{:02}", (d as u64) / 60, (d as u64) % 60))
            .unwrap_or_else(|| "--:--".into());
        let tag = if k.synced {
            root.bi("Tersinkron", "Synced")
        } else {
            root.bi("Teks biasa", "Plain text")
        };
        let tag_color = if k.synced {
            theme::accent_text()
        } else {
            theme::muted()
        };
        panel = panel.child(
            div()
                .id(SharedString::from(format!("lyr-cand-{i}")))
                .cursor_pointer()
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .border_b_1()
                .border_color(theme::line())
                .hover(|s| s.bg(theme::panel_2()))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.terapkan_kandidat(lrc.clone(), cx);
                    // Panelnya hilang: kembalikan fokus supaya shortcut jalan.
                    if !this.lyrics_search_open {
                        this.root_focus.focus(window);
                    }
                }))
                .child(
                    div()
                        .text_sm()
                        .text_color(theme::ink())
                        .child(SharedString::from(k.track_name.clone())),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .child(
                            div()
                                .text_color(theme::muted())
                                .child(SharedString::from(k.artist_name.clone())),
                        )
                        .child(div().text_color(theme::line_strong()).child(durasi))
                        .child(div().text_color(tag_color).child(tag)),
                ),
        );
    }

    panel
}

impl Root {
    /// Terapkan hasil lirik baru (cache/network/pilihan user).
    pub(crate) fn apply_lyrics(&mut self, state: LyricsState, cx: &mut Context<Self>) {
        self.lyrics_active = None;
        self.lyrics_user_scrolled = false;
        self.lyrics_state = state;
        self.lyrics_roman_lines.clear();
        self.lyrics_trans_lines.clear();
        self.lyrics_resolved_target = None;
        self.lyrics_trans_loading = false;
        if let LyricsState::Ready(p) = &self.lyrics_state {
            self.lyrics_roman_lines = if self.lyrics_roman {
                hitung_roman(p)
            } else {
                Vec::new()
            };
            self.recompute_active(cx);
        }
        if self.lyrics_trans_aktif() {
            self.muat_terjemahan(cx);
        }
        cx.notify();
    }

    /// Hitung ulang baris aktif pakai offset pengguna saat ini.
    pub(crate) fn recompute_active(&mut self, cx: &mut Context<Self>) {
        if let LyricsState::Ready(p) = &self.lyrics_state {
            let idx = baris_aktif(p, self.audio_snap.position_ms, self.lyrics_offset);
            if idx != self.lyrics_active {
                self.lyrics_active = idx;
                if !self.lyrics_user_scrolled {
                    if let Some(i) = idx {
                        if self.lyrics_fullscreen {
                            self.gulir_ke_baris(true, i, false, cx);
                        } else if self.lyrics_open {
                            self.gulir_ke_baris(false, i, false, cx);
                        } else {
                            self.lyrics_scroll.scroll_to_item(i);
                            self.lyrics_fullscreen_scroll.scroll_to_item(i);
                        }
                    }
                }
            }
        }
    }

    /// Target offset (px) agar baris `idx` mendarat di ~38% tinggi viewport.
    fn target_lirik(handle: &ScrollHandle, idx: usize) -> Option<f32> {
        let item = handle.bounds_for_item(idx)?;
        let view = handle.bounds();
        let h = f32::from(view.size.height);
        if !h.is_finite() || h <= 1.0 {
            return None;
        }
        let item_center = f32::from(item.origin.y) + f32::from(item.size.height) / 2.0;
        let target = f32::from(view.origin.y) + h * 0.34 - item_center;
        let max = f32::from(handle.max_offset().height);
        // `clamp(min, max)` panic bila max NaN/negatif (viewport belum terukur).
        let max = if max.is_finite() && max > 0.0 {
            max
        } else {
            0.0
        };
        if !target.is_finite() {
            return None;
        }
        Some(target.clamp(-max, 0.0))
    }

    /// Smooth eased scroll ke baris `idx`. `reengage` menyalakan auto-follow
    /// lagi setelah animasi selesai. Animasi dimatikan = lompat instan.
    pub(crate) fn gulir_ke_baris(
        &mut self,
        fullscreen: bool,
        idx: usize,
        reengage: bool,
        cx: &mut Context<Self>,
    ) {
        let handle = if fullscreen {
            self.lyrics_fullscreen_scroll.clone()
        } else {
            self.lyrics_scroll.clone()
        };
        let Some(target) = Self::target_lirik(&handle, idx) else {
            handle.scroll_to_item(idx);
            if reengage {
                self.lyrics_user_scrolled = false;
            }
            cx.notify();
            return;
        };
        let from = f32::from(handle.offset().y);
        let durasi = if self.animations_enabled {
            anim::LYRIC_SCROLL_MS
        } else {
            0
        };
        if durasi == 0 || (target - from).abs() < 0.75 {
            let x = handle.offset().x;
            handle.set_offset(gpui::point(x, px(target)));
            self.lyrics_anim = None;
            if reengage {
                self.lyrics_user_scrolled = false;
            }
            cx.notify();
            return;
        }

        self.lyrics_anim_seq = self.lyrics_anim_seq.wrapping_add(1);
        let id = self.lyrics_anim_seq;
        self.lyrics_anim = Some(LyricScrollAnim {
            id,
            mulai: Instant::now(),
            dari: from,
            ke: target,
            durasi_ms: durasi,
            fullscreen,
            reengage,
        });
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(16))
                .await;
            let lanjut = this
                .update(cx, |root, cx| {
                    let Some(animasi) = root.lyrics_anim.clone() else {
                        return false;
                    };
                    if animasi.id != id {
                        return false;
                    }
                    let p = (animasi.mulai.elapsed().as_secs_f32() * 1000.0
                        / animasi.durasi_ms as f32)
                        .clamp(0.0, 1.0);
                    let eased = anim::ease_out_cubic(p);
                    let y = animasi.dari + (animasi.ke - animasi.dari) * eased;
                    let handle = if animasi.fullscreen {
                        &root.lyrics_fullscreen_scroll
                    } else {
                        &root.lyrics_scroll
                    };
                    let x = handle.offset().x;
                    handle.set_offset(gpui::point(x, px(y)));
                    if p >= 1.0 {
                        root.lyrics_anim = None;
                        if animasi.reengage {
                            root.lyrics_user_scrolled = false;
                        }
                        cx.notify();
                        return false;
                    }
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !lanjut {
                break;
            }
        })
        .detach();
    }

    pub(crate) fn set_lyrics_offset(&mut self, delta: i64, cx: &mut Context<Self>) {
        self.lyrics_offset = (self.lyrics_offset + delta).clamp(-30_000, 30_000);
        self.simpan_offset();
        self.recompute_active(cx);
        cx.notify();
    }

    pub(crate) fn reset_lyrics_offset(&mut self, cx: &mut Context<Self>) {
        self.lyrics_offset = 0;
        self.simpan_offset();
        self.recompute_active(cx);
        cx.notify();
    }

    /// Seret scrollbar lirik (inline atau layar penuh) memakai posisi Y kursor.
    pub(crate) fn seret_scrollbar_lirik(&mut self, y: f32) -> bool {
        let (model, handle) = if self.lirik_fs_scroll_model.aktif() {
            (
                self.lirik_fs_scroll_model.clone(),
                self.lyrics_fullscreen_scroll.clone(),
            )
        } else if self.lirik_scroll_model.aktif() {
            (self.lirik_scroll_model.clone(), self.lyrics_scroll.clone())
        } else {
            return false;
        };
        if model.seret(&handle, y) {
            self.lyrics_user_scrolled = true;
            self.lyrics_anim = None;
            true
        } else {
            false
        }
    }

    fn simpan_offset(&self) {
        let Some(track) = &self.selected_track else {
            return;
        };
        if let Err(e) =
            db_lyrics::set_lyrics_offset(&self.state.db, &track.video_id, self.lyrics_offset)
        {
            tracing::warn!(error = %e, "gagal menyimpan offset lirik");
        }
    }

    pub(crate) fn toggle_roman(&mut self, cx: &mut Context<Self>) {
        self.lyrics_roman = !self.lyrics_roman;
        let _ = kaset_core::db::set_setting(
            &self.state.db,
            "lyrics.romanized",
            if self.lyrics_roman { "true" } else { "false" },
        );
        if self.lyrics_roman && self.lyrics_roman_lines.is_empty() {
            if let LyricsState::Ready(p) = &self.lyrics_state {
                self.lyrics_roman_lines = hitung_roman(p);
            }
        }
        cx.notify();
    }

    pub(crate) fn toggle_aksara(&mut self, cx: &mut Context<Self>) {
        self.lyrics_aksara = !self.lyrics_aksara;
        if !self.lyrics_aksara && self.lyrics_roman_lines.is_empty() {
            if let LyricsState::Ready(p) = &self.lyrics_state {
                self.lyrics_roman_lines = hitung_roman(p);
            }
        }
        cx.notify();
    }

    /// Kembali ke baris aktif dengan gulir halus, lalu nyalakan auto-follow.
    pub(crate) fn kembali_ke_baris_aktif(&mut self, cx: &mut Context<Self>) {
        let Some(i) = self.lyrics_active else {
            self.lyrics_user_scrolled = false;
            cx.notify();
            return;
        };
        let fs = self.lyrics_fullscreen;
        self.gulir_ke_baris(fs, i, true, cx);
    }

    pub(crate) fn set_lyrics_fs_size(&mut self, idx: usize, cx: &mut Context<Self>) {
        self.lyrics_fs_size = idx.min(2);
        let _ = kaset_core::db::set_setting(
            &self.state.db,
            "lirik.ukuran_font",
            &self.lyrics_fs_size.to_string(),
        );
        cx.notify();
    }

    pub(crate) fn lyrics_trans_aktif(&self) -> bool {
        self.lyrics_trans_mode.is_enabled()
    }

    /// Label ringkas tombol terjemahan sesuai mode aktif (`Auto → ID`, `Auto → EN`, `Auto (ID)`, dll.).
    pub(crate) fn label_tombol_terjemah(&self) -> String {
        if self.lyrics_trans_loading {
            return self.bi("Menerjemahkan…", "Translating…").to_string();
        }
        match self.lyrics_trans_mode {
            TranslationMode::Off => self.bi("Terjemah", "Translate").to_string(),
            TranslationMode::Auto => match self.lyrics_resolved_target {
                Some("id") => "Auto → ID".to_string(),
                Some("en") => "Auto → EN".to_string(),
                Some(other) => format!("Auto → {}", other.to_uppercase()),
                None => {
                    if matches!(self.lyrics_state, LyricsState::Ready(_)) {
                        "Auto (ID)".to_string()
                    } else {
                        "Auto".to_string()
                    }
                }
            },
            TranslationMode::Id => self.bi("Terjemah ID", "Translate ID").to_string(),
            TranslationMode::En => self.bi("Terjemah EN", "Translate EN").to_string(),
        }
    }

    /// Siklus mode terjemahan: `Off -> Auto -> ID -> EN -> Off`.
    pub(crate) fn siklus_terjemahan(&mut self, cx: &mut Context<Self>) {
        self.set_lyrics_trans_mode(self.lyrics_trans_mode.cycle(), cx);
    }

    /// Atur mode terjemahan secara langsung, simpan ke SQLite, dan muat ulang bila aktif.
    pub(crate) fn set_lyrics_trans_mode(&mut self, mode: TranslationMode, cx: &mut Context<Self>) {
        if self.lyrics_trans_mode == mode {
            return;
        }
        self.lyrics_trans_mode = mode;
        if let Err(e) = save_translation_mode(&self.state.db, mode) {
            tracing::warn!(error = %e, "gagal menyimpan mode terjemahan lirik");
        }
        gen_naik(&self.lyrics_gen);
        self.lyrics_trans_lines.clear();
        self.lyrics_resolved_target = None;
        self.lyrics_trans_loading = false;
        if mode.is_enabled() {
            self.muat_terjemahan(cx);
        }
        cx.notify();
    }

    /// Terjemahan per baris: evaluasi target (Auto/ID/EN) -> cache SQLite -> Google Translate (async).
    pub(crate) fn muat_terjemahan(&mut self, cx: &mut Context<Self>) {
        let LyricsState::Ready(p) = &self.lyrics_state else {
            return;
        };
        let Some(track) = self.selected_track.clone() else {
            return;
        };
        let lines: Vec<String> = p.lines.iter().map(|l| l.text.clone()).collect();
        if lines.is_empty() {
            return;
        }
        let line_refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let target = self.lyrics_trans_mode.resolve_target(&line_refs);
        self.lyrics_resolved_target = target;

        let Some(lang_str) = target else {
            // Mode Off atau Auto mendeteksi lagu sudah berbahasa Indonesia (skip otomatis).
            self.lyrics_trans_lines.clear();
            self.lyrics_trans_loading = false;
            cx.notify();
            return;
        };

        let hash = calculate_lyrics_hash(&lines);
        let lang = lang_str.to_string();

        if let Ok(Some(cached)) =
            get_cached_translation(&self.state.db, &track.video_id, &lang, &hash)
        {
            self.lyrics_trans_lines = cached.lines;
            self.lyrics_trans_loading = false;
            cx.notify();
            return;
        }

        let gen = self.lyrics_gen.load(Ordering::SeqCst);
        let state = Arc::clone(&self.state);
        let slot = Arc::clone(&self.trans_result);
        let video_id = track.video_id.clone();
        self.lyrics_trans_loading = true;
        cx.notify();

        self.rt.spawn(async move {
            let hasil = translate_lyrics_lines(lines, &lang)
                .await
                .map_err(|e| e.to_string());
            if let Ok(result) = &hasil {
                if let Err(e) = save_cached_translation(&state.db, &video_id, &lang, &hash, result)
                {
                    tracing::warn!(error = %e, "gagal menyimpan cache terjemahan");
                }
            }
            if let Ok(mut g) = slot.lock() {
                *g = Some((gen, hasil));
            }
        });
    }

    pub(crate) fn buka_cari_lirik(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lyrics_search_open = true;
        if self.lyrics_search_input.is_empty() {
            if let Some(t) = &self.selected_track {
                self.lyrics_search_input = format!("{} {}", t.title, t.artist);
            }
        }
        self.lyrics_search_caret = crate::text_input::Caret::di_akhir(&self.lyrics_search_input);
        self.lyrics_search_focus.focus(window);
        cx.notify();
    }

    /// Tutup panel dan kembalikan fokus: fokus yang tertinggal di input yang
    /// sudah hilang membuat shortcut (Spasi dkk.) mati.
    pub(crate) fn tutup_cari_lirik(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lyrics_search_open = false;
        self.root_focus.focus(window);
        cx.notify();
    }

    pub(crate) fn jalankan_cari_lirik(&mut self, cx: &mut Context<Self>) {
        let q = self.lyrics_search_input.trim().to_string();
        if q.is_empty() {
            self.lyrics_search_msg = Some(
                self.bi("Isi judul/artis dulu.", "Enter a title or artist first.")
                    .into(),
            );
            cx.notify();
            return;
        }
        self.lyrics_search_loading = true;
        self.lyrics_search_msg = None;
        self.lyrics_search_results.clear();
        cx.notify();

        let gen = gen_naik(&self.lyrics_search_gen);
        let slot = Arc::clone(&self.lyrics_search_result);
        let durasi = self
            .selected_track
            .as_ref()
            .and_then(|t| t.duration_ms)
            .map(|d| d as f64 / 1000.0);
        self.rt.spawn(async move {
            let hasil = cari_lrclib(&q, durasi).await;
            if let Ok(mut g) = slot.lock() {
                *g = Some((gen, hasil));
            }
        });
    }

    /// Terapkan kandidat lirik pilihan pengguna & simpan ke SQLite.
    pub(crate) fn terapkan_kandidat(&mut self, lrc: String, cx: &mut Context<Self>) {
        let Some(track) = self.selected_track.clone() else {
            return;
        };
        let parsed = parse_lrc(&lrc);
        if parsed.lines.is_empty() {
            self.show_toast(
                self.bi("Lirik kandidat kosong", "Candidate lyrics are empty"),
                crate::model::ToastKind::Danger,
            );
            cx.notify();
            return;
        }
        if let Err(e) = db_lyrics::set_lyrics_text(
            &self.state.db,
            &track.video_id,
            &lrc,
            "lrclib",
            Some(self.lyrics_offset),
        ) {
            self.show_toast(
                format!(
                    "{}: {e}",
                    self.bi("Gagal menyimpan lirik", "Failed to save lyrics")
                ),
                crate::model::ToastKind::Danger,
            );
            cx.notify();
            return;
        }
        gen_naik(&self.lyrics_gen);
        self.lyrics_search_open = false;
        self.apply_lyrics(LyricsState::Ready(parsed), cx);
        self.show_toast(
            self.bi("Lirik manual diterapkan", "Manual lyrics applied"),
            crate::model::ToastKind::Ok,
        );
    }

    /// Dialog impor `.lrc` (diproses di thread sendiri, lihat `files.rs`).
    pub(crate) fn pick_lyrics_file(&mut self, cx: &mut Context<Self>) {
        crate::files::pick_lrc(Arc::clone(&self.pick_queue));
        cx.notify();
    }

    pub(crate) fn impor_lrc_path(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        let Some(track) = self.selected_track.clone() else {
            self.show_toast(
                self.bi("Putar lagu dulu", "Play a track first"),
                crate::model::ToastKind::Danger,
            );
            cx.notify();
            return;
        };
        let meta = match std::fs::metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                self.show_toast(
                    format!(
                        "{}: {e}",
                        self.bi("Tidak bisa membuka berkas", "Cannot open file")
                    ),
                    crate::model::ToastKind::Danger,
                );
                cx.notify();
                return;
            }
        };
        if meta.len() > 1024 * 1024 {
            self.show_toast(
                self.bi("Berkas lirik lebih dari 1 MB", "Lyrics file exceeds 1 MB"),
                crate::model::ToastKind::Danger,
            );
            cx.notify();
            return;
        }
        let teks = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                self.show_toast(
                    format!(
                        "{}: {e}",
                        self.bi("Gagal membaca lirik", "Failed to read lyrics")
                    ),
                    crate::model::ToastKind::Danger,
                );
                cx.notify();
                return;
            }
        };
        let parsed = parse_lrc(&teks);
        if parsed.lines.is_empty() {
            self.show_toast(
                self.bi("Berkas tidak berisi lirik", "File contains no lyrics"),
                crate::model::ToastKind::Danger,
            );
            cx.notify();
            return;
        }
        if let Err(e) = db_lyrics::set_lyrics_text(
            &self.state.db,
            &track.video_id,
            &teks,
            "impor",
            Some(self.lyrics_offset),
        ) {
            self.show_toast(
                format!(
                    "{}: {e}",
                    self.bi("Gagal menyimpan lirik", "Failed to save lyrics")
                ),
                crate::model::ToastKind::Danger,
            );
            cx.notify();
            return;
        }
        gen_naik(&self.lyrics_gen);
        self.apply_lyrics(LyricsState::Ready(parsed), cx);
        self.show_toast(
            self.bi("Lirik diimpor", "Lyrics imported"),
            crate::model::ToastKind::Ok,
        );
    }

    pub(crate) fn hapus_lirik(&mut self, cx: &mut Context<Self>) {
        let Some(track) = &self.selected_track else {
            return;
        };
        match db_lyrics::delete_lyrics(&self.state.db, &track.video_id) {
            Ok(true) => {
                gen_naik(&self.lyrics_gen);
                let empty_msg = self.bi("Lirik dihapus.", "Lyrics deleted.").to_string();
                self.apply_lyrics(LyricsState::Empty(empty_msg), cx);
                self.show_toast(
                    self.bi("Lirik dihapus", "Lyrics deleted"),
                    crate::model::ToastKind::Info,
                );
            }
            Ok(false) => {
                self.show_toast(
                    self.bi("Tidak ada lirik tersimpan", "No saved lyrics"),
                    crate::model::ToastKind::Info,
                );
                cx.notify();
            }
            Err(e) => {
                self.show_toast(
                    format!(
                        "{}: {e}",
                        self.bi("Gagal menghapus lirik", "Failed to delete lyrics")
                    ),
                    crate::model::ToastKind::Danger,
                );
                cx.notify();
            }
        }
    }
}

/// Indeks baris aktif saat ini (None untuk lirik polos / belum mulai).
pub fn baris_aktif(parsed: &ParsedLyrics, position_ms: u64, offset_ms: i64) -> Option<usize> {
    parsed.active_index(position_ms as i64, offset_ms)
}

/// Generation counter bersama: hasil lagu lama yang terlambat dibuang.
pub fn gen_naik(gen: &std::sync::atomic::AtomicU64) -> u64 {
    gen.fetch_add(1, Ordering::SeqCst) + 1
}

pub type TranslationSlot = Arc<std::sync::Mutex<Option<(u64, Result<TranslationResult, String>)>>>;
pub type SearchSlot = Arc<std::sync::Mutex<Option<(u64, Result<Vec<KandidatLirik>, String>)>>>;

#[cfg(test)]
mod tests_polish {
    use super::*;

    #[test]
    fn progres_baris_terjepit_0_sd_1() {
        assert_eq!(line_progress(500, 1000, 5000), 0.0);
        assert!((line_progress(3000, 1000, 5000) - 0.5).abs() < 0.001);
        assert_eq!(line_progress(9000, 1000, 5000), 1.0);
        assert!((line_progress(1600, 1000, 1200) - 0.5).abs() < 0.001);
    }

    #[test]
    fn jeda_instrumental_intro_dan_tengah_lagu() {
        let intro = interlude_state(2000, 0, 8000, true).unwrap();
        assert!((intro.0 - 6.0).abs() < 0.01);
        assert_eq!(intro.1, 1);
        assert!(interlude_state(7800, 0, 8000, true).is_none());

        assert!(interlude_state(5000, 1000, 7000, false).is_none());
        assert!(interlude_state(4500, 1000, 11000, false).is_none());
        let mid = interlude_state(7000, 1000, 11000, false).unwrap();
        assert!((mid.0 - 4.0).abs() < 0.01);
        assert_eq!(mid.1, 2);
        assert!(interlude_state(11000, 1000, 11000, false).is_none());
    }

    #[test]
    fn format_timestamp_ringkas() {
        assert_eq!(fmt_ts(-500), "0:00");
        assert_eq!(fmt_ts(65_000), "1:05");
    }

    #[test]
    fn deteksi_aksara_non_latin() {
        let latin = parse_lrc("[00:01.00] Don’t stop the café ♪\n[00:04.00] Still here");
        assert!(!has_non_latin_script(&latin));

        let jp = parse_lrc("[00:01.00] 夜に駆ける");
        assert!(has_non_latin_script(&jp));

        let kr = parse_lrc("[00:01.00] 안녕하세요");
        assert!(has_non_latin_script(&kr));

        let cn = parse_lrc("[00:01.00] 你好世界");
        assert!(has_non_latin_script(&cn));
    }
}
