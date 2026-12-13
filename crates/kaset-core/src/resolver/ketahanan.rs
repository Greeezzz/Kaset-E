//! Primitif ketahanan untuk resolver stream: waktu yang tidak ikut "tidur"
//! bersama CPU, cache `visitorData` ber-TTL, dan klasifikasi galat.
//!
//! # Kenapa bukan `Instant` saja
//!
//! Di Android (Linux) `Instant` memakai `CLOCK_MONOTONIC`, yang **berhenti**
//! selama perangkat tidur (Doze). Cooldown 20 dtk, breaker 60 dtk, atau TTL
//! satu jam yang diukur dengan `Instant` saja tetap "berlaku" setelah HP
//! ditinggal semalaman, karena jam monotoniknya hampir tidak maju. Akibatnya
//! keadaan basi (cooldown lama, `visitorData` basi, breaker terbuka) ikut
//! terbawa ke pagi hari.
//!
//! [`Waktu`] menyimpan dua jam sekaligus (monotonik + jam dinding) dan
//! memakai yang **lebih besar** untuk mengukur umur. Memajukan jam dinding
//! hanya bisa mempercepat kedaluwarsa (aman untuk cooldown/TTL); memundurkan
//! jam dinding tidak berpengaruh karena jam monotonik tetap jadi lantainya.

use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Umur maksimum `visitorData` sebelum dianggap basi dan diambil ulang.
pub(crate) const VISITOR_TTL: Duration = Duration::from_secs(60 * 60);

/// Jeda minimum sejak kegagalan terakhir sebelum [`crate::catalog::StreamResolver::pulihkan`]
/// benar-benar mereset keadaan. Mencegah "COBA LAGI" yang ditekan beruntun
/// menghantam YouTube tanpa jeda (cooldown bot-check ada karena alasan itu).
pub(crate) const PULIHKAN_MIN_JEDA: Duration = Duration::from_secs(3);

fn dinding_ms_sekarang() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Satu titik waktu: jam monotonik + jam dinding (epoch ms).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Waktu {
    pub mono: Instant,
    pub dinding_ms: i64,
}

impl Waktu {
    pub fn sekarang() -> Self {
        Self {
            mono: Instant::now(),
            dinding_ms: dinding_ms_sekarang(),
        }
    }

    /// Umur sejak `awal`: yang lebih besar antara selisih monotonik dan selisih
    /// jam dinding (jam dinding yang mundur dianggap nol).
    pub fn umur_sejak(&self, awal: &Waktu) -> Duration {
        let mono = self.mono.saturating_duration_since(awal.mono);
        let dinding = Duration::from_millis((self.dinding_ms - awal.dinding_ms).max(0) as u64);
        mono.max(dinding)
    }

    /// Tenggat `durasi` ke depan dari titik ini.
    pub fn tenggat(&self, durasi: Duration) -> Tenggat {
        let ms = i64::try_from(durasi.as_millis()).unwrap_or(i64::MAX);
        Tenggat {
            mono: self.mono.checked_add(durasi).unwrap_or(self.mono),
            dinding_ms: self.dinding_ms.saturating_add(ms),
        }
    }
}

/// Batas waktu yang lewat jika SALAH SATU jam (monotonik / dinding) sudah
/// melewatinya.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tenggat {
    mono: Instant,
    dinding_ms: i64,
}

impl Tenggat {
    /// Sisa waktu; `None` kalau sudah lewat (atau tepat habis).
    pub fn sisa(&self, sekarang: &Waktu) -> Option<Duration> {
        let mono = self
            .mono
            .checked_duration_since(sekarang.mono)
            .filter(|d| !d.is_zero())?;
        let dinding_ms = self.dinding_ms - sekarang.dinding_ms;
        if dinding_ms <= 0 {
            return None;
        }
        Some(mono.min(Duration::from_millis(dinding_ms as u64)))
    }
}

