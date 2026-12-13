//! Suara mekanik dek kaset, disintesis prosedural (tanpa berkas audio).
//!
//! Dipakai desktop (dicampur lewat output rodio) dan Android (FFI → `AudioTrack`
//! sonifikasi), jadi karakter suaranya identik. Hasil deterministik.

/// Jenis suara mekanik.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SfxDek {
    /// Tombol Play/Pause.
    PutarJeda,
    /// Sakelar Next/Prev.
    Ganti,
    /// Latch Dek Kaset dibuka.
    BukaDek,
    /// Dek Kaset ditutup/eject.
    TutupDek,
}

impl SfxDek {
    pub const SEMUA: [SfxDek; 4] = [
        SfxDek::PutarJeda,
        SfxDek::Ganti,
        SfxDek::BukaDek,
        SfxDek::TutupDek,
    ];

    /// Kode stabil untuk FFI.
    pub fn kode(self) -> &'static str {
        match self {
            SfxDek::PutarJeda => "play",
            SfxDek::Ganti => "skip",
            SfxDek::BukaDek => "open",
            SfxDek::TutupDek => "close",
        }
    }

    pub fn dari_kode(kode: &str) -> Option<Self> {
        Self::SEMUA.into_iter().find(|s| s.kode() == kode)
    }
}

/// Satu benturan mekanik: desis pendek + dua resonansi teredam.
struct Ketuk {
    mulai_ms: f32,
    amp: f32,
    /// Resonansi badan (Hz) dan klik tajam (Hz).
    badan_hz: f32,
    klik_hz: f32,
    /// Konstanta peluruhan (ms).
    luruh_ms: f32,
}

const fn ketuk(mulai_ms: f32, amp: f32, badan_hz: f32, klik_hz: f32, luruh_ms: f32) -> Ketuk {
    Ketuk {
        mulai_ms,
        amp,
        badan_hz,
        klik_hz,
        luruh_ms,
    }
}

/// Puncak keluaran: sengaja rendah supaya tidak menutupi musik.
const PUNCAK: f32 = 0.32;

fn resep(jenis: SfxDek) -> (f32, &'static [Ketuk]) {
    const PUTAR: [Ketuk; 2] = [
        ketuk(0.0, 1.0, 190.0, 2_600.0, 7.0),
        ketuk(22.0, 0.45, 320.0, 3_400.0, 4.0),
    ];
    const GANTI: [Ketuk; 2] = [
        ketuk(0.0, 0.6, 420.0, 3_800.0, 3.5),
        ketuk(34.0, 0.8, 260.0, 3_000.0, 5.0),
    ];
    const BUKA: [Ketuk; 3] = [
        ketuk(0.0, 0.55, 300.0, 3_200.0, 4.0),
        ketuk(48.0, 1.0, 130.0, 1_700.0, 16.0),
        ketuk(105.0, 0.35, 240.0, 2_200.0, 9.0),
    ];
    const TUTUP: [Ketuk; 2] = [
        ketuk(0.0, 0.5, 260.0, 2_800.0, 5.0),
        ketuk(62.0, 1.0, 105.0, 1_400.0, 20.0),
    ];
    match jenis {
        SfxDek::PutarJeda => (70.0, &PUTAR),
        SfxDek::Ganti => (80.0, &GANTI),
        SfxDek::BukaDek => (170.0, &BUKA),
        SfxDek::TutupDek => (160.0, &TUTUP),
    }
}

/// Sintesis sampel mono `f32` pada `sample_rate`.
pub fn sintesis(jenis: SfxDek, sample_rate: u32) -> Vec<f32> {
    let sr = sample_rate.clamp(8_000, 192_000) as f32;
    let (durasi_ms, daftar) = resep(jenis);
    let n = (sr * durasi_ms / 1_000.0) as usize;
    let mut out = vec![0.0_f32; n];
    let mut acak: u32 = 0x9E37_79B9 ^ (jenis as u32 + 1);
    let tau = 2.0 * std::f32::consts::PI;
    for k in daftar {
        let awal = (sr * k.mulai_ms / 1_000.0) as usize;
        let mut desis_lalu = 0.0_f32;
        for (i, s) in out.iter_mut().enumerate().skip(awal) {
            let t = (i - awal) as f32 / sr;
            let env = (-t * 1_000.0 / k.luruh_ms).exp();
            if env < 1e-4 {
                break;
            }
            acak ^= acak << 13;
            acak ^= acak >> 17;
            acak ^= acak << 5;
            let derau = (acak as f32 / u32::MAX as f32) * 2.0 - 1.0;
            // Selisih orde satu: desis bernada tinggi, mirip gesekan logam.
            let desis = derau - desis_lalu;
            desis_lalu = derau;
            let badan = (tau * k.badan_hz * t).sin();
            let klik = (tau * k.klik_hz * t).sin() * (-t * 3_000.0 / k.luruh_ms).exp();
            *s += k.amp * env * (0.55 * badan + 0.35 * klik + 0.18 * desis);
        }
    }
    let maks = out.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    let skala = if maks > 0.0 { PUNCAK / maks } else { 0.0 };
    // Fade-in 0.5 ms dan fade-out 6 ms: tidak ada klik digital di ujung.
    let masuk = (sr * 0.0005).max(1.0);
    let keluar = (sr * 0.006).max(1.0);
    for (i, s) in out.iter_mut().enumerate() {
        let a = (i as f32 / masuk).min(1.0);
        let b = ((n - 1 - i) as f32 / keluar).min(1.0);
        *s *= skala * a * b;
    }
    out
}

/// PCM 16-bit little-endian mono (untuk `AudioTrack` Android).
pub fn sintesis_pcm16(jenis: SfxDek, sample_rate: u32) -> Vec<u8> {
    sintesis(jenis, sample_rate)
        .into_iter()
        .flat_map(|v| ((v.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pendek_pelan_dan_tanpa_ujung_tajam() {
        for j in SfxDek::SEMUA {
            let s = sintesis(j, 44_100);
            assert!(!s.is_empty() && s.len() < 44_100 / 4, "{j:?}");
            assert!(s.iter().all(|v| v.is_finite() && v.abs() <= PUNCAK + 1e-6));
            assert!(s.iter().any(|v| v.abs() > PUNCAK * 0.9));
            assert_eq!(s[0], 0.0);
            assert_eq!(*s.last().unwrap(), 0.0);
            assert_eq!(s, sintesis(j, 44_100), "harus deterministik");
            assert_eq!(sintesis_pcm16(j, 44_100).len(), s.len() * 2);
            assert_eq!(SfxDek::dari_kode(j.kode()), Some(j));
        }
        assert_eq!(SfxDek::dari_kode("x"), None);
    }
}
