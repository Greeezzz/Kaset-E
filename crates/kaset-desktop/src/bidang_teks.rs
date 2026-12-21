//! Isi field teks satu baris yang digambar sendiri, supaya mouse bisa menaruh
//! kursor dan memblok teks. Dipakai semua kolom teks Kaset.
//!
//! - klik = taruh kursor, drag = blok, `Shift`+klik = perluas blok
//! - klik dua kali = pilih kata, tiga kali = pilih semua
//! - teks yang lebih panjang dari field ikut bergeser mengikuti kursor
//!
//! Tombol keyboard tetap lewat `text_input::kunci` (lihat [`ketik`]).

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    canvas, fill, point, prelude::*, px, size, App, Bounds, ContentMask, DispatchPhase, Entity,
    HitboxBehavior, Keystroke, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    SharedString, TextRun, Window,
};

use crate::text_input::{self, Aksi, Caret};
use crate::{theme, Root};

/// State tampilan yang harus bertahan antar-frame.
#[derive(Default)]
pub struct Keadaan {
    /// Seberapa jauh teks sudah digeser ke kiri.
    geser: Cell<f32>,
    /// Tombol kiri sedang ditahan untuk memblok.
    seret: Cell<bool>,
}

/// Teks dan kursor milik field di `Root` (`None` bila field sudah tidak ada).
pub type Akses = fn(&mut Root) -> Option<(&mut String, &mut Caret)>;

/// Yang perlu dikerjakan pemanggil setelah satu tombol.
#[derive(Debug, PartialEq, Eq)]
pub enum Hasil {
    Lanjut,
    Kirim,
    Batal,
}

/// Terapkan satu tombol ke field, termasuk salin/potong/tempel.
pub fn ketik(
    teks: &mut String,
    caret: &mut Caret,
    ks: &Keystroke,
    maks: usize,
    cx: &mut App,
) -> Hasil {
    match text_input::kunci(teks, caret, ks, maks) {
        Aksi::Kirim => return Hasil::Kirim,
        Aksi::Batal => return Hasil::Batal,
        Aksi::Salin(t) | Aksi::Potong(t) => {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
        }
        Aksi::Tempel => {
            if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                text_input::sisip(teks, caret, t.trim(), maks);
            }
        }
        Aksi::Diam | Aksi::Berubah => {}
    }
    Hasil::Lanjut
}

/// Rentang "kata" di sekitar offset byte `pos`: huruf/angka, spasi, atau tanda
/// baca yang berderet.
fn kata_di(teks: &str, pos: usize) -> (usize, usize) {
    fn jenis(c: char) -> u8 {
        if c.is_alphanumeric() {
            0
        } else if c.is_whitespace() {
            1
        } else {
            2
        }
    }
    let pos = pos.min(teks.len());
    // Di ujung teks, ambil karakter terakhir.
    let Some((awal, ch)) = teks.char_indices().take_while(|(i, _)| *i <= pos).last() else {
        return (0, 0);
    };
    let j = jenis(ch);
    let mulai = teks
        .get(..awal)
        .unwrap_or("")
        .char_indices()
        .rev()
        .take_while(|(_, c)| jenis(*c) == j)
        .last()
        .map_or(awal, |(i, _)| i);
    let selesai = teks
        .get(awal..)
        .unwrap_or("")
        .char_indices()
        .find(|(_, c)| jenis(*c) != j)
        .map_or(teks.len(), |(i, _)| awal + i);
    (mulai, selesai)
}

/// Geseran baru supaya kursor tetap terlihat di field selebar `lebar`.
fn geser_baru(geser: f32, x_kursor: f32, lebar_teks: f32, lebar: f32) -> f32 {
    if !geser.is_finite() || !x_kursor.is_finite() || !lebar_teks.is_finite() || !lebar.is_finite()
    {
        return 0.0;
    }
    let mut g = geser;
    if x_kursor - g > lebar {
        g = x_kursor - lebar;
    }
    if x_kursor < g {
        g = x_kursor;
    }
    let maks = (lebar_teks - lebar).max(0.0);
    g.clamp(0.0, maks)
}