/// Cache `visitorData` per client dengan umur maksimum (TTL).
///
/// Tanpa TTL, token yang sudah basi di sisi YouTube dipakai terus sampai
/// aplikasi di-restart — satu-satunya hal yang membuangnya dulu hanyalah galat
/// `LOGIN_REQUIRED`.
#[derive(Debug)]
pub(crate) struct CacheVisitor {
    ttl: Duration,
    isi: HashMap<&'static str, (String, Waktu)>,
}

impl CacheVisitor {
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            isi: HashMap::new(),
        }
    }

    /// Nilai yang masih segar; `None` kalau tidak ada atau sudah melewati TTL.
    pub fn ambil(&self, kunci: &str, sekarang: &Waktu) -> Option<String> {
        let (nilai, disimpan) = self.isi.get(kunci)?;
        (sekarang.umur_sejak(disimpan) < self.ttl).then(|| nilai.clone())
    }

    pub fn simpan(&mut self, kunci: &'static str, nilai: String, sekarang: Waktu) {
        self.isi.insert(kunci, (nilai, sekarang));
    }

    pub fn buang(&mut self, kunci: &str) {
        self.isi.remove(kunci);
    }

    pub fn kosongkan(&mut self) {
        self.isi.clear();
    }

    /// Jumlah entri yang tersimpan (hanya dipakai tes).
    #[cfg(test)]
    pub fn jumlah(&self) -> usize {
        self.isi.len()
    }
}

/// Kelas galat resolver: menentukan pemulihan apa yang masuk akal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KelasGalat {
    /// `LOGIN_REQUIRED` / "Sign in to confirm": bot-check. Cooldown, bukan retry.
    BotCheck,
    /// Video memang tidak bisa diputar (privat, dihapus, dibatasi). Retry sia-sia.
    Permanen,
    /// Timeout, DNS, koneksi putus/reset, TLS, body terpotong. Biasanya soket
    /// zombie sesudah jaringan berganti atau perangkat tidur: butuh koneksi baru.
    Jaringan,
    /// HTTP 400/401/403/412 dari endpoint `/player`: token/visitor basi atau
    /// sesi ditolak. Butuh `visitorData` baru.
    SesiBasi,
    /// Sisanya (5xx, parsing, format kosong, ...).
    Lain,
}

/// Alasan YouTube menolak VIDEO-nya sendiri (bukan gangguan jaringan, token,
/// atau versi client). Dipakai supaya pesan ke pengguna tidak menyamaratakan
/// semua kegagalan sebagai "video diblokir".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TolakVideo {
    Usia,
    Privat,
    Wilayah,
    Dihapus,
    Lain,
}

/// Baca penolakan tingkat video dari galat berbentuk
/// `LABEL: status <STATUS> — <alasan>`. `None` bila galatnya bukan dari
/// `playabilityStatus`, atau penolakannya soal client/bot (client lain masih
/// bisa berhasil).
pub(crate) fn tolakan_video(pesan: &str) -> Option<TolakVideo> {
    // Penanda harus tepat sesudah label, supaya teks lain (body probe, URL)
    // yang kebetulan memuat kata yang sama tidak ikut terbaca.
    let (_, sisa) = pesan.split_once(": ")?;
    let sisa = sisa.strip_prefix("status ")?;
    let (status, alasan) = sisa.split_once(" — ").unwrap_or((sisa, ""));
    let a = alasan.to_ascii_lowercase();
    let ada = |daftar: &[&str]| daftar.iter().any(|m| a.contains(m));

    // Client usang / tidak dikenali: itu vonis atas client-nya, bukan videonya.
    if ada(&[
        "on this app",
        "no longer supported",
        "latest version of youtube",
        "update the app",
    ]) {
        return None;
    }
    let status_usia = matches!(
        status,
        "AGE_CHECK_REQUIRED" | "AGE_VERIFICATION_REQUIRED" | "CONTENT_CHECK_REQUIRED"
    );
    if status_usia
        || ada(&[
            "confirm your age",
            "inappropriate for some",
            "age-restricted",
        ])
    {
        return Some(TolakVideo::Usia);
    }
    if ada(&["private"]) {
        return Some(TolakVideo::Privat);
    }
    // `LOGIN_REQUIRED` selain usia/privat = bot-check.
    if !matches!(status, "UNPLAYABLE" | "ERROR" | "LIVE_STREAM_OFFLINE") {
        return None;
    }
    if ada(&["not a bot"]) {
        return None;
    }
    if ada(&["country", "your region", "your location"]) {
        return Some(TolakVideo::Wilayah);
    }
    if ada(&[
        "removed",
        "terminated",
        "no longer available",
        "does not exist",
    ]) {
        return Some(TolakVideo::Dihapus);
    }
    Some(TolakVideo::Lain)
}

