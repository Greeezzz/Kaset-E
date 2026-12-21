//! Cache prefetch URL stream audio untuk lagu berikutnya.
//!
//! Resolve InnerTube makan 1-3 detik. Saat lagu hampir habis, URL lagu
//! berikutnya bisa disiapkan di latar belakang; perpindahan lagu lalu tidak
//! menunggu jaringan. Modul ini murni (tanpa I/O) supaya batas kapasitas,
//! TTL, dan konsumsi bisa diuji tanpa resolver sungguhan.
//!
//! Aturan mengikuti `KasetMediaService` (Android): kapasitas 3 entri, entri
//! kedaluwarsa dibuang, dan entri berumur >10 menit dianggap basi walau
//! `expires_at` belum lewat.

use crate::models::ResolvedStream;

/// Jumlah maksimum lagu yang URL-nya disimpan.
pub const KAPASITAS: usize = 3;
/// Batas umur entri sejak disimpan (10 menit), sama dengan perilaku Android.
pub const UMUR_MAKS_MS: i64 = 10 * 60_000;
/// Ambang prefetch: 75% durasi atau sisa <20 detik.
pub const AMBANG_SISA_MS: u64 = 20_000;

/// Jeda wajib setelah lagu baru mulai sebelum prefetch boleh jalan.
///
/// Skip cepat beruntun tidak boleh menjadi rentetan request InnerTube (memicu
/// bot-check). Delapan detik cukup untuk membedakan "mendengarkan" vs "skip".
pub const JEDA_PREFETCH: std::time::Duration = std::time::Duration::from_secs(8);

/// Prefetch hanya boleh jalan bila jendela debounce lewat DAN resolver tidak
/// sedang cooldown (bot-check). Mengembalikan false = skip diam-diam (no-op).
pub fn boleh_prefetch(sedang_cooldown: bool, debounce_lewat: bool) -> bool {
    !sedang_cooldown && debounce_lewat
}

/// Kapan prefetch sebaiknya dimulai untuk lagu aktif.
pub fn saatnya_prefetch(posisi_ms: u64, durasi_ms: u64) -> bool {
    if durasi_ms == 0 {
        return false;
    }
    let posisi = posisi_ms.min(durasi_ms);
    posisi.saturating_mul(4) >= durasi_ms.saturating_mul(3)
        || durasi_ms.saturating_sub(posisi) < AMBANG_SISA_MS
}

struct Entri {
    video_id: String,
    stream: ResolvedStream,
    disimpan_ms: i64,
}

impl Entri {
    fn basi(&self, sekarang_ms: i64) -> bool {
        self.stream.is_expired(sekarang_ms)
            || sekarang_ms.saturating_sub(self.disimpan_ms) > UMUR_MAKS_MS
    }
}

/// Cache prefetch berurutan (paling lama di indeks 0).
#[derive(Default)]
pub struct PrefetchCache {
    entri: Vec<Entri>,
}

