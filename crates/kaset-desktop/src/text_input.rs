//! Input teks universal untuk seluruh field Kaset Desktop.
//!
//! GPUI 0.2.x tidak punya widget teks bawaan, jadi setiap field sebelumnya
//! hanya `String` + `pop()` — tanpa caret, seleksi, atau clipboard. Modul ini
//! menyimpan satu `Caret` (posisi byte + anchor seleksi) dan menyediakan:
//!
//! - `Ctrl+A` pilih semua, `Ctrl+C`/`Ctrl+X` salin/potong, `Ctrl+V` tempel
//! - `Backspace`/`Delete` menghapus seleksi atau satu karakter di sisi caret
//! - `Home`/`End`, panah kiri/kanan, `Shift` + panah untuk memperluas seleksi
//! - tampilan (teks, blok seleksi, caret) digambar `bidang_teks::isi`, yang juga
//!   membaca klik dan drag mouse
//!
//! Semua batas dihitung pada boundary `char` UTF-8 sehingga teks Indonesia
//! (dan emoji) tidak pernah memotong karakter di tengah.

use gpui::Keystroke;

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
        self.head = clamp_char_boundary(text, self.head);
        self.anchor = clamp_char_boundary(text, self.anchor);
    }
}

/// Jepit offset byte ke `0..=text.len()` dan mundurkan hingga tepat di batas
/// karakter UTF-8 yang valid. Tidak pernah panic untuk string kosong, emoji
/// 4-byte, CJK, atau offset stale.
pub(crate) fn clamp_char_boundary(text: &str, pos: usize) -> usize {
    let mut i = pos.min(text.len());
    while i > 0 && !text.is_char_boundary(i) {
        i -= 1;
    }
    i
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
    caret.koreksi(text);
    if !caret.seleksi() {
        return false;
    }
    let (a, b) = caret.range();
    if a < b && b <= text.len() && text.is_char_boundary(a) && text.is_char_boundary(b) {
        text.replace_range(a..b, "");
    }
    caret.pindah(clamp_char_boundary(text, a));
    true
}

