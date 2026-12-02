//! Token warna UI native Kaset.
//!
//! Nilai diambil dari spesifikasi Tahap 0 (tema gelap):
//!
//! | Token   | Hex       | Pemakaian                        |
//! |---------|-----------|----------------------------------|
//! | `bg`    | `#0A0A0A` | latar jendela                    |
//! | `panel` | `#121212` | sidebar, kartu, player bar       |
//! | `line`  | `#262626` | garis 1px pemisah                |
//! | `accent`| `#F5D000` | sorotan, item aktif, angka       |
//! | `ink`   | `#EEEEE8` | teks utama                       |
//! | `muted` | `#9A9A94` | teks sekunder / label mono       |
//!
//! ## Catatan yang perlu keputusan pemilik proyek
//!
//! Palet di atas TIDAK identik dengan token `DESIGN-ENDFIELD.md` yang dipakai
//! aplikasi Tauri dan landing page:
//!
//! | Token  | GPUI (Tahap 0) | DESIGN-ENDFIELD |
//! |--------|----------------|-----------------|
//! | bg     | `#0A0A0A`      | `#0F1011`       |
//! | panel  | `#121212`      | `#171819`       |
//! | line   | `#262626`      | `rgba(238,238,232,0.14)` |
//! | accent | `#F5D000`      | `#FFE600`       |
//!
//! Perbedaan bg/panel/line sangat kecil dan sulit dilihat berdampingan, tapi
//! `#F5D000` vs `#FFE600` terlihat jelas kalau kedua UI disandingkan: yang satu
//! kuning sedikit kehijauan, yang lain kuning murni. Kalau UI native dimaksudkan
//! sebagai pengganti aplikasi Tauri, sebaiknya disatukan ke token
//! `DESIGN-ENDFIELD` supaya tidak ada dua identitas visual.
//!
//! Kedua-duanya tetap aman untuk kontras: di atas `#0A0A0A`, `#F5D000`
//! berkontras ~11:1 dan `#EEEEE8` ~18:1 — jauh di atas ambang WCAG AA.
//! Yang TIDAK boleh dilakukan (aturan yang sama dengan web): teks kuning di atas
//! permukaan terang. Tema ini gelap seluruhnya, jadi risikonya tidak ada.

use gpui::rgb;
use gpui::Hsla;

/// Konversi `u32` 0xRRGGBB ke `Hsla` sekali di awal.
///
/// Dibuat sebagai fungsi, bukan konstanta, karena `rgb()` GPUI mengembalikan
/// `Rgba` dan `Hsla::from` adalah konversi trait yang tidak bisa dipakai dalam
/// `const`. Nilainya tetap dihitung sekali saat init.
#[inline]
fn warna(hex: u32) -> Hsla {
    rgb(hex).into()
}

pub fn bg() -> Hsla {
    warna(0x0A0A0A)
}

pub fn panel() -> Hsla {
    warna(0x121212)
}

/// Panel sedikit lebih terang, untuk baris yang disorot/hover.
pub fn panel_2() -> Hsla {
    warna(0x1A1A1A)
}

pub fn line() -> Hsla {
    warna(0x262626)
}

/// Aksen kuning. Selalu dipasangkan dengan teks `#111111` (bukan putih) saat
/// dipakai sebagai isian: kuning + putih gagal WCAG AA (~1.2:1), kuning + ink
/// ~11:1. Aturan ini sama dengan aplikasi Tauri dan landing page.
pub fn accent() -> Hsla {
    warna(0xF5D000)
}

pub fn ink() -> Hsla {
    warna(0xEEEEE8)
}

pub fn muted() -> Hsla {
    warna(0x9A9A94)
}

/// Teks gelap di atas latar aksen kuning.
pub fn accent_ink() -> Hsla {
    warna(0x111111)
}
