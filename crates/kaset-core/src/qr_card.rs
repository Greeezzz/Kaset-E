//! QR Profile Payload & PNG Card Renderer (`1080px`, tema Gelap & Kertas).
//!
//! Menggunakan crate `qrcode` murni Rust (tanpa dependensi C) untuk menghasilkan
//! matriks QR tajam yang bisa dirender langsung di GPUI/Compose maupun diekspor
//! sebagai kartu PNG 1080×1350 siap bagikan.

use std::io::Cursor;

use ab_glyph::FontRef;
use image::{imageops::FilterType, ImageFormat, Rgba, RgbaImage};
use qrcode::{Color as QrColor, EcLevel, QrCode};

use crate::error::{AppError, AppResult};
use crate::quote_card::{draw_text, load_fallback_fonts, measure_text};

pub const QR_CARD_WIDTH: u32 = 1080;
pub const QR_CARD_HEIGHT: u32 = 1350;
/// Base URL publik untuk profil Kaset (mudah diganti di satu konstanta).
pub const PUBLIC_PROFILE_BASE_URL: &str = "https://kaset.cheloarchive.my.id/u/";

const FONT_HEADING_BYTES: &[u8] =
    include_bytes!("../../kaset-desktop/assets/fonts/PlusJakartaSans-Bold.ttf");
const FONT_BODY_SEMI_BYTES: &[u8] =
    include_bytes!("../../kaset-desktop/assets/fonts/Inter-SemiBold.ttf");
const FONT_BODY_REG_BYTES: &[u8] =
    include_bytes!("../../kaset-desktop/assets/fonts/Inter-Regular.ttf");

/// URL publik standar Kaset untuk profil (format `https://` agar clickable di kamera HP & Google Lens).
pub fn profile_deep_link(handle: &str) -> String {
    format!(
        "{}{}",
        PUBLIC_PROFILE_BASE_URL,
        handle.trim().trim_start_matches('@').to_ascii_lowercase()
    )
}

/// Matriks QR murni untuk dirender oleh GPUI (Desktop) atau Compose (Android).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrMatrix {
    pub size: usize,
    pub modules: Vec<bool>,
}

impl QrMatrix {
    #[inline]
    pub fn get(&self, x: usize, y: usize) -> bool {
        if x >= self.size || y >= self.size {
            return false;
        }
        self.modules[y * self.size + x]
    }
}