/// Sisipkan teks di caret, menimpa seleksi lebih dulu.
pub fn sisip(text: &mut String, caret: &mut Caret, masuk: &str, maks: usize) {
    caret.koreksi(text);
    hapus_seleksi(text, caret);
    for ch in masuk.chars().filter(|c| !c.is_control()) {
        if text.chars().count() >= maks {
            break;
        }
        let pos = clamp_char_boundary(text, caret.head);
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
                    if let Some(slice) = text.get(a..b) {
                        return Aksi::Salin(slice.to_string());
                    }
                }
                return Aksi::Diam;
            }
            "x" => {
                if caret.seleksi() {
                    let (a, b) = caret.range();
                    if let Some(slice) = text.get(a..b) {
                        let isi = slice.to_string();
                        hapus_seleksi(text, caret);
                        return Aksi::Potong(isi);
                    }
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
                let head = clamp_char_boundary(text, caret.head);
                let a = sebelum(text, head);
                if a < head && text.is_char_boundary(a) && text.is_char_boundary(head) {
                    text.replace_range(a..head, "");
                }
                caret.pindah(clamp_char_boundary(text, a));
                Aksi::Berubah
            } else {
                Aksi::Diam
            }
        }
        "delete" => {
            if hapus_seleksi(text, caret) {
                Aksi::Berubah
            } else if caret.head < text.len() {
                let head = clamp_char_boundary(text, caret.head);
                let b = sesudah(text, head);
                if head < b
                    && b <= text.len()
                    && text.is_char_boundary(head)
                    && text.is_char_boundary(b)
                {
                    text.replace_range(head..b, "");
                }
                caret.koreksi(text);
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
                Some(c) if !c.is_empty() => {
                    #[cfg(target_os = "windows")]
                    {
                        Some(terapkan_case_alfabet(
                            c,
                            ks.modifiers.shift,
                            caps_lock_aktif(),
                        ))
                    }
                    #[cfg(not(target_os = "windows"))]
                    {
                        Some(c.to_string())
                    }
                }
                _ if ks.key == "space" => Some(" ".to_string()),
                _ if ks.key.chars().count() == 1
                    && ks.key.chars().all(|c| c.is_ascii_graphic()) =>
                {
                    Some(terapkan_case_alfabet(
                        &ks.key,
                        ks.modifiers.shift,
                        caps_lock_aktif(),
                    ))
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

/// Baca status toggle Caps Lock langsung dari Win32 (`VK_CAPITAL`) karena
/// `gpui-0.2.2` di Windows tidak selalu meneruskan Caps Lock ke `Keystroke::key_char`.
#[cfg(target_os = "windows")]
fn caps_lock_aktif() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL};
    // Bit terendah (0x0001) menandakan status toggle Caps Lock sedang ON.
    unsafe { (GetKeyState(VK_CAPITAL as i32) & 1) != 0 }
}

#[cfg(not(target_os = "windows"))]
fn caps_lock_aktif() -> bool {
    false
}

/// Terapkan aturan kapitalisasi standar OS (`shift XOR caps_lock`) khusus untuk
/// huruf alfabet ASCII, sambil membiarkan angka, simbol, spasi, dan karakter lain utuh.
fn terapkan_case_alfabet(s: &str, shift: bool, caps_lock: bool) -> String {
    let kapital = shift ^ caps_lock;
    s.chars()
        .map(|c| {
            if c.is_ascii_alphabetic() {
                if kapital {
                    c.to_ascii_uppercase()
                } else {
                    c.to_ascii_lowercase()
                }
            } else {
                c
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::terapkan_case_alfabet;

    #[test]
    fn kombinasi_shift_dan_caps_lock_pada_huruf() {
        // Shift OFF, Caps OFF -> huruf kecil
        assert_eq!(terapkan_case_alfabet("a", false, false), "a");
        assert_eq!(terapkan_case_alfabet("A", false, false), "a");
        // Shift ON, Caps OFF -> huruf kapital
        assert_eq!(terapkan_case_alfabet("a", true, false), "A");
        assert_eq!(terapkan_case_alfabet("A", true, false), "A");
        // Shift OFF, Caps ON -> huruf kapital
        assert_eq!(terapkan_case_alfabet("a", false, true), "A");
        assert_eq!(terapkan_case_alfabet("z", false, true), "Z");
        // Shift ON, Caps ON -> kembali huruf kecil
        assert_eq!(terapkan_case_alfabet("A", true, true), "a");
        assert_eq!(terapkan_case_alfabet("a", true, true), "a");
    }

    #[test]
    fn angka_dan_simbol_tidak_diubah_caps_lock() {
        assert_eq!(terapkan_case_alfabet("1", false, true), "1");
        assert_eq!(terapkan_case_alfabet("!", true, true), "!");
        assert_eq!(terapkan_case_alfabet("!", true, false), "!");
        assert_eq!(terapkan_case_alfabet("@#_-", false, true), "@#_-");
        assert_eq!(terapkan_case_alfabet(" ", false, true), " ");
    }

    #[test]
    fn input_cepat_multibyte_emoji_cjk_arab_dan_caret_stale_tidak_panic() {
        use super::{clamp_char_boundary, kunci, sisip, Aksi, Caret};

        let mut text = String::from("🎵夜に駆ける مرحبا 🤓");
        // Caret stale di tengah byte emoji 4-byte & melewati panjang string.
        let mut caret = Caret {
            head: 2,
            anchor: 999,
        };
        caret.koreksi(&text);
        assert!(text.is_char_boundary(caret.head));
        assert!(text.is_char_boundary(caret.anchor));

        // Paste dengan caret stale tidak boleh panic.
        caret = Caret { head: 3, anchor: 1 };
        sisip(&mut text, &mut caret, "🔥✨", 160);
        assert!(text.is_char_boundary(caret.head));
        assert!(text.contains("🔥✨"));

        // Clear teks dari luar tanpa mereset caret, lalu sisip / backspace / delete / Ctrl+C.
        text.clear();
        sisip(&mut text, &mut caret, "Halo 😈", 160);
        assert_eq!(text, "Halo 😈");

        let ks_bs = gpui::Keystroke {
            key: "backspace".into(),
            ..Default::default()
        };
        assert!(matches!(
            kunci(&mut text, &mut caret, &ks_bs, 160),
            Aksi::Berubah
        ));
        assert_eq!(text, "Halo ");

        let ks_copy = gpui::Keystroke {
            modifiers: gpui::Modifiers {
                control: true,
                ..Default::default()
            },
            key: "c".into(),
            ..Default::default()
        };
        caret = Caret {
            head: 99,
            anchor: 1,
        };
        let aksi = kunci(&mut text, &mut caret, &ks_copy, 160);
        assert!(matches!(aksi, Aksi::Salin(s) if s == "alo "));
        assert_eq!(clamp_char_boundary("🎵", 2), 0);
        assert_eq!(clamp_char_boundary("🎵", 4), 4);
    }
}