/// Klasifikasi pesan galat satu client InnerTube.
pub(crate) fn klasifikasi(pesan: &str) -> KelasGalat {
    // Penolakan tingkat video dicek DULU: "Sign in to confirm your age" dan
    // video privat datang sebagai `LOGIN_REQUIRED`, tapi bukan bot-check —
    // kalau dianggap bot, satu video begitu membekukan semua client.
    if tolakan_video(pesan).is_some() {
        return KelasGalat::Permanen;
    }
    if pesan.contains("LOGIN_REQUIRED") || pesan.contains("Sign in to confirm") {
        return KelasGalat::BotCheck;
    }
    let kecil = pesan.to_ascii_lowercase();
    const PERMANEN: &[&str] = &[
        "video unavailable",
        "this video is private",
        "has been removed",
        "no longer available",
        "not available in your country",
        "video tidak dapat diputar",
    ];
    if PERMANEN.iter().any(|m| kecil.contains(m)) {
        return KelasGalat::Permanen;
    }
    const JARINGAN: &[&str] = &[
        "gagal menghubungi innertube",
        "probe request gagal",
        "timeout",
        "timed out",
        "error sending request",
        "error trying to connect",
        "tcp connect error",
        "connection reset",
        "connection closed",
        "connection refused",
        "connection aborted",
        "broken pipe",
        "network is unreachable",
        "dns error",
        "handshake",
        "error decoding response body",
        "unexpected eof",
        "incomplete message",
        "channel closed",
    ];
    if JARINGAN.iter().any(|m| kecil.contains(m)) {
        return KelasGalat::Jaringan;
    }
    // Hanya galat dari endpoint `/player` ("LABEL: HTTP 403 — ..."); HTTP 403 dari
    // probe googlevideo (pagar PO Token) bukan tanda visitor basi.
    if !kecil.contains("semua format gagal probe") {
        const SESI: &[&str] = &[": http 400", ": http 401", ": http 403", ": http 412"];
        if SESI.iter().any(|m| kecil.contains(m)) {
            return KelasGalat::SesiBasi;
        }
    }
    KelasGalat::Lain
}

/// Apakah satu putaran penuh ulang (visitor baru + koneksi baru) berguna?
pub(crate) fn layak_retry_penuh(alasan: &[String]) -> bool {
    alasan
        .iter()
        .any(|a| matches!(klasifikasi(a), KelasGalat::Jaringan | KelasGalat::SesiBasi))
}