/// Bangun matriks QR dari `payload` (error correction level M).
pub fn qr_matrix(payload: &str) -> AppResult<QrMatrix> {
    let trimmed = payload.trim();
    if trimmed.is_empty() {
        return Err(AppError::invalid("payload QR tidak boleh kosong"));
    }
    let code = QrCode::with_error_correction_level(trimmed.as_bytes(), EcLevel::M)
        .map_err(|e| AppError::invalid(format!("gagal menyusun QR: {e}")))?;
    let size = code.width();
    let mut modules = Vec::with_capacity(size * size);
    for y in 0..size {
        for x in 0..size {
            modules.push(matches!(code[(x, y)], QrColor::Dark));
        }
    }
    Ok(QrMatrix { size, modules })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QrCardTheme {
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrCardSpec {
    pub display_name: String,
    pub handle: String,
    pub equipped_title: Option<String>,
    pub bio: Option<String>,
    pub listening_hours: i32,
    pub active_streak: i32,
    pub avatar_bytes: Option<Vec<u8>>,
    pub theme: QrCardTheme,
}

struct CardPalette {
    outer: Rgba<u8>,
    card: Rgba<u8>,
    surface_2: Rgba<u8>,
    border: Rgba<u8>,
    accent: Rgba<u8>,
    accent_ink: Rgba<u8>,
    accent_text: Rgba<u8>,
    ink: Rgba<u8>,
    muted: Rgba<u8>,
}

fn card_palette(theme: QrCardTheme) -> CardPalette {
    match theme {
        QrCardTheme::Dark => CardPalette {
            outer: Rgba([0x0D, 0x0F, 0x14, 0xFF]),
            card: Rgba([0x15, 0x18, 0x20, 0xFF]),
            surface_2: Rgba([0x1E, 0x22, 0x2D, 0xFF]),
            border: Rgba([0x2B, 0x31, 0x40, 0xFF]),
            accent: Rgba([0xFA, 0xCC, 0x15, 0xFF]),
            accent_ink: Rgba([0x10, 0x12, 0x17, 0xFF]),
            accent_text: Rgba([0xFA, 0xCC, 0x15, 0xFF]),
            ink: Rgba([0xF3, 0xF5, 0xF8, 0xFF]),
            muted: Rgba([0x96, 0x9F, 0xB0, 0xFF]),
        },
        QrCardTheme::Light => CardPalette {
            outer: Rgba([0xE9, 0xE7, 0xDF, 0xFF]),
            card: Rgba([0xF8, 0xF7, 0xF3, 0xFF]),
            surface_2: Rgba([0xEE, 0xEC, 0xE4, 0xFF]),
            border: Rgba([0xD4, 0xD0, 0xC4, 0xFF]),
            accent: Rgba([0xFA, 0xCC, 0x15, 0xFF]),
            accent_ink: Rgba([0x12, 0x14, 0x18, 0xFF]),
            accent_text: Rgba([0x92, 0x6B, 0x00, 0xFF]),
            ink: Rgba([0x14, 0x17, 0x1D, 0xFF]),
            muted: Rgba([0x5D, 0x64, 0x72, 0xFF]),
        },
    }
}

/// Render kartu profil QR (`1080×1350` PNG) untuk tema Gelap atau Kertas.
pub fn render_qr_card_png(spec: &QrCardSpec) -> AppResult<Vec<u8>> {
    let payload = profile_deep_link(&spec.handle);
    let matrix = qr_matrix(&payload)?;

    let font_heading = FontRef::try_from_slice(FONT_HEADING_BYTES)
        .map_err(|e| AppError::invalid(format!("gagal memuat font heading: {e}")))?;
    let font_semi = FontRef::try_from_slice(FONT_BODY_SEMI_BYTES)
        .map_err(|e| AppError::invalid(format!("gagal memuat font semibold: {e}")))?;
    let font_reg = FontRef::try_from_slice(FONT_BODY_REG_BYTES)
        .map_err(|e| AppError::invalid(format!("gagal memuat font regular: {e}")))?;
    let fallbacks = load_fallback_fonts();
    let pal = card_palette(spec.theme);

    let mut img = RgbaImage::from_pixel(QR_CARD_WIDTH, QR_CARD_HEIGHT, pal.outer);

    // Kartu utama Clean Modern rounded.
    let pad = 56i32;
    let cx = pad;
    let cy = pad;
    let cw = QR_CARD_WIDTH as i32 - pad * 2;
    let ch = QR_CARD_HEIGHT as i32 - pad * 2;
    fill_rounded_rect(&mut img, cx, cy, cw, ch, 36, pal.card);
    stroke_rounded_rect(&mut img, cx, cy, cw, ch, 36, 2, pal.border);

    // Header atas: badge KASET di kiri, ringkasan jam/streak di kanan.
    let header_y = cy + 44;
    let inner_x = cx + 48;
    let badge_sz = 44i32;
    fill_rounded_rect(
        &mut img, inner_x, header_y, badge_sz, badge_sz, 12, pal.accent,
    );
    let k_w = measure_text(&font_heading, &fallbacks, 28.0, "K");
    draw_text(
        &mut img,
        &font_heading,
        &fallbacks,
        28.0,
        inner_x + ((badge_sz as f32 - k_w) / 2.0) as i32,
        header_y + 8,
        "K",
        pal.accent_ink,
    );
    draw_text(
        &mut img,
        &font_heading,
        &fallbacks,
        26.0,
        inner_x + badge_sz + 14,
        header_y + 9,
        "Kaset",
        pal.ink,
    );

    if spec.listening_hours > 0 || spec.active_streak > 0 {
        let stats_txt = if spec.active_streak > 0 {
            format!(
                "{}h · {}d streak",
                spec.listening_hours.max(0),
                spec.active_streak
            )
        } else {
            format!("{}h listening", spec.listening_hours.max(0))
        };
        let sw = measure_text(&font_semi, &fallbacks, 22.0, &stats_txt);
        let pill_w = sw as i32 + 34;
        let pill_x = cx + cw - 48 - pill_w;
        fill_rounded_rect(
            &mut img,
            pill_x,
            header_y + 3,
            pill_w,
            38,
            19,
            pal.surface_2,
        );
        draw_text(
            &mut img,
            &font_semi,
            &fallbacks,
            22.0,
            pill_x + 17,
            header_y + 11,
            &stats_txt,
            pal.muted,
        );
    }

    // Avatar lingkaran di tengah atas.
    let center_x = QR_CARD_WIDTH as i32 / 2;
    let avatar_r = 76i32;
    let avatar_cy = cy + 206;
    fill_circle(&mut img, center_x, avatar_cy, avatar_r + 6, pal.accent);
    fill_circle(&mut img, center_x, avatar_cy, avatar_r + 2, pal.card);

    let mut drew_avatar = false;
    if let Some(bytes) = spec.avatar_bytes.as_deref() {
        if let Ok(decoded) = image::load_from_memory(bytes) {
            let diam = (avatar_r * 2) as u32;
            let resized = decoded
                .resize_to_fill(diam, diam, FilterType::Lanczos3)
                .to_rgba8();
            blit_circle(&mut img, &resized, center_x, avatar_cy, avatar_r);
            drew_avatar = true;
        }
    }
    if !drew_avatar {
        fill_circle(&mut img, center_x, avatar_cy, avatar_r, pal.surface_2);
        let initial: String = spec
            .display_name
            .trim()
            .chars()
            .next()
            .or_else(|| spec.handle.trim().chars().next())
            .unwrap_or('K')
            .to_uppercase()
            .collect();
        let iw = measure_text(&font_heading, &fallbacks, 64.0, &initial);
        draw_text(
            &mut img,
            &font_heading,
            &fallbacks,
            64.0,
            center_x - (iw / 2.0) as i32,
            avatar_cy - 34,
            &initial,
            pal.accent_text,
        );
    }

    // Nama tampilan, @handle, equipped title, dan bio ringkas.
    let max_text_w = (cw - 120) as f32;
    let name_src = if spec.display_name.trim().is_empty() {
        "Kaset Listener"
    } else {
        spec.display_name.trim()
    };
    let name_fit = truncate_fit(&font_heading, &fallbacks, 46.0, name_src, max_text_w);
    let name_w = measure_text(&font_heading, &fallbacks, 46.0, &name_fit);
    let mut y = avatar_cy + avatar_r + 28;
    draw_text(
        &mut img,
        &font_heading,
        &fallbacks,
        46.0,
        center_x - (name_w / 2.0) as i32,
        y,
        &name_fit,
        pal.ink,
    );
    y += 58;

    let handle_txt = format!("@{}", spec.handle.trim().trim_start_matches('@'));
    let handle_fit = truncate_fit(&font_semi, &fallbacks, 28.0, &handle_txt, max_text_w);
    let handle_w = measure_text(&font_semi, &fallbacks, 28.0, &handle_fit);
    draw_text(
        &mut img,
        &font_semi,
        &fallbacks,
        28.0,
        center_x - (handle_w / 2.0) as i32,
        y,
        &handle_fit,
        pal.accent_text,
    );
    y += 42;

    if let Some(title) = spec
        .equipped_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let t_fit = truncate_fit(&font_semi, &fallbacks, 22.0, title, max_text_w - 40.0);
        let tw = measure_text(&font_semi, &fallbacks, 22.0, &t_fit);
        let pw = tw as i32 + 34;
        fill_rounded_rect(
            &mut img,
            center_x - pw / 2,
            y + 4,
            pw,
            38,
            19,
            pal.surface_2,
        );
        draw_text(
            &mut img,
            &font_semi,
            &fallbacks,
            22.0,
            center_x - (tw / 2.0) as i32,
            y + 12,
            &t_fit,
            pal.ink,
        );
        y += 52;
    }

    if let Some(bio) = spec.bio.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let bio_fit = truncate_fit(&font_reg, &fallbacks, 23.0, bio, max_text_w);
        let bw = measure_text(&font_reg, &fallbacks, 23.0, &bio_fit);
        draw_text(
            &mut img,
            &font_reg,
            &fallbacks,
            23.0,
            center_x - (bw / 2.0) as i32,
            y + 4,
            &bio_fit,
            pal.muted,
        );
    }

    // Kotak QR kontras tinggi (selalu putih + modul hitam dengan quiet zone >= 4 modul
    // di kedua tema Gelap & Kertas agar 100% instan terbaca kamera HP & Google Lens).
    let qr_box_size = 560i32;
    let qr_box_x = center_x - qr_box_size / 2;
    let qr_box_y = cy + ch - qr_box_size - 156;
    fill_rounded_rect(
        &mut img,
        qr_box_x,
        qr_box_y,
        qr_box_size,
        qr_box_size,
        28,
        Rgba([0xFF, 0xFF, 0xFF, 0xFF]),
    );
    stroke_rounded_rect(
        &mut img,
        qr_box_x,
        qr_box_y,
        qr_box_size,
        qr_box_size,
        28,
        2,
        pal.border,
    );

    // Sisakan minimal 4 modul quiet zone di setiap sisi (kiri, kanan, atas, bawah).
    let total_modules = matrix.size as i32 + 8;
    let cell = (qr_box_size / total_modules).max(1);
    let actual_qr = cell * matrix.size as i32;
    let qx0 = qr_box_x + (qr_box_size - actual_qr) / 2;
    let qy0 = qr_box_y + (qr_box_size - actual_qr) / 2;
    let dark = Rgba([0x10, 0x12, 0x17, 0xFF]);

    for my in 0..matrix.size {
        for mx in 0..matrix.size {
            if matrix.get(mx, my) {
                fill_rect(
                    &mut img,
                    qx0 + mx as i32 * cell,
                    qy0 + my as i32 * cell,
                    cell,
                    cell,
                    dark,
                );
            }
        }
    }

    // Footer link & petunjuk scan.
    let link_y = qr_box_y + qr_box_size + 34;
    let link_fit = truncate_fit(&font_semi, &fallbacks, 26.0, &payload, max_text_w);
    let lw = measure_text(&font_semi, &fallbacks, 26.0, &link_fit);
    draw_text(
        &mut img,
        &font_semi,
        &fallbacks,
        26.0,
        center_x - (lw / 2.0) as i32,
        link_y,
        &link_fit,
        pal.ink,
    );

    let sub_txt = "Scan or paste link in Kaset Social";
    let sub_w = measure_text(&font_reg, &fallbacks, 21.0, sub_txt);
    draw_text(
        &mut img,
        &font_reg,
        &fallbacks,
        21.0,
        center_x - (sub_w / 2.0) as i32,
        link_y + 38,
        sub_txt,
        pal.muted,
    );

    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png)
        .map_err(|e| AppError::invalid(format!("gagal encode PNG QR: {e}")))?;
    Ok(out.into_inner())
}

