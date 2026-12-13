//! Input teks universal untuk seluruh field Kaset Desktop.
//!
//! GPUI 0.2.x tidak punya widget teks bawaan, jadi setiap field sebelumnya
//! hanya `String` + `pop()` — tanpa caret, seleksi, atau clipboard. Modul ini
//! menyimpan satu `Caret` (posisi byte + anchor seleksi) dan menyediakan:
//!
//! - `Ctrl+A` pilih semua, `Ctrl+C`/`Ctrl+X` salin/potong, `Ctrl+V` tempel
//! - `Backspace`/`Delete` menghapus seleksi atau satu karakter di sisi caret
//! - `Home`/`End`, panah kiri/kanan, `Shift` + panah untuk memperluas seleksi
//! - `tampilan()` menggambar teks + highlight seleksi + caret vertikal
//!
//! Semua batas dihitung pada boundary `char` UTF-8 sehingga teks Indonesia
//! (dan emoji) tidak pernah memotong karakter di tengah.

use gpui::{div, prelude::*, px, Div, Keystroke, SharedString};

use crate::theme;

/// Posisi caret dan anchor seleksi (offset byte di dalam `String`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caret {
    pub head: usize,
    pub anchor: usize,
}

impl Caret {
    pub fn di_akhir(text: &str) -> Self {
        let n = text.len();
        Self { head: n, anchor: n }
    }

    pub fn seleksi(&self) -> bool {
        self.head != self.anchor
    }

    /// Rentang seleksi terurut (mulai, selesai).
    pub fn range(&self) -> (usize, usize) {
        if self.head <= self.anchor {
            (self.head, self.anchor)
        } else {
            (self.anchor, self.head)
        }
    }

    pub fn pindah(&mut self, pos: usize) {
        self.head = pos;
        self.anchor = pos;
    }

    pub fn pilih_semua(&mut self, text: &str) {
        self.anchor = 0;
        self.head = text.len();
    }

    /// Pertahankan caret valid setelah teks diganti dari luar (mis. muat ulang).
    pub fn koreksi(&mut self, text: &str) {
        let n = text.len();
        if self.head > n || !text.is_char_boundary(self.head) {
            self.head = sebelum(text, n.min(text.len()));
        }
        if self.anchor > n || !text.is_char_boundary(self.anchor) {
            self.anchor = self.head;
        }
    }
}

/// Hasil satu penekanan tombol. Pemanggil yang menyentuh clipboard (karena
/// butuh `Window`/`App`), bukan modul ini.
pub enum Aksi {
    Diam,
    Berubah,
    Kirim,
    Batal,
    Salin(String),
    Potong(String),
    Tempel,
}

fn sebelum(text: &str, pos: usize) -> usize {
    let mut i = pos.min(text.len());
    while i > 0 && !text.is_char_boundary(i) {
        i -= 1;
    }
    if i == pos {
        let mut j = pos.min(text.len());
        if j == 0 {
            return 0;
        }
        j -= 1;
        while j > 0 && !text.is_char_boundary(j) {
            j -= 1;
        }
        return j;
    }
    i
}

fn sesudah(text: &str, pos: usize) -> usize {
    let mut i = (pos + 1).min(text.len());
    while i < text.len() && !text.is_char_boundary(i) {
        i += 1;
    }
    i
}

fn hapus_seleksi(text: &mut String, caret: &mut Caret) -> bool {
    if !caret.seleksi() {
        return false;
    }
    let (a, b) = caret.range();
    text.replace_range(a..b, "");
    caret.pindah(a);
    true
}

/// Sisipkan teks di caret, menimpa seleksi lebih dulu.
pub fn sisip(text: &mut String, caret: &mut Caret, masuk: &str, maks: usize) {
    hapus_seleksi(text, caret);
    for ch in masuk.chars().filter(|c| !c.is_control()) {
        if text.chars().count() >= maks {
            break;
        }
        let pos = caret.head.min(text.len());
        text.insert(pos, ch);
        caret.pindah(pos + ch.len_utf8());
    }
}

