//! Panel kanan 2-tab (Tahap 5B): `02 // QUEUE` dan `02 // LYRICS`.
//!
//! Shell panel + tab antrean ada di sini; isi tab lirik tetap di `lyrics.rs`.
//! Semua aksi antrean memakai `kaset-core` lalu menyimpan ke SQLite supaya
//! urutan yang terlihat sama dengan yang dipulihkan saat app dibuka lagi.

use std::path::PathBuf;

use gpui::{div, prelude::*, px, uniform_list, Context, Div, Render, SharedString, Window};

use kaset_core::db;
use kaset_core::models::Track;

use crate::model::{format_duration, ToastKind, TrackRow, Urungkan};
use crate::theme;
use crate::ui;
use crate::{assets, covers, Root};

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
            .rounded(theme::r_md())
            .bg(theme::panel_2())
            .border_1()
            .border_color(theme::accent())
            .shadow_md()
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
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .line_clamp(1)
                            .child(SharedString::from(self.title.clone())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .line_clamp(1)
                            .child(SharedString::from(self.artist.clone())),
                    ),
            )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PanelTab {
    Queue,
    Debar,
    #[allow(dead_code)]
    Lyrics,
}

pub fn render_panel(root: &Root, _window: &Window, cx: &mut Context<Root>) -> Div {
    render_queue(root, cx)
}

