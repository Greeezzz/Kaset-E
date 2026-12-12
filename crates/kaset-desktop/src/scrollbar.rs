//! Scrollbar taktis yang bisa di-drag (mockup `bindCustomScrollbar`).
//!
//! GPUI tidak menggambar scrollbar native, jadi daftar panjang memakai track
//! tipis di kanan: thumb mengikuti posisi gulir, bisa diseret, track bisa
//! diklik untuk lompat, dan badge `#042 / 479` muncul selama menyeret.
//!
//! Sumber kebenaran posisi adalah `UniformListScrollHandle` (indeks item atas
//! yang terlihat), sehingga thumb tetap sinkron walau digulir dengan roda
//! mouse. `Root` menyimpan `Model` bersama dan meneruskan gerakan mouse global
//! saat drag aktif ke `seret()`.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    div, prelude::*, px, Bounds, Context, Div, MouseButton, Pixels, ScrollHandle, ScrollStrategy,
    SharedString, UniformListScrollHandle,
};

use crate::{theme, Root};

/// Tinggi minimum thumb (px) — sama dengan mockup.
const THUMB_MIN: f32 = 40.0;

#[derive(Default)]
pub struct Model {
    total: Cell<usize>,
    /// Indeks item paling atas yang sedang tampil.
    top: Cell<usize>,
    /// Batas layar dari track (koordinat jendela).
    track: Cell<Bounds<Pixels>>,
    /// Offset pegangan di dalam thumb saat drag dimulai.
    grab: Cell<Option<f32>>,
    /// Tinggi thumb terakhir (dipakai untuk hitungan drag).
    thumb_h: Cell<f32>,
}

impl Model {
    pub fn baru() -> Rc<Self> {
        Rc::new(Self::default())
    }

    pub fn atur_total(&self, total: usize, atas: usize) {
        self.total.set(total);
        self.top.set(atas.min(total.saturating_sub(1)));
    }

    pub fn aktif(&self) -> bool {
        self.grab.get().is_some()
    }

    pub fn lepas(&self) {
        self.grab.set(None);
    }

    /// Geser thumb ke fraksi `0..1`, lalu gulirkan daftar ke indeks itu.
    pub fn lompat(&self, handle: &UniformListScrollHandle, rasio: f32) {
        let total = self.total.get();
        if total == 0 {
            return;
        }
        let rasio = rasio.clamp(0.0, 1.0);
        let idx = (rasio * (total.saturating_sub(1)) as f32).round() as usize;
        self.top.set(idx);
        handle.scroll_to_item(idx, ScrollStrategy::Top);
    }

    fn geometri(&self) -> (f32, f32, f32) {
        let b = self.track.get();
        let tinggi = f32::from(b.size.height);
        // Frame pertama: `on_children_prepainted` belum mengukur track, jadi
        // tinggi masih 0/NaN. `clamp(min, max)` panic bila max < min — thumb
        // baru digambar setelah track punya tinggi nyata.
        if !tinggi.is_finite() || tinggi <= 0.0 {
            return (0.0, 0.0, f32::from(b.origin.y));
        }
        let min_thumb = THUMB_MIN.min(tinggi);
        let thumb = (tinggi * 14.0 / self.total.get().max(1) as f32).clamp(min_thumb, tinggi);
        (tinggi, thumb, f32::from(b.origin.y))
    }

    /// Fraksi dari posisi kursor global (dipakai saat drag dan klik track).
    pub fn rasio_dari_y(&self, y: f32, offset_thumb: f32) -> f32 {
        let (tinggi, thumb, atas) = self.geometri();
        let max_y = (tinggi - thumb).max(1.0);
        ((y - atas - offset_thumb) / max_y).clamp(0.0, 1.0)
    }

    pub fn mulai_seret(&self, y: f32) {
        let (_, thumb, atas) = self.geometri();
        let total = self.total.get();
        let rasio = if total > 1 {
            self.top.get() as f32 / (total - 1) as f32
        } else {
            0.0
        };
        let (tinggi, _, _) = self.geometri();
        let y_thumb = atas + rasio * (tinggi - thumb).max(0.0);
        self.grab.set(Some((y - y_thumb).clamp(0.0, thumb)));
    }

    /// Seret aktif: perbarui posisi gulir. `true` kalau ada perubahan.
    pub fn seret(&self, handle: &UniformListScrollHandle, y: f32) -> bool {
        let Some(offset) = self.grab.get() else {
            return false;
        };
        let rasio = self.rasio_dari_y(y, offset);
        self.lompat(handle, rasio);
        true
    }
}

