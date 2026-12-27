//! Panel AUDIO ENGINE (v1.3.0 Batch 2): normalisasi volume, EQ grafis 10-band,
//! preset, dan toggle suara mekanik dek.
//!
//! Dibuka dari player bar (tombol EQ) atau Pengaturan. Slider bisa diseret
//! mouse; dengan keyboard: `Tab` berpindah, `↑`/`↓` ±1 dB, `0` kembali nol.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    div, prelude::*, px, Bounds, Context, Div, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, SharedString,
};
use kaset_core::audio_dsp::{
    self, gain_normalisasi_db, AudioSettings, BAND, GAIN_MAKS_DB, KODE_CUSTOM, KODE_TAPE_WARMTH,
    LABEL_FREKUENSI, PRESET,
};
use kaset_core::audio_transisi::{
    jepit_crossfade, ModeTransisi, CROSSFADE_MAKS_DTK, CROSSFADE_MIN_DTK,
};
use kaset_core::deck_sfx::SfxDek;

use crate::{theme, ui, Root};

/// Tinggi rel slider.
const TINGGI_REL: f32 = 144.0;

/// Posisi tiap rel slider (diisi saat prepaint) untuk seret mouse.
pub type BatasRel = [Rc<Cell<Bounds<Pixels>>>; BAND];

pub fn batas_rel_baru() -> BatasRel {
    std::array::from_fn(|_| Rc::new(Cell::new(Bounds::default())))
}

/// Nilai dB dari posisi vertikal kursor pada rel, dibulatkan 0.5 dB.
fn db_di(batas: Bounds<Pixels>, pos: Point<Pixels>) -> Option<f32> {
    let h = f32::from(batas.size.height);
    if h <= 1.0 {
        return None;
    }
    let frac = ((f32::from(pos.y) - f32::from(batas.origin.y)) / h).clamp(0.0, 1.0);
    let db = (0.5 - frac) * 2.0 * GAIN_MAKS_DB;
    Some((db * 2.0).round() / 2.0)
}

fn teks_db(db: f32) -> String {
    if db == 0.0 {
        "0".to_string()
    } else {
        format!("{db:+.1}")
    }
}

impl Root {
    pub(crate) fn buka_panel_audio(&mut self, cx: &mut Context<Self>) {
        self.audio_panel_open = true;
        self.sleep_menu_open = false;
        self.profile_menu = false;
        self.create_menu = false;
        self.sort_menu_open = false;
        cx.notify();
    }

    pub(crate) fn tutup_panel_audio(&mut self, cx: &mut Context<Self>) {
        self.lepas_eq();
        self.audio_panel_open = false;
        cx.notify();
    }

    fn simpan_audio(&self) {
        if let Err(e) = audio_dsp::simpan(&self.state.db, &self.audio_cfg) {
            tracing::warn!(error = %e, "gagal menyimpan preferensi audio");
        }
    }

    /// Terapkan perubahan ke mesin audio lalu simpan.
    fn ubah_audio(&mut self, f: impl FnOnce(&mut AudioSettings), cx: &mut Context<Self>) {
        f(&mut self.audio_cfg);
        self.audio.atur_audio(&self.audio_cfg);
        self.simpan_audio();
        cx.notify();
    }

    pub(crate) fn toggle_normalisasi(&mut self, cx: &mut Context<Self>) {
        self.ubah_audio(|c| c.normalisasi = !c.normalisasi, cx);
    }

    pub(crate) fn toggle_deck_sfx(&mut self, cx: &mut Context<Self>) {
        self.ubah_audio(|c| c.deck_sfx = !c.deck_sfx, cx);
        // Contoh suara saat baru dinyalakan.
        self.sfx(SfxDek::PutarJeda);
    }

    /// Suara mekanik dek untuk tindakan pengguna (diam bila toggle mati).
    pub(crate) fn sfx(&self, jenis: SfxDek) {
        if self.audio_cfg.deck_sfx {
            self.audio.bunyikan(jenis);
        }
    }

