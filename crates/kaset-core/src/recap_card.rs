//! Renderer PNG untuk Kartu Arsip Pita Bulanan (Cassette J-Card 1080×1350 px).
//!
//! Menggunakan `image` + `ab_glyph` dengan font yang di-embed langsung ke biner
//! agar hasil render deterministik tanpa bergantung pada font sistem OS.

use std::io::Cursor;
use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};

use crate::db::stats::RekapBulanan;
use crate::error::{AppError, AppResult};

pub const CARD_WIDTH: u32 = 1080;
pub const CARD_HEIGHT: u32 = 1350;

const FONT_DISPLAY_BYTES: &[u8] =
    include_bytes!("../../kaset-desktop/assets/fonts/BarlowCondensed-Bold.ttf");
const FONT_MONO_BYTES: &[u8] =
    include_bytes!("../../kaset-desktop/assets/fonts/IBMPlexMono-Medium.ttf");

const BG: Rgba<u8> = Rgba([0x11, 0x13, 0x17, 0xFF]);
const PANEL: Rgba<u8> = Rgba([0x18, 0x1B, 0x21, 0xFF]);
const PANEL_2: Rgba<u8> = Rgba([0x1F, 0x23, 0x2B, 0xFF]);
const LINE: Rgba<u8> = Rgba([0x2A, 0x2E, 0x36, 0xFF]);
const ACCENT: Rgba<u8> = Rgba([0xFA, 0xCC, 0x15, 0xFF]);
const DANGER: Rgba<u8> = Rgba([0xEF, 0x44, 0x44, 0xFF]);
const INK: Rgba<u8> = Rgba([0xF3, 0xF4, 0xF6, 0xFF]);
const MUTED: Rgba<u8> = Rgba([0x8E, 0x95, 0xA2, 0xFF]);

static FALLBACK_FONT_BYTES: OnceLock<Vec<Vec<u8>>> = OnceLock::new();

fn fallback_font_bytes() -> &'static [Vec<u8>] {
    FALLBACK_FONT_BYTES.get_or_init(|| {
        #[cfg(target_os = "windows")]
        let candidates = [
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\YuGothM.ttc",
            r"C:\Windows\Fonts\malgun.ttf",
            r"C:\Windows\Fonts\seguisym.ttf",
        ];
        #[cfg(target_os = "macos")]
        let candidates = [
            "/System/Library/Fonts/PingFang.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/System/Library/Fonts/AppleSDGothicNeo.ttc",
        ];
        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        let candidates = [
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        ];
        let mut out = Vec::new();
        for p in candidates {
            if let Ok(bytes) = std::fs::read(p) {
                out.push(bytes);
            }
        }
        out
    })
}

fn load_fallback_fonts() -> Vec<FontRef<'static>> {
    fallback_font_bytes()
        .iter()
        .filter_map(|b| {
            FontRef::try_from_slice_and_index(b, 0)
                .or_else(|_| FontRef::try_from_slice(b))
                .ok()
        })
        .collect()
}