fn badge(teks: String, y: f32) -> Div {
    div()
        .absolute()
        .right(px(24.0))
        .top(px(y))
        .px_2()
        .py_1()
        .rounded(theme::r_micro())
        .bg(theme::accent())
        .text_color(theme::accent_ink())
        .text_size(theme::ts_label())
        .font_family(theme::font_mono())
        .font_weight(gpui::FontWeight::BOLD)
        .whitespace_nowrap()
        .child(SharedString::from(teks))
}

/// Track + thumb. `total` diisi pemanggil lewat `model.atur_total`.
pub fn render(model: &Rc<Model>, handle: &UniformListScrollHandle, cx: &mut Context<Root>) -> Div {
    let total = model.total.get();
    if total <= 1 {
        return div().w(px(0.0));
    }
    let (tinggi, thumb, _) = model.geometri();
    let rasio = (model.top.get() as f32 / (total - 1) as f32).clamp(0.0, 1.0);
    let y = rasio * (tinggi - thumb).max(0.0);
    model.thumb_h.set(thumb);

    let aktif = model.aktif();
    let warna_thumb = if aktif { theme::accent() } else { theme::dim() };
    let badge_teks = format!("#{:03} / {}", model.top.get() + 1, total);
    let badge_y = (y + thumb / 2.0 - 11.0).max(0.0);

    let model_thumb = Rc::clone(model);
    let model_drag = Rc::clone(model);
    let model_track = Rc::clone(model);
    let handle_thumb = handle.clone();

    div()
        .absolute()
        .top(px(6.0))
        .bottom(px(6.0))
        .right(px(3.0))
        .w(px(14.0))
        .on_children_prepainted(move |b, _w, _cx| {
            if let Some(first) = b.first() {
                model_track.track.set(*first);
            }
        })
        .child(
            div()
                .size_full()
                .rounded(theme::r_micro())
                .cursor_pointer()
                .occlude()
                .when(aktif, |el| el.bg(theme::line()))
                .id("tactical-scrollbar")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |_this, ev: &gpui::MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        let y = f32::from(ev.position.y);
                        let thumb_h = model_thumb.thumb_h.get();
                        let rasio = model_thumb.rasio_dari_y(y, thumb_h / 2.0);
                        model_thumb.lompat(&handle_thumb, rasio);
                        model_thumb.grab.set(Some(thumb_h / 2.0));
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .id("tactical-scrollbar-thumb")
                        .absolute()
                        .left(px(3.0))
                        .right(px(3.0))
                        .top(px(y))
                        .h(px(thumb))
                        .rounded(theme::r_micro())
                        .bg(warna_thumb)
                        .when(aktif, |el| el.opacity(1.0))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |_this, ev: &gpui::MouseDownEvent, _w, cx| {
                                cx.stop_propagation();
                                model_drag.mulai_seret(f32::from(ev.position.y));
                                cx.notify();
                            }),
                        ),
                )
                .when(aktif, |el| el.child(badge(badge_teks, badge_y))),
        )
}

/// Model scrollbar untuk daftar non-seragam (lirik): rasio murni dari offset
/// piksel `ScrollHandle`, bukan indeks item.
#[derive(Default)]
pub struct FreeModel {
    track: Cell<Bounds<Pixels>>,
    grab: Cell<Option<f32>>,
    thumb_h: Cell<f32>,
}

impl FreeModel {
    pub fn baru() -> Rc<Self> {
        Rc::new(Self::default())
    }

    pub fn aktif(&self) -> bool {
        self.grab.get().is_some()
    }

    pub fn lepas(&self) {
        self.grab.set(None);
    }

    /// Geser offset lirik mengikuti posisi Y kursor selama thumb diseret.
    pub fn seret(&self, handle: &ScrollHandle, y: f32) -> bool {
        if self.grab.get().is_none() {
            return false;
        }
        let b = self.track.get();
        let tinggi = f32::from(b.size.height).max(1.0);
        let thumb = self.thumb_h.get().max(THUMB_MIN);
        let atas = f32::from(b.origin.y);
        let rasio = self.rasio_dari_y(y, tinggi, thumb, atas);
        let max = f32::from(handle.max_offset().height);
        let x = handle.offset().x;
        handle.set_offset(gpui::point(x, px(-rasio * max)));
        true
    }

