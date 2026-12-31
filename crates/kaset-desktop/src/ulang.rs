//! Kebijakan putar ulang otomatis (Repeat One / Repeat All).
//!
//! Dulu setiap putaran lagu = resolve InnerTube baru + unduh baru, dan satu
//! kegagalan saja (cooldown bot-check, HTTP 403/410, jaringan putus sesaat)
//! berakhir sebagai status `Error` tanpa percobaan lagi: musik berhenti
//! setelah beberapa putaran dan tidak jalan lagi. Sekarang:
//!
//! 1. URL stream hasil resolve disimpan untuk putaran berikutnya selama masih
//!    jauh dari kedaluwarsa ([`layak_simpan`]), jadi putaran ke-2, ke-3, … tidak
//!    menyentuh InnerTube sama sekali.
//! 2. Bila putaran otomatis gagal karena sebab yang mungkin sementara, mulai
//!    ulang dengan resolve baru, berbatas [`MAKS_PERCOBAAN`] kali dengan jeda
//!    bertahap. Lewat batas itu berhenti dan memberi tahu pengguna (tidak ada
//!    loop tak berujung saat offline).
//!
//! Semua keputusan di sini murni (waktu dimasukkan dari luar) supaya bisa
//! diuji tanpa audio maupun jaringan.

use kaset_core::models::ResolvedStream;

/// Milidetik monoton sejak pemanggilan pertama (jam untuk jadwal percobaan).
pub fn jam_ms() -> u64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static MULAI: OnceLock<Instant> = OnceLock::new();
    MULAI.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Banyak percobaan ulang beruntun sebelum menyerah.
pub const MAKS_PERCOBAAN: u32 = 3;
/// Jeda sebelum percobaan ke-1, ke-2, ke-3 (ms).
const JEDA_MS: [u64; MAKS_PERCOBAAN as usize] = [1_500, 4_000, 10_000];
/// URL baru disimpan untuk putaran berikutnya hanya bila masih berlaku lebih
/// lama dari ini; sisanya dianggap terlalu mepet kedaluwarsa.
pub const SISA_MINIMAL_MS: i64 = 5 * 60_000;

/// URL ini layak dipakai lagi pada putaran berikutnya?
pub fn layak_simpan(stream: &ResolvedStream, sekarang_ms: i64) -> bool {
    stream.expires_at_ms.saturating_sub(sekarang_ms) >= SISA_MINIMAL_MS
}

/// Galat video tidak tersedia secara permanen di YouTube (dihapus, privat,
/// dibatasi umur/wilayah). Beda dari galat perangkat audio atau jaringan.
pub fn galat_tidak_tersedia(galat: &str) -> bool {
    let lower = galat.to_ascii_lowercase();
    [
        "[usia]",
        "dibatasi",
        "[privat]",
        "[wilayah]",
        "[dihapus]",
        "video unavailable",
        "private video",
        "deleted video",
        "this video has been removed",
        "video tidak tersedia",
    ]
    .iter()
    .any(|k| lower.contains(k))
}

/// Galat yang tidak akan sembuh dengan mengulang (dibatasi umur, privat,
/// tidak ada perangkat audio, dst.).
pub fn galat_permanen(galat: &str) -> bool {
    galat.contains("Perangkat audio") || galat_tidak_tersedia(galat)
}

/// Keputusan setelah sebuah putaran otomatis gagal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keputusan {
    /// Bukan putaran otomatis, atau galat permanen: tampilkan galatnya.
    Tampilkan,
    /// Mulai ulang (dengan resolve baru) setelah `ms` milidetik.
    CobaLagi { ms: u64, ke: u32 },
    /// Batas percobaan habis: tampilkan galatnya.
    Menyerah,
}

#[derive(Debug, Default)]
pub struct KebijakanUlang {
    /// Putaran berikutnya yang dimulai adalah putaran otomatis.
    siap: bool,
    /// Lagu yang sedang dimuat/diputar dimulai oleh putaran otomatis.
    aktif: bool,
    gagal_beruntun: u32,
    tertunda_ms: Option<u64>,
}