/// Elemen isi field. Font dan ukuran mengikuti gaya teks induknya. `aktif` =
/// field sedang menerima ketikan (kursor/blok digambar hanya saat aktif).
pub fn isi(
    entity: Entity<Root>,
    teks: &str,
    caret: Caret,
    aktif: bool,
    keadaan: Rc<Keadaan>,
    kosong: &'static str,
    akses: Akses,
) -> impl IntoElement {
    let teks = teks.to_string();
    let mut caret = caret;
    caret.koreksi(&teks);
    let ada_teks = !teks.is_empty();

    canvas(
        move |batas: Bounds<Pixels>, window: &mut Window, _cx: &mut App| {
            let gaya = window.text_style();
            let ukuran = gaya.font_size.to_pixels(window.rem_size());
            // `shape_line` menolak baris baru; penggantinya sama panjang (byte).
            let tampil = if ada_teks {
                teks.replace(['\n', '\r'], " ")
            } else {
                kosong.to_string()
            };
            let run = TextRun {
                len: tampil.len(),
                font: gaya.font(),
                color: if ada_teks {
                    theme::ink()
                } else {
                    theme::muted()
                },
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let baris =
                window
                    .text_system()
                    .shape_line(SharedString::from(tampil), ukuran, &[run], None);
            // Zona klik sedikit lebih luas dari teksnya: klik di bantalan kiri/kanan
            // atau di tepi atas/bawah kotak tetap menaruh kursor (di awal/akhir).
            let zona = Bounds::new(
                point(batas.left() - px(12.0), batas.top() - px(8.0)),
                size(batas.size.width + px(24.0), batas.size.height + px(16.0)),
            );
            let hitbox = window.insert_hitbox(zona, HitboxBehavior::Normal);
            (teks, baris, hitbox)
        },
        move |batas, (_teks, baris, hitbox), window, cx| {
            let x_dari = |i: usize| {
                if ada_teks {
                    f32::from(baris.x_for_index(i))
                } else {
                    0.0
                }
            };
            // Sisakan ruang untuk kursor di ujung kanan.
            let lebar = (f32::from(batas.size.width) - 2.0).max(0.0);
            let geser = if aktif {
                let lebar_teks = if ada_teks {
                    f32::from(baris.width)
                } else {
                    0.0
                };
                geser_baru(keadaan.geser.get(), x_dari(caret.head), lebar_teks, lebar)
            } else {
                0.0
            };
            keadaan.geser.set(geser);
            let asal = batas.left() - px(geser);

            window.with_content_mask(Some(ContentMask { bounds: batas }), |window| {
                if aktif && caret.seleksi() {
                    let (a, b) = caret.range();
                    let (xa, xb) = (x_dari(a), x_dari(b));
                    window.paint_quad(fill(
                        Bounds::new(
                            point(asal + px(xa), batas.top()),
                            size(px(xb - xa), batas.size.height),
                        ),
                        theme::accent_soft(),
                    ));
                }
                if let Err(e) = baris.paint(point(asal, batas.top()), batas.size.height, window, cx)
                {
                    tracing::warn!(error = %e, "gagal menggambar teks field");
                }
                if aktif && !caret.seleksi() {
                    window.paint_quad(fill(
                        Bounds::new(
                            point(asal + px(x_dari(caret.head)), batas.top() + px(1.0)),
                            size(px(1.5), batas.size.height - px(2.0)),
                        ),
                        theme::accent(),
                    ));
                }
            });

            // Offset byte teks di bawah pointer.
            let indeks = {
                let baris = baris.clone();
                move |x: Pixels| {
                    if ada_teks {
                        baris.closest_index_for_x(x - asal)
                    } else {
                        0
                    }
                }
            };

            window.on_mouse_event({
                let (indeks, entity, keadaan) = (indeks.clone(), entity.clone(), keadaan.clone());
                move |ev: &MouseDownEvent, fase, window, cx| {
                    if fase != DispatchPhase::Bubble
                        || ev.button != MouseButton::Left
                        || !hitbox.is_hovered(window)
                    {
                        return;
                    }
                    let pos = indeks(ev.position.x);
                    let (klik, shift) = (ev.click_count, ev.modifiers.shift);
                    keadaan.seret.set(klik == 1);
                    entity.update(cx, |root, cx| {
                        if let Some((isi, caret)) = akses(root) {
                            match klik {
                                0 | 1 if shift => caret.head = pos,
                                0 | 1 => caret.pindah(pos),
                                2 => {
                                    let (a, b) = kata_di(isi, pos.min(isi.len()));
                                    caret.anchor = a;
                                    caret.head = b;
                                }
                                _ => caret.pilih_semua(isi),
                            }
                            caret.koreksi(isi);
                        }
                        cx.notify();
                    });
                }
            });

            window.on_mouse_event({
                let (entity, keadaan) = (entity.clone(), keadaan.clone());
                move |ev: &MouseMoveEvent, fase, _window, cx| {
                    if fase != DispatchPhase::Bubble || !keadaan.seret.get() {
                        return;
                    }
                    // Tombol sudah dilepas di luar jendela.
                    if ev.pressed_button != Some(MouseButton::Left) {
                        keadaan.seret.set(false);
                        return;
                    }
                    let pos = indeks(ev.position.x);
                    entity.update(cx, |root, cx| {
                        if let Some((isi, caret)) = akses(root) {
                            caret.head = pos;
                            caret.koreksi(isi);
                        }
                        cx.notify();
                    });
                }
            });

            window.on_mouse_event(move |_: &MouseUpEvent, fase, _window, _cx| {
                if fase == DispatchPhase::Bubble {
                    keadaan.seret.set(false);
                }
            });
        },
    )
    .flex_1()
    .min_w(px(0.0))
    .h(px(18.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn klik_ganda_memilih_satu_kata() {
        let t = "Hati-Hati di Jalan";
        assert_eq!(kata_di(t, 1), (0, 4));
        assert_eq!(kata_di(t, 4), (4, 5));
        assert_eq!(kata_di(t, 9), (9, 10));
        assert_eq!(kata_di(t, 10), (10, 12));
        assert_eq!(kata_di(t, 12), (12, 13));
        assert_eq!(kata_di(t, t.len()), (13, t.len()));
        assert_eq!(kata_di("", 0), (0, 0));
    }

    #[test]
    fn klik_ganda_aman_untuk_huruf_multibyte() {
        let t = "夜に 駆ける";
        let (a, b) = kata_di(t, 3);
        assert_eq!(&t[a..b], "夜に");
    }

    #[test]
    fn geseran_mengikuti_kursor() {
        // Muat: tidak digeser.
        assert_eq!(geser_baru(0.0, 80.0, 90.0, 100.0), 0.0);
        // Kursor lewat tepi kanan.
        assert_eq!(geser_baru(0.0, 250.0, 300.0, 100.0), 150.0);
        // Masih terlihat: diam.
        assert_eq!(geser_baru(150.0, 200.0, 300.0, 100.0), 150.0);
        // Balik ke kiri.
        assert_eq!(geser_baru(150.0, 40.0, 300.0, 100.0), 40.0);
        // Teks memendek: tidak menyisakan ruang kosong.
        assert_eq!(geser_baru(150.0, 120.0, 120.0, 100.0), 20.0);
    }
}
