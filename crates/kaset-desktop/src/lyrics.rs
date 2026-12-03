//! Panel lirik tersinkronisasi (Tahap 4).
//!
//! Isi modul ini sengaja dipisah dari `main.rs` supaya `Root` tidak makin gemuk
//! sebelum tahap redesign visual: state + pemuatan LRCLIB/SQLite + render panel
//! ada di sini, sementara `Root` hanya menyimpan state dan mengaitkannya ke
//! player bar.
//!
//! Catatan performa: baris aktif dihitung dari `position_ms` yang sudah dipoll
//! `Root` (250 ms), bukan timer baru. Auto-scroll hanya dipanggil saat indeks
//! baris berubah, jadi tidak ada kerja per frame.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use gpui::{div, prelude::*, px, uniform_list, Context, Div, SharedString};

use kaset_core::db::lyrics as db_lyrics;
use kaset_core::lyrics::lrc::{parse_lrc, ParsedLyrics};
use kaset_core::lyrics::lrclib::fetch_lrclib;
use kaset_core::state::AppState;

use crate::theme;
use crate::Root;

/// Status panel lirik untuk satu lagu.
pub enum LyricsState {
    /// Belum ada lagu, atau panel belum pernah memuat.
    Idle,
    Loading,
    Ready(ParsedLyrics),
    /// Lirik tidak ada / gagal diambil. String = pesan untuk pengguna.
    Empty(String),
}

impl Default for LyricsState {
    fn default() -> Self {
        LyricsState::Idle
    }
}

/// Ambil lirik: cache SQLite dulu, baru LRCLIB (sekaligus simpan ke cache).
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

/// Render panel lirik di sisi kanan area utama.
///
/// Dipanggil dari `Root::render`; akses field `Root` aman karena modul ini
/// adalah turunan modul crate (privat tetap terlihat oleh anak modul).
pub fn render_panel(root: &Root, cx: &mut Context<Root>) -> Div {
    let mut panel = div()
        .w(px(340.0))
        .h_full()
        .flex()
        .flex_col()
        .bg(theme::panel())
        .border_l_1()
        .border_color(theme::line())
        .p_3()
        .gap_2();

    panel = panel.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_xs()
                    .text_color(theme::muted())
                    .child("LIRIK // LRCLIB"),
            )
            .child(
                div()
                    .id("lyrics-close")
                    .cursor_pointer()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .border_1()
                    .border_color(theme::line())
                    .text_color(theme::muted())
                    .hover(|s| s.bg(theme::panel_2()))
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.lyrics_visible = false;
                        cx.notify();
                    }))
                    .child("TUTUP"),
            ),
    );

    match &root.lyrics_state {
        LyricsState::Idle => panel.child(
            div()
                .text_sm()
                .text_color(theme::muted())
                .child("Putar lagu untuk melihat lirik."),
        ),
        LyricsState::Loading => panel.child(
            div()
                .text_sm()
                .text_color(theme::accent())
                .child("Memuat lirik…"),
        ),
        LyricsState::Empty(pesan) => panel.child(
            div()
                .text_sm()
                .text_color(theme::muted())
                .child(SharedString::from(pesan.clone())),
        ),
        LyricsState::Ready(parsed) if !parsed.is_synced => {
            // Lirik polos: tanpa timestamp, jadi tidak ada seek per baris.
            let mut body = div()
                .id("lyrics-plain")
                .flex_1()
                .min_h(px(0.0))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1();
            for line in &parsed.lines {
                body = body.child(
                    div()
                        .text_sm()
                        .text_color(theme::ink())
                        .child(SharedString::from(line.text.clone())),
                );
            }
            panel.child(body)
        }
        LyricsState::Ready(parsed) => {
            let lines = parsed.lines.clone();
            let count = lines.len();
            let active = root.lyrics_active;
            let scroll = root.lyrics_scroll.clone();

            let list = uniform_list(
                "lyrics-synced",
                count,
                cx.processor(move |_this, range: std::ops::Range<usize>, _window, cx| {
                    let mut items = Vec::with_capacity(range.len());
                    for idx in range {
                        let Some(line) = lines.get(idx) else {
                            continue;
                        };
                        let is_active = active == Some(idx);
                        let ts = line.time_ms;
                        items.push(
                            div()
                                .id(SharedString::from(format!("lyr-{idx}")))
                                .w_full()
                                .px_2()
                                .py_1()
                                .cursor_pointer()
                                .text_sm()
                                .when(is_active, |el| {
                                    el.text_color(theme::accent()).bg(theme::panel_2())
                                })
                                .when(!is_active, |el| {
                                    el.text_color(theme::muted())
                                        .hover(|s| s.text_color(theme::ink()))
                                })
                                .on_click(cx.listener(move |this, _, _window, cx| {
                                    this.seek_to_ms(ts, cx);
                                }))
                                .child(SharedString::from(line.text.clone())),
                        );
                    }
                    items
                }),
            )
            .track_scroll(scroll)
            .flex_1()
            .min_h(px(0.0))
            .w_full();

            panel.child(list)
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