    /// Seret slider: terapkan live, simpan saat dilepas.
    fn seret_eq(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(i) = self.eq_drag else {
            return;
        };
        let Some(db) = db_di(self.eq_bounds[i].get(), pos) else {
            return;
        };
        if self.audio_cfg.eq.enabled && self.audio_cfg.eq.bands[i] == db {
            return;
        }
        self.audio_cfg.eq.atur_band(i, db);
        self.audio.atur_audio(&self.audio_cfg);
        cx.notify();
    }

    /// Akhiri seret slider (aman dipanggil kapan pun).
    pub(crate) fn lepas_eq(&mut self) {
        if self.eq_drag.take().is_some() {
            self.simpan_audio();
        }
    }

    fn atur_crossfade(&mut self, detik: u32, cx: &mut Context<Self>) {
        let detik = jepit_crossfade(detik);
        if self.audio_cfg.crossfade_dtk != detik {
            self.ubah_audio(|c| c.crossfade_dtk = detik, cx);
        }
    }

    fn tombol_crossfade(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let m = &ev.keystroke.modifiers;
        if m.control || m.alt || m.platform {
            return;
        }
        let kini = u32::from(self.audio_cfg.crossfade_dtk);
        let baru = match ev.keystroke.key.as_str() {
            "right" | "up" => kini + 1,
            "left" | "down" => kini.saturating_sub(1),
            "home" => u32::from(CROSSFADE_MIN_DTK),
            "end" => u32::from(CROSSFADE_MAKS_DTK),
            _ => return,
        };
        // Jangan sampai ke shortcut root (←/→ = seek, ↑/↓ = volume).
        cx.stop_propagation();
        self.atur_crossfade(baru, cx);
    }

    fn tombol_slider(&mut self, i: usize, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let m = &ev.keystroke.modifiers;
        if m.control || m.alt || m.platform {
            return;
        }
        let kini = self.audio_cfg.eq.bands[i];
        let baru = match ev.keystroke.key.as_str() {
            "up" => kini + 1.0,
            "down" => kini - 1.0,
            "pageup" => kini + 3.0,
            "pagedown" => kini - 3.0,
            "home" => GAIN_MAKS_DB,
            "end" => -GAIN_MAKS_DB,
            "0" => 0.0,
            _ => return,
        };
        // Jangan sampai ke shortcut root (↑/↓ = volume).
        cx.stop_propagation();
        self.ubah_audio(|c| c.eq.atur_band(i, baru), cx);
    }

    /// Teks info normalisasi untuk lagu aktif.
    pub(crate) fn info_normalisasi(&self) -> String {
        if !self.audio_cfg.normalisasi {
            return self.bi("Nonaktif", "Off").to_string();
        }
        match self.audio_snap.loudness_db {
            Some(l) => format!(
                "{}: {:+.1} dB",
                self.bi("Lagu ini", "This track"),
                gain_normalisasi_db(Some(l))
            ),
            None if self.selected_track.is_some() => self
                .bi(
                    "Lagu ini: data tidak ada (0 dB)",
                    "This track: no data (0 dB)",
                )
                .to_string(),
            None => self.bi("Belum ada lagu", "No track playing").to_string(),
        }
    }
}

fn judul_seksi(judul: &str, keterangan: String) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .flex_1()
        .min_w(px(0.0))
        .child(
            div()
                .text_size(theme::ts_body())
                .font_family(theme::font_body())
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme::ink())
                .child(SharedString::from(judul.to_string())),
        )
        .child(
            div()
                .text_size(theme::ts_label())
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .child(SharedString::from(keterangan)),
        )
}

fn saklar(
    id: &'static str,
    on: bool,
    root: &Root,
    cx: &mut Context<Root>,
    aksi: fn(&mut Root, &mut Context<Root>),
) -> gpui::Stateful<Div> {
    ui::tombol_kb(
        ui::switch(id, on),
        root,
        ui::Lapisan::Modal,
        ui::Ukur::Tetap,
        cx,
        move |this, _w, cx| aksi(this, cx),
    )
}