impl KebijakanUlang {
    /// Dipanggil tepat sebelum lagu berikutnya dimulai otomatis (lagu habis
    /// dengan repeat aktif) dan sebelum percobaan ulang.
    pub fn tandai_otomatis(&mut self) {
        self.siap = true;
    }

    /// Dipanggil tiap pemutaran lagu dimulai. Mulai manual (klik, next, prev)
    /// membersihkan semua sisa percobaan.
    pub fn mulai(&mut self) {
        self.aktif = std::mem::take(&mut self.siap);
        if !self.aktif {
            self.gagal_beruntun = 0;
        }
        self.tertunda_ms = None;
    }

    /// Lagu benar-benar sudah berbunyi.
    pub fn berhasil(&mut self) {
        self.gagal_beruntun = 0;
        self.tertunda_ms = None;
    }

    /// Putaran/lagu yang sedang dimuat gagal dengan `galat`.
    pub fn gagal(&mut self, galat: &str, sekarang_ms: u64) -> Keputusan {
        if !self.aktif || galat_permanen(galat) {
            return Keputusan::Tampilkan;
        }
        let idx = self.gagal_beruntun as usize;
        let Some(&jeda) = JEDA_MS.get(idx) else {
            self.tertunda_ms = None;
            return Keputusan::Menyerah;
        };
        self.gagal_beruntun += 1;
        self.tertunda_ms = Some(sekarang_ms.saturating_add(jeda));
        Keputusan::CobaLagi {
            ms: jeda,
            ke: self.gagal_beruntun,
        }
    }

    /// Sudah waktunya memulai ulang? Mengonsumsi jadwalnya.
    pub fn jatuh_tempo(&mut self, sekarang_ms: u64) -> bool {
        match self.tertunda_ms {
            Some(t) if sekarang_ms >= t => {
                self.tertunda_ms = None;
                true
            }
            _ => false,
        }
    }

    /// Aktifkan retry otomatis untuk lagu yang sedang berjalan (misalnya saat
    /// stream terputus mendadak di background akibat gangguan sinyal sementara).
    pub fn aktifkan_pemulihan(&mut self) {
        self.aktif = true;
    }

    /// True bila sedang menunggu jeda sebelum percobaan ulang otomatis.
    pub fn sedang_menunggu(&self) -> bool {
        self.tertunda_ms.is_some()
    }

    #[cfg(test)]
    pub fn menunggu(&self) -> bool {
        self.tertunda_ms.is_some()
    }

