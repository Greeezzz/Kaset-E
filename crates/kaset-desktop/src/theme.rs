//! Token visual runtime Kaset Desktop (Clean Modern — Dark & Kertas).
//!
//! Dua tema yang seluruh pasangan teksnya telah diverifikasi WCAG 2.2 AA
//! (>= 4.5:1 teks normal, >= 3:1 teks besar & cincin fokus):
//! - `Mode::Dark`  = "Clean Dark" (default)
//! - `Mode::Light` = "Kertas Clean"
//!
//! Warna disimpan di `Theme` (struct `Copy`), mode aktif di `AtomicU8` supaya
//! tombol tema mengganti seluruh UI tanpa restart dan tanpa meneruskan
//! `&Theme` ke setiap fungsi render.
//!
//! ## Font
//!
//! Font Clean Modern (`Plus Jakarta Sans`, `Inter`, serta `IBM Plex Mono` untuk
//! angka tabular dan `IBM Plex Sans` sebagai cadangan) ditanam langsung di
//! binary (`include_bytes!`). DirectWrite menangani fallback aksara CJK dan
//! Emoji ke font sistem secara otomatis saat glyph tidak tersedia di font utama.

use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};

use gpui::{px, rgb, rgba, App, Hsla, Pixels};

/// Warna aksen bawaan Kaset (kuning khas).
pub const DEFAULT_ACCENT_RGB: u32 = 0xF2C900;

/// Mode sumber warna aksen antarmuka.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AccentMode {
    #[default]
    Default,
    Event,
    Custom,
}

impl AccentMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Event => "event",
            Self::Custom => "custom",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "event" | "seasonal" => Self::Event,
            "custom" => Self::Custom,
            _ => Self::Default,
        }
    }
}

/// Palet pilihan cepat (preset) untuk mode Custom.
pub const ACCENT_PRESETS: &[(&str, u32)] = &[
    ("Kaset", 0xF2C900),
    ("Winter", 0x7DD3FC),
    ("Emerald", 0x10B981),
    ("Sakura", 0xF472B6),
    ("Violet", 0xA78BFA),
    ("Coral", 0xFB7185),
    ("Sunset", 0xF59E0B),
    ("Cyan", 0x22D3EE),
];

/// Parse `#RRGGBB` atau `RRGGBB` menjadi `0x00RRGGBB`.
pub fn parse_hex_rgb(raw: &str) -> Option<u32> {
    let s = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(s, 16).ok()
}

pub fn format_hex_rgb(c: u32) -> String {
    format!("#{:06X}", c & 0x00FF_FFFF)
}

/// Konversi HSV (`h`: 0..360, `s`: 0..1, `v`: 0..1) ke `0x00RRGGBB`.
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> u32 {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let r = ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let g = ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let b = ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    (r << 16) | (g << 8) | b
}

