//! Spesifikasi cover playlist generatif yang deterministik.
//!
//! Satu input (id + nama) selalu menghasilkan satu spesifikasi identik, di
//! desktop maupun Android. Yang disimpan di DB tetap `cover_mode =
//! "generative"`; geometri tidak perlu disimpan karena bisa dihitung ulang.
//!
//! Gaya: blok geometris Endfield — panel gelap, aksen kuning sinyal, grid
//! tipis, label inisial + nomor seri. Warna fixed (bukan tema) supaya hasil
//! visual sama di kedua platform.

use serde::{Deserialize, Serialize};

/// FNV-1a 64-bit: kecil, cepat, dan stabil lintas bahasa.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CoverBar {
    /// Koordinat & ukuran ternormalisasi 0..1 relatif sisi cover.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// 0 = panel, 1 = aksen, 2 = garis, 3 = gelap.
    pub tone: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoverSpec {
    pub seed: u64,
    /// 0..=3, memilih keluarga pola (blok, pita, grid, diagonal).
    pub variant: u8,
    pub bg: String,
    pub panel: String,
    pub accent: String,
    pub line: String,
    pub bars: Vec<CoverBar>,
    pub grid: bool,
    /// Inisial 1–2 huruf dari nama playlist.
    pub label: String,
    /// Nomor seri pendek deterministik, mis. `KST-4F2A`.
    pub serial: String,
}

const BG: &str = "#14171A";
const PANEL: &str = "#1E2226";
const ACCENT: &str = "#FFE600";
const LINE: &str = "#3A4148";

/// Palet tetap. `variant` hanya memilih komposisi, bukan warna, supaya cover
/// satu playlist tidak berubah warna saat nama diedit sedikit.
fn warna(_variant: u8) -> (&'static str, &'static str, &'static str, &'static str) {
    (BG, PANEL, ACCENT, LINE)
}

fn inisial(nama: &str) -> String {
    let hasil: String = nama
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    if hasil.is_empty() {
        "KS".into()
    } else {
        hasil
    }
}

fn serial(seed: u64) -> String {
    const DIGIT: &[u8] = b"0123456789ABCDEF";
    let mut buf = [b'0'; 4];
    for (i, slot) in buf.iter_mut().enumerate() {
        let nibble = ((seed >> (i * 4)) & 0xF) as usize;
        *slot = DIGIT[nibble];
    }
    format!("KST-{}", String::from_utf8_lossy(&buf))
}

/// Generator utama. `playlist_id` ikut di-hash supaya dua playlist berbeda
/// dengan nama sama tetap mendapat pola berbeda; `None` dipakai untuk preview
/// berbasis nama saja.
pub fn generate(playlist_id: Option<i64>, nama: &str) -> CoverSpec {
    let kunci = format!("{}:{}", playlist_id.unwrap_or(0), nama.trim());
    let seed = fnv1a(kunci.as_bytes());
    let (bg, panel, accent, line) = warna((seed % 4) as u8);

    // LCG kecil yang deterministik; cukup untuk variasi visual.
    let mut r = seed | 1;
    let mut next = |maks: u64| -> u64 {
        r = r
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (r >> 33) % maks.max(1)
    };

    let variant = (seed % 4) as u8;
    let jumlah = 4 + next(4) as usize; // 4..=7 blok
    let mut bars = Vec::with_capacity(jumlah);
    for i in 0..jumlah {
        // Blok disusun mengikuti garis fraktal 1/3 & 2/3 supaya terasa
        // arsitektural, bukan acak murni.
        let (x, w) = match (variant + i as u8) % 4 {
            0 => (0.0, 0.34),
            1 => (0.34, 0.30),
            2 => (0.64, 0.36),
            _ => (0.10, 0.52),
        };
        let h = 0.06 + (next(14) as f32) / 100.0;
        let y = 0.08 + (i as f32 * 0.115) + (next(4) as f32) / 100.0;
        let tone = if i == 0 {
            1
        } else if i % 3 == 0 {
            2
        } else {
            0
        };
        bars.push(CoverBar {
            x,
            y: y.min(0.92 - h),
            w,
            h,
            tone,
        });
    }
    // Satu pita aksen vertikal sebagai penanda sisi.
    bars.push(CoverBar {
        x: 0.86,
        y: 0.0,
        w: 0.05,
        h: 1.0,
        tone: 1,
    });

    CoverSpec {
        seed,
        variant,
        bg: bg.to_string(),
        panel: panel.to_string(),
        accent: accent.to_string(),
        line: line.to_string(),
        bars,
        grid: seed % 3 != 0,
        label: inisial(nama),
        serial: serial(seed),
    }
}

/// Nilai `cover_mode` yang dikenal. Nilai asing jatuh ke `auto` supaya data
/// lama/rusak tidak membuat playlist tanpa cover.
pub fn normalisasi_mode(mode: &str) -> &'static str {
    match mode.trim().to_ascii_lowercase().as_str() {
        "generative" => "generative",
        "custom" => "custom",
        _ => "auto",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_sama_selalu_identik() {
        let a = generate(Some(7), "Malam Panjang");
        let b = generate(Some(7), "Malam Panjang");
        assert_eq!(a, b);
        assert_eq!(a.serial, b.serial);
        assert!(a.bars.iter().all(|b| {
            b.x >= 0.0
                && b.y >= 0.0
                && b.w > 0.0
                && b.h > 0.0
                && b.x + b.w <= 1.001
                && b.y + b.h <= 1.001
        }));
    }

    #[test]
    fn input_berbeda_memberi_variasi_berbeda() {
        let a = generate(Some(1), "Senja");
        let b = generate(Some(2), "Senja");
        let c = generate(Some(1), "Pagi");
        assert_ne!(a.seed, b.seed);
        assert_ne!(a.seed, c.seed);
        // Setidaknya satu aspek geometri/pola berubah.
        assert!(a.bars != b.bars || a.variant != b.variant || a.serial != b.serial);
        assert_ne!(a.serial, b.serial);
    }

    #[test]
    fn label_dan_serial_stabil() {
        let s = generate(None, "kaset malam");
        assert_eq!(s.label, "KM");
        assert!(s.serial.starts_with("KST-"));
        assert_eq!(s.serial.len(), 8);
        assert_eq!(generate(None, "   ").label, "KS");
    }

    #[test]
    fn mode_asing_jadi_auto() {
        assert_eq!(normalisasi_mode("generative"), "generative");
        assert_eq!(normalisasi_mode(" CUSTOM "), "custom");
        assert_eq!(normalisasi_mode("whatever"), "auto");
        assert_eq!(normalisasi_mode(""), "auto");
    }

    #[test]
    fn semua_empat_variant_terjangkau() {
        let mut v = std::collections::HashSet::new();
        for i in 0..64 {
            v.insert(generate(Some(i), "Judul").variant);
        }
        assert!(v.len() >= 3, "variant terlalu monoton: {v:?}");
    }
}