fn chip(
    kode: &'static str,
    label: &'static str,
    root: &Root,
    cx: &mut Context<Root>,
) -> gpui::Stateful<Div> {
    let on = root.audio_cfg.eq.enabled && root.audio_cfg.eq.preset == kode;
    let mut el = ui::pill(SharedString::from(format!("eq-preset-{kode}")), label, on);
    // TAPE WARMTH = preset khas Kaset: disorot walau belum dipilih.
    if kode == KODE_TAPE_WARMTH && !on {
        el = el
            .border_color(theme::accent())
            .text_color(theme::accent_text());
    }
    ui::tombol_kb(
        el,
        root,
        ui::Lapisan::Modal,
        ui::Ukur::Tetap,
        cx,
        move |this, _w, cx| this.ubah_audio(|c| c.eq.pilih_preset(kode), cx),
    )
}

fn slider(i: usize, root: &Root, cx: &mut Context<Root>) -> Div {
    let db = root.audio_cfg.eq.bands[i].clamp(-GAIN_MAKS_DB, GAIN_MAKS_DB);
    let aktif = root.audio_cfg.eq.enabled;
    let tengah = TINGGI_REL / 2.0;
    let y = tengah - db / GAIN_MAKS_DB * tengah;
    let isi = if aktif {
        theme::seg_fill()
    } else {
        theme::muted()
    };

    let rel = div()
        .relative()
        .w(px(28.0))
        .h(px(TINGGI_REL))
        // Rel halus membulat.
        .child(
            div()
                .absolute()
                .top_0()
                .left(px(12.0))
                .w(px(4.0))
                .h_full()
                .rounded_full()
                .bg(theme::seg_empty()),
        )
        // Garis 0 dB.
        .child(
            div()
                .absolute()
                .top(px(tengah))
                .left(px(4.0))
                .w(px(20.0))
                .h(px(1.0))
                .bg(theme::line()),
        )
        // Isi dari tengah ke nilai.
        .child(
            div()
                .absolute()
                .top(px(y.min(tengah)))
                .left(px(12.0))
                .w(px(4.0))
                .h(px((y - tengah).abs()))
                .rounded_full()
                .bg(isi),
        )
        // Kenop pill membulat.
        .child(
            div()
                .absolute()
                .top(px(y - 5.0))
                .left(px(6.0))
                .w(px(16.0))
                .h(px(10.0))
                .rounded_full()
                .bg(isi),
        );

    let slot = Rc::clone(&root.eq_bounds[i]);
    let pegangan = div()
        .id(("eq-band", i))
        .tab_index(0)
        .tab_stop(true)
        .p_1()
        .border_2()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .when(root.fokus_kb, |el| {
            el.focus(|s| s.border_color(theme::focus_ring()))
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                this.fokus_kb = false;
                this.eq_drag = Some(i);
                this.seret_eq(ev.position, cx);
                cx.notify();
            }),
        )
        .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, _w, cx| {
            this.tombol_slider(i, ev, cx);
        }))
        .child(
            div()
                .on_children_prepainted(move |b, _w, _cx| {
                    if let Some(r) = b.first() {
                        slot.set(*r);
                    }
                })
                .child(rel),
        );

    let label = |teks: String, warna: gpui::Hsla| {
        div()
            .text_size(theme::ts_label())
            .font_family(theme::font_mono())
            .text_color(warna)
            .child(SharedString::from(teks))
    };

    div()
        .flex()
        .flex_col()
        .items_center()
        .w(px(46.0))
        .gap_1()
        .child(label(
            teks_db(db),
            if aktif && db != 0.0 {
                theme::accent_text()
            } else {
                theme::muted()
            },
        ))
        .child(pegangan)
        .child(label(LABEL_FREKUENSI[i].to_string(), theme::ink()))
}