/// Apakah galat ini sebaiknya memicu pengambilan ulang `visitorData`?
pub(crate) fn perlu_visitor_baru(pesan: &str) -> bool {
    matches!(
        klasifikasi(pesan),
        KelasGalat::BotCheck | KelasGalat::SesiBasi
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waktu(mono: Instant, dinding_ms: i64) -> Waktu {
        Waktu { mono, dinding_ms }
    }

    #[test]
    fn umur_memakai_jam_dinding_saat_cpu_tidur() {
        let t0 = Instant::now();
        let awal = waktu(t0, 1_000_000);
        // CPU tidur 8 jam: jam monotonik nyaris tidak maju, jam dinding maju.
        let bangun = waktu(t0 + Duration::from_secs(3), 1_000_000 + 8 * 3_600_000);
        assert_eq!(bangun.umur_sejak(&awal), Duration::from_secs(8 * 3_600));
    }

    #[test]
    fn umur_mengabaikan_jam_dinding_yang_mundur() {
        let t0 = Instant::now();
        let awal = waktu(t0, 5_000_000);
        // Pengguna memundurkan jam OS 1 jam: umur tetap mengikuti monotonik.
        let kini = waktu(t0 + Duration::from_secs(90), 5_000_000 - 3_600_000);
        assert_eq!(kini.umur_sejak(&awal), Duration::from_secs(90));
    }

    #[test]
    fn tenggat_habis_bila_salah_satu_jam_melewatinya() {
        let t0 = Instant::now();
        let awal = waktu(t0, 10_000);
        let td = awal.tenggat(Duration::from_secs(20));

        // Belum lewat di kedua jam.
        let sisa = td
            .sisa(&waktu(t0 + Duration::from_secs(5), 15_000))
            .unwrap();
        assert_eq!(sisa, Duration::from_secs(15));

        // Monotonik belum lewat, jam dinding sudah (tidur panjang) → habis.
        assert!(td
            .sisa(&waktu(t0 + Duration::from_secs(5), 10_000 + 3_600_000))
            .is_none());

        // Jam dinding mundur: monotoniklah yang menentukan sisa.
        let sisa = td.sisa(&waktu(t0 + Duration::from_secs(5), 0)).unwrap();
        assert_eq!(sisa, Duration::from_secs(15));

        // Monotonik lewat → habis walau jam dinding mundur.
        assert!(td.sisa(&waktu(t0 + Duration::from_secs(21), 0)).is_none());
        // Tepat habis dihitung habis.
        assert!(td
            .sisa(&waktu(t0 + Duration::from_secs(20), 10_000))
            .is_none());
    }

    #[test]
    fn visitor_segar_dalam_ttl_dan_basi_sesudahnya() {
        let t0 = Instant::now();
        let mut c = CacheVisitor::new(VISITOR_TTL);
        c.simpan("101", "token-a".into(), waktu(t0, 0));

        let hampir = waktu(t0 + Duration::from_secs(59 * 60), 59 * 60_000);
        assert_eq!(c.ambil("101", &hampir).as_deref(), Some("token-a"));

        let lewat = waktu(t0 + Duration::from_secs(60 * 60), 60 * 60_000);
        assert!(c.ambil("101", &lewat).is_none(), "tepat TTL sudah basi");
        assert!(c.ambil("tidak-ada", &hampir).is_none());
    }

    #[test]
    fn visitor_basi_setelah_tidur_semalaman_meski_monotonik_diam() {
        // Bug asli: jam monotonik hampir berhenti saat Doze, jadi cache
        // `visitorData` tanpa TTL wall-clock tidak pernah kedaluwarsa.
        let t0 = Instant::now();
        let mut c = CacheVisitor::new(VISITOR_TTL);
        c.simpan("101", "token-lama".into(), waktu(t0, 0));
        let pagi = waktu(t0 + Duration::from_secs(120), 9 * 3_600_000);
        assert!(c.ambil("101", &pagi).is_none());
    }

    #[test]
    fn visitor_buang_dan_kosongkan() {
        let t0 = Instant::now();
        let now = waktu(t0, 0);
        let mut c = CacheVisitor::new(VISITOR_TTL);
        c.simpan("101", "a".into(), now);
        c.simpan("3", "b".into(), now);
        assert_eq!(c.jumlah(), 2);
        c.buang("101");
        assert!(c.ambil("101", &now).is_none());
        assert_eq!(c.ambil("3", &now).as_deref(), Some("b"));
        c.kosongkan();
        assert_eq!(c.jumlah(), 0);
    }

    #[test]
    fn tolakan_video_dibedakan_dari_bot_dan_client_usang() {
        use TolakVideo::*;
        let t = |s: &str| tolakan_video(s);
        assert_eq!(
            t("A: status LOGIN_REQUIRED — Sign in to confirm your age"),
            Some(Usia)
        );
        assert_eq!(
            t("A: status LOGIN_REQUIRED — This video is private"),
            Some(Privat)
        );
        assert_eq!(t("A: status CONTENT_CHECK_REQUIRED — x"), Some(Usia));
        assert_eq!(
            t("A: status UNPLAYABLE — This video is not available"),
            Some(Lain)
        );
        // Bot-check (apostrof lurus maupun miring) dan client usang bukan vonis video.
        assert_eq!(
            t("A: status LOGIN_REQUIRED — Sign in to confirm you’re not a bot"),
            None
        );
        assert_eq!(
            t("A: status UNPLAYABLE — The following content is not available on this app."),
            None
        );
        // "status" di dalam body probe tidak ikut terbaca.
        assert_eq!(
            t("A: player=200 tapi semua format gagal probe [x: status ERROR — private]"),
            None
        );
        assert_eq!(
            klasifikasi("A: status LOGIN_REQUIRED — Sign in to confirm your age"),
            KelasGalat::Permanen
        );
    }

    #[test]
    fn klasifikasi_galat_resolver() {
        use KelasGalat::*;
        assert_eq!(
            klasifikasi("VISIONOS: status LOGIN_REQUIRED — Sign in to confirm you're not a bot"),
            BotCheck
        );
        assert_eq!(
            klasifikasi("IOS: status UNPLAYABLE — Video unavailable"),
            Permanen
        );
        assert_eq!(
            klasifikasi("VISIONOS: gagal menghubungi InnerTube: error sending request"),
            Jaringan
        );
        assert_eq!(klasifikasi("ANDROID: timeout (8 dtk)"), Jaringan);
        assert_eq!(
            klasifikasi("IOS: probe request gagal: connection reset by peer"),
            Jaringan
        );
        assert_eq!(
            klasifikasi("VISIONOS: HTTP 403 Forbidden — {\"error\":{}}"),
            SesiBasi
        );
        assert_eq!(klasifikasi("VISIONOS: HTTP 400 Bad Request — x"), SesiBasi);
        // 403 dari probe googlevideo = pagar PO Token, bukan visitor basi.
        assert_eq!(
            klasifikasi("IOS: player=200 tapi semua format gagal probe [itag=140(HTTP 403 (bytes=1-2) — x)]"),
            Lain
        );
        assert_eq!(klasifikasi("IOS: HTTP 500 Internal Server Error — x"), Lain);
        assert_eq!(
            klasifikasi("ANDROID: streamingData tidak ada pada response"),
            Lain
        );
    }

    #[test]
    fn retry_penuh_hanya_untuk_galat_yang_bisa_pulih() {
        let jaringan = vec![
            "VISIONOS: timeout (8 dtk)".to_string(),
            "IOS: player=200 tapi semua format gagal probe [x]".to_string(),
        ];
        assert!(layak_retry_penuh(&jaringan));
        let sesi = vec!["VISIONOS: HTTP 403 Forbidden — x".to_string()];
        assert!(layak_retry_penuh(&sesi));
        let permanen = vec!["IOS: status UNPLAYABLE — Video unavailable".to_string()];
        assert!(!layak_retry_penuh(&permanen));
        let bot = vec!["VISIONOS: status LOGIN_REQUIRED — Sign in to confirm".to_string()];
        assert!(!layak_retry_penuh(&bot), "bot-check ditangani cooldown");
        assert!(!layak_retry_penuh(&[]));
    }

    #[test]
    fn visitor_baru_untuk_bot_check_dan_sesi_basi_saja() {
        assert!(perlu_visitor_baru(
            "X: status LOGIN_REQUIRED — Sign in to confirm"
        ));
        assert!(perlu_visitor_baru("X: HTTP 403 Forbidden — x"));
        assert!(!perlu_visitor_baru("X: timeout (8 dtk)"));
        assert!(!perlu_visitor_baru(
            "X: status UNPLAYABLE — Video unavailable"
        ));
        assert!(!perlu_visitor_baru("X: HTTP 500 — x"));
    }
}