    fn geometri(&self, view: f32, isi: f32) -> (f32, f32, f32) {
        let b = self.track.get();
        let tinggi = f32::from(b.size.height);
        // Sama seperti `Model::geometri`: jangan clamp sebelum track terukur.
        if !tinggi.is_finite() || tinggi <= 0.0 || !view.is_finite() || view <= 0.0 {
            return (0.0, 0.0, f32::from(b.origin.y));
        }
        let isi = if isi.is_finite() && isi > 1.0 {
            isi
        } else {
            view.max(1.0)
        };
        let porsi = (view / isi).clamp(0.05, 1.0);
        let min_thumb = THUMB_MIN.min(tinggi);
        let thumb = (tinggi * porsi).clamp(min_thumb, tinggi);
        (tinggi, thumb, f32::from(b.origin.y))
    }

    fn mulai_seret(&self, y: f32, rasio: f32, tinggi: f32, thumb: f32, atas: f32) {
        let y_thumb = atas + rasio * (tinggi - thumb).max(0.0);
        self.grab.set(Some((y - y_thumb).clamp(0.0, thumb)));
    }

    fn rasio_dari_y(&self, y: f32, tinggi: f32, thumb: f32, atas: f32) -> f32 {
        let grab = self.grab.get().unwrap_or(thumb / 2.0);
        ((y - atas - grab) / (tinggi - thumb).max(1.0)).clamp(0.0, 1.0)
    }
}

/// Track + thumb untuk daftar bebas (lirik). Seret/klik menggeser `ScrollHandle`
/// dan menandai `lyrics_user_scrolled` supaya auto-follow berhenti.
pub fn render_free(model: &Rc<FreeModel>, handle: &ScrollHandle, cx: &mut Context<Root>) -> Div {
    let max = f32::from(handle.max_offset().height);
    let view = f32::from(handle.bounds().size.height);
    if !max.is_finite() || !view.is_finite() || max <= 1.0 || view <= 1.0 {
        return div().w(px(0.0));
    }
    let rasio = (-f32::from(handle.offset().y) / max).clamp(0.0, 1.0);
    let (tinggi, thumb, atas) = model.geometri(view, view + max);
    let y = rasio * (tinggi - thumb).max(0.0);
    model.thumb_h.set(thumb);

    let aktif = model.aktif();
    let warna_thumb = if aktif { theme::accent() } else { theme::dim() };
    let badge_teks = format!("{:.0}%", rasio * 100.0);
    let badge_y = (y + thumb / 2.0 - 11.0).max(0.0);

    let model_thumb = Rc::clone(model);
    let model_drag = Rc::clone(model);
    let model_track = Rc::clone(model);
    let handle_thumb = handle.clone();

    div()
        .absolute()
        .top(px(6.0))
        .bottom(px(6.0))
        .right(px(3.0))
        .w(px(14.0))
        .on_children_prepainted(move |b, _w, _cx| {
            if let Some(first) = b.first() {
                model_track.track.set(*first);
            }
        })
        .child(
            div()
                .size_full()
                .rounded(theme::r_micro())
                .cursor_pointer()
                .occlude()
                .when(aktif, |el| el.bg(theme::line()))
                .id("lirik-scrollbar")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                        cx.stop_propagation();
                        this.lyrics_user_scrolled = true;
                        this.lyrics_anim = None;
                        let y = f32::from(ev.position.y);
                        model_thumb.grab.set(Some(thumb / 2.0));
                        let r = model_thumb.rasio_dari_y(y, tinggi, thumb, atas);
                        let x = handle_thumb.offset().x;
                        handle_thumb.set_offset(gpui::point(x, px(-r * max)));
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .id("lirik-scrollbar-thumb")
                        .absolute()
                        .left(px(3.0))
                        .right(px(3.0))
                        .top(px(y))
                        .h(px(thumb))
                        .rounded(theme::r_micro())
                        .bg(warna_thumb)
                        .when(aktif, |el| el.opacity(1.0))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                                cx.stop_propagation();
                                this.lyrics_user_scrolled = true;
                                this.lyrics_anim = None;
                                model_drag.mulai_seret(
                                    f32::from(ev.position.y),
                                    rasio,
                                    tinggi,
                                    thumb,
                                    atas,
                                );
                                cx.notify();
                            }),
                        ),
                )
                .when(aktif, |el| el.child(badge(badge_teks, badge_y))),
        )
}