fn truncate_fit(
    font: &FontRef<'_>,
    fallbacks: &[FontRef<'_>],
    px: f32,
    text: &str,
    max_w: f32,
) -> String {
    if measure_text(font, fallbacks, px, text) <= max_w {
        return text.to_string();
    }
    let mut acc = String::new();
    for ch in text.chars() {
        let mut next = acc.clone();
        next.push(ch);
        let candidate = format!("{next}…");
        if measure_text(font, fallbacks, px, &candidate) > max_w {
            break;
        }
        acc = next;
    }
    if acc.is_empty() {
        "…".to_string()
    } else {
        format!("{}…", acc.trim_end())
    }
}

fn put_px(img: &mut RgbaImage, x: i32, y: i32, color: Rgba<u8>) {
    if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
        img.put_pixel(x as u32, y as u32, color);
    }
}

fn fill_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, color: Rgba<u8>) {
    for py in y..(y + h) {
        for px in x..(x + w) {
            put_px(img, px, py, color);
        }
    }
}

fn inside_rounded_rect(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32, r: i32) -> bool {
    if px < x || py < y || px >= x + w || py >= y + h {
        return false;
    }
    let rx = if px < x + r {
        x + r - px
    } else if px >= x + w - r {
        px - (x + w - r - 1)
    } else {
        0
    };
    let ry = if py < y + r {
        y + r - py
    } else if py >= y + h - r {
        py - (y + h - r - 1)
    } else {
        0
    };
    rx * rx + ry * ry <= r * r
}

