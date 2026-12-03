//! Panel kanan 2-tab (Tahap 5B): `02 // QUEUE` dan `02 // LYRICS`.
//!
//! Shell panel + tab antrean ada di sini; isi tab lirik tetap di `lyrics.rs`.
//! Semua aksi antrean memakai `kaset-core` lalu menyimpan ke SQLite supaya
//! urutan yang terlihat sama dengan yang dipulihkan saat app dibuka lagi.

use gpui::{div, prelude::*, px, uniform_list, Context, Div, SharedString, Window};

use kaset_core::db;
use kaset_core::models::Track;

use crate::theme;
use crate::ui;
use crate::{lyrics, Root, TrackRow};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PanelTab {
    Queue,
    Lyrics,
}

pub fn render_panel(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    let queue_tab = root.panel_tab == PanelTab::Queue;
    let lyrics_tab = root.panel_tab == PanelTab::Lyrics;

    div()
        .w(px(336.0))
        .h_full()
        .flex()
        .flex_col()
        .bg(theme::panel())
        .border_l_1()
        .border_color(theme::line())
        // Header: dua tab + tutup.
        .child(
            div()
                .px_3()
                .pt_3()
                .pb_2()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1()
                        .child(
                            div()
                                .id("tab-queue")
                                .cursor_pointer()
                                .px_3()
                                .py_2()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .border_b_2()
                                .border_color(if queue_tab {
                                    theme::accent()
                                } else {
                                    theme::panel()
                                })
                                .when(queue_tab, |el| el.bg(theme::tab_active_bg()))
                                .text_color(if queue_tab {
                                    theme::tab_active_text()
                                } else {
                                    theme::muted()
                                })
                                .hover(|s| s.text_color(theme::ink()))
                                .on_click(cx.listener(|this, _, _window, cx| {
                                    this.panel_tab = PanelTab::Queue;
                                    cx.notify();
                                }))
                                .child("02 // QUEUE"),
                        )
                        .child(
                            div()
                                .id("tab-lyrics")
                                .cursor_pointer()
                                .px_3()
                                .py_2()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .border_b_2()
                                .border_color(if lyrics_tab {
                                    theme::accent()
                                } else {
                                    theme::panel()
                                })
                                .when(lyrics_tab, |el| el.bg(theme::tab_active_bg()))
                                .text_color(if lyrics_tab {
                                    theme::tab_active_text()
                                } else {
                                    theme::muted()
                                })
                                .hover(|s| s.text_color(theme::ink()))
                                .on_click(cx.listener(|this, _, _window, cx| {
                                    this.panel_tab = PanelTab::Lyrics;
                                    if matches!(this.lyrics_state, lyrics::LyricsState::Idle) {
                                        if let Some(t) = this.selected_track.clone() {
                                            this.muat_lirik(&t, cx);
                                        }
                                    }
                                    cx.notify();
                                }))
                                .child("02 // LYRICS"),
                        ),
                )
                .when(lyrics_tab, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .id("lyr-tools")
                                    .cursor_pointer()
                                    .px_1()
                                    .py_1()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .text_color(if root.lyrics_tools {
                                        theme::accent_text()
                                    } else {
                                        theme::muted()
                                    })
                                    .hover(|s| s.text_color(theme::ink()))
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.toggle_lyrics_tools(cx)
                                    }))
                                    .child("ALAT"),
                            )
                            .child(
                                div()
                                    .id("lyr-full")
                                    .cursor_pointer()
                                    .px_1()
                                    .py_1()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .text_color(theme::muted())
                                    .hover(|s| s.text_color(theme::accent_text()))
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.toggle_fullscreen_lyrics(cx)
                                    }))
                                    .child("FULL"),
                            ),
                    )
                })
                .child(
                    div()
                        .id("panel-close")
                        .cursor_pointer()
                        .px_2()
                        .py_1()
                        .text_sm()
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .hover(|s| s.text_color(theme::ink()))
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.panel_open = false;
                            cx.notify();
                        }))
                        .child("×"),
                ),
        )
        .child(ui::divider())
        .child(match root.panel_tab {
            PanelTab::Queue => render_queue(root, cx),
            PanelTab::Lyrics => lyrics::render_body(root, window, cx),
        })
}