/// Render kartu Arsip Pita Bulanan bergaya Cassette J-Card ke PNG 1080×1350 px.
pub fn render_recap_card_png(
    rekap: &RekapBulanan,
    nama_profil: Option<&str>,
) -> AppResult<Vec<u8>> {
    let font_display = FontRef::try_from_slice(FONT_DISPLAY_BYTES)
        .map_err(|e| AppError::invalid(format!("gagal memuat font display: {e}")))?;
    let font_mono = FontRef::try_from_slice(FONT_MONO_BYTES)
        .map_err(|e| AppError::invalid(format!("gagal memuat font mono: {e}")))?;
    let fallbacks = load_fallback_fonts();

    let mut img = RgbaImage::from_pixel(CARD_WIDTH, CARD_HEIGHT, BG);

    // Bingkai luar 1px
    let pad = 48i32;
    let inner_w = CARD_WIDTH as i32 - pad * 2;
    stroke_rect(
        &mut img,
        pad,
        pad,
        inner_w,
        CARD_HEIGHT as i32 - pad * 2,
        LINE,
    );

    let x0 = pad + 32;
    let x1 = CARD_WIDTH as i32 - pad - 32;
    let content_w = x1 - x0;

    // 1. Header Strip
    draw_text(
        &mut img,
        &font_mono,
        &fallbacks,
        20.0,
        x0,
        86,
        "KASET // ARSIP PITA",
        ACCENT,
    );
    let status_color = if rekap.sedang_berjalan { DANGER } else { MUTED };
    let status_teks = if rekap.sedang_berjalan {
        "REC"
    } else {
        "ARCHIVED"
    };
    let dot_space = if rekap.sedang_berjalan { 16 } else { 0 };
    let status_w = measure_text(&font_mono, &fallbacks, 18.0, status_teks) as i32 + 24 + dot_space;
    let status_x = x1 - status_w;
    fill_rect(&mut img, status_x, 76, status_w, 34, PANEL_2);
    stroke_rect(&mut img, status_x, 76, status_w, 34, status_color);
    if rekap.sedang_berjalan {
        fill_rect(&mut img, status_x + 12, 89, 8, 8, DANGER);
    }
    draw_text(
        &mut img,
        &font_mono,
        &fallbacks,
        18.0,
        status_x + 12 + dot_space,
        85,
        status_teks,
        status_color,
    );
    draw_text_right(
        &mut img,
        &font_mono,
        &fallbacks,
        20.0,
        status_x - 16,
        86,
        &rekap.kode_pita,
        INK,
    );
    draw_hline(&mut img, x0, x1, 130, LINE);

    // 2. Cassette Tape Window
    let win_y = 152;
    let win_h = 226;
    fill_rect(&mut img, x0, win_y, content_w, win_h, PANEL);
    stroke_rect(&mut img, x0, win_y, content_w, win_h, ACCENT);

    // Dual circular reels + tape strip
    let reel_cy = win_y + 72;
    let left_rx = x0 + 82;
    let right_rx = x1 - 82;
    draw_reel(&mut img, left_rx, reel_cy);
    draw_reel(&mut img, right_rx, reel_cy);

    let strip_x = left_rx + 56;
    let strip_w = (right_rx - 56) - strip_x;
    fill_rect(&mut img, strip_x, reel_cy - 18, strip_w, 36, PANEL_2);
    stroke_rect(&mut img, strip_x, reel_cy - 18, strip_w, 36, LINE);
    let tier_str = format!("{} // {}", rekap.tier_pita_kode, rekap.tier_pita_label);
    let tier_tw = measure_text(&font_mono, &fallbacks, 18.0, &tier_str) as i32;
    draw_text(
        &mut img,
        &font_mono,
        &fallbacks,
        18.0,
        strip_x + (strip_w - tier_tw) / 2,
        reel_cy - 8,
        &tier_str,
        ACCENT,
    );

    // Large month label inside tape window
    let bulan_label = fmt_nama_bulan_panjang(&rekap.periode).to_uppercase();
    draw_text(
        &mut img,
        &font_display,
        &fallbacks,
        64.0,
        x0 + 32,
        win_y + 136,
        &bulan_label,
        INK,
    );
    draw_text_right(
        &mut img,
        &font_mono,
        &fallbacks,
        18.0,
        x1 - 32,
        win_y + 166,
        &rekap.periode,
        MUTED,
    );

    // 3. Hero Metrik
    let hero_y = 404;
    let durasi_str = fmt_durasi(rekap.total_ms);
    draw_text(
        &mut img,
        &font_mono,
        &fallbacks,
        16.0,
        x0,
        hero_y,
        "TOTAL WAKTU DENGAR",
        MUTED,
    );
    draw_text(
        &mut img,
        &font_display,
        &fallbacks,
        84.0,
        x0,
        hero_y + 20,
        &durasi_str,
        INK,
    );

    if let Some(delta) = rekap.delta_total_ms_persen {
        let naik = delta >= 0.0;
        let d_str = if naik {
            format!("+{:.0}% VS BULAN LALU", delta)
        } else {
            format!("{:.0}% VS BULAN LALU", delta)
        };
        let d_w = measure_text(&font_mono, &fallbacks, 18.0, &d_str) as i32 + 24;
        let d_x = x1 - d_w;
        fill_rect(&mut img, d_x, hero_y + 42, d_w, 36, PANEL_2);
        stroke_rect(
            &mut img,
            d_x,
            hero_y + 42,
            d_w,
            36,
            if naik { ACCENT } else { LINE },
        );
        draw_text(
            &mut img,
            &font_mono,
            &fallbacks,
            18.0,
            d_x + 12,
            hero_y + 52,
            &d_str,
            if naik { ACCENT } else { MUTED },
        );
    }

    // 4 KPI Boxes
    let kpi_y = hero_y + 118;
    let gap = 14;
    let kpi_w = (content_w - gap * 3) / 4;
    let kpis = [
        ("PUTAR", format!("{}", rekap.jumlah_putar)),
        ("LAGU", format!("{}", rekap.lagu_unik)),
        ("ARTIS", format!("{}", rekap.artis_unik)),
        ("HARI AKTIF", format!("{}", rekap.hari_aktif)),
    ];
    for (i, (label, val)) in kpis.iter().enumerate() {
        let kx = x0 + (i as i32) * (kpi_w + gap);
        fill_rect(&mut img, kx, kpi_y, kpi_w, 84, PANEL);
        stroke_rect(&mut img, kx, kpi_y, kpi_w, 84, LINE);
        draw_text(
            &mut img,
            &font_mono,
            &fallbacks,
            15.0,
            kx + 14,
            kpi_y + 14,
            label,
            MUTED,
        );
        draw_text(
            &mut img,
            &font_display,
            &fallbacks,
            38.0,
            kx + 14,
            kpi_y + 36,
            val,
            INK,
        );
    }

    // Persona Block
    let per_y = kpi_y + 100;
    fill_rect(&mut img, x0, per_y, content_w, 78, PANEL_2);
    stroke_rect(&mut img, x0, per_y, content_w, 78, LINE);
    let per_title = format!("{} // {}", rekap.persona_kode, rekap.persona_judul);
    draw_text(
        &mut img,
        &font_mono,
        &fallbacks,
        20.0,
        x0 + 18,
        per_y + 16,
        &per_title,
        ACCENT,
    );
    draw_text(
        &mut img,
        &font_mono,
        &fallbacks,
        16.0,
        x0 + 18,
        per_y + 46,
        &truncate_text(
            &font_mono,
            &fallbacks,
            16.0,
            &rekap.persona_subjudul,
            (content_w - 36) as f32,
        ),
        MUTED,
    );

    // 4. Ritme 24 Jam
    let jam_y = per_y + 100;
    draw_text(
        &mut img,
        &font_mono,
        &fallbacks,
        16.0,
        x0,
        jam_y,
        "RITME 24 JAM",
        MUTED,
    );
    let bar_top = jam_y + 28;
    let bar_max_h = 72;
    let maks_jam = rekap
        .distribusi_jam
        .iter()
        .copied()
        .max()
        .unwrap_or(0)
        .max(1);
    let bar_gap = 6;
    let bar_w = (content_w - bar_gap * 23) / 24;
    for j in 0..24usize {
        let ms = rekap.distribusi_jam.get(j).copied().unwrap_or(0);
        let bh = if ms == 0 {
            5
        } else {
            (((ms as f32 / maks_jam as f32) * bar_max_h as f32) as i32).max(8)
        };
        let bx = x0 + (j as i32) * (bar_w + bar_gap);
        let by = bar_top + (bar_max_h - bh);
        let color = if ms == 0 {
            PANEL_2
        } else if rekap.jam_puncak == Some(j as u8) {
            ACCENT
        } else {
            MUTED
        };
        fill_rect(&mut img, bx, by, bar_w, bh, color);
    }
    let scale_y = bar_top + bar_max_h + 10;
    for (idx, lbl) in [(0, "00"), (6, "06"), (12, "12"), (18, "18"), (23, "23")] {
        let bx = x0 + idx * (bar_w + bar_gap);
        draw_text(
            &mut img, &font_mono, &fallbacks, 14.0, bx, scale_y, lbl, MUTED,
        );
    }

    // 5. SIDE A // TOP 5 LAGU
    let top_y = scale_y + 34;
    draw_hline(&mut img, x0, x1, top_y, LINE);
    draw_text(
        &mut img,
        &font_mono,
        &fallbacks,
        18.0,
        x0,
        top_y + 14,
        "SIDE A // TOP 5 LAGU",
        ACCENT,
    );

    let mut row_y = top_y + 50;
    if rekap.top_lagu.is_empty() {
        draw_text(
            &mut img,
            &font_mono,
            &fallbacks,
            18.0,
            x0,
            row_y + 12,
            "Belum ada data lagu untuk bulan ini.",
            MUTED,
        );
    } else {
        for (i, l) in rekap.top_lagu.iter().take(5).enumerate() {
            let rank = format!("{:02}", i + 1);
            draw_text(
                &mut img,
                &font_mono,
                &fallbacks,
                20.0,
                x0,
                row_y + 6,
                &rank,
                ACCENT,
            );
            let meta_str = format!("{}x \u{00B7} {}", l.putaran, fmt_durasi(l.total_ms));
            let meta_w = measure_text(&font_mono, &fallbacks, 18.0, &meta_str);
            let max_title_w = (content_w as f32) - 56.0 - meta_w - 24.0;
            let judul = truncate_text(
                &font_display,
                &fallbacks,
                26.0,
                &l.judul,
                max_title_w.max(120.0),
            );
            let artis = truncate_text(
                &font_mono,
                &fallbacks,
                15.5,
                &l.artis,
                max_title_w.max(120.0),
            );
            draw_text(
                &mut img,
                &font_display,
                &fallbacks,
                26.0,
                x0 + 48,
                row_y,
                &judul,
                INK,
            );
            draw_text(
                &mut img,
                &font_mono,
                &fallbacks,
                15.5,
                x0 + 48,
                row_y + 28,
                &artis,
                MUTED,
            );
            draw_text_right(
                &mut img,
                &font_mono,
                &fallbacks,
                18.0,
                x1,
                row_y + 10,
                &meta_str,
                MUTED,
            );
            row_y += 56;
        }
    }

    // 6. Footer
    let foot_y = CARD_HEIGHT as i32 - pad - 92;
    draw_hline(&mut img, x0, x1, foot_y, LINE);
    let profil = nama_profil
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("OPERATOR KASET");
    draw_text(
        &mut img,
        &font_mono,
        &fallbacks,
        18.0,
        x0,
        foot_y + 20,
        &profil.to_uppercase(),
        INK,
    );
    let jam_puncak_str = match rekap.jam_puncak {
        Some(j) => format!("JAM PUNCAK {:02}:00 - {:02}:00", j, (j + 1) % 24),
        None => "JAM PUNCAK -".to_string(),
    };
    draw_text(
        &mut img,
        &font_mono,
        &fallbacks,
        16.0,
        x0,
        foot_y + 48,
        &jam_puncak_str,
        MUTED,
    );

    // Minimalist geometric barcode di pojok kanan bawah
    let bc_bars = [4, 2, 6, 2, 3, 5, 2, 4, 2, 6, 3, 2, 5, 2, 4, 3, 2, 6];
    let mut bx = x1 - 120;
    for (idx, w) in bc_bars.iter().enumerate() {
        let color = if idx % 5 == 0 { ACCENT } else { INK };
        fill_rect(&mut img, bx, foot_y + 18, *w, 48, color);
        bx += *w + 3;
    }

    let mut out = Vec::new();
    DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .map_err(|e| AppError::invalid(format!("gagal encode PNG: {e}")))?;
    Ok(out)
}