/// Tangani satu `Keystroke` untuk field satu baris. `maks` = batas karakter.
pub fn kunci(text: &mut String, caret: &mut Caret, ks: &Keystroke, maks: usize) -> Aksi {
    caret.koreksi(text);
    let ctrl = ks.modifiers.control || ks.modifiers.platform;

    if ctrl {
        match ks.key.to_ascii_lowercase().as_str() {
            "a" => {
                caret.pilih_semua(text);
                return Aksi::Berubah;
            }
            "c" => {
                if caret.seleksi() {
                    let (a, b) = caret.range();
                    return Aksi::Salin(text[a..b].to_string());
                }
                return Aksi::Diam;
            }
            "x" => {
                if caret.seleksi() {
                    let (a, b) = caret.range();
                    let isi = text[a..b].to_string();
                    hapus_seleksi(text, caret);
                    return Aksi::Potong(isi);
                }
                return Aksi::Diam;
            }
            "v" => return Aksi::Tempel,
            _ => return Aksi::Diam,
        }
    }

    match ks.key.as_str() {
        "enter" | "return" => Aksi::Kirim,
        "escape" => Aksi::Batal,
        "tab" => Aksi::Diam,
        "backspace" => {
            if hapus_seleksi(text, caret) {
                Aksi::Berubah
            } else if caret.head > 0 {
                let a = sebelum(text, caret.head);
                text.replace_range(a..caret.head, "");
                caret.pindah(a);
                Aksi::Berubah
            } else {
                Aksi::Diam
            }
        }
        "delete" => {
            if hapus_seleksi(text, caret) {
                Aksi::Berubah
            } else if caret.head < text.len() {
                let b = sesudah(text, caret.head);
                text.replace_range(caret.head..b, "");
                Aksi::Berubah
            } else {
                Aksi::Diam
            }
        }
        "home" => {
            caret.head = 0;
            if !ks.modifiers.shift {
                caret.anchor = 0;
            }
            Aksi::Berubah
        }
        "end" => {
            caret.head = text.len();
            if !ks.modifiers.shift {
                caret.anchor = text.len();
            }
            Aksi::Berubah
        }
        "left" => {
            let pos = sebelum(text, caret.head);
            caret.head = pos;
            if !ks.modifiers.shift {
                caret.anchor = pos;
            }
            Aksi::Berubah
        }
        "right" => {
            let pos = sesudah(text, caret.head);
            caret.head = pos;
            if !ks.modifiers.shift {
                caret.anchor = pos;
            }
            Aksi::Berubah
        }
        "up" => {
            caret.head = 0;
            if !ks.modifiers.shift {
                caret.anchor = 0;
            }
            Aksi::Berubah
        }
        "down" => {
            caret.head = text.len();
            if !ks.modifiers.shift {
                caret.anchor = text.len();
            }
            Aksi::Berubah
        }
        _ => {
            if ks.modifiers.alt {
                return Aksi::Diam;
            }
            let masuk = match ks.key_char.as_deref() {
                Some(c) if !c.is_empty() => Some(c.to_string()),
                _ if ks.key == "space" => Some(" ".to_string()),
                _ if ks.key.chars().count() == 1
                    && ks.key.chars().all(|c| c.is_ascii_graphic()) =>
                {
                    Some(ks.key.clone())
                }
                _ => None,
            };
            match masuk {
                Some(s) => {
                    sisip(text, caret, &s, maks);
                    Aksi::Berubah
                }
                None => Aksi::Diam,
            }
        }
    }
}

/// Isi field: teks + highlight seleksi + caret (saat fokus).
///
/// Dipisah menjadi tiga span supaya highlight hanya menutup bagian yang
/// terseleksi, sama seperti seleksi teks native. Placeholder dipakai saat teks
/// kosong (tanpa caret kalau tidak fokus).
pub fn tampilan(text: &str, caret: &Caret, fokus: bool, kosong: &str) -> Vec<Div> {
    let warna = if text.is_empty() {
        // Placeholder tetap butuh 4.5:1 → `muted`, bukan `dim`.
        theme::muted()
    } else {
        theme::ink()
    };

    if text.is_empty() {
        let mut parts = Vec::new();
        if fokus {
            parts.push(caret_bar());
        }
        parts.push(
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_color(warna)
                .child(SharedString::from(kosong.to_string())),
        );
        return parts;
    }

    let mut parts = Vec::new();

    if caret.seleksi() {
        let (a, b) = caret.range();
        let (a, b) = (a.min(text.len()), b.min(text.len()));
        if a > 0 {
            parts.push(teks(&text[..a], warna));
        }
        parts.push(
            div()
                .flex_none()
                .whitespace_nowrap()
                .bg(theme::accent_soft())
                .text_color(theme::ink())
                .child(SharedString::from(text[a..b].to_string())),
        );
        if b < text.len() {
            parts.push(teks(&text[b..], warna));
        }
        return parts;
    }

    let pos = caret.head.min(text.len());
    let pos = if text.is_char_boundary(pos) {
        pos
    } else {
        sebelum(text, pos)
    };
    if pos > 0 {
        parts.push(teks(&text[..pos], warna));
    }
    if fokus {
        parts.push(caret_bar());
    }
    if pos < text.len() {
        parts.push(teks(&text[pos..], warna));
    }
    parts
}

fn teks(isi: &str, warna: gpui::Hsla) -> Div {
    div()
        .flex_none()
        .whitespace_nowrap()
        .text_color(warna)
        .child(SharedString::from(isi.to_string()))
}

fn caret_bar() -> Div {
    div()
        .flex_none()
        .w(px(1.5))
        .h(px(15.0))
        .my_auto()
        .bg(theme::accent())
}
