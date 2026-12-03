//! Token visual runtime Kaset (Tahap 5A, arah `DESIGN-ENDFIELD`).
//!
//! Dua tema dengan nilai identik `src/styles/tokens.css`:
//! - `Mode::Dark`  = "Terminal Malam" (default)
//! - `Mode::Light` = "Terminal Kertas"
//!
//! Warna disimpan di `Theme` (struct biasa), mode aktif di `AtomicU8` supaya
//! tombol tema mengganti seluruh UI tanpa restart dan tanpa meneruskan
//! `&Theme` ke setiap fungsi render. Accessor lama (`theme::bg()`,
//! `accent()`, …) tetap ada sebagai pembungkus tipis agar diff kecil.
//!
//! ## Font
//!
//! Repo hanya menyimpan font versi web (`.woff2` di `dist/assets`). DirectWrite
//! di Windows butuh `.ttf`/`.otf`, jadi `register_fonts` memindai `public/fonts`
//! dan `assets/fonts` saat startup: kalau file ttf/otf ditaruh di sana, font
//! ikut terdaftar tanpa perubahan kode; kalau tidak ada, UI memakai font sistem
//! yang bersih (Segoe UI / Consolas) dan tidak gagal compile.

use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use gpui::{rgb, rgba, App, Hsla};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Dark => "GELAP",
            Mode::Light => "TERANG",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Mode::Dark => Mode::Light,
            Mode::Light => Mode::Dark,
        }
    }
}

/// Token warna satu tema. Semua permukaan UI mengambil warna dari sini.
#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: Hsla,
    pub panel: Hsla,
    pub panel_2: Hsla,
    pub ink: Hsla,
    pub ink_muted: Hsla,
    pub line: Hsla,
    pub line_strong: Hsla,
    pub accent: Hsla,
    pub accent_ink: Hsla,
    /// Warna teks/ikon aksen di atas permukaan netral (`bg`/`panel`/`panel_2`).
    /// Dark: kuning. Light: hitam pekat — kuning `accent` tidak terbaca di kertas.
    pub accent_text: Hsla,
    /// Ikon hati favorit aktif (di Light dibedakan merah agar beda dari `♡`).
    pub heart: Hsla,
    pub danger: Hsla,
    pub ok: Hsla,
    pub seg_fill: Hsla,
    pub seg_empty: Hsla,
}