fn render_queue(root: &Root, cx: &mut Context<Root>) -> Div {
    let count = root.queue_items.len();
    let user_count = root.user_queue_items.len();
    let active = root.queue_active;

    let mut body = div()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .flex()
        .flex_col()
        .px_3()
        .py_3()
        .gap_2();

    // Header aksi cepat: tombol Kosongkan tonal saat ada antrean.
    if count > 0 || user_count > 0 {
        body = body.child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme::muted())
                        .child(SharedString::from(format!(
                            "{} {}",
                            user_count + count,
                            root.bi("lagu di antrean", "tracks in queue")
                        ))),
                )
                .child(
                    div()
                        .id("btn-reset-queue")
                        .px_2p5()
                        .py_1()
                        .rounded(theme::r_pill())
                        .bg(theme::panel_2())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::panel_3()).text_color(theme::ink()))
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme::muted())
                        .child(root.bi("Bersihkan", "Clear"))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.queue_clear(cx);
                        })),
                ),
        );
    }

    // Baris toggle Autoplay: lanjut lagu rekomendasi otomatis saat antrean habis.
    body = body.child(
        div()
            .w_full()
            .px_2p5()
            .py_1p5()
            .rounded(theme::r_md())
            .bg(theme::panel_2())
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(theme::ts_label())
                            .font_family(theme::font_body())
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme::ink())
                            .child(root.bi("Autoplay rekomendasi", "Autoplay similar")),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .child(root.bi(
                                "Lanjut lagu acak saat antrean habis",
                                "Keep playing similar tracks at queue end",
                            )),
                    ),
            )
            .child(
                ui::switch("queue-autoplay-switch", root.autoplay_enabled)
                    .on_click(cx.listener(|this, _, _w, cx| this.toggle_autoplay(cx))),
            ),
    );

    // Sedang diputar: kartu lembut dengan bilah aksen kiri.
    if let Some(trk) = &root.selected_track {
        body = body.child(
            div()
                .relative()
                .w_full()
                .p_2p5()
                .rounded(theme::r_lg())
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .overflow_hidden()
                .bg(theme::accent_soft())
                .child(
                    div()
                        .absolute()
                        .left(px(0.0))
                        .top(px(8.0))
                        .bottom(px(8.0))
                        .w(px(3.0))
                        .rounded(theme::r_pill())
                        .bg(theme::accent()),
                )
                .child(
                    div()
                        .flex_none()
                        .rounded(theme::r_sm())
                        .overflow_hidden()
                        .child(covers::art(44.0, &trk.video_id, &trk.title, &root.covers)),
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
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme::accent_text())
                                .child(root.bi("Sedang diputar", "Now playing")),
                        )
                        .child(
                            div()
                                .text_size(theme::ts_body())
                                .font_family(theme::font_body())
                                .font_weight(gpui::FontWeight::SEMIBOLD)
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
                                .child(root.artis_dengan_penanda(trk)),
                        ),
                ),
        );
    }

    if count == 0 && user_count == 0 {
        return body.child(ui::empty_state(
            root.bi("Antrean kosong", "Queue is empty"),
            root.bi(
                "Putar playlist atau tambah lagu ke antrean.",
                "Play a playlist or add tracks to the queue.",
            ),
        ));
    }

    // Seksi 1: Diputar duluan — persisten saat ganti playlist/search.
    if user_count > 0 {
        let mut special_box = div().w_full().flex().flex_col().gap_1().pb_2().child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::accent_text())
                        .child(SharedString::from(format!(
                            "{} · {user_count}",
                            root.bi("Diputar duluan", "Up next")
                        ))),
                )
                .child(
                    div()
                        .id("btn-clear-user-queue")
                        .px_2()
                        .py(px(2.0))
                        .rounded(theme::r_pill())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::panel_2()).text_color(theme::ink()))
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(root.bi("Hapus", "Clear"))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.queue_clear_user(cx);
                        })),
                ),
        );

        for (idx, trk) in root.user_queue_items.iter().enumerate() {
            let title = trk.title.clone();
            let artist = root.artis_dengan_penanda(trk);
            let cover = div()
                .flex_none()
                .rounded(theme::r_sm())
                .overflow_hidden()
                .child(covers::art(34.0, &trk.video_id, &trk.title, &root.covers));
            special_box = special_box.child(
                div()
                    .id(SharedString::from(format!("uq-{idx}")))
                    .w_full()
                    .h(px(46.0))
                    .px_2()
                    .rounded(theme::r_md())
                    .bg(theme::panel_2())
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(cover)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(theme::ts_meta())
                                    .font_family(theme::font_body())
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(theme::ink())
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .line_clamp(1)
                                    .child(SharedString::from(title)),
                            )
                            .child(
                                div()
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_body())
                                    .text_color(theme::muted())
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .line_clamp(1)
                                    .child(artist),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("uq-del-{idx}")))
                            .w(px(24.0))
                            .h(px(24.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(theme::r_sm())
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::panel_3()).text_color(theme::ink()))
                            .text_size(theme::ts_label())
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .child("×")
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                this.queue_remove_user(idx, cx);
                            })),
                    ),
            );
        }

        body = body.child(special_box);
    }

    let start = root.queue_active.map(|c| (c + 1).min(count)).unwrap_or(0);
    let sisa = count.saturating_sub(start);
    body = body.child(
        div()
            .pt_1()
            .text_size(theme::ts_label())
            .font_family(theme::font_body())
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme::muted())
            .child(root.bi("Selanjutnya", "Next up")),
    );
    if sisa == 0 {
        return body.child(
            div()
                .p_2()
                .text_xs()
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(root.bi("Tidak ada lagu berikutnya.", "No upcoming tracks.")),
        );
    }

    let handle = root.queue_scroll.clone();
    let atas = root.queue_window.0.saturating_sub(start);
    root.queue_scroll_model.atur_total(sisa, atas);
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
                let is_saran = this.saran_ids.contains(&trk.video_id);
                let trk_del = trk.clone();
                let trk_menu = trk.clone();
                let drag = QueueDrag {
                    from: pos,
                    title: trk.title.clone(),
                    artist: trk.artist.clone(),
                    cover: this.covers.path_thumb(&trk.video_id),
                };

                rows.push(
                    div()
                        .id(SharedString::from(format!("q-{pos}")))
                        .on_mouse_down(
                            gpui::MouseButton::Right,
                            cx.listener(move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                                let pos = (f32::from(ev.position.x), f32::from(ev.position.y));
                                this.open_track_menu_at(&trk_menu, None, pos, cx);
                            }),
                        )
                        .w_full()
                        .h(px(50.0))
                        .rounded(theme::r_md())
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .when(is_active, |el| el.bg(theme::accent_soft()))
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
                                .text_size(theme::ts_label())
                                .font_family(theme::font_mono())
                                .text_color(theme::dim())
                                .child("⋮⋮"),
                        )
                        .child(
                            div()
                                .flex_none()
                                .rounded(theme::r_sm())
                                .overflow_hidden()
                                .child(covers::art(36.0, &trk.video_id, &trk.title, &this.covers)),
                        )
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
                                        .text_size(theme::ts_meta())
                                        .font_family(theme::font_body())
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .line_clamp(1)
                                        .text_color(if is_active {
                                            theme::accent_text()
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
                                                .text_size(theme::ts_label())
                                                .font_family(theme::font_body())
                                                .text_color(theme::muted())
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .line_clamp(1)
                                                .child(this.artis_dengan_penanda(trk)),
                                        )
                                        .when(is_saran, |el| {
                                            el.child(
                                                div()
                                                    .text_size(theme::ts_label())
                                                    .font_family(theme::font_mono())
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(theme::accent_text())
                                                    .child(this.bi("Saran", "Pick")),
                                            )
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_mono())
                                .text_color(theme::muted())
                                .child(SharedString::from(format_duration(trk.duration_ms))),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("q-del-{pos}")))
                                .cursor_pointer()
                                .w(px(22.0))
                                .h(px(22.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(theme::r_micro())
                                .hover(|s| s.bg(theme::panel_3()))
                                .on_click(cx.listener(move |this, _, _window, cx| {
                                    let _ = &trk_del;
                                    this.queue_remove(pos, cx)
                                }))
                                .child(assets::icon("close", 13.0, theme::muted())),
                        ),
                );
            }
            rows
        }),
    )
    .track_scroll(handle)
    .flex_1()
    .min_h(px(0.0))
    .w_full();

    let stage = div()
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .child(list)
        .child(crate::scrollbar::render(
            &root.queue_scroll_model,
            &root.queue_scroll,
            cx,
        ));

    body.child(stage)
}