fn draw_reel(img: &mut RgbaImage, cx: i32, cy: i32) {
    draw_circle_outline(img, cx, cy, 42, LINE);
    draw_circle_outline(img, cx, cy, 20, ACCENT);
    draw_circle_outline(img, cx, cy, 8, LINE);
    fill_rect(img, cx - 1, cy - 20, 2, 12, ACCENT);
    fill_rect(img, cx - 1, cy + 8, 2, 12, ACCENT);
    fill_rect(img, cx - 20, cy - 1, 12, 2, ACCENT);
    fill_rect(img, cx + 8, cy - 1, 12, 2, ACCENT);
}

fn fill_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, color: Rgba<u8>) {
    let x0 = x.max(0) as u32;
    let y0 = y.max(0) as u32;
    let x1 = (x + w).min(img.width() as i32).max(0) as u32;
    let y1 = (y + h).min(img.height() as i32).max(0) as u32;
    for py in y0..y1 {
        for px in x0..x1 {
            img.put_pixel(px, py, color);
        }
    }
}

fn stroke_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, color: Rgba<u8>) {
    fill_rect(img, x, y, w, 1, color);
    fill_rect(img, x, y + h - 1, w, 1, color);
    fill_rect(img, x, y, 1, h, color);
    fill_rect(img, x + w - 1, y, 1, h, color);
}

