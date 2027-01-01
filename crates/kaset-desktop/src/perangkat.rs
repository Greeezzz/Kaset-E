//! Pemantau perangkat keluaran audio.
//!
//! `rodio 0.20` tidak memberi kait ke callback galat cpal, jadi saat headset
//! atau Bluetooth dicabut Windows menggugurkan stream (`AUDCLNT_E_DEVICE_
//! INVALIDATED`) tanpa ada yang memberi tahu aplikasi: sink tetap mengaku
//! "memutar", posisi tidak maju, dan tombol Play hanya men-toggle sink mati.
//!
//! Modul ini memutuskan, dari daftar perangkat yang terlihat, apakah stream
//! yang sedang terbuka sudah mati. Logikanya murni (waktu dan daftar perangkat
//! dimasukkan dari luar) supaya bisa diuji tanpa kartu suara.

/// Lama posisi tidak maju (saat berstatus memutar) sebelum dicurigai mati.
pub const BATAS_MACET_MS: u64 = 3_000;
/// Jarak antar pemeriksaan daftar perangkat (enumerasi WASAPI tidak gratis).
pub const JEDA_PERIKSA_MS: u64 = 750;

/// Perangkat keluaran yang terlihat sistem saat ini.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DaftarPerangkat {
    /// Nama semua perangkat keluaran yang aktif.
    pub semua: Vec<String>,
    /// Nama perangkat keluaran bawaan sistem (`None` = tidak ada).
    pub bawaan: Option<String>,
}

/// Baca daftar perangkat dari cpal. `None` bila sistem menolak enumerasi
/// (dianggap tidak tahu, bukan "perangkat hilang").
pub fn baca_daftar() -> Option<DaftarPerangkat> {
    use rodio::cpal::traits::{DeviceTrait, HostTrait};
    let host = rodio::cpal::default_host();
    let semua = host
        .output_devices()
        .ok()?
        .filter_map(|d| d.name().ok())
        .collect();
    let bawaan = host.default_output_device().and_then(|d| d.name().ok());
    Some(DaftarPerangkat { semua, bawaan })
}

/// Nama perangkat bawaan sekarang (dipakai saat membuka stream baru).
pub fn nama_bawaan() -> Option<String> {
    use rodio::cpal::traits::{DeviceTrait, HostTrait};
    rodio::cpal::default_host()
        .default_output_device()
        .and_then(|d| d.name().ok())
}

/// Nama perangkat yang aman dipantau: hanya bila namanya benar-benar muncul
/// di daftar enumerasi. Sebagian backend (mis. ALSA) menamai perangkat bawaan
/// dengan label yang tidak ada di daftar; memantau nama seperti itu akan
/// menganggapnya "dicabut" terus-menerus.
pub fn nama_terpantau(nama: Option<String>, daftar: Option<&DaftarPerangkat>) -> Option<String> {
    let daftar = daftar?;
    nama.filter(|n| daftar.semua.iter().any(|x| x == n))
}

/// Pantau stream yang sedang terbuka.
#[derive(Debug, Clone)]
pub struct Pantau {
    nama_dibuka: Option<String>,
    posisi_terakhir: u64,
    sejak_ms: u64,
    cek_terakhir_ms: Option<u64>,
}

impl Pantau {
    pub fn baru(nama_dibuka: Option<String>, sekarang_ms: u64) -> Self {
        Self {
            nama_dibuka,
            posisi_terakhir: 0,
            sejak_ms: sekarang_ms,
            cek_terakhir_ms: None,
        }
    }

    /// Apakah sudah waktunya memeriksa daftar perangkat lagi?
    pub fn waktunya_periksa(&mut self, sekarang_ms: u64) -> bool {
        match self.cek_terakhir_ms {
            Some(t) if sekarang_ms.saturating_sub(t) < JEDA_PERIKSA_MS => false,
            _ => {
                self.cek_terakhir_ms = Some(sekarang_ms);
                true
            }
        }
    }