fn render_queue(root: &Root, cx: &mut Context<Root>) -> Div {
    let count = root.queue_items.len();
    let active = root.queue_active;

    let mut body = div()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .flex()
        .flex_col()
        .p_3()
        .gap_2()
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
                        .text_color(theme::muted())
                        .child(SharedString::from(format!("{count} ITEMS"))),
                )
                .child(
                    ui::ghost("queue-clear", "BERSIHKAN")
                        .on_click(cx.listener(|this, _, _window, cx| this.queue_clear(cx))),
                ),
        );

    // NOW PLAYING ringkas.
    if let Some(trk) = &root.selected_track {
        body = body.child(
            div()
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .gap_1()
                .bg(theme::panel_2())
                .border_l(px(3.0))
                .border_color(theme::accent())
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::accent_text())
                        .child("NOW PLAYING"),
                )
                .child(
                    div()
                        .text_sm()
                        .font_family(theme::font_body())
                        .text_color(theme::ink())
                        .child(SharedString::from(trk.title.clone())),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(SharedString::from(trk.artist.clone())),
                ),
        );
    }

    if count == 0 {
        return body.child(ui::empty_state(
            "QUEUE KOSONG",
            "Putar playlist atau tambah lagu.",
        ));
    }

    let items = root.queue_items.clone();
    let saran = root.saran_ids.clone();
    let list =
        uniform_list(
            "queue-list",
            items.len(),
            cx.processor(move |_this, range: std::ops::Range<usize>, _window, cx| {
                let mut rows = Vec::with_capacity(range.len());
                for pos in range {
                    let Some(trk) = items.get(pos) else {
                        continue;
                    };
                    let is_active = active == Some(pos);
                    let is_saran = saran.contains(&trk.video_id);
                    let trk_move = trk.clone();
                    let trk_del = trk.clone();

                    rows.push(
                        div()
                            .id(SharedString::from(format!("q-{pos}")))
                            .w_full()
                            .h(px(56.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .pl_2()
                            .pr_1()
                            .border_l(px(3.0))
                            .border_color(if is_active {
                                theme::accent()
                            } else {
                                theme::panel()
                            })
                            .when(is_active, |el| el.bg(theme::panel_2()))
                            .when(!is_active, |el| el.hover(|s| s.bg(theme::panel_2())))
                            .child(
                                div()
                                    .id(SharedString::from(format!("q-play-{pos}")))
                                    .cursor_pointer()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .overflow_hidden()
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        this.queue_play(pos, cx)
                                    }))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_family(theme::font_body())
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_color(if is_active {
                                                theme::accent()
                                            } else {
                                                theme::ink()
                                            })
                                            .child(SharedString::from(trk.title.clone())),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_family(theme::font_body())
                                                    .text_color(theme::muted())
                                                    .whitespace_nowrap()
                                                    .overflow_hidden()
                                                    .child(SharedString::from(trk.artist.clone())),
                                            )
                                            .when(is_saran, |el| {
                                                el.child(
                                                    div()
                                                        .text_xs()
                                                        .font_family(theme::font_mono())
                                                        .text_color(theme::accent_text())
                                                        .child("[SARAN]"),
                                                )
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("q-up-{pos}")))
                                    .cursor_pointer()
                                    .px_1()
                                    .text_xs()
                                    .text_color(theme::muted())
                                    .hover(|s| s.text_color(theme::ink()))
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        this.queue_move(pos, -1, cx)
                                    }))
                                    .child("↑"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("q-down-{pos}")))
                                    .cursor_pointer()
                                    .px_1()
                                    .text_xs()
                                    .text_color(theme::muted())
                                    .hover(|s| s.text_color(theme::ink()))
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        this.queue_move(pos, 1, cx)
                                    }))
                                    .child("↓"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("q-del-{pos}")))
                                    .cursor_pointer()
                                    .px_1()
                                    .text_sm()
                                    .text_color(theme::muted())
                                    .hover(|s| s.text_color(theme::danger()))
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        let _ = &trk_del;
                                        this.queue_remove(pos, cx)
                                    }))
                                    .child("×"),
                            ),
                    );
                    let _ = &trk_move;
                }
                rows
            }),
        )
        .flex_1()
        .min_h(px(0.0))
        .w_full();

    body.child(list)
}

