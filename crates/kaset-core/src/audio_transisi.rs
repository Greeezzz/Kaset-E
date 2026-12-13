//! Transisi antar-lagu (v1.3.0 Batch 3): mode gapless/crossfade, kurva
//! *equal-power*, dan aturan kapan sebuah transisi aman dijalankan.
//!
//! Tidak ada dependensi audio. Desktop memakai modul ini langsung; Android
//! memanggil [`fade_ms`] lewat FFI dan menyalin [`gain_keluar`]/[`gain_masuk`]
//! di `audio/PemudarTransisi.kt` — ubah keduanya sekaligus.
//!
//! Aturan hanya berlaku untuk transisi **alami** (lagu habis sendiri). Skip
//! manual, seek, dan jeda selalu membatalkan transisi.

use std::f32::consts::FRAC_PI_2;

/// Durasi crossfade terpendek (detik).
pub const CROSSFADE_MIN_DTK: u8 = 1;
/// Durasi crossfade terpanjang (detik).
pub const CROSSFADE_MAKS_DTK: u8 = 12;
/// Durasi crossfade awal (detik).
pub const CROSSFADE_AWAL_DTK: u8 = 4;
/// Sisa waktu lagu (di luar durasi fade) saat lagu berikutnya mulai disiapkan.
const SIAPKAN_SISA_MS: u64 = 45_000;

/// Cara berpindah ke lagu berikutnya saat lagu aktif habis.
///
/// Default [`ModeTransisi::Gapless`]: kalau lagu berikutnya belum siap,
/// perilakunya persis sama dengan versi sebelumnya (tidak ada regresi), dan
/// Android memang sudah pre-queue sejak v1.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModeTransisi {
    Mati,
    #[default]
    Gapless,
    Crossfade,
}

impl ModeTransisi {
    pub const SEMUA: [ModeTransisi; 3] = [Self::Mati, Self::Gapless, Self::Crossfade];

    /// Kode stabil yang disimpan di DB / dikirim lewat FFI.
    pub fn kode(self) -> &'static str {
        match self {
            Self::Mati => "off",
            Self::Gapless => "gapless",
            Self::Crossfade => "crossfade",
        }
    }

    pub fn dari_kode(kode: &str) -> Option<Self> {
        Self::SEMUA.into_iter().find(|m| m.kode() == kode)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mati => "MATI",
            Self::Gapless => "GAPLESS",
            Self::Crossfade => "CROSSFADE",
        }
    }
}

/// Jepit durasi ke `1..=12` detik.
pub fn jepit_crossfade(detik: u32) -> u8 {
    detik.clamp(u32::from(CROSSFADE_MIN_DTK), u32::from(CROSSFADE_MAKS_DTK)) as u8
}

/// Lagu minimal sepanjang ini agar boleh di-crossfade: `2 × fade + 4` detik.
pub fn durasi_minimal_ms(detik: u8) -> u64 {
    (2 * u64::from(jepit_crossfade(u32::from(detik))) + 4) * 1_000
}

/// Durasi crossfade (ms) untuk transisi alami `kini → berikut`; `0` = tanpa
/// crossfade. Durasi yang tidak diketahui (`0`) dianggap tidak aman.
pub fn fade_ms(mode: ModeTransisi, detik: u8, durasi_kini_ms: u64, durasi_berikut_ms: u64) -> u64 {
    if mode != ModeTransisi::Crossfade {
        return 0;
    }
    let minimal = durasi_minimal_ms(detik);
    if durasi_kini_ms < minimal || durasi_berikut_ms < minimal {
        return 0;
    }
    u64::from(jepit_crossfade(u32::from(detik))) * 1_000
}

/// Sudah waktunya mengunduh lagu berikutnya untuk disambung?
pub fn saatnya_siapkan(posisi_ms: u64, durasi_ms: u64, fade_ms: u64) -> bool {
    durasi_ms > 0 && durasi_ms.saturating_sub(posisi_ms) <= SIAPKAN_SISA_MS + fade_ms
}

/// Gain lagu yang keluar pada progres `t` (0 = awal fade, 1 = selesai).
pub fn gain_keluar(t: f32) -> f32 {
    let t = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        1.0
    };
    (t * FRAC_PI_2).cos().max(0.0)
}

/// Gain lagu yang masuk pada progres `t`. `keluar² + masuk² = 1`.
pub fn gain_masuk(t: f32) -> f32 {
    let t = if t.is_finite() {
        t.clamp(0.0, 1.0)
    } else {
        1.0
    };
    (t * FRAC_PI_2).sin().max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_power_di_sepanjang_fade() {
        for i in 0..=100 {
            let t = i as f32 / 100.0;
            let (a, b) = (gain_keluar(t), gain_masuk(t));
            assert!((a * a + b * b - 1.0).abs() < 1e-5, "t={t}");
        }
        assert_eq!((gain_keluar(0.0), gain_masuk(0.0)), (1.0, 0.0));
        assert!(gain_keluar(1.0) < 1e-6 && (gain_masuk(1.0) - 1.0).abs() < 1e-6);
        assert!(gain_keluar(f32::NAN) < 1e-6);
        assert!((gain_masuk(7.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn lagu_pendek_atau_tak_diketahui_tidak_di_crossfade() {
        let m = ModeTransisi::Crossfade;
        // 4 dtk → minimal 12 dtk.
        assert_eq!(durasi_minimal_ms(4), 12_000);
        assert_eq!(fade_ms(m, 4, 12_000, 12_000), 4_000);
        assert_eq!(fade_ms(m, 4, 11_999, 200_000), 0);
        assert_eq!(fade_ms(m, 4, 200_000, 11_999), 0);
        assert_eq!(fade_ms(m, 4, 0, 200_000), 0);
        assert_eq!(fade_ms(m, 4, 200_000, 0), 0);
        assert_eq!(fade_ms(ModeTransisi::Gapless, 4, 200_000, 200_000), 0);
        assert_eq!(fade_ms(ModeTransisi::Mati, 4, 200_000, 200_000), 0);
    }

    #[test]
    fn durasi_dijepit_dan_kode_bolak_balik() {
        assert_eq!(jepit_crossfade(0), 1);
        assert_eq!(jepit_crossfade(99), 12);
        assert_eq!(
            fade_ms(ModeTransisi::Crossfade, 99, 300_000, 300_000),
            12_000
        );
        for m in ModeTransisi::SEMUA {
            assert_eq!(ModeTransisi::dari_kode(m.kode()), Some(m));
        }
        assert_eq!(ModeTransisi::dari_kode("x"), None);
        assert_eq!(ModeTransisi::default(), ModeTransisi::Gapless);
    }

    #[test]
    fn jendela_persiapan() {
        assert!(!saatnya_siapkan(0, 200_000, 0));
        assert!(saatnya_siapkan(155_000, 200_000, 0));
        assert!(!saatnya_siapkan(150_000, 200_000, 4_000));
        assert!(saatnya_siapkan(151_000, 200_000, 4_000));
        assert!(!saatnya_siapkan(10, 0, 0));
    }
}