impl PrefetchCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entri.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entri.is_empty()
    }

    /// Buang semua entri kedaluwarsa/basi.
    pub fn bersihkan(&mut self, sekarang_ms: i64) {
        self.entri.retain(|e| !e.basi(sekarang_ms));
    }

    /// Ada URL valid untuk `video_id` saat ini (tanpa mengonsumsinya).
    pub fn ada(&self, video_id: &str, sekarang_ms: i64) -> bool {
        self.entri
            .iter()
            .any(|e| e.video_id == video_id && !e.basi(sekarang_ms))
    }

    /// Simpan hasil resolve. Entri lama dengan `video_id` sama diganti.
    /// Kapasitas dijaga: entri tertua dibuang lebih dulu.
    pub fn simpan(
        &mut self,
        stream: ResolvedStream,
        video_id: impl Into<String>,
        sekarang_ms: i64,
    ) {
        let video_id = video_id.into();
        self.bersihkan(sekarang_ms);
        self.entri.retain(|e| e.video_id != video_id);
        self.entri.push(Entri {
            video_id,
            stream,
            disimpan_ms: sekarang_ms,
        });
        while self.entri.len() > KAPASITAS {
            self.entri.remove(0);
        }
    }

    /// Salinan URL yang masih valid **tanpa** menghapusnya (dipakai menyiapkan
    /// sambungan lagu; `start_playback` tetap bisa memakainya bila batal).
    pub fn intip(&self, video_id: &str, sekarang_ms: i64) -> Option<ResolvedStream> {
        self.entri
            .iter()
            .find(|e| e.video_id == video_id && !e.basi(sekarang_ms))
            .map(|e| e.stream.clone())
    }

    /// Ambil URL yang masih valid; entri selalu dihapus (consume) walau basi.
    pub fn ambil(&mut self, video_id: &str, sekarang_ms: i64) -> Option<ResolvedStream> {
        let pos = self.entri.iter().position(|e| e.video_id == video_id)?;
        let entri = self.entri.remove(pos);
        if entri.basi(sekarang_ms) {
            None
        } else {
            Some(entri.stream)
        }
    }

    /// Hapus entri untuk `video_id` tertentu (invalidasi saat URL mengembalikan
    /// HTTP 403/410 atau EOF awal). Mengembalikan `true` jika ada yang dihapus.
    pub fn buang(&mut self, video_id: &str) -> bool {
        let sebelum = self.entri.len();
        self.entri.retain(|e| e.video_id != video_id);
        self.entri.len() != sebelum
    }

    pub fn kosongkan(&mut self) {
        self.entri.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    const SEKARANG: i64 = 1_000_000;

    #[test]
    fn hit_dan_consume() {
        let mut c = PrefetchCache::new();
        c.simpan(stream("a", SEKARANG + 60_000), "a", SEKARANG);
        assert!(c.ada("a", SEKARANG));
        let s = c.ambil("a", SEKARANG).expect("harus hit");
        assert_eq!(s.url, "https://contoh/a");
        assert!(c.ambil("a", SEKARANG).is_none(), "consume harus menghapus");
        assert!(c.is_empty());
    }

    #[test]
    fn miss_tanpa_entri() {
        let mut c = PrefetchCache::new();
        assert!(c.ambil("tidak-ada", SEKARANG).is_none());
        assert!(!c.ada("tidak-ada", SEKARANG));
    }

    #[test]
    fn ttl_expired_tidak_dipakai() {
        let mut c = PrefetchCache::new();
        c.simpan(stream("a", SEKARANG + 10), "a", SEKARANG);
        assert!(!c.ada("a", SEKARANG + 20), "expires_at lewat = basi");
        assert!(c.ambil("a", SEKARANG + 20).is_none());
        assert!(c.is_empty(), "entri basi tetap dibuang saat consume");

        // Umur >10 menit juga basi walau expires_at jauh.
        c.simpan(stream("b", SEKARANG + 10 * UMUR_MAKS_MS), "b", SEKARANG);
        assert!(c.ambil("b", SEKARANG + UMUR_MAKS_MS + 1).is_none());
    }

    #[test]
    fn eviksi_menjaga_maks_tiga() {
        let mut c = PrefetchCache::new();
        for id in ["a", "b", "c", "d"] {
            c.simpan(stream(id, SEKARANG + 60_000), id, SEKARANG);
        }
        assert_eq!(c.len(), KAPASITAS);
        assert!(!c.ada("a", SEKARANG), "entri tertua harus dibuang");
        for id in ["b", "c", "d"] {
            assert!(c.ada(id, SEKARANG));
        }
    }

    #[test]
    fn simpan_id_sama_mengganti_bukan_menambah() {
        let mut c = PrefetchCache::new();
        c.simpan(stream("a", SEKARANG + 60_000), "a", SEKARANG);
        c.simpan(stream("a", SEKARANG + 120_000), "a", SEKARANG);
        assert_eq!(c.len(), 1);
    }

    #[test]
    fn ambang_prefetch_sesuai_aturan() {
        assert!(!saatnya_prefetch(0, 200_000));
        assert!(!saatnya_prefetch(100_000, 200_000));
        assert!(saatnya_prefetch(150_000, 200_000), "75% durasi");
        assert!(saatnya_prefetch(181_000, 200_000), "sisa <20 detik");
        assert!(!saatnya_prefetch(0, 0), "durasi tak diketahui");
    }

    #[test]
    fn guard_cooldown_dan_debounce() {
        assert!(boleh_prefetch(false, true), "normal: boleh");
        assert!(!boleh_prefetch(false, false), "debounce belum lewat");
        assert!(!boleh_prefetch(true, true), "cooldown bot-check: skip diam");
        assert!(!boleh_prefetch(true, false));
        assert_eq!(JEDA_PREFETCH.as_secs(), 8);
    }

    #[test]
    fn buang_menginvalidasi_entri_cache_url_saat_403() {
        let mut c = PrefetchCache::new();
        c.simpan(stream("a", SEKARANG + 60_000), "a", SEKARANG);
        c.simpan(stream("b", SEKARANG + 60_000), "b", SEKARANG);
        assert!(c.buang("a"));
        assert!(!c.ada("a", SEKARANG));
        assert!(c.ada("b", SEKARANG));
        assert!(!c.buang("a"), "buang kedua harus false");
    }
}