fn fill_rounded_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, r: i32, color: Rgba<u8>) {
    let r = r.min(w / 2).min(h / 2).max(0);
    for py in y..(y + h) {
        for px in x..(x + w) {
            if inside_rounded_rect(px, py, x, y, w, h, r) {
                put_px(img, px, py, color);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn stroke_rounded_rect(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    r: i32,
    thick: i32,
    color: Rgba<u8>,
) {
    let r = r.min(w / 2).min(h / 2).max(0);
    let inner_r = (r - thick).max(0);
    for py in y..(y + h) {
        for px in x..(x + w) {
            let in_outer = inside_rounded_rect(px, py, x, y, w, h, r);
            let in_inner = inside_rounded_rect(
                px,
                py,
                x + thick,
                y + thick,
                w - thick * 2,
                h - thick * 2,
                inner_r,
            );
            if in_outer && !in_inner {
                put_px(img, px, py, color);
            }
        }
    }
}

fn fill_circle(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, color: Rgba<u8>) {
    let r2 = r * r;
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r2 {
                put_px(img, cx + dx, cy + dy, color);
            }
        }
    }
}

fn blit_circle(img: &mut RgbaImage, src: &RgbaImage, cx: i32, cy: i32, r: i32) {
    let r2 = r * r;
    let diam = r * 2;
    for dy in -r..r {
        for dx in -r..r {
            if dx * dx + dy * dy <= r2 {
                let sx = (dx + r).clamp(0, diam - 1) as u32;
                let sy = (dy + r).clamp(0, diam - 1) as u32;
                if sx < src.width() && sy < src.height() {
                    put_px(img, cx + dx, cy + dy, *src.get_pixel(sx, sy));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_matrix_menghasilkan_matriks_valid() {
        let link = profile_deep_link("Chelo_Kaset");
        assert!(link.starts_with("https://"));
        assert_eq!(link, format!("{PUBLIC_PROFILE_BASE_URL}chelo_kaset"));
        let m = qr_matrix(&link).expect("qr matrix");
        assert!(m.size >= 21);
        assert_eq!(m.modules.len(), m.size * m.size);
        // Finder pattern pojok kiri atas (0,0) selalu gelap.
        assert!(m.get(0, 0));
        assert!(!m.get(m.size + 5, m.size + 5));
        assert!(qr_matrix("   ").is_err());
    }

    #[test]
    fn render_qr_card_png_gelap_terang_dan_cjk_aman() {
        let png_sig = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

        let dark = render_qr_card_png(&QrCardSpec {
            display_name: "Chelo Kebab".into(),
            handle: "chelo.kaset".into(),
            equipped_title: Some("Pita Emas 2026".into()),
            bio: Some("Kolektor OST game & J-Pop malam hari.".into()),
            listening_hours: 54,
            active_streak: 9,
            avatar_bytes: None,
            theme: QrCardTheme::Dark,
        })
        .expect("render dark");
        assert!(dark.starts_with(&png_sig));
        let dec_dark = image::load_from_memory(&dark)
            .expect("decode dark")
            .to_rgba8();
        assert_eq!(dec_dark.width(), QR_CARD_WIDTH);
        assert_eq!(dec_dark.height(), QR_CARD_HEIGHT);
        // Verifikasi quiet zone putih di dalam kotak QR (sisi atas & kiri).
        let qr_box_x = (QR_CARD_WIDTH as i32 / 2 - 280) as u32;
        let qr_box_y = (56 + (QR_CARD_HEIGHT as i32 - 112) - 560 - 156) as u32;
        assert_eq!(
            *dec_dark.get_pixel(qr_box_x + 20, qr_box_y + 20),
            Rgba([0xFF, 0xFF, 0xFF, 0xFF])
        );

        let light_cjk = render_qr_card_png(&QrCardSpec {
            display_name: "自由の翼 · とても長いユーザー名テスト 🎧".into(),
            handle: "jiyuu_no_tsubasa_2026".into(),
            equipped_title: Some("冬のレコードコレクター".into()),
            bio: Some(
                "好きな曲を毎日聴いています — CJK & long bio truncation safety check!".into(),
            ),
            listening_hours: 120,
            active_streak: 30,
            avatar_bytes: None,
            theme: QrCardTheme::Light,
        })
        .expect("render light cjk");
        assert!(light_cjk.starts_with(&png_sig));
        let dec_light = image::load_from_memory(&light_cjk)
            .expect("decode light")
            .to_rgba8();
        assert_eq!(dec_light.width(), QR_CARD_WIDTH);
        assert_eq!(dec_light.height(), QR_CARD_HEIGHT);
        assert_eq!(
            *dec_light.get_pixel(qr_box_x + 20, qr_box_y + 20),
            Rgba([0xFF, 0xFF, 0xFF, 0xFF])
        );
    }
}
