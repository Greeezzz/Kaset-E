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
    calculate_lyrics_hash, get_cached_translation, save_cached_translation, translate_lyrics_lines,
    TranslationResult,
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
                return LyricsState::Empty("Lirik ditemukan tapi kosong.".into());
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
        Ok(None) => LyricsState::Empty("Lirik tidak ditemukan di LRCLIB.".into()),
        Err(e) => {
            tracing::warn!(error = %e, "LRCLIB gagal");
            LyricsState::Empty(format!("Gagal mengambil lirik: {e}"))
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

/// Isi lirik saja (tanpa strip alat) — dipakai Mode Lirik Lebar.
pub fn render_lines(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    let mut body = div().flex_1().min_h(px(0.0)).w_full().flex().flex_col();
    if let Some(trk) = &root.selected_track {
        if let Some(warna) = root.covers.ambient(&trk.video_id) {
            body = body.bg(covers::ambient_bg(theme::panel(), Some(warna)));
        }
    }

    if root.lyrics_search_open {
        body = body.child(render_search(root, window, cx));
    }

    match &root.lyrics_state {
        LyricsState::Idle => body.child(
            div()
                .p_3()
                .text_sm()
                .text_color(theme::muted())
                .child("Putar lagu untuk melihat lirik."),
        ),
        LyricsState::Loading => body.child(
            div()
                .p_3()
                .text_sm()
                .text_color(theme::accent_text())
                .child("Memuat lirik…"),
        ),
        LyricsState::Empty(pesan) => {
            let mut kartu = div()
                .mx_auto()
                .my_auto()
                .w_full()
                .max_w(px(460.0))
                .p_4()
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .bg(theme::bg())
                .border_1()
                .border_color(theme::line())
                .text_center();
            if let Some(trk) = &root.selected_track {
                kartu = kartu
                    .child(covers::art(40.0, &trk.video_id, &trk.title, &root.covers))
                    .child(
                        div()
                            .text_sm()
                            .font_family(theme::font_body())
                            .text_color(theme::ink())
                            .child(SharedString::from(trk.title.clone())),
                    );
            }
            body.child(
                kartu
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme::font_mono())
                            .text_color(theme::accent_text())
                            .child("SYS // LIRIK TIDAK ADA"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .child(SharedString::from(pesan.clone())),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::primary("lyr-open-search", "CARI LRCLIB")
                                    .min_w(px(240.0))
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.lyrics_search_open = true;
                                        if this.lyrics_search_input.is_empty() {
                                            if let Some(t) = &this.selected_track {
                                                this.lyrics_search_input =
                                                    format!("{} {}", t.title, t.artist);
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                ui::ghost("lyr-open-import", "IMPOR .LRC")
                                    .min_w(px(240.0))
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
                list = list.child(render_line(root, cx, idx, line.text.clone(), false, None));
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
                .gap_1()
                .px_2()
                .pr_4()
                .py_2()
                .on_scroll_wheel(cx.listener(|this, ev: &gpui::ScrollWheelEvent, _w, cx| {
                    let d = f32::from(ev.delta.pixel_delta(px(1.0)).y);
                    if d.abs() > 0.5 {
                        this.lyrics_user_scrolled = true;
                        this.lyrics_anim = None;
                        cx.notify();
                    }
                }));

            for (idx, line) in parsed.lines.iter().enumerate() {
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
                list = list.child(render_line(
                    root,
                    cx,
                    idx,
                    line.text.clone(),
                    active == Some(idx),
                    Some((line.time_ms, roman, terjemah)),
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
                                    .h(px(32.0))
                                    .px_4()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .rounded(px(3.0))
                                    .bg(theme::accent())
                                    .text_size(px(10.5))
                                    .font_family(theme::font_mono())
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme::accent_ink())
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
                                    .child("↑ KEMBALI KE BARIS AKTIF"),
                            ),
                    )
                });
            body.child(stage)
        }
    }
}

fn ts_label(ms: i64) -> String {
    let s = (ms.max(0) as u64) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

fn render_line(
    root: &Root,
    cx: &mut Context<Root>,
    idx: usize,
    text: String,
    is_active: bool,
    synced: Option<(i64, Option<String>, Option<String>)>,
) -> gpui::Stateful<Div> {
    let (ts, roman, terjemah) = match synced {
        Some((ts, r, t)) => (Some(ts), r, t),
        None => (None, None, None),
    };

    let lewat = root.lyrics_active.map(|a| idx < a).unwrap_or(false);
    let aksara = root.lyrics_aksara;
    let fs = match root.lyrics_fs_size {
        0 => 14.5,
        2 => 20.0,
        _ => 17.0,
    };
    let teks_utama = if !aksara {
        roman.clone().unwrap_or_else(|| text.clone())
    } else {
        text.clone()
    };
    let mut content = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap_1()
        .text_size(px(fs))
        .font_family(theme::font_body())
        .font_weight(gpui::FontWeight::MEDIUM)
        .line_height(px(fs * 1.5))
        .when(is_active, |el| {
            el.text_color(theme::ink())
                .font_weight(gpui::FontWeight::BOLD)
        })
        .when(!is_active && lewat, |el| {
            el.text_color(theme::muted().opacity(0.5))
        })
        .when(!is_active && !lewat, |el| {
            el.text_color(theme::muted())
                .hover(|s| s.text_color(theme::ink()))
        })
        .child(SharedString::from(teks_utama));

    if aksara {
        if let Some(r) = roman {
            content = content.child(
                div()
                    .text_size(px(12.0))
                    .font_family(theme::font_mono())
                    .text_color(if is_active {
                        theme::ink().opacity(0.8)
                    } else {
                        theme::muted()
                    })
                    .child(SharedString::from(r)),
            );
        }
    }
    if let Some(t) = terjemah {
        content = content.child(
            div()
                .mt(px(2.0))
                .pl(px(8.0))
                .border_l(px(2.0))
                .border_color(if is_active {
                    theme::accent()
                } else {
                    theme::line()
                })
                .text_size(px(13.5))
                .text_color(if is_active {
                    theme::ink()
                } else {
                    theme::muted()
                })
                .child(SharedString::from(t)),
        );
    }

    let mut row = div()
        .id(SharedString::from(format!("lyr-{idx}")))
        .w_full()
        .flex()
        .flex_row()
        .items_start()
        .gap_2()
        .mx_1()
        .pl_3()
        .pr_2()
        .py_2()
        .rounded(px(10.0))
        .border_l(px(3.0))
        .border_color(if is_active {
            theme::accent()
        } else {
            theme::panel()
        })
        .when(is_active, |el| el.bg(theme::accent_soft()))
        .when(!is_active, |el| el.hover(|s| s.bg(theme::panel_2())));

    if let Some(ts) = ts {
        let target = (ts - root.lyrics_offset).max(0);
        row = row
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _window, cx| {
                this.lyrics_user_scrolled = false;
                this.seek_to_ms(target, cx);
            }))
            .child(
                div()
                    .w(px(50.0))
                    .flex_none()
                    .mt(px(2.0))
                    .px_1()
                    .py(px(1.0))
                    .border_1()
                    .border_color(if is_active {
                        theme::accent_ink()
                    } else {
                        theme::panel()
                    })
                    .bg(if is_active {
                        theme::accent()
                    } else {
                        theme::panel()
                    })
                    .text_size(px(11.0))
                    .font_family(theme::font_mono())
                    .text_center()
                    .text_color(if is_active {
                        theme::accent_ink()
                    } else {
                        theme::muted()
                    })
                    .child(SharedString::from(ts_label(ts))),
            );
    }

    if is_active {
        row.child(anim::enter(
            content,
            SharedString::from(format!("lyr-act-{idx}")),
            root.animations_enabled,
            anim::TRANSITION_MS,
            0.0,
        ))
    } else {
        row.child(content)
    }
}

/// Input + hasil pencarian manual LRCLIB.
fn render_search(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    let focused = root.lyrics_search_focus.is_focused(window);
    let shown = if root.lyrics_search_input.is_empty() && !focused {
        "Judul / artis untuk dicari di LRCLIB".to_string()
    } else {
        format!(
            "{}{}",
            root.lyrics_search_input,
            if focused { "|" } else { "" }
        )
    };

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
                    .text_color(if root.lyrics_search_input.is_empty() {
                        theme::muted()
                    } else {
                        theme::ink()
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
                    .on_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, _w, cx| {
                        cx.stop_propagation();
                        let ks = &ev.keystroke;
                        if ks.modifiers.control && ks.key == "v" {
                            if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
                                this.lyrics_search_input.push_str(text.trim());
                            }
                            cx.notify();
                            return;
                        }
                        match ks.key.as_str() {
                            "backspace" => {
                                this.lyrics_search_input.pop();
                            }
                            "enter" => {
                                this.jalankan_cari_lirik(cx);
                                return;
                            }
                            "escape" => {
                                this.lyrics_search_open = false;
                            }
                            _ => {
                                if let Some(ch) = ks.key_char.as_ref() {
                                    if !ks.modifiers.control && !ks.modifiers.platform {
                                        this.lyrics_search_input.push_str(ch);
                                    }
                                }
                            }
                        }
                        cx.notify();
                    }))
                    .child(SharedString::from(shown)),
            )
            .child(
                ui::primary("lyr-search-run", "CARI")
                    .on_click(cx.listener(|this, _, _w, cx| this.jalankan_cari_lirik(cx))),
            )
            .child(ui::ghost("lyr-search-close", "x").on_click(cx.listener(
                |this, _, _window, cx| {
                    this.lyrics_search_open = false;
                    cx.notify();
                },
            ))),
    );

    if root.lyrics_search_loading {
        panel = panel.child(
            div()
                .text_xs()
                .text_color(theme::accent_text())
                .child("Mencari kandidat..."),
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
        let tag = if k.synced { "SYNCED" } else { "PLAIN" };
        let tag_color = if k.synced {
            theme::accent_text()
        } else {
            theme::muted()
        };
        panel =
            panel.child(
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
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.terapkan_kandidat(lrc.clone(), cx)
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
        self.lyrics_trans_loading = false;
        if let LyricsState::Ready(p) = &self.lyrics_state {
            self.lyrics_roman_lines = if self.lyrics_roman {
                hitung_roman(p)
            } else {
                Vec::new()
            };
            self.recompute_active(cx);
        }
        if self.lyrics_trans {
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
        let target = f32::from(view.origin.y) + h * 0.38 - item_center;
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

    pub(crate) fn toggle_terjemahan(&mut self, cx: &mut Context<Self>) {
        self.lyrics_trans = !self.lyrics_trans;
        if self.lyrics_trans && self.lyrics_trans_lines.is_empty() {
            self.muat_terjemahan(cx);
        }
        cx.notify();
    }

    /// Ganti bahasa terjemahan; muat ulang bila panel terjemahan aktif.
    pub(crate) fn set_lyrics_lang(&mut self, lang: &str, cx: &mut Context<Self>) {
        let lang = if lang == "en" { "en" } else { "id" };
        if self.lyrics_lang == lang {
            return;
        }
        self.lyrics_lang = lang.to_string();
        self.lyrics_trans_lines.clear();
        if self.lyrics_trans {
            self.muat_terjemahan(cx);
        }
        cx.notify();
    }

    /// Terjemahan per baris: cache SQLite -> Google Translate (async).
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
        let hash = calculate_lyrics_hash(&lines);
        let lang = self.lyrics_lang.clone();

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

    pub(crate) fn jalankan_cari_lirik(&mut self, cx: &mut Context<Self>) {
        let q = self.lyrics_search_input.trim().to_string();
        if q.is_empty() {
            self.lyrics_search_msg = Some("Isi judul/artis dulu.".into());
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
            self.show_toast("Lirik kandidat kosong", crate::ToastKind::Danger);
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
                format!("Gagal menyimpan lirik: {e}"),
                crate::ToastKind::Danger,
            );
            cx.notify();
            return;
        }
        self.lyrics_search_open = false;
        self.apply_lyrics(LyricsState::Ready(parsed), cx);
        self.show_toast("Lirik manual diterapkan", crate::ToastKind::Ok);
    }

    /// Dialog impor `.lrc` (diproses di thread sendiri, lihat `files.rs`).
    pub(crate) fn pick_lyrics_file(&mut self, cx: &mut Context<Self>) {
        crate::files::pick_lrc(Arc::clone(&self.pick_queue));
        cx.notify();
    }

    pub(crate) fn impor_lrc_path(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        let Some(track) = self.selected_track.clone() else {
            self.show_toast("Putar lagu dulu", crate::ToastKind::Danger);
            cx.notify();
            return;
        };
        let meta = match std::fs::metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                self.show_toast(
                    format!("Tidak bisa membuka berkas: {e}"),
                    crate::ToastKind::Danger,
                );
                cx.notify();
                return;
            }
        };
        if meta.len() > 1024 * 1024 {
            self.show_toast("Berkas lirik lebih dari 1 MB", crate::ToastKind::Danger);
            cx.notify();
            return;
        }
        let teks = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                self.show_toast(
                    format!("Gagal membaca lirik: {e}"),
                    crate::ToastKind::Danger,
                );
                cx.notify();
                return;
            }
        };
        let parsed = parse_lrc(&teks);
        if parsed.lines.is_empty() {
            self.show_toast("Berkas tidak berisi lirik", crate::ToastKind::Danger);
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
                format!("Gagal menyimpan lirik: {e}"),
                crate::ToastKind::Danger,
            );
            cx.notify();
            return;
        }
        self.apply_lyrics(LyricsState::Ready(parsed), cx);
        self.show_toast("Lirik diimpor", crate::ToastKind::Ok);
    }

    pub(crate) fn hapus_lirik(&mut self, cx: &mut Context<Self>) {
        let Some(track) = &self.selected_track else {
            return;
        };
        match db_lyrics::delete_lyrics(&self.state.db, &track.video_id) {
            Ok(true) => {
                self.apply_lyrics(LyricsState::Empty("Lirik dihapus.".into()), cx);
                self.show_toast("Lirik dihapus", crate::ToastKind::Info);
            }
            Ok(false) => {
                self.show_toast("Tidak ada lirik tersimpan", crate::ToastKind::Info);
                cx.notify();
            }
            Err(e) => {
                self.show_toast(
                    format!("Gagal menghapus lirik: {e}"),
                    crate::ToastKind::Danger,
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