/// Keterangan singkat mode transisi.
pub(crate) fn keterangan_transisi(cfg: &AudioSettings, bahasa: kaset_core::i18n::Bahasa) -> String {
    match cfg.transisi {
        ModeTransisi::Mati => ui::bi(
            bahasa,
            "Lagu berikutnya dimuat setelah lagu habis",
            "Next track loads after current track ends",
        )
        .to_string(),
        ModeTransisi::Gapless => ui::bi(
            bahasa,
            "Disambung tanpa jeda bila sudah terunduh",
            "Seamless transition when tracks are downloaded",
        )
        .to_string(),
        ModeTransisi::Crossfade => match bahasa {
            kaset_core::i18n::Bahasa::Id => format!(
                "Bertumpuk {} dtk · skip manual tetap langsung",
                cfg.crossfade_dtk
            ),
            kaset_core::i18n::Bahasa::En => {
                format!("Overlap {}s · manual skip stays instant", cfg.crossfade_dtk)
            }
        },
    }
}

/// Slider durasi crossfade: 12 segmen; klik/seret, atau fokus lalu `←`/`→`.
fn slider_crossfade(root: &Root, cx: &mut Context<Root>) -> Div {
    let kini = root.audio_cfg.crossfade_dtk;
    let mut rel = div()
        .id("crossfade-slider")
        .tab_index(0)
        .tab_stop(true)
        .flex()
        .flex_row()
        .gap(px(2.0))
        .p_1()
        .border_2()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .when(root.fokus_kb, |el| {
            el.focus(|s| s.border_color(theme::focus_ring()))
        })
        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _w, cx| {
            this.tombol_crossfade(ev, cx);
        }));
    for d in CROSSFADE_MIN_DTK..=CROSSFADE_MAKS_DTK {
        rel = rel.child(
            div()
                .id(("crossfade-seg", usize::from(d)))
                .w(px(24.0))
                .h(px(18.0))
                .bg(if d <= kini {
                    theme::seg_fill()
                } else {
                    theme::seg_empty()
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _w, cx| {
                        this.fokus_kb = false;
                        this.atur_crossfade(u32::from(d), cx);
                    }),
                )
                .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _w, cx| {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.atur_crossfade(u32::from(d), cx);
                    }
                })),
        );
    }
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(rel)
        .child(
            div()
                .text_size(theme::ts_label())
                .font_family(theme::font_mono())
                .text_color(theme::accent_text())
                .child(SharedString::from(format!(
                    "{kini} {}",
                    root.bi("dtk", "s")
                ))),
        )
}

fn seksi_transisi(root: &Root, cx: &mut Context<Root>) -> Div {
    let cfg = &root.audio_cfg;
    let bahasa = root.bahasa_aktif();
    let mut mode = div().flex().flex_row().gap_2();
    for m in ModeTransisi::SEMUA {
        let lbl = match m {
            ModeTransisi::Mati => root.bi("Mati", "Off"),
            ModeTransisi::Gapless => "Gapless",
            ModeTransisi::Crossfade => "Crossfade",
        };
        let pil = ui::pill(
            SharedString::from(format!("transisi-{}", m.kode())),
            lbl,
            cfg.transisi == m,
        );
        mode = mode.child(ui::tombol_kb(
            pil,
            root,
            ui::Lapisan::Modal,
            ui::Ukur::Tetap,
            cx,
            move |this, _w, cx| this.ubah_audio(|c| c.transisi = m, cx),
        ));
    }
    let mut el = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(judul_seksi(
            root.bi("Transisi lagu", "Track transitions"),
            keterangan_transisi(cfg, bahasa),
        ))
        .child(mode);
    if cfg.transisi == ModeTransisi::Crossfade {
        el = el.child(slider_crossfade(root, cx));
    }
    el
}

