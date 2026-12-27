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
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use gpui::{px, rgb, rgba, App, Hsla, Pixels};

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

fn tema_gelap() -> Theme {
    Theme {
        canvas: warna(0x08090C),
        bg: warna(0x14161C),
        panel: warna(0x14161C),
        panel_2: warna(0x1D2029),
        panel_3: warna(0x252936),
        ink: warna(0xF4F5F8),
        ink_muted: warna(0x9DA4B4),
        ink_dim: warna(0x8B92A3),
        line: warna_a(0xF4F5F814),
        line_strong: warna_a(0xF4F5F829),
        accent: warna(0xF2C900),
        accent_soft: warna_a(0xF2C90029),
        accent_ink: warna(0x121317),
        accent_text: warna(0xF2C900),
        heart: warna(0xF2C900),
        danger: warna(0xFCA5A5),
        ok: warna(0x4ADE80),
        seg_fill: warna(0xF2C900),
        seg_empty: warna_a(0xF4F5F81A),
    }
}

fn tema_terang() -> Theme {
    Theme {
        canvas: warna(0xE9E7E0),
        bg: warna(0xFFFFFF),
        panel: warna(0xFFFFFF),
        panel_2: warna(0xEFECE4),
        panel_3: warna(0xE5E1D6),
        ink: warna(0x14161A),
        ink_muted: warna(0x525866),
        ink_dim: warna(0x5C6270),
        line: warna_a(0x14161A14),
        line_strong: warna_a(0x14161A29),
        accent: warna(0xF2C900),
        accent_soft: warna_a(0xC9970029),
        accent_ink: warna(0x14161A),
        // Amber gelap: kontras 6.25:1 di #FFFFFF dan 5.30:1 di #EFECE4.
        accent_text: warna(0x7A5C00),
        heart: warna(0xD93838),
        danger: warna(0xB91C1C),
        ok: warna(0x15803D),
        seg_fill: warna(0x14161A),
        seg_empty: warna_a(0x14161A14),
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
}

fn lirik_gelap() -> LirikPalette {
    LirikPalette {
        bg: warna(0x0E1016),
        tint: warna(0x1D2029),
        panel: warna(0x14161C),
        ink: warna(0xF4F5F8),
        ink_near: warna(0xC3C8D4),
        ink_far: warna(0x8B92A3),
        accent: warna(0xF2C900),
        accent_ink: warna(0x121317),
        accent_text: warna(0xF2C900),
        accent_soft: warna_a(0xF2C90029),
        seg_fill: warna(0xF2C900),
        seg_empty: warna(0x2F3542),
        line: warna_a(0xF4F5F814),
        hover: warna_a(0xF4F5F80F),
    }
}

fn lirik_terang() -> LirikPalette {
    LirikPalette {
        bg: warna(0xF5F4F0),
        tint: warna(0xE9E7E0),
        panel: warna(0xFFFFFF),
        ink: warna(0x14161A),
        ink_near: warna(0x383D49),
        ink_far: warna(0x59606E),
        accent: warna(0xF2C900),
        accent_ink: warna(0x14161A),
        accent_text: warna(0x7A5C00),
        accent_soft: warna_a(0xC9970029),
        seg_fill: warna(0x14161A),
        seg_empty: warna(0xC9C5B9),
        line: warna_a(0x14161A14),
        hover: warna_a(0x14161A0D),
    }
}

fn lirik_redup_malam() -> LirikPalette {
    LirikPalette {
        bg: warna(0x07080C),
        tint: warna(0x11141C),
        panel: warna(0x0D0F15),
        ink: warna(0xE8EBF0),
        ink_near: warna(0xA4ACBE),
        ink_far: warna(0x7F879A),
        accent: warna(0xF2C900),
        accent_ink: warna(0x07080C),
        accent_text: warna(0xF2C900),
        accent_soft: warna_a(0xF2C9001F),
        seg_fill: warna(0xF2C900),
        seg_empty: warna(0x232833),
        line: warna_a(0xF4F5F814),
        hover: warna_a(0xF4F5F80D),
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