    pub fn batal(&mut self) {
        self.siap = false;
        self.aktif = false;
        self.gagal_beruntun = 0;
        self.tertunda_ms = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaset_core::models::{RepeatMode, Track};
    use kaset_core::prefetch::PrefetchCache;
    use kaset_core::queue::QueueManager;

    const SEKARANG: i64 = 1_000_000;

    fn stream(id: &str, expires_at_ms: i64) -> ResolvedStream {
        ResolvedStream {
            url: format!("https://contoh/{id}"),
            mime: "audio/mp4".into(),
            bitrate_kbps: Some(128),
            expires_at_ms,
            user_agent: None,
            client: None,
            loudness_db: None,
            duration_ms: None,
        }
    }

    fn lagu(id: &str) -> Track {
        Track {
            video_id: id.to_string(),
            title: format!("Lagu {id}"),
            artist: "Artis".into(),
            album: None,
            duration_ms: Some(180_000),
            cover_key: Track::cover_key_for(id),
        }
    }

    #[test]
    fn url_mepet_kedaluwarsa_tidak_disimpan() {
        assert!(layak_simpan(
            &stream("a", SEKARANG + SISA_MINIMAL_MS),
            SEKARANG
        ));
        assert!(!layak_simpan(
            &stream("a", SEKARANG + SISA_MINIMAL_MS - 1),
            SEKARANG
        ));
        assert!(!layak_simpan(&stream("a", SEKARANG - 5), SEKARANG));
    }

    #[test]
    fn galat_permanen_tidak_diulang() {
        assert!(galat_permanen("Perangkat audio tidak tersedia: x"));
        assert!(galat_permanen("Video dibatasi YouTube (wajib login)"));
        assert!(galat_permanen("[wilayah] tidak tersedia"));
        assert!(!galat_permanen("Resolve gagal: [jaringan] timeout"));
        assert!(!galat_permanen("Stream HTTP 403"));
    }

    #[test]
    fn mulai_manual_tidak_pernah_mengulang() {
        let mut k = KebijakanUlang::default();
        k.mulai();
        assert_eq!(k.gagal("[jaringan] x", 0), Keputusan::Tampilkan);
        assert!(!k.menunggu());
    }

    #[test]
    fn percobaan_berbatas_lalu_menyerah() {
        let mut k = KebijakanUlang::default();
        k.tandai_otomatis();
        k.mulai();
        let mut t = 0u64;
        for ke in 1..=MAKS_PERCOBAAN {
            match k.gagal("[jaringan] x", t) {
                Keputusan::CobaLagi { ms, ke: n } => {
                    assert_eq!(n, ke);
                    assert!(!k.jatuh_tempo(t + ms - 1), "belum waktunya");
                    t += ms;
                    assert!(k.jatuh_tempo(t));
                }
                lain => panic!("harusnya coba lagi, dapat {lain:?}"),
            }
            // Percobaan ulang juga lewat jalur otomatis.
            k.tandai_otomatis();
            k.mulai();
        }
        assert_eq!(k.gagal("[jaringan] x", t), Keputusan::Menyerah);
        assert!(!k.menunggu(), "tidak boleh ada jadwal sisa");
    }

    #[test]
    fn berhasil_mengembalikan_jatah_percobaan() {
        let mut k = KebijakanUlang::default();
        k.tandai_otomatis();
        k.mulai();
        assert!(matches!(k.gagal("x", 0), Keputusan::CobaLagi { .. }));
        k.tandai_otomatis();
        k.mulai();
        k.berhasil();
        // Putaran-putaran berikutnya mendapat jatah penuh lagi.
        for _ in 0..5 {
            k.tandai_otomatis();
            k.mulai();
            assert!(matches!(k.gagal("x", 0), Keputusan::CobaLagi { ke: 1, .. }));
            k.tandai_otomatis();
            k.mulai();
            k.berhasil();
        }
    }

    #[test]
    fn mulai_manual_membatalkan_jadwal() {
        let mut k = KebijakanUlang::default();
        k.tandai_otomatis();
        k.mulai();
        assert!(matches!(k.gagal("x", 0), Keputusan::CobaLagi { .. }));
        assert!(k.menunggu());
        k.mulai(); // pengguna menekan lagu lain
        assert!(!k.menunggu());
        assert_eq!(k.gagal("x", 0), Keputusan::Tampilkan);
    }

    // ---- Simulasi siklus putar ulang -------------------------------------

    /// Resolver palsu: gagal pada panggilan ke-n yang ada di `gagal_pada`
    /// (mulai dari 1), atau selalu gagal setelah `mati_sejak`.
    struct Resolver {
        panggilan: u32,
        gagal_pada: Vec<u32>,
        mati_sejak: Option<u32>,
        /// URL hasil resolve cepat kedaluwarsa, jadi tidak pernah disimpan:
        /// setiap putaran harus resolve lagi.
        pendek: bool,
    }

    impl Resolver {
        fn resolve(&mut self, id: &str) -> Result<ResolvedStream, String> {
            self.panggilan += 1;
            if self.gagal_pada.contains(&self.panggilan)
                || self.mati_sejak.is_some_and(|m| self.panggilan >= m)
            {
                return Err("Resolve gagal: [jaringan] timeout".into());
            }
            let umur = if self.pendek { 60_000 } else { 6 * 3_600_000 };
            Ok(stream(id, SEKARANG + umur))
        }
    }

    #[derive(Debug, Default)]
    struct Hasil {
        putaran_selesai: u32,
        resolve: u32,
        berhenti_karena_galat: bool,
    }

    /// Meniru `Root`: lagu habis → `play_next` → `mulai_putar` (cache URL,
    /// resolve) → Playing atau Error → kebijakan ulang. Berjalan sampai
    /// `target` putaran lagu tuntas atau pemutaran berhenti.
    fn simulasikan(
        mode: RepeatMode,
        jumlah_lagu: usize,
        target: u32,
        mut resolver: Resolver,
    ) -> Hasil {
        let mut q = QueueManager::new(7);
        for i in 0..jumlah_lagu {
            q.add_biasa(lagu(&format!("t{i}")));
        }
        q.set_repeat(mode);
        let mut cache = PrefetchCache::new();
        let mut kebijakan = KebijakanUlang::default();
        let mut hasil = Hasil::default();
        let mut jam_ms: u64 = 0;

        let mut sekarang_track = q.current().unwrap().track.clone();
        kebijakan.mulai(); // lagu pertama: manual

        while hasil.putaran_selesai < target {
            // mulai_putar
            let id = sekarang_track.video_id.clone();
            let url = match cache.ambil(&id, SEKARANG) {
                Some(s) => Ok(s),
                None => resolver.resolve(&id),
            };
            match url {
                Ok(s) => {
                    if layak_simpan(&s, SEKARANG) {
                        cache.simpan(s, id.clone(), SEKARANG);
                    }
                    kebijakan.berhasil();
                    // Lagu diputar sampai habis.
                    hasil.putaran_selesai += 1;
                    jam_ms += 180_000;
                    // play_next
                    kebijakan.tandai_otomatis();
                    let berikut = if q.repeat() == RepeatMode::One {
                        q.current().map(|i| i.track.clone())
                    } else {
                        q.advance().map(|i| i.track.clone())
                    };
                    match berikut {
                        Some(t) => sekarang_track = t,
                        None => break,
                    }
                    kebijakan.mulai();
                }
                Err(galat) => match kebijakan.gagal(&galat, jam_ms) {
                    Keputusan::CobaLagi { ms, .. } => {
                        jam_ms += ms;
                        assert!(kebijakan.jatuh_tempo(jam_ms));
                        // Percobaan ulang: buang URL lama, resolve baru.
                        let _ = cache.ambil(&sekarang_track.video_id, SEKARANG);
                        kebijakan.tandai_otomatis();
                        kebijakan.mulai();
                    }
                    Keputusan::Tampilkan | Keputusan::Menyerah => {
                        hasil.berhenti_karena_galat = true;
                        break;
                    }
                },
            }
        }
        hasil.resolve = resolver.panggilan;
        hasil
    }

    fn normal() -> Resolver {
        Resolver {
            panggilan: 0,
            gagal_pada: vec![],
            mati_sejak: None,
            pendek: false,
        }
    }

    #[test]
    fn repeat_one_sepuluh_putaran_beruntun_hanya_satu_resolve() {
        let h = simulasikan(RepeatMode::One, 3, 30, normal());
        assert_eq!(h.putaran_selesai, 30);
        assert!(!h.berhenti_karena_galat);
        assert_eq!(h.resolve, 1, "putaran ke-2 dst. memakai URL tersimpan");
    }

    #[test]
    fn repeat_all_banyak_siklus_tidak_macet() {
        // 3 lagu × 10 siklus.
        let h = simulasikan(RepeatMode::All, 3, 30, normal());
        assert_eq!(h.putaran_selesai, 30);
        assert!(!h.berhenti_karena_galat);
        assert_eq!(h.resolve, 3, "tiap lagu di-resolve sekali saja");
    }

    #[test]
    fn repeat_all_satu_lagu_tidak_macet() {
        let h = simulasikan(RepeatMode::All, 1, 25, normal());
        assert_eq!(h.putaran_selesai, 25);
        assert_eq!(h.resolve, 1);
    }

    #[test]
    fn repeat_one_pulih_dari_kegagalan_sesaat() {
        // Tanpa cache (URL pendek umur) tiap putaran resolve lagi. Resolve
        // ke-5 dan ke-6 gagal di tengah loop (mis. cooldown singkat): loop
        // harus tetap sampai 20 putaran.
        let h = simulasikan(
            RepeatMode::One,
            2,
            20,
            Resolver {
                panggilan: 0,
                gagal_pada: vec![5, 6],
                mati_sejak: None,
                pendek: true,
            },
        );
        assert_eq!(h.putaran_selesai, 20);
        assert!(!h.berhenti_karena_galat);
        assert_eq!(h.resolve, 22, "20 putaran + 2 percobaan ulang");
    }

    #[test]
    fn kegagalan_tepat_di_tengah_loop_dipulihkan_dengan_resolve_baru() {
        // Cache dikosongkan di tengah loop (URL kedaluwarsa / entri basi):
        // resolve ulang gagal dua kali berturut-turut lalu berhasil.
        let mut q = QueueManager::new(1);
        q.add_biasa(lagu("a"));
        q.set_repeat(RepeatMode::One);
        let mut r = Resolver {
            panggilan: 0,
            gagal_pada: vec![2, 3],
            mati_sejak: None,
            pendek: false,
        };
        let mut k = KebijakanUlang::default();
        k.mulai();
        assert!(r.resolve("a").is_ok());
        let mut t = 0u64;
        let mut ok = false;
        // Putaran otomatis berikutnya tanpa cache.
        k.tandai_otomatis();
        k.mulai();
        for _ in 0..=MAKS_PERCOBAAN {
            match r.resolve("a") {
                Ok(_) => {
                    k.berhasil();
                    ok = true;
                    break;
                }
                Err(e) => match k.gagal(&e, t) {
                    Keputusan::CobaLagi { ms, .. } => {
                        t += ms;
                        assert!(k.jatuh_tempo(t));
                        k.tandai_otomatis();
                        k.mulai();
                    }
                    lain => panic!("tidak boleh menyerah dulu: {lain:?}"),
                },
            }
        }
        assert!(ok, "harus pulih setelah dua kegagalan");
        assert_eq!(r.panggilan, 4);
    }

    #[test]
    fn offline_total_berhenti_setelah_batas_percobaan() {
        // Resolve mati sejak panggilan ke-1: tepat 1 + MAKS_PERCOBAAN
        // panggilan, lalu berhenti (tidak loop tanpa akhir).
        let h = simulasikan(
            RepeatMode::One,
            1,
            10,
            Resolver {
                panggilan: 0,
                gagal_pada: vec![],
                mati_sejak: Some(1),
                pendek: false,
            },
        );
        assert!(h.berhenti_karena_galat);
        assert_eq!(h.putaran_selesai, 0);
        // Lagu pertama dimulai manual: tidak ada percobaan ulang otomatis.
        assert_eq!(h.resolve, 1);
    }

    #[test]
    fn putus_di_tengah_loop_dicoba_ulang_lalu_berhenti() {
        // Loop berjalan dua putaran, lalu jaringan mati selamanya dan URL
        // tersimpan sudah dibuang: percobaan berbatas, lalu berhenti.
        let mut k = KebijakanUlang::default();
        k.tandai_otomatis();
        k.mulai();
        let mut resolve = 0u32;
        let mut t = 0u64;
        loop {
            resolve += 1;
            match k.gagal("Resolve gagal: [jaringan] x", t) {
                Keputusan::CobaLagi { ms, .. } => {
                    t += ms;
                    assert!(k.jatuh_tempo(t));
                    k.tandai_otomatis();
                    k.mulai();
                }
                Keputusan::Menyerah => break,
                Keputusan::Tampilkan => panic!("putaran otomatis harus dicoba ulang"),
            }
            assert!(resolve < 50, "tidak boleh loop tanpa akhir");
        }
        assert_eq!(resolve, MAKS_PERCOBAAN + 1);
    }
}