impl Root {
    pub(crate) fn simpan_queue(&self) {
        let snap = self.state.queue_snapshot();
        if let Err(e) = db::queue::save(&self.state.db, &snap) {
            tracing::warn!(error = %e, "gagal menyimpan antrean");
        }
    }

    /// Segarkan cermin antrean untuk panel (user_queue + play order + posisi aktif).
    pub(crate) fn refresh_queue(&mut self) {
        let (items, user_items, active) = self.state.with_queue(|q| {
            let order = q.play_order();
            let cursor = q.cursor();
            let rows: Vec<TrackRow> = order
                .iter()
                .map(|i| TrackRow::from_track(&i.track))
                .collect();
            let user_rows: Vec<TrackRow> = q
                .user_queue()
                .iter()
                .map(|i| TrackRow::from_track(&i.track))
                .collect();
            let active = if rows.is_empty() { None } else { Some(cursor) };
            (rows, user_rows, active)
        });
        self.queue_items = items;
        self.user_queue_items = user_items;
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

    /// Snapshot antrean untuk URUNGKAN (POLISH-UIUX B4).
    fn urungkan_antrean(&self) -> Urungkan {
        Urungkan::Antrean {
            snapshot: Box::new(self.state.queue_snapshot()),
            lagu: self.lagu_aktif_id(),
        }
    }

    pub(crate) fn queue_remove(&mut self, pos: usize, cx: &mut Context<Self>) {
        let undo = self.urungkan_antrean();
        let ok = self.state.with_queue(|q| q.remove(pos));
        if ok {
            self.simpan_queue();
            self.refresh_queue();
            let msg = self.bi("Lagu dihapus dari antrean", "Track removed from queue");
            self.show_toast_urungkan(msg, undo);
            cx.notify();
        }
    }

    pub(crate) fn queue_remove_user(&mut self, idx: usize, cx: &mut Context<Self>) {
        let undo = self.urungkan_antrean();
        let ok = self.state.with_queue(|q| q.remove_user_queue(idx));
        if ok {
            self.simpan_queue();
            self.refresh_queue();
            let msg = self.bi("Lagu dihapus dari antrean", "Track removed from queue");
            self.show_toast_urungkan(msg, undo);
            cx.notify();
        }
    }

    pub(crate) fn queue_clear_user(&mut self, cx: &mut Context<Self>) {
        let undo = self.urungkan_antrean();
        self.state.with_queue(|q| q.clear_user_queue());
        self.simpan_queue();
        self.refresh_queue();
        let msg = self.bi("Daftar diputar duluan dikosongkan", "Up next queue cleared");
        self.show_toast_urungkan(msg, undo);
        cx.notify();
    }

    pub(crate) fn queue_clear(&mut self, cx: &mut Context<Self>) {
        let undo = self.urungkan_antrean();
        self.state.with_queue(|q| q.reset_queue());
        let _ = db::queue::clear(&self.state.db);
        self.refresh_queue();
        let msg = self.bi("Antrean dikosongkan", "Queue cleared");
        self.show_toast_urungkan(msg, undo);
        cx.notify();
    }

    /// Tambah ke belakang antrean spesial (Add to Queue).
    pub(crate) fn enqueue_track(&mut self, trk: TrackRow, cx: &mut Context<Self>) {
        let t: Track = trk.to_track();
        self.state.with_queue(|q| q.enqueue(t));
        self.simpan_queue();
        self.refresh_queue();
        let msg = self.bi("Ditambahkan ke antrean", "Added to queue");
        self.show_toast(msg, ToastKind::Ok);
        cx.notify();
    }

    /// Sisipkan tepat setelah lagu aktif.
    pub(crate) fn enqueue_next(&mut self, trk: TrackRow, cx: &mut Context<Self>) {
        let t: Track = trk.to_track();
        self.state.with_queue(|q| q.play_next(t));
        self.simpan_queue();
        self.refresh_queue();
        let msg = self.bi("Diputar berikutnya", "Playing next");
        self.show_toast(msg, ToastKind::Ok);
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