fn warna(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// `0xRRGGBBAA` — dipakai untuk `line`/`seg_empty` yang butuh alpha.
fn warna_a(hex: u32) -> Hsla {
    rgba(hex).into()
}

fn tema_gelap() -> Theme {
    Theme {
        bg: warna(0x0F1011),
        panel: warna(0x171819),
        panel_2: warna(0x212325),
        ink: warna(0xEEEEE8),
        ink_muted: warna(0x9A9A94),
        line: warna_a(0xEEEEE829),
        line_strong: warna(0xEEEEE8),
        accent: warna(0xFFE600),
        accent_ink: warna(0x111111),
        accent_text: warna(0xFFE600),
        heart: warna(0xFFE600),
        danger: warna(0xFF5C52),
        ok: warna(0x4CC27A),
        seg_fill: warna(0xFFE600),
        seg_empty: warna_a(0xEEEEE829),
    }
}

fn tema_terang() -> Theme {
    Theme {
        bg: warna(0xE8E8E2),
        panel: warna(0xF4F4EF),
        panel_2: warna(0xDADAD3),
        ink: warna(0x111111),
        ink_muted: warna(0x55554F),
        line: warna_a(0x11111124),
        line_strong: warna(0x111111),
        accent: warna(0xFFE600),
        accent_ink: warna(0x111111),
        accent_text: warna(0x111111),
        heart: warna(0xD93829),
        danger: warna(0xE5372E),
        ok: warna(0x2F8F4E),
        seg_fill: warna(0x111111),
        seg_empty: warna_a(0x11111124),
    }
}

static MODE: AtomicU8 = AtomicU8::new(0);

pub fn mode() -> Mode {
    if MODE.load(Ordering::Relaxed) == 1 {
        Mode::Light
    } else {
        Mode::Dark
    }
}

pub fn set_mode(m: Mode) {
    MODE.store(
        match m {
            Mode::Dark => 0,
            Mode::Light => 1,
        },
        Ordering::Relaxed,
    );
}

pub fn toggle_mode() -> Mode {
    let next = mode().toggle();
    set_mode(next);
    next
}

/// Tema aktif. `Theme` adalah `Copy` berisi `Hsla`, jadi aman dipanggil per
/// frame; nilainya dibangun sekali per mode.
pub fn current() -> Theme {
    static GELAP: OnceLock<Theme> = OnceLock::new();
    static TERANG: OnceLock<Theme> = OnceLock::new();
    match mode() {
        Mode::Dark => *GELAP.get_or_init(tema_gelap),
        Mode::Light => *TERANG.get_or_init(tema_terang),
    }
}

// ---------- Accessor lama (dipertahankan agar diff kecil) ----------
pub fn bg() -> Hsla {
    current().bg
}
pub fn panel() -> Hsla {
    current().panel
}
pub fn panel_2() -> Hsla {
    current().panel_2
}
pub fn line() -> Hsla {
    current().line
}
pub fn line_strong() -> Hsla {
    current().line_strong
}
pub fn accent() -> Hsla {
    current().accent
}
pub fn ink() -> Hsla {
    current().ink
}
pub fn muted() -> Hsla {
    current().ink_muted
}
pub fn accent_ink() -> Hsla {
    current().accent_ink
}
/// Teks/ikon aksen di atas permukaan netral. Lihat catatan di `Theme`.
pub fn accent_text() -> Hsla {
    current().accent_text
}
pub fn heart() -> Hsla {
    current().heart
}
/// Latar tab aktif: Light = pill kuning penuh, Dark = transparan (teks kuning).
pub fn tab_active_bg() -> Hsla {
    match mode() {
        Mode::Dark => current().panel,
        Mode::Light => current().accent,
    }
}
pub fn tab_active_text() -> Hsla {
    match mode() {
        Mode::Dark => current().accent,
        Mode::Light => current().accent_ink,
    }
}
pub fn danger() -> Hsla {
    current().danger
}
pub fn ok() -> Hsla {
    current().ok
}
pub fn seg_fill() -> Hsla {
    current().seg_fill
}
/// Latar panel LCD monokrom kaset (Endfield: gelap pekat di kedua tema).
pub fn lcd_bg() -> Hsla {
    match mode() {
        Mode::Dark => gpui::rgb(0x0A0B0C).into(),
        Mode::Light => gpui::rgb(0x141517).into(),
    }
}

/// Teks di atas `lcd_bg`: hijau fosfor redup, kontras di dua tema.
pub fn lcd_ink() -> Hsla {
    gpui::rgb(0xB9E36B).into()
}

pub fn seg_empty() -> Hsla {
    current().seg_empty
}

// ---------- Font ----------
pub fn font_display() -> &'static str {
    if fonts_registered() {
        "Barlow Condensed"
    } else {
        "Segoe UI Semibold"
    }
}

pub fn font_body() -> &'static str {
    if fonts_registered() {
        "IBM Plex Sans"
    } else {
        "Segoe UI"
    }
}

pub fn font_mono() -> &'static str {
    if fonts_registered() {
        "IBM Plex Mono"
    } else {
        "Consolas"
    }
}

static FONTS_OK: AtomicU8 = AtomicU8::new(0);

pub fn fonts_registered() -> bool {
    FONTS_OK.load(Ordering::Relaxed) == 1
}

/// Daftarkan font self-host bila ada di disk (`public/fonts`, `assets/fonts`).
/// `.woff2` dilewati karena DirectWrite butuh ttf/otf.
pub fn register_fonts(cx: &mut App) {
    let mut kandidat: Vec<Vec<u8>> = Vec::new();
    for dir in [
        "public/fonts",
        "assets/fonts",
        "crates/kaset-desktop/assets/fonts",
    ] {
        let Ok(entries) = std::fs::read_dir(Path::new(dir)) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase());
            if !matches!(ext.as_deref(), Some("ttf" | "otf")) {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&p) {
                kandidat.push(bytes);
            }
        }
    }

    if kandidat.is_empty() {
        tracing::info!("font self-host ttf/otf tidak ada; memakai font sistem");
        return;
    }

    let jumlah = kandidat.len();
    let fonts = kandidat.into_iter().map(std::borrow::Cow::Owned).collect();
    match cx.text_system().add_fonts(fonts) {
        Ok(()) => {
            FONTS_OK.store(1, Ordering::Relaxed);
            tracing::info!(jumlah, "font self-host terdaftar");
        }
        Err(e) => tracing::warn!(error = %e, "gagal mendaftarkan font self-host"),
    }
}