/// Konversi `0x00RRGGBB` ke HSV (`h`: 0..360, `s`: 0..1, `v`: 0..1).
pub fn rgb_to_hsv(rgb_val: u32) -> (f32, f32, f32) {
    let r = ((rgb_val >> 16) & 0xFF) as f32 / 255.0;
    let g = ((rgb_val >> 8) & 0xFF) as f32 / 255.0;
    let b = (rgb_val & 0xFF) as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if (max - r).abs() < 1e-6 {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if (max - g).abs() < 1e-6 {
        60.0 * (((b - r) / d) + 2.0)
    } else {
        60.0 * (((r - g) / d) + 4.0)
    };
    let s = if max < 1e-6 { 0.0 } else { d / max };
    (h, s, max)
}

fn srgb_lin(c: u8) -> f32 {
    let x = c as f32 / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

/// Luminansi relatif WCAG (0.0..=1.0).
fn luminansi(rgb_val: u32) -> f32 {
    let r = srgb_lin(((rgb_val >> 16) & 0xFF) as u8);
    let g = srgb_lin(((rgb_val >> 8) & 0xFF) as u8);
    let b = srgb_lin((rgb_val & 0xFF) as u8);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn kontras(a: u32, b: u32) -> f32 {
    let la = luminansi(a);
    let lb = luminansi(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Geser kecerahan warna aksen hingga rasio kontras terhadap `latar` >= 4.5 (WCAG AA).
fn aksen_teks_aman(accent_rgb: u32, latar: u32, gelap: bool) -> u32 {
    if kontras(accent_rgb, latar) >= 4.5 {
        return accent_rgb;
    }
    let (h, s, mut v) = rgb_to_hsv(accent_rgb);
    let mut s_adj = s;
    for _ in 0..24 {
        if gelap {
            v = (v + 0.05).min(1.0);
            if v >= 0.99 {
                s_adj = (s_adj - 0.06).max(0.15);
            }
        } else {
            v = (v - 0.05).max(0.12);
            s_adj = (s_adj + 0.03).min(1.0);
        }
        let cand = hsv_to_rgb(h, s_adj, v);
        if kontras(cand, latar) >= 4.5 {
            return cand;
        }
    }
    if gelap {
        0xF4F5F8
    } else {
        0x14161A
    }
}

/// Pilih teks gelap atau terang di atas tombol berisi `accent_rgb`.
fn aksen_ink_aman(accent_rgb: u32) -> u32 {
    if kontras(accent_rgb, 0x121317) >= kontras(accent_rgb, 0xF4F5F8) {
        0x121317
    } else {
        0xF4F5F8
    }
}

fn with_alpha(rgb_val: u32, alpha: u8) -> u32 {
    ((rgb_val & 0x00FF_FFFF) << 8) | (alpha as u32)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

impl Mode {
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
    /// Kanvas terluar di belakang panel-panel melayang.
    pub canvas: Hsla,
    pub bg: Hsla,
    pub panel: Hsla,
    pub panel_2: Hsla,
    pub panel_3: Hsla,
    pub ink: Hsla,
    pub ink_muted: Hsla,
    pub ink_dim: Hsla,
    pub line: Hsla,
    pub line_strong: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    pub accent_ink: Hsla,
    /// Warna teks/ikon aksen di atas permukaan netral (`bg`/`panel`/`panel_2`).
    /// Dark: kuning `#F2C900`. Light: amber gelap `#7A5C00` agar terbaca di kertas.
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

/// `0xRRGGBBAA` — dipakai untuk token transparan (`line`, `accent_soft`, `seg_empty`).
fn warna_a(hex: u32) -> Hsla {
    rgba(hex).into()
}

fn tema_gelap(accent_rgb: u32, ui_opacity: f32) -> Theme {
    let aksen_txt = if accent_rgb == DEFAULT_ACCENT_RGB {
        DEFAULT_ACCENT_RGB
    } else {
        aksen_teks_aman(accent_rgb, 0x14161C, true)
    };
    let aksen_ink = aksen_ink_aman(accent_rgb);
    let op = ui_opacity.clamp(UI_OPACITY_MIN, UI_OPACITY_MAX);
    let a_panel = (op * 255.0).round() as u8;
    let (canvas, bg, panel, panel_2, panel_3) = if a_panel < 254 {
        let a_p2 = ((op + 0.06).clamp(0.32, 1.0) * 255.0).round() as u8;
        let a_p3 = ((op + 0.14).clamp(0.42, 1.0) * 255.0).round() as u8;
        (
            warna(0x08090C),
            warna_a(with_alpha(0x14161C, a_panel)),
            warna_a(with_alpha(0x14161C, a_panel)),
            warna_a(with_alpha(0x1D2029, a_p2)),
            warna_a(with_alpha(0x252936, a_p3)),
        )
    } else {
        (
            warna(0x08090C),
            warna(0x14161C),
            warna(0x14161C),
            warna(0x1D2029),
            warna(0x252936),
        )
    };
    Theme {
        canvas,
        bg,
        panel,
        panel_2,
        panel_3,
        ink: warna(0xF4F5F8),
        ink_muted: warna(0x9DA4B4),
        ink_dim: warna(0x8B92A3),
        line: warna_a(0xF4F5F814),
        line_strong: warna_a(0xF4F5F829),
        accent: warna(accent_rgb),
        accent_soft: warna_a(with_alpha(accent_rgb, 0x29)),
        accent_ink: warna(aksen_ink),
        accent_text: warna(aksen_txt),
        heart: warna(accent_rgb),
        danger: warna(0xFCA5A5),
        ok: warna(0x4ADE80),
        seg_fill: warna(accent_rgb),
        seg_empty: warna_a(0xF4F5F81A),
    }
}

fn tema_terang(accent_rgb: u32, ui_opacity: f32) -> Theme {
    let aksen_txt = if accent_rgb == DEFAULT_ACCENT_RGB {
        0x7A5C00
    } else {
        aksen_teks_aman(accent_rgb, 0xFFFFFF, false)
    };
    let aksen_ink = aksen_ink_aman(accent_rgb);
    let soft_rgb = if accent_rgb == DEFAULT_ACCENT_RGB {
        0xC99700
    } else {
        accent_rgb
    };
    let seg_rgb = if accent_rgb == DEFAULT_ACCENT_RGB {
        0x14161A
    } else {
        aksen_txt
    };
    let op = ui_opacity.clamp(UI_OPACITY_MIN, UI_OPACITY_MAX);
    let a_panel = (op * 255.0).round() as u8;
    let (canvas, bg, panel, panel_2, panel_3) = if a_panel < 254 {
        let a_p2 = ((op + 0.06).clamp(0.32, 1.0) * 255.0).round() as u8;
        let a_p3 = ((op + 0.14).clamp(0.42, 1.0) * 255.0).round() as u8;
        (
            warna(0xE9E7E0),
            warna_a(with_alpha(0xFFFFFF, a_panel)),
            warna_a(with_alpha(0xFFFFFF, a_panel)),
            warna_a(with_alpha(0xEFECE4, a_p2)),
            warna_a(with_alpha(0xE5E1D6, a_p3)),
        )
    } else {
        (
            warna(0xE9E7E0),
            warna(0xFFFFFF),
            warna(0xFFFFFF),
            warna(0xEFECE4),
            warna(0xE5E1D6),
        )
    };
    Theme {
        canvas,
        bg,
        panel,
        panel_2,
        panel_3,
        ink: warna(0x14161A),
        ink_muted: warna(0x525866),
        ink_dim: warna(0x5C6270),
        line: warna_a(0x14161A14),
        line_strong: warna_a(0x14161A29),
        accent: warna(accent_rgb),
        accent_soft: warna_a(with_alpha(soft_rgb, 0x29)),
        accent_ink: warna(aksen_ink),
        // Amber gelap default: kontras 6.25:1 di #FFFFFF dan 5.30:1 di #EFECE4.
        accent_text: warna(aksen_txt),
        heart: warna(0xD93838),
        danger: warna(0xB91C1C),
        ok: warna(0x15803D),
        seg_fill: warna(seg_rgb),
        seg_empty: warna_a(0x14161A14),
    }
}

/// Batas opacity panel UI Desktop (`25%..=100%`).
pub const UI_OPACITY_MIN: f32 = 0.25;
pub const UI_OPACITY_MAX: f32 = 1.00;
/// Opacity panel bawaan saat wallpaper kustom aktif.
pub const UI_OPACITY_WALLPAPER_DEFAULT: f32 = 0.84;

static MODE: AtomicU8 = AtomicU8::new(0);
static ACCENT_RGB: AtomicU32 = AtomicU32::new(DEFAULT_ACCENT_RGB);
static WALLPAPER_ACTIVE: AtomicBool = AtomicBool::new(false);
static UI_OPACITY_PCT: AtomicU8 = AtomicU8::new(100);
/// Paksa permukaan UI 100% solid (dipakai Mode Mini & Floating Lyrics agar
/// tidak ikut transparan / tembus wallpaper desktop).
static FORCE_SOLID_UI: AtomicBool = AtomicBool::new(false);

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

pub fn accent_rgb() -> u32 {
    ACCENT_RGB.load(Ordering::Relaxed) & 0x00FF_FFFF
}

pub fn set_accent_rgb(rgb_val: u32) {
    ACCENT_RGB.store(rgb_val & 0x00FF_FFFF, Ordering::Relaxed);
}

pub fn wallpaper_active() -> bool {
    WALLPAPER_ACTIVE.load(Ordering::Relaxed)
}

pub fn set_wallpaper_active(active: bool) {
    WALLPAPER_ACTIVE.store(active, Ordering::Relaxed);
}

pub fn ui_opacity_pct() -> u8 {
    UI_OPACITY_PCT.load(Ordering::Relaxed).clamp(25, 100)
}

pub fn ui_opacity() -> f32 {
    (ui_opacity_pct() as f32 / 100.0).clamp(UI_OPACITY_MIN, UI_OPACITY_MAX)
}

pub fn set_ui_opacity(opacity: f32) {
    let pct = (opacity.clamp(UI_OPACITY_MIN, UI_OPACITY_MAX) * 100.0)
        .round()
        .clamp(25.0, 100.0) as u8;
    UI_OPACITY_PCT.store(pct, Ordering::Relaxed);
}

pub fn set_force_solid(solid: bool) {
    FORCE_SOLID_UI.store(solid, Ordering::Relaxed);
}

pub fn effective_ui_opacity() -> f32 {
    if FORCE_SOLID_UI.load(Ordering::Relaxed) {
        UI_OPACITY_MAX
    } else {
        ui_opacity()
    }
}

pub fn toggle_mode() -> Mode {
    let next = mode().toggle();
    set_mode(next);
    next
}

/// Tema aktif. `Theme` adalah `Copy` berisi `Hsla`, ringan dihitung per frame
/// sehingga perubahan aksen (Event / Color Wheel / Hex), wallpaper, dan opacity
/// panel UI langsung terlihat di seluruh antarmuka tanpa restart.
pub fn current() -> Theme {
    let accent = accent_rgb();
    let op = effective_ui_opacity();
    match mode() {
        Mode::Dark => tema_gelap(accent, op),
        Mode::Light => tema_terang(accent, op),
    }
}

// ---------- Accessor warna ----------
/// Kanvas terluar di belakang panel-panel melayang.
#[allow(dead_code)]
pub fn canvas() -> Hsla {
    current().canvas
}
pub fn bg() -> Hsla {
    current().bg
}
pub fn panel() -> Hsla {
    current().panel
}
pub fn panel_2() -> Hsla {
    current().panel_2
}
/// Permukaan tingkat ketiga (hover, chip, input pasif, badge).
pub fn panel_3() -> Hsla {
    current().panel_3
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
/// Aksen transparan untuk highlight seleksi, chip aktif, dan baris aktif.
pub fn accent_soft() -> Hsla {
    current().accent_soft
}
pub fn ink() -> Hsla {
    current().ink
}
pub fn muted() -> Hsla {
    current().ink_muted
}
/// Teks sekunder paling redup (tetap >= 5.18:1 WCAG AA).
pub fn dim() -> Hsla {
    current().ink_dim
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
pub fn danger() -> Hsla {
    current().danger
}
pub fn ok() -> Hsla {
    current().ok
}
pub fn seg_fill() -> Hsla {
    current().seg_fill
}
/// Cincin fokus keyboard (B6). Memakai `ink` (>= 16:1 di kedua tema), bukan
/// `line_strong` yang terlalu rendah kontrasnya atau `accent` yang berarti aktif.
pub fn focus_ring() -> Hsla {
    current().ink
}
/// Latar panel LCD monokrom kaset (gelap pekat di kedua tema).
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

// ------------------------------------------------- lirik ambient (dua tema)
// Token permukaan lirik semantik penuh untuk Clean Dark, Kertas Clean, dan
// Mode Redup (dark room) layar penuh. Seluruh pasangan teks >= 5.56:1 (AA).

/// Palet warna permukaan lirik untuk satu konteks tampilan.
#[derive(Clone, Copy)]
pub struct LirikPalette {
    pub bg: Hsla,
    pub tint: Hsla,
    pub panel: Hsla,
    pub ink: Hsla,
    pub ink_near: Hsla,
    pub ink_far: Hsla,
    pub accent: Hsla,
    pub accent_ink: Hsla,
    pub accent_text: Hsla,
    pub accent_soft: Hsla,
    pub seg_fill: Hsla,
    pub seg_empty: Hsla,
    pub line: Hsla,
    pub hover: Hsla,
    /// Latar pelindung lembut tiap baris lirik saat wallpaper/transparansi aktif
    /// agar teks lirik tidak menyatu dengan gambar latar.
    pub line_scrim: Hsla,
    /// Latar baris lirik aktif (lebih pekat saat wallpaper/transparansi aktif).
    pub line_active_bg: Hsla,
}

fn lirik_gelap() -> LirikPalette {
    let ac = accent_rgb();
    let txt = if ac == DEFAULT_ACCENT_RGB {
        DEFAULT_ACCENT_RGB
    } else {
        aksen_teks_aman(ac, 0x0E1016, true)
    };
    let op = effective_ui_opacity();
    let translucent = wallpaper_active() || op < 0.99;
    let a_bg = (op * 255.0).round().clamp(64.0, 255.0) as u8;
    let a_panel = ((op + 0.08).clamp(0.38, 1.0) * 255.0).round() as u8;
    let (bg, panel, line_scrim, line_active_bg) = if translucent && a_bg < 254 {
        (
            warna_a(with_alpha(0x0E1016, a_bg)),
            warna_a(with_alpha(0x14161C, a_panel)),
            warna_a(0x0B0D138A),
            warna_a(0x0B0D13CC),
        )
    } else if translucent {
        (
            warna(0x0E1016),
            warna(0x14161C),
            warna_a(0x0B0D1370),
            warna_a(with_alpha(ac, 0x33)),
        )
    } else {
        (
            warna(0x0E1016),
            warna(0x14161C),
            gpui::Hsla::transparent_black(),
            warna_a(with_alpha(ac, 0x29)),
        )
    };
    LirikPalette {
        bg,
        tint: warna(0x1D2029),
        panel,
        ink: warna(0xF4F5F8),
        ink_near: if translucent {
            warna(0xD8DCE6)
        } else {
            warna(0xC3C8D4)
        },
        ink_far: if translucent {
            warna(0xABB2C2)
        } else {
            warna(0x8B92A3)
        },
        accent: warna(ac),
        accent_ink: warna(aksen_ink_aman(ac)),
        accent_text: warna(txt),
        accent_soft: warna_a(with_alpha(ac, 0x29)),
        seg_fill: warna(ac),
        seg_empty: warna(0x2F3542),
        line: warna_a(0xF4F5F814),
        hover: warna_a(0xF4F5F81A),
        line_scrim,
        line_active_bg,
    }
}

fn lirik_terang() -> LirikPalette {
    let ac = accent_rgb();
    let txt = if ac == DEFAULT_ACCENT_RGB {
        0x7A5C00
    } else {
        aksen_teks_aman(ac, 0xF5F4F0, false)
    };
    let soft = if ac == DEFAULT_ACCENT_RGB {
        0xC99700
    } else {
        ac
    };
    let seg = if ac == DEFAULT_ACCENT_RGB {
        0x14161A
    } else {
        txt
    };
    let op = effective_ui_opacity();
    let translucent = wallpaper_active() || op < 0.99;
    let a_bg = (op * 255.0).round().clamp(64.0, 255.0) as u8;
    let a_panel = ((op + 0.08).clamp(0.42, 1.0) * 255.0).round() as u8;
    let (bg, panel, line_scrim, line_active_bg) = if translucent && a_bg < 254 {
        (
            warna_a(with_alpha(0xF5F4F0, a_bg)),
            warna_a(with_alpha(0xFFFFFF, a_panel)),
            warna_a(0xFFFFFFAD),
            warna_a(0xFFFFFFE6),
        )
    } else if translucent {
        (
            warna(0xF5F4F0),
            warna(0xFFFFFF),
            warna_a(0xFFFFFF99),
            warna_a(with_alpha(soft, 0x33)),
        )
    } else {
        (
            warna(0xF5F4F0),
            warna(0xFFFFFF),
            gpui::Hsla::transparent_black(),
            warna_a(with_alpha(soft, 0x29)),
        )
    };
    LirikPalette {
        bg,
        tint: warna(0xE9E7E0),
        panel,
        ink: warna(0x14161A),
        ink_near: warna(0x282C36),
        ink_far: if translucent {
            warna(0x3F4654)
        } else {
            warna(0x59606E)
        },
        accent: warna(ac),
        accent_ink: warna(aksen_ink_aman(ac)),
        accent_text: warna(txt),
        accent_soft: warna_a(with_alpha(soft, 0x29)),
        seg_fill: warna(seg),
        seg_empty: warna(0xC9C5B9),
        line: warna_a(0x14161A14),
        hover: warna_a(0x14161A12),
        line_scrim,
        line_active_bg,
    }
}

fn lirik_redup_malam() -> LirikPalette {
    let ac = accent_rgb();
    let txt = if ac == DEFAULT_ACCENT_RGB {
        DEFAULT_ACCENT_RGB
    } else {
        aksen_teks_aman(ac, 0x07080C, true)
    };
    LirikPalette {
        bg: warna(0x07080C),
        tint: warna(0x11141C),
        panel: warna(0x0D0F15),
        ink: warna(0xE8EBF0),
        ink_near: warna(0xA4ACBE),
        ink_far: warna(0x7F879A),
        accent: warna(ac),
        accent_ink: warna(aksen_ink_aman(ac)),
        accent_text: warna(txt),
        accent_soft: warna_a(with_alpha(ac, 0x1F)),
        seg_fill: warna(ac),
        seg_empty: warna(0x232833),
        line: warna_a(0xF4F5F814),
        hover: warna_a(0xF4F5F80D),
        line_scrim: gpui::Hsla::transparent_black(),
        line_active_bg: warna_a(with_alpha(ac, 0x1F)),
    }
}

/// Palet lirik aktif; `dim_room = true` memaksa Mode Redup gelap di tema apa pun.
pub fn lirik_palette(dim_room: bool) -> LirikPalette {
    if dim_room {
        lirik_redup_malam()
    } else {
        match mode() {
            Mode::Dark => lirik_gelap(),
            Mode::Light => lirik_terang(),
        }
    }
}

/// Teks lirik baris dekat (delegasi ke `lirik_palette(false)`).
#[allow(dead_code)]
pub fn lyric_near() -> Hsla {
    lirik_palette(false).ink_near
}

/// Teks lirik baris jauh (delegasi ke `lirik_palette(false)`).
#[allow(dead_code)]
pub fn lyric_far() -> Hsla {
    lirik_palette(false).ink_far
}

/// Dasar panel lirik (delegasi ke `lirik_palette(false)`).
#[allow(dead_code)]
pub fn lirik_dasar() -> Hsla {
    lirik_palette(false).bg
}

/// Teks lirik aktif (delegasi ke `lirik_palette(false)`).
#[allow(dead_code)]
pub fn lirik_putih() -> Hsla {
    lirik_palette(false).ink
}

/// Teks lirik non-aktif / metadata (delegasi ke `lirik_palette(false)`).
#[allow(dead_code)]
pub fn lirik_redup() -> Hsla {
    lirik_palette(false).ink_far
}

/// Aksen lirik (delegasi ke `lirik_palette(false)`).
#[allow(dead_code)]
pub fn lirik_aksen() -> Hsla {
    lirik_palette(false).accent
}

/// Garis tipis adaptif tema di atas panel lirik (`alpha` 0..1).
#[allow(dead_code)]
pub fn lirik_garis(alpha: f32) -> Hsla {
    let l = match mode() {
        Mode::Dark => 1.0,
        Mode::Light => 0.05,
    };
    Hsla {
        h: 0.0,
        s: 0.0,
        l,
        a: alpha,
    }
}

pub fn seg_empty() -> Hsla {
    current().seg_empty
}

/// Garis grid latar (dipertahankan sementara untuk kompatibilitas Layer 1;
/// dihapus bersama toggle grid di Layer 2).
pub fn grid_line() -> Hsla {
    match mode() {
        Mode::Dark => gpui::rgba(0xF4F5F80D).into(),
        Mode::Light => gpui::rgba(0x14161A0E).into(),
    }
}

// ---------- Skala tipografi (Clean Modern) ----------
// Skala tetap 11.5 / 12.5 / 13.5 / 16 / 22 / 28 px.

/// 11.5 px — label kecil, metadata, badge.
pub fn ts_label() -> Pixels {
    px(11.5)
}
/// 12.5 px — meta sekunder, artis, keterangan.
pub fn ts_meta() -> Pixels {
    px(12.5)
}
/// 13.5 px — teks isi utama, judul baris.
pub fn ts_body() -> Pixels {
    px(13.5)
}
/// 16 px — judul kartu / seksi kecil.
pub fn ts_title() -> Pixels {
    px(16.0)
}
/// 22 px — judul seksi.
#[allow(dead_code)]
pub fn ts_head() -> Pixels {
    px(22.0)
}
/// 28 px — display.
pub fn ts_display() -> Pixels {
    px(28.0)
}

// ---------- Skala radius (Clean Modern) ----------

/// 8 px — thumbnail, pill ringkas, badge.
#[allow(dead_code)]
pub fn r_sm() -> Pixels {
    px(8.0)
}
/// 10 px — tombol, item navigasi, input, baris daftar.
pub fn r_md() -> Pixels {
    px(10.0)
}
/// 14 px — kartu bersarang, ubin KPI, cover art besar.
pub fn r_lg() -> Pixels {
    px(14.0)
}
/// 16 px — panel shell melayang (Top Bar, Sidebar, Main Stage, Right Panel, Player Bar, modal).
#[allow(dead_code)]
pub fn r_panel() -> Pixels {
    px(16.0)
}
/// 999 px — CTA utama, search bar, tombol putar bulat, switch, pill.
pub fn r_pill() -> Pixels {
    px(999.0)
}
/// 8 px — alias transisi untuk call site lama hingga migrasi Layer 2–3 selesai.
/// (`kaset_deck.rs` tidak memanggil `r_micro()` sehingga geometri mekanik kaset aman.)
pub fn r_micro() -> Pixels {
    px(8.0)
}

// ---------- Font ----------

const BIT_JAKARTA: u8 = 1 << 0;
const BIT_INTER: u8 = 1 << 1;
const BIT_PLEX_SANS: u8 = 1 << 2;
const BIT_PLEX_MONO: u8 = 1 << 3;

static FONTS_BITS: AtomicU8 = AtomicU8::new(0);

pub fn font_display() -> &'static str {
    let bits = FONTS_BITS.load(Ordering::Relaxed);
    if bits & BIT_JAKARTA != 0 {
        "Plus Jakarta Sans"
    } else if bits & BIT_INTER != 0 {
        "Inter"
    } else if bits & BIT_PLEX_SANS != 0 {
        "IBM Plex Sans"
    } else {
        "Segoe UI Semibold"
    }
}

pub fn font_body() -> &'static str {
    let bits = FONTS_BITS.load(Ordering::Relaxed);
    if bits & BIT_INTER != 0 {
        "Inter"
    } else if bits & BIT_PLEX_SANS != 0 {
        "IBM Plex Sans"
    } else {
        "Segoe UI"
    }
}

pub fn font_mono() -> &'static str {
    if FONTS_BITS.load(Ordering::Relaxed) & BIT_PLEX_MONO != 0 {
        "IBM Plex Mono"
    } else {
        "Consolas"
    }
}

#[allow(dead_code)]
pub fn fonts_registered() -> bool {
    let req = BIT_JAKARTA | BIT_INTER | BIT_PLEX_MONO;
    (FONTS_BITS.load(Ordering::Relaxed) & req) == req
}

/// Font Clean Modern (static TTF) + cadangan yang ditanam di binary.
/// File `BarlowCondensed-*.ttf` tetap di disk untuk renderer PNG `kaset-core`.
const FONT_JAKARTA_REGULAR: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-Regular.ttf");
const FONT_JAKARTA_MEDIUM: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-Medium.ttf");
const FONT_JAKARTA_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-SemiBold.ttf");
const FONT_JAKARTA_BOLD: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-Bold.ttf");

const FONT_INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const FONT_INTER_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Inter-Medium.ttf");
const FONT_INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const FONT_INTER_BOLD: &[u8] = include_bytes!("../assets/fonts/Inter-Bold.ttf");

const FONT_PLEX_SANS: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-Variable.ttf");
const FONT_PLEX_MONO_REGULAR: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf");
const FONT_PLEX_MONO_MEDIUM: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-Medium.ttf");
const FONT_PLEX_MONO_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-SemiBold.ttf");

/// Daftarkan font self-host yang tertanam di binary.
pub fn register_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(FONT_JAKARTA_REGULAR),
        Cow::Borrowed(FONT_JAKARTA_MEDIUM),
        Cow::Borrowed(FONT_JAKARTA_SEMIBOLD),
        Cow::Borrowed(FONT_JAKARTA_BOLD),
        Cow::Borrowed(FONT_INTER_REGULAR),
        Cow::Borrowed(FONT_INTER_MEDIUM),
        Cow::Borrowed(FONT_INTER_SEMIBOLD),
        Cow::Borrowed(FONT_INTER_BOLD),
        Cow::Borrowed(FONT_PLEX_SANS),
        Cow::Borrowed(FONT_PLEX_MONO_REGULAR),
        Cow::Borrowed(FONT_PLEX_MONO_MEDIUM),
        Cow::Borrowed(FONT_PLEX_MONO_SEMIBOLD),
    ];
    let jumlah = fonts.len();
    match cx.text_system().add_fonts(fonts) {
        Ok(()) => {
            // Verifikasi nama family nyata yang dikenali DirectWrite (nameID 16).
            let tersedia = cx.text_system().all_font_names();
            let punya = |nama: &str| tersedia.iter().any(|n| n.eq_ignore_ascii_case(nama));
            let jakarta = punya("Plus Jakarta Sans");
            let inter = punya("Inter");
            let plex = punya("IBM Plex Sans");
            let mono = punya("IBM Plex Mono");

            let mut bits = 0u8;
            if jakarta {
                bits |= BIT_JAKARTA;
            }
            if inter {
                bits |= BIT_INTER;
            }
            if plex {
                bits |= BIT_PLEX_SANS;
            }
            if mono {
                bits |= BIT_PLEX_MONO;
            }
            FONTS_BITS.store(bits, Ordering::Relaxed);

            if jakarta && inter && mono {
                tracing::info!(jumlah, "font Clean Modern tertanam terdaftar");
            } else {
                tracing::warn!(
                    jakarta,
                    inter,
                    plex,
                    mono,
                    "sebagian family font tertanam tidak dikenali DirectWrite"
                );
            }
        }
        Err(e) => tracing::warn!(error = %e, "gagal mendaftarkan font tertanam"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_dan_format_hex_rgb() {
        assert_eq!(parse_hex_rgb("#7DD3FC"), Some(0x7DD3FC));
        assert_eq!(parse_hex_rgb("f2c900"), Some(0xF2C900));
        assert_eq!(parse_hex_rgb("#12345"), None);
        assert_eq!(parse_hex_rgb("#GGGGGG"), None);
        assert_eq!(format_hex_rgb(0x7DD3FC), "#7DD3FC");
    }

    #[test]
    fn hsv_roundtrip_dan_kontras_wcag_aa() {
        let (h, s, v) = rgb_to_hsv(0x7DD3FC);
        let back = hsv_to_rgb(h, s, v);
        let dr = (((back >> 16) & 0xFF) as i32 - 0x7D).abs();
        let dg = (((back >> 8) & 0xFF) as i32 - 0xD3).abs();
        let db = ((back & 0xFF) as i32 - 0xFC).abs();
        assert!(dr <= 2 && dg <= 2 && db <= 2);

        // Warna gelap di tema gelap dan warna terang di tema terang harus diangkat kontrasnya >= 4.5.
        let txt_dark = aksen_teks_aman(0x1E293B, 0x14161C, true);
        assert!(kontras(txt_dark, 0x14161C) >= 4.5);
        let txt_light = aksen_teks_aman(0x7DD3FC, 0xFFFFFF, false);
        assert!(kontras(txt_light, 0xFFFFFF) >= 4.5);
        assert_eq!(aksen_ink_aman(0xF2C900), 0x121317);
        assert_eq!(aksen_ink_aman(0x1D4ED8), 0xF4F5F8);
    }
}