impl Root {
    pub(crate) fn simpan_queue(&self) {
        let snap = self.state.queue_snapshot();
        if let Err(e) = db::queue::save(&self.state.db, &snap) {
            tracing::warn!(error = %e, "gagal menyimpan antrean");
        }
    }

    /// Segarkan cermin antrean untuk panel (play order + posisi aktif).
    pub(crate) fn refresh_queue(&mut self) {
        let (items, active) = self.state.with_queue(|q| {
            let order = q.play_order();
            let cursor = q.cursor();
            let rows: Vec<TrackRow> = order
                .iter()
                .map(|i| TrackRow::from_track(&i.track))
                .collect();
            let active = if rows.is_empty() { None } else { Some(cursor) };
            (rows, active)
        });
        self.queue_items = items;
        self.queue_active = active;

        // Badge [SARAN]: hanya saat smart shuffle; bobot dari core.
        self.saran_ids.clear();
        if self.shuffle_pintar {
            let sekarang = db::now_ms();
            if let Ok(map) = db::listen::riwayat_untuk_shuffle(&self.state.db) {
                for t in &self.queue_items {
                    let w = kaset_core::queue::smart::bobot(map.get(&t.video_id), sekarang);
                    if w >= 1.2 {
                        self.saran_ids.insert(t.video_id.clone());
                    }
                }
            }
        }
    }

    pub(crate) fn queue_play(&mut self, pos: usize, cx: &mut Context<Self>) {
        let track = self.state.with_queue(|q| {
            if q.jump_to(pos) {
                q.current().map(|i| i.track.clone())
            } else {
                None
            }
        });
        if let Some(t) = track {
            self.simpan_queue();
            self.start_playback(TrackRow::from_track(&t), cx);
        }
    }

    pub(crate) fn queue_move(&mut self, pos: usize, delta: i32, cx: &mut Context<Self>) {
        let target = pos as i32 + delta;
        let ok = self.state.with_queue(|q| {
            if target < 0 || target as usize >= q.len() {
                false
            } else {
                q.move_item(pos, target as usize)
            }
        });
        if ok {
            self.simpan_queue();
            self.refresh_queue();
            cx.notify();
        }
    }

    pub(crate) fn queue_remove(&mut self, pos: usize, cx: &mut Context<Self>) {
        let ok = self.state.with_queue(|q| q.remove(pos));
        if ok {
            self.simpan_queue();
            self.refresh_queue();
            self.show_toast("Lagu dihapus dari antrean", crate::ToastKind::Info);
            cx.notify();
        }
    }

    pub(crate) fn queue_clear(&mut self, cx: &mut Context<Self>) {
        self.state.with_queue(|q| q.clear());
        let _ = db::queue::clear(&self.state.db);
        self.refresh_queue();
        self.show_toast("Antrean dibersihkan", crate::ToastKind::Info);
        cx.notify();
    }

    /// Tambah ke akhir antrean (menu aksi).
    pub(crate) fn enqueue_track(&mut self, trk: TrackRow, cx: &mut Context<Self>) {
        let t: Track = trk.to_track();
        self.state.with_queue(|q| q.add(t));
        self.simpan_queue();
        self.refresh_queue();
        self.show_toast("Ditambahkan ke antrean", crate::ToastKind::Ok);
        cx.notify();
    }

    /// Sisipkan tepat setelah lagu aktif.
    pub(crate) fn enqueue_next(&mut self, trk: TrackRow, cx: &mut Context<Self>) {
        let t: Track = trk.to_track();
        self.state.with_queue(|q| q.play_next(t));
        self.simpan_queue();
        self.refresh_queue();
        self.show_toast("Diputar berikutnya", crate::ToastKind::Ok);
        cx.notify();
    }
}