    /// Paksa pemeriksaan berikutnya jalan sekarang (mis. tepat saat Play).
    pub fn paksa_periksa(&mut self) {
        self.cek_terakhir_ms = None;
    }

    /// Reset acuan posisi saat lagu baru mulai diputar agar posisi lagu lama
    /// tidak memicu deteksi macet palsu.
    pub fn reset_posisi(&mut self, posisi_ms: u64, sekarang_ms: u64) {
        self.posisi_terakhir = posisi_ms;
        self.sejak_ms = sekarang_ms;
    }

    /// `true` bila audio berstatus memutar dan data TIDAK sedang menunggu
    /// jaringan (`!sedang_buffering`), namun posisi sama sekali tidak maju
    /// selama >= [`BATAS_MACET_MS`] — tanda thread callback WASAPI/cpal mati
    /// diam-diam (mis. terputus saat main game fullscreen) meski nama perangkat
    /// masih sama.
    pub fn stream_macet_lokal(
        &self,
        sekarang_ms: u64,
        sedang_memutar: bool,
        sedang_buffering: bool,
    ) -> bool {
        sedang_memutar
            && !sedang_buffering
            && sekarang_ms.saturating_sub(self.sejak_ms) >= BATAS_MACET_MS
    }

    /// `true` bila stream yang terbuka sudah pasti/hampir pasti mati.
    ///
    /// - Perangkat yang dibuka tidak ada lagi di daftar → mati (dicabut).
    /// - Posisi macet ≥ [`BATAS_MACET_MS`] saat seharusnya memutar **dan**
    ///   perangkat bawaan sudah beda → mati (endpoint dipindah driver).
    ///   Macet saja tidak cukup: jaringan lambat juga menahan posisi.
    pub fn mati(
        &mut self,
        sekarang_ms: u64,
        posisi_ms: u64,
        sedang_memutar: bool,
        daftar: Option<&DaftarPerangkat>,
    ) -> bool {
        if !sedang_memutar || posisi_ms != self.posisi_terakhir {
            self.posisi_terakhir = posisi_ms;
            self.sejak_ms = sekarang_ms;
        }
        let (Some(daftar), Some(nama)) = (daftar, self.nama_dibuka.as_deref()) else {
            return false;
        };
        if !daftar.semua.iter().any(|n| n == nama) {
            return true;
        }
        let macet = sedang_memutar && sekarang_ms.saturating_sub(self.sejak_ms) >= BATAS_MACET_MS;
        macet && daftar.bawaan.as_deref() != Some(nama)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn daftar(semua: &[&str], bawaan: Option<&str>) -> DaftarPerangkat {
        DaftarPerangkat {
            semua: semua.iter().map(|s| s.to_string()).collect(),
            bawaan: bawaan.map(str::to_string),
        }
    }

    #[test]
    fn perangkat_masih_ada_tidak_dianggap_mati() {
        let mut p = Pantau::baru(Some("Headset".into()), 0);
        let d = daftar(&["Headset", "Speaker"], Some("Headset"));
        for t in 0..20u64 {
            assert!(!p.mati(t * 500, t * 500, true, Some(&d)));
        }
    }

    #[test]
    fn headset_dicabut_langsung_terdeteksi() {
        let mut p = Pantau::baru(Some("Headset".into()), 0);
        let d = daftar(&["Speaker"], Some("Speaker"));
        assert!(p.mati(500, 500, true, Some(&d)));
    }

    #[test]
    fn tanpa_perangkat_sama_sekali_dianggap_mati() {
        let mut p = Pantau::baru(Some("Headset".into()), 0);
        let d = daftar(&[], None);
        assert!(p.mati(500, 500, true, Some(&d)));
    }

    #[test]
    fn menancap_headset_baru_tidak_menjeda_lagu_di_speaker() {
        // Bawaan pindah ke headset, tapi speaker (yang dibuka) masih ada dan
        // posisinya terus maju: lagu tidak boleh dijeda.
        let mut p = Pantau::baru(Some("Speaker".into()), 0);
        let d = daftar(&["Speaker", "Headset"], Some("Headset"));
        for t in 0..20u64 {
            assert!(!p.mati(t * 500, t * 500, true, Some(&d)));
        }
    }

    #[test]
    fn macet_saja_tidak_cukup_misal_jaringan_lambat() {
        let mut p = Pantau::baru(Some("Speaker".into()), 0);
        let d = daftar(&["Speaker"], Some("Speaker"));
        assert!(!p.mati(0, 1_000, true, Some(&d)));
        assert!(!p.mati(10_000, 1_000, true, Some(&d)));
    }

    #[test]
    fn macet_dan_bawaan_pindah_dianggap_mati() {
        let mut p = Pantau::baru(Some("Speaker".into()), 0);
        let d = daftar(&["Speaker", "Headset"], Some("Headset"));
        assert!(!p.mati(0, 1_000, true, Some(&d)));
        assert!(!p.mati(2_000, 1_000, true, Some(&d)));
        assert!(p.mati(3_000, 1_000, true, Some(&d)));
    }

    #[test]
    fn jeda_manual_tidak_dihitung_macet() {
        let mut p = Pantau::baru(Some("Speaker".into()), 0);
        let d = daftar(&["Speaker", "Headset"], Some("Headset"));
        for t in 0..20u64 {
            assert!(!p.mati(t * 1_000, 1_000, false, Some(&d)));
        }
    }

    #[test]
    fn enumerasi_gagal_berarti_tidak_tahu() {
        let mut p = Pantau::baru(Some("Headset".into()), 0);
        assert!(!p.mati(10_000, 0, true, None));
        let mut q = Pantau::baru(None, 0);
        assert!(!q.mati(10_000, 0, true, Some(&daftar(&[], None))));
    }

    #[test]
    fn nama_di_luar_daftar_tidak_dipantau() {
        let d = daftar(&["Speaker"], Some("default"));
        assert_eq!(
            nama_terpantau(Some("Speaker".into()), Some(&d)).as_deref(),
            Some("Speaker")
        );
        assert_eq!(nama_terpantau(Some("default".into()), Some(&d)), None);
        assert_eq!(nama_terpantau(Some("Speaker".into()), None), None);
        // Tanpa nama terpantau, stream tidak pernah dianggap mati.
        let mut p = Pantau::baru(None, 0);
        assert!(!p.mati(60_000, 0, true, Some(&d)));
    }

    #[test]
    fn paksa_periksa_melewati_jeda() {
        let mut p = Pantau::baru(None, 0);
        assert!(p.waktunya_periksa(0));
        assert!(!p.waktunya_periksa(10));
        p.paksa_periksa();
        assert!(p.waktunya_periksa(11));
    }

    #[test]
    fn periksa_dibatasi_jedanya() {
        let mut p = Pantau::baru(None, 0);
        assert!(p.waktunya_periksa(0));
        assert!(!p.waktunya_periksa(JEDA_PERIKSA_MS - 1));
        assert!(p.waktunya_periksa(JEDA_PERIKSA_MS));
    }

    #[test]
    fn macet_lokal_tanpa_buffering_terdeteksi_meski_nama_perangkat_sama() {
        let mut p = Pantau::baru(Some("Headphones".into()), 0);
        let d = daftar(&["Headphones"], Some("Headphones"));
        // Posisi 0 tidak maju selama 3 detik saat Playing & bukan buffering.
        assert!(!p.mati(0, 0, true, Some(&d)));
        assert!(!p.stream_macet_lokal(2_000, true, false));
        // Saat sedang buffering jaringan: TIDAK dianggap WASAPI mati.
        assert!(!p.stream_macet_lokal(3_500, true, true));
        // Bukan buffering & posisi macet >= 3 detik: WASAPI mati terdeteksi!
        assert!(p.stream_macet_lokal(3_000, true, false));
        // Reset saat lagu baru mulai -> timer kembali bersih.
        p.reset_posisi(0, 3_000);
        assert!(!p.stream_macet_lokal(4_000, true, false));
    }
}
