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
//! Font Endfield ditanam langsung di binary (`include_bytes!`) supaya tidak
//! bergantung pada file disk atau fallback Segoe UI / Consolas. Kalau
//! registrasi gagal, accessor tetap jatuh ke font sistem agar UI tidak rusak.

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
        bg: warna(0x0C0D10),
        panel: warna(0x14161B),
        panel_2: warna(0x1B1E25),
        panel_3: warna(0x232730),
        ink: warna(0xF2F3F6),
        ink_muted: warna(0x949BA6),
        ink_dim: warna(0x5C626E),
        line: warna_a(0xFFFFFF12),
        line_strong: warna_a(0xFFFFFF24),
        accent: warna(0xF2DA24),
        accent_soft: warna_a(0xF2DA241F),
        accent_ink: warna(0x0C0D10),
        accent_text: warna(0xF2DA24),
        heart: warna(0xF2DA24),
        danger: warna(0xF05252),
        ok: warna(0x4ADE80),
        seg_fill: warna(0xF2DA24),
        seg_empty: warna_a(0xFFFFFF1A),
    }
}

fn tema_terang() -> Theme {
    Theme {
        bg: warna(0xF3F2EC),
        panel: warna(0xFFFFFF),
        panel_2: warna(0xE8E6DD),
        panel_3: warna(0xDFDDD2),
        ink: warna(0x12141A),
        ink_muted: warna(0x535865),
        ink_dim: warna(0x858B97),
        line: warna_a(0x0C0D1014),
        line_strong: warna_a(0x0C0D1029),
        accent: warna(0xE2C200),
        accent_soft: warna_a(0xE2C20029),
        accent_ink: warna(0x111318),
        // Amber gelap: tetap terbaca sebagai "aksen" di kertas (≥ 5.4:1 di semua panel).
        accent_text: warna(0x6B5300),
        heart: warna(0xD93838),
        danger: warna(0xD93838),
        ok: warna(0x2F8F4E),
        seg_fill: warna(0x12141A),
        seg_empty: warna_a(0x0C0D1014),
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
/// Permukaan tingkat ketiga (chip, input pasif, badge).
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
/// Teks paling redup (nomor urut, metadata, placeholder sekunder).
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
/// Cincin fokus keyboard (B6). Sengaja memakai `ink`, bukan `line_strong`:
/// `line_strong` hanya ±1.5:1 terhadap `panel` di kedua tema (di bawah 3:1
/// untuk indikator fokus), sedangkan `ink` ≥ 16:1 di panel gelap maupun kertas.
/// Kuning `accent` juga dihindari karena sudah berarti "aktif/terpilih".
pub fn focus_ring() -> Hsla {
    current().ink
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

// ------------------------------------------------- lirik ambient (dua tema)
// Token permukaan lirik semantik penuh untuk kedua tema (Terminal Malam &
// Terminal Kertas) serta Mode Redup (dark room) khusus layar penuh Desktop.
// Seluruh pasangan teks >= 5.30:1 (WCAG 2.2 AA).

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
        bg: warna(0x0C0D10),
        tint: warna(0x1D222B),
        panel: warna(0x14161B),
        ink: warna(0xF4F5F8),
        ink_near: warna(0xB8BEC8),
        ink_far: warna(0x8E95A2),
        accent: warna(0xFFE600),
        accent_ink: warna(0x0C0D10),
        accent_text: warna(0xFFE600),
        accent_soft: warna_a(0xFFE60021),
        seg_fill: warna(0xFFE600),
        seg_empty: warna(0x2F3542),
        line: warna_a(0xFFFFFF18),
        hover: warna_a(0xFFFFFF0D),
    }
}

fn lirik_terang() -> LirikPalette {
    LirikPalette {
        bg: warna(0xF3F2EC),
        tint: warna(0xE5E2D7),
        panel: warna(0xFFFFFF),
        ink: warna(0x121417),
        ink_near: warna(0x383C44),
        ink_far: warna(0x525761),
        accent: warna(0xFFE600),
        accent_ink: warna(0x121417),
        accent_text: warna(0x6B5300),
        accent_soft: warna_a(0xFFE60047),
        seg_fill: warna(0x121417),
        seg_empty: warna(0xC9C5B9),
        line: warna_a(0x0C0D101E),
        hover: warna_a(0x0C0D100F),
    }
}

fn lirik_redup_malam() -> LirikPalette {
    LirikPalette {
        bg: warna(0x07080A),
        tint: warna(0x101319),
        panel: warna(0x0D0F13),
        ink: warna(0xE8EBF0),
        ink_near: warna(0x9EA6B4),
        ink_far: warna(0x7C8492),
        accent: warna(0xFFE600),
        accent_ink: warna(0x07080A),
        accent_text: warna(0xFFE600),
        accent_soft: warna_a(0xFFE6001A),
        seg_fill: warna(0xFFE600),
        seg_empty: warna(0x232833),
        line: warna_a(0xFFFFFF14),
        hover: warna_a(0xFFFFFF0D),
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

/// Garis grid latar (soft top-fade tactical grid).
pub fn grid_line() -> Hsla {
    match mode() {
        Mode::Dark => gpui::rgba(0xFFFFFF0E).into(),
        Mode::Light => gpui::rgba(0x0C0D1011).into(),
    }
}

// ---------- Skala tipografi (POLISH-UIUX B1) ----------
// Skala tetap 11 / 12 / 13 / 15 / 20 / 28. Komponen memakai helper ini, bukan
// `text_size(px(..))` mentah. 11 px = batas bawah (label mono teknis,
// metadata); di bawah itu tidak terbaca di layar HiDPI dengan scaling.
// Angka display besar (KPI, judul hero >= 16 px) sengaja bebas.

/// 11 px — label mono teknis, metadata, badge.
pub fn ts_label() -> Pixels {
    px(11.0)
}
/// 12 px — meta sekunder, artis, keterangan.
pub fn ts_meta() -> Pixels {
    px(12.0)
}
/// 13 px — teks isi kecil, judul baris.
pub fn ts_body() -> Pixels {
    px(13.0)
}
/// 15 px — judul kartu / seksi kecil.
pub fn ts_title() -> Pixels {
    px(15.0)
}
/// 20 px — judul seksi.
#[allow(dead_code)]
pub fn ts_head() -> Pixels {
    px(20.0)
}
/// 28 px — display.
pub fn ts_display() -> Pixels {
    px(28.0)
}

// ---------- Sudut (POLISH-UIUX B3) ----------
// GPUI tidak punya clip-path, jadi chamfer Endfield didekati dengan sudut
// nyaris siku (0–3 px) + corner bracket (`ui::bracketed`). Lingkaran penuh
// hanya untuk titik indikator, thumb seek, dan gulungan pita (bentuk fisik).

/// 2 px — radius standar kartu, tombol, pill, badge, chip.
pub fn r_micro() -> Pixels {
    px(2.0)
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

/// Font Endfield yang ditanam di binary (bukan dibaca dari disk).
const FONT_BARLOW_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/BarlowCondensed-SemiBold.ttf");
const FONT_BARLOW_BOLD: &[u8] = include_bytes!("../assets/fonts/BarlowCondensed-Bold.ttf");
const FONT_PLEX_SANS: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-Variable.ttf");
const FONT_PLEX_MONO_REGULAR: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf");
const FONT_PLEX_MONO_MEDIUM: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-Medium.ttf");
const FONT_PLEX_MONO_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-SemiBold.ttf");

/// Daftarkan font self-host yang tertanam di binary.
pub fn register_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(FONT_BARLOW_SEMIBOLD),
        Cow::Borrowed(FONT_BARLOW_BOLD),
        Cow::Borrowed(FONT_PLEX_SANS),
        Cow::Borrowed(FONT_PLEX_MONO_REGULAR),
        Cow::Borrowed(FONT_PLEX_MONO_MEDIUM),
        Cow::Borrowed(FONT_PLEX_MONO_SEMIBOLD),
    ];
    let jumlah = fonts.len();
    match cx.text_system().add_fonts(fonts) {
        Ok(()) => {
            // DirectWrite bisa "berhasil" mendaftarkan file tetapi family-nya
            // tetap tak dikenali (mis. name table Windows mencatat
            // "Barlow Condensed SemiBold"). Verifikasi nama nyata dulu.
            let tersedia = cx.text_system().all_font_names();
            let punya = |nama: &str| tersedia.iter().any(|n| n.eq_ignore_ascii_case(nama));
            let barlow = punya("Barlow Condensed");
            let plex = punya("IBM Plex Sans");
            let mono = punya("IBM Plex Mono");
            if barlow && plex && mono {
                FONTS_OK.store(1, Ordering::Relaxed);
                tracing::info!(jumlah, "font Endfield tertanam terdaftar");
            } else {
                tracing::warn!(
                    barlow,
                    plex,
                    mono,
                    "family font tertanam tidak dikenali DirectWrite"
                );
            }
        }
        Err(e) => tracing::warn!(error = %e, "gagal mendaftarkan font tertanam"),
    }
}