fn draw_hline(img: &mut RgbaImage, x0: i32, x1: i32, y: i32, color: Rgba<u8>) {
    fill_rect(img, x0, y, x1 - x0, 1, color);
}

fn draw_circle_outline(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, color: Rgba<u8>) {
    let r_out = (r * r) as f32;
    let r_in = ((r - 2).max(0) * (r - 2).max(0)) as f32;
    for dy in -r..=r {
        for dx in -r..=r {
            let d2 = (dx * dx + dy * dy) as f32;
            if d2 <= r_out && d2 >= r_in {
                let px = cx + dx;
                let py = cy + dy;
                if px >= 0 && py >= 0 && (px as u32) < img.width() && (py as u32) < img.height() {
                    img.put_pixel(px as u32, py as u32, color);
                }
            }
        }
    }
}

fn pick_font_for_char<'a>(
    primary: &'a FontRef<'a>,
    fallbacks: &'a [FontRef<'static>],
    ch: char,
) -> &'a FontRef<'a> {
    if primary.glyph_id(ch).0 != 0 {
        return primary;
    }
    for fb in fallbacks {
        if fb.glyph_id(ch).0 != 0 {
            return fb;
        }
    }
    primary
}

fn measure_text(font: &FontRef<'_>, fallbacks: &[FontRef<'static>], size: f32, text: &str) -> f32 {
    let scale = PxScale::from(size);
    let mut w = 0.0f32;
    for ch in text.chars() {
        let f = pick_font_for_char(font, fallbacks, ch);
        let scaled = f.as_scaled(scale);
        let gid = f.glyph_id(ch);
        w += scaled.h_advance(gid);
    }
    w
}

