//! Panel kanan 2-tab (Tahap 5B): `02 // QUEUE` dan `02 // LYRICS`.
//!
//! Shell panel + tab antrean ada di sini; isi tab lirik tetap di `lyrics.rs`.
//! Semua aksi antrean memakai `kaset-core` lalu menyimpan ke SQLite supaya
//! urutan yang terlihat sama dengan yang dipulihkan saat app dibuka lagi.

use std::path::PathBuf;

use gpui::{div, prelude::*, px, uniform_list, Context, Div, Render, SharedString, Window};

use kaset_core::db;
use kaset_core::models::Track;

use crate::theme;
use crate::ui;
use crate::{covers, Root, TrackRow};

/// Nilai yang dibawa saat baris queue diseret.
#[derive(Clone)]
struct QueueDrag {
    from: usize,
    title: String,
    artist: String,
    cover: Option<PathBuf>,
}

/// Preview ringkas yang mengikuti kursor saat drag.
struct DragGhost {
    title: String,
    artist: String,
    cover: Option<PathBuf>,
}

impl Render for DragGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let img = match &self.cover {
            Some(p) => div()
                .w(px(32.0))
                .h(px(32.0))
                .flex_none()
                .overflow_hidden()
                .child(
                    gpui::img(p.clone())
                        .w_full()
                        .h_full()
                        .object_fit(gpui::ObjectFit::Cover),
                ),
            None => div().w(px(32.0)).h(px(32.0)).flex_none().bg(theme::panel()),
        };
        div()
            .w(px(220.0))
            .p_2()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .bg(theme::panel())
            .border_1()
            .border_color(theme::accent())
            .child(img)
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
                            .child(SharedString::from(self.title.clone())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .child(SharedString::from(self.artist.clone())),
                    ),
            )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PanelTab {
    Queue,
    Lyrics,
}

pub fn render_panel(root: &Root, _window: &Window, cx: &mut Context<Root>) -> Div {
    let count = root.queue_items.len();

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
                .pt_3()
                .pb_2()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::accent_text())
                        .child("02 // QUEUE"),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::muted())
                                .child(SharedString::from(format!("{count} ITEMS"))),
                        )
                        .child(
                            ui::ghost("queue-clear-h", "BERSIHKAN")
                                .on_click(cx.listener(|this, _, _w, cx| this.queue_clear(cx))),
                        )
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
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.panel_tab = PanelTab::Queue;
                                    this.right_now_playing = true;
                                    this.panel_open = false;
                                    cx.notify();
                                }))
                                .child("×"),
                        ),
                ),
        )
        .child(ui::divider())
        .child(render_queue(root, cx))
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
        .gap_2();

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
                        .child("SEDANG DIPUTAR"),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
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
                ),
        );
    }

    if count == 0 {
        return body.child(ui::empty_state(
            "QUEUE KOSONG",
            "Putar playlist atau tambah lagu.",
        ));
    }

    let start = root.queue_active.map(|c| (c + 1).min(count)).unwrap_or(0);
    let sisa = count.saturating_sub(start);
    body = body.child(
        div()
            .pt_1()
            .text_xs()
            .font_family(theme::font_mono())
            .text_color(theme::muted())
            .child("SELANJUTNYA"),
    );
    if sisa == 0 {
        return body.child(
            div()
                .p_2()
                .text_xs()
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child("Tidak ada lagu berikutnya."),
        );
    }

    let saran = root.saran_ids.clone();
    let list = uniform_list(
        "queue-list",
        sisa,
        cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
            this.queue_window = (start + range.start, start + range.end);
            let mut rows = Vec::with_capacity(range.len());
            for slot in range {
                let pos = start + slot;
                let Some(trk) = this.queue_items.get(pos) else {
                    continue;
                };
                let is_active = active == Some(pos);
                let is_saran = saran.contains(&trk.video_id);
                let trk_del = trk.clone();
                let drag = QueueDrag {
                    from: pos,
                    title: trk.title.clone(),
                    artist: trk.artist.clone(),
                    cover: this.covers.path_thumb(&trk.video_id),
                };

                rows.push(
                    div()
                        .id(SharedString::from(format!("q-{pos}")))
                        .w_full()
                        .h(px(56.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .pl_1()
                        .pr_1()
                        .border_l(px(3.0))
                        .border_color(if is_active {
                            theme::accent()
                        } else {
                            theme::panel()
                        })
                        .when(is_active, |el| el.bg(theme::panel_2()))
                        .when(!is_active, |el| el.hover(|s| s.bg(theme::panel_2())))
                        .on_drag(drag, move |v: &QueueDrag, _p, _w, cx| {
                            let title = v.title.clone();
                            let artist = v.artist.clone();
                            let cover = v.cover.clone();
                            cx.new(|_| DragGhost {
                                title,
                                artist,
                                cover,
                            })
                        })
                        .drag_over::<QueueDrag>(|s, _v, _w, _cx| {
                            s.border_t(px(2.0)).border_color(theme::accent())
                        })
                        .on_drop(cx.listener(move |this, d: &QueueDrag, _w, cx| {
                            this.queue_reorder(d.from, pos, cx)
                        }))
                        .child(
                            div()
                                .flex_none()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::muted())
                                .child("⋮⋮"),
                        )
                        .child(covers::art(36.0, &trk.video_id, &trk.title, &this.covers))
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
                                .on_click(
                                    cx.listener(move |this, _, _window, cx| {
                                        this.queue_play(pos, cx)
                                    }),
                                )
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
                                .flex_none()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::muted())
                                .child(SharedString::from(crate::format_duration(trk.duration_ms))),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("q-del-{pos}")))
                                .cursor_pointer()
                                .px_1()
                                .text_sm()
                                .text_color(theme::muted().opacity(0.55))
                                .hover(|s| s.text_color(theme::danger()).opacity(1.0))
                                .on_click(cx.listener(move |this, _, _window, cx| {
                                    let _ = &trk_del;
                                    this.queue_remove(pos, cx)
                                }))
                                .child("×"),
                        ),
                );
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

    /// Pindahkan item hasil drag-and-drop. Tidak memutus lagu aktif karena
    /// hanya urutan item yang berubah; cursor diperbarui oleh core.
    pub(crate) fn queue_reorder(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        let target = reorder_target(from, to, self.queue_items.len());
        if target == from {
            return;
        }
        let ok = self.state.with_queue(|q| q.move_item(from, target));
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

/// Indeks tujuan yang valid untuk drag-and-drop queue.
fn reorder_target(from: usize, to: usize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let _ = from;
    to.min(len - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reorder_target_di_dalam_batas() {
        assert_eq!(reorder_target(2, 5, 8), 5);
        assert_eq!(reorder_target(7, 99, 8), 7);
        assert_eq!(reorder_target(0, 0, 8), 0);
        assert_eq!(reorder_target(3, 1, 0), 0);
    }
}