/// Lapisan modal panel audio.
pub fn render(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let cfg = &root.audio_cfg;

    let kepala = div()
        .px_5()
        .py_3p5()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .border_b_1()
        .border_color(theme::line())
        .child(
            div()
                .text_size(theme::ts_title())
                .font_family(theme::font_display())
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme::ink())
                .child(root.bi("Suara & EQ", "Sound & EQ")),
        )
        .child(ui::tombol_kb(
            ui::ghost("audio-x", "×"),
            root,
            ui::Lapisan::Modal,
            ui::Ukur::GHOST,
            cx,
            |this, _w, cx| this.tutup_panel_audio(cx),
        ));

    let normalisasi = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(judul_seksi(
            root.bi("Samakan volume antar lagu", "Normalize track loudness"),
            format!("Target -14 LUFS · {}", root.info_normalisasi()),
        ))
        .child(saklar(
            "audio-normalisasi",
            cfg.normalisasi,
            root,
            cx,
            |this, cx| this.toggle_normalisasi(cx),
        ));

    let kepala_eq = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(judul_seksi(
            root.bi("EQ grafis 10-band", "10-band graphic EQ"),
            if cfg.eq.enabled {
                root.bi("Aktif · preamp otomatis", "Active · auto preamp")
                    .to_string()
            } else {
                root.bi("Nonaktif", "Off").to_string()
            },
        ))
        .child(ui::tombol_kb(
            ui::ghost("audio-eq-reset", root.bi("Atur ulang", "Reset")),
            root,
            ui::Lapisan::Modal,
            ui::Ukur::GHOST,
            cx,
            |this, _w, cx| this.ubah_audio(|c| c.eq.reset(), cx),
        ))
        .child(saklar("audio-eq", cfg.eq.enabled, root, cx, |this, cx| {
            this.ubah_audio(|c| c.eq.enabled = !c.eq.enabled, cx)
        }));

    let mut chips = div().flex().flex_row().flex_wrap().gap_2();
    for p in PRESET.iter() {
        chips = chips.child(chip(p.kode, p.label, root, cx));
    }
    chips = chips.child(chip(KODE_CUSTOM, "Custom", root, cx));

    let mut deret = div().flex().flex_row().justify_between();
    for i in 0..BAND {
        deret = deret.child(slider(i, root, cx));
    }

    let sfx = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(judul_seksi(
            root.bi("Suara mekanik dek", "Deck mechanical SFX"),
            root.bi(
                "Klik kaset saat putar, lanjut, dan buka/tutup dek",
                "Cassette clicks on play, skip, and opening/closing the deck",
            )
            .to_string(),
        ))
        .child(saklar("audio-sfx", cfg.deck_sfx, root, cx, |this, cx| {
            this.toggle_deck_sfx(cx)
        }));

    div()
        .id("audio-backdrop")
        .absolute()
        .inset_0()
        .bg(gpui::rgba(0x00000088))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _w, cx| {
            if ev.pressed_button == Some(MouseButton::Left) {
                this.seret_eq(ev.position, cx);
            } else {
                this.lepas_eq();
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _, _w, cx| {
                this.lepas_eq();
                cx.stop_propagation();
            }),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|this, _, _w, _cx| this.lepas_eq()),
        )
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .id("audio-card")
                .w(px(560.0))
                .max_h_full()
                .overflow_y_scroll()
                .rounded(theme::r_panel())
                .flex()
                .flex_col()
                .bg(theme::panel_2())
                .border_1()
                .border_color(theme::line())
                .shadow_lg()
                .child(kepala)
                .child(
                    div()
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(normalisasi)
                        .child(ui::divider())
                        .child(kepala_eq)
                        .child(chips)
                        .child(deret)
                        .child(ui::divider())
                        .child(seksi_transisi(root, cx))
                        .child(ui::divider())
                        .child(sfx),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    #[test]
    fn posisi_rel_ke_db() {
        let b = Bounds::new(point(px(0.0), px(100.0)), size(px(28.0), px(144.0)));
        let di = |y: f32| db_di(b, point(px(5.0), px(y)));
        assert_eq!(di(100.0), Some(GAIN_MAKS_DB));
        assert_eq!(di(172.0), Some(0.0));
        assert_eq!(di(244.0), Some(-GAIN_MAKS_DB));
        assert_eq!(di(0.0), Some(GAIN_MAKS_DB));
        assert_eq!(db_di(Bounds::default(), point(px(0.0), px(0.0))), None);
        assert_eq!(teks_db(0.0), "0");
        assert_eq!(teks_db(-2.5), "-2.5");
    }
}