fn truncate_text(
    font: &FontRef<'_>,
    fallbacks: &[FontRef<'static>],
    size: f32,
    text: &str,
    max_w: f32,
) -> String {
    if measure_text(font, fallbacks, size, text) <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut candidate = out.clone();
        candidate.push(ch);
        candidate.push_str("...");
        if measure_text(font, fallbacks, size, &candidate) > max_w {
            break;
        }
        out.push(ch);
    }
    out.push_str("...");
    out
}

#[allow(clippy::too_many_arguments)]
fn draw_text_right(
    img: &mut RgbaImage,
    font: &FontRef<'_>,
    fallbacks: &[FontRef<'static>],
    size: f32,
    right_x: i32,
    top_y: i32,
    text: &str,
    color: Rgba<u8>,
) {
    let w = measure_text(font, fallbacks, size, text) as i32;
    draw_text(img, font, fallbacks, size, right_x - w, top_y, text, color);
}

#[allow(clippy::too_many_arguments)]
fn draw_text(
    img: &mut RgbaImage,
    font: &FontRef<'_>,
    fallbacks: &[FontRef<'static>],
    size: f32,
    start_x: i32,
    top_y: i32,
    text: &str,
    color: Rgba<u8>,
) {
    let scale = PxScale::from(size);
    let baseline = top_y as f32 + font.as_scaled(scale).ascent();
    let mut caret_x = start_x as f32;

    for ch in text.chars() {
        let f = pick_font_for_char(font, fallbacks, ch);
        let scaled = f.as_scaled(scale);
        let gid = f.glyph_id(ch);
        let glyph = gid.with_scale_and_position(scale, ab_glyph::point(caret_x, baseline));
        if let Some(outlined) = f.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            outlined.draw(|gx, gy, cov| {
                let px = bounds.min.x as i32 + gx as i32;
                let py = bounds.min.y as i32 + gy as i32;
                if px >= 0 && py >= 0 && (px as u32) < img.width() && (py as u32) < img.height() {
                    let alpha = cov.clamp(0.0, 1.0);
                    if alpha > 0.01 {
                        let dst = img.get_pixel(px as u32, py as u32);
                        let blend = |s: u8, d: u8| -> u8 {
                            ((s as f32 * alpha) + (d as f32 * (1.0 - alpha))).round() as u8
                        };
                        img.put_pixel(
                            px as u32,
                            py as u32,
                            Rgba([
                                blend(color[0], dst[0]),
                                blend(color[1], dst[1]),
                                blend(color[2], dst[2]),
                                0xFF,
                            ]),
                        );
                    }
                }
            });
        }
        caret_x += scaled.h_advance(gid);
    }
}

fn fmt_durasi(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    let (j, m) = (s / 3600, (s % 3600) / 60);
    if j > 0 {
        format!("{j} JAM {m:02} MNT")
    } else {
        format!("{m} MNT {:02} DTK", s % 60)
    }
}

fn fmt_nama_bulan_panjang(periode: &str) -> String {
    const NAMA: [&str; 12] = [
        "Januari",
        "Februari",
        "Maret",
        "April",
        "Mei",
        "Juni",
        "Juli",
        "Agustus",
        "September",
        "Oktober",
        "November",
        "Desember",
    ];
    if let Some((y, m)) = periode.split_once('-') {
        if let Ok(bulan) = m.parse::<usize>() {
            if (1..=12).contains(&bulan) {
                return format!("{} {y}", NAMA[bulan - 1]);
            }
        }
    }
    periode.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::stats::{TopArtistStat, TopTrackStat};

    #[test]
    fn render_recap_card_png_valid_1080x1350() {
        let mut dist = vec![0i64; 24];
        dist[22] = 4_200_000;
        dist[21] = 2_100_000;
        let rekap = RekapBulanan {
            periode: "2026-12".into(),
            total_ms: 46_800_000,
            jumlah_putar: 84,
            lagu_unik: 32,
            artis_unik: 14,
            hari_aktif: 19,
            hari_teraktif: Some("2026-12-08".into()),
            hari_teraktif_ms: 7_200_000,
            jam_puncak: Some(22),
            distribusi_jam: dist,
            sedang_berjalan: true,
            kode_pita: "KST-2612".into(),
            tier_pita_kode: "TYPE II".into(),
            tier_pita_label: "C-90 CHROME".into(),
            persona_kode: "NIGHT OWL".into(),
            persona_judul: "PITA LARUT".into(),
            persona_subjudul: "Paling aktif memutar musik larut malam".into(),
            top_lagu: vec![TopTrackStat {
                video_id: "abc".into(),
                judul: "Lagu Malam yang Panjang Sekali Judulnya".into(),
                artis: "星街すいせい / 周杰倫".into(),
                total_ms: 3_600_000,
                putaran: 12,
            }],
            top_artis: vec![TopArtistStat {
                artis: "Artis Malam".into(),
                total_ms: 3_600_000,
                putaran: 12,
                jumlah_lagu: 1,
            }],
            delta_total_ms_persen: Some(18.5),
        };

        let png = render_recap_card_png(&rekap, Some("Operator")).expect("render PNG");
        assert!(
            png.starts_with(b"\x89PNG\r\n\x1a\n"),
            "harus memiliki header PNG valid"
        );
        let decoded = image::load_from_memory(&png).expect("decode PNG");
        assert_eq!(decoded.width(), 1080);
        assert_eq!(decoded.height(), 1350);
    }
}
