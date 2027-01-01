pub mod artist;
pub mod mock;
pub mod youtube_music;
pub mod youtube_search;

use async_trait::async_trait;

use crate::error::{AppError, AppResult};
use crate::models::{Quality, SearchResults, Track};

/// Sumber metadata (YouTube Music). Di balik trait karena API internalnya
/// sering berubah — UI tidak boleh tahu implementasinya (ARCHITECTURE.md §3).
#[async_trait]
pub trait MusicCatalog: Send + Sync {
    async fn search(&self, query: &str) -> AppResult<SearchResults>;
    async fn suggestions(&self, query: &str) -> AppResult<Vec<String>>;
    async fn track(&self, video_id: &str) -> AppResult<Track>;

    /// Halaman artis dari katalog (nama, foto, lagu populer, album/single).
    ///
    /// Default: tidak didukung. `catalog::artist::muat_profil_artis` menangkap
    /// galat ini dan jatuh ke pencarian lagu, jadi katalog tiruan/uji tidak
    /// perlu mengimplementasikannya.
    async fn profil_artis_online(
        &self,
        _nama: &str,
    ) -> AppResult<crate::catalog::artist::ProfilOnline> {
        Err(AppError::invalid(
            "profil artis online belum didukung katalog ini",
        ))
    }

    /// Lagu radio / "Up Next" dari grafik pendengar YouTube Music untuk satu
    /// `video_id` benih (lintas artis yang se-vibe/se-genre).
    ///
    /// Default kosong agar katalog mock/uji tidak perlu implementasi jaringan.
    async fn radio(&self, _video_id: &str, _batas: usize) -> AppResult<Vec<Track>> {
        Ok(Vec::new())
    }

    /// Apakah ini katalog nyata (bukan mock). Dipakai UI/Settings untuk
    /// menampilkan status, dan test untuk memastikan fallback bekerja.
    fn is_live(&self) -> bool {
        true
    }
}

#[async_trait]
pub trait StreamResolver: Send + Sync {
    /// Mengembalikan URL audio langsung + masa berlaku.
    async fn resolve(
        &self,
        video_id: &str,
        quality: Quality,
    ) -> AppResult<crate::models::ResolvedStream>;

    /// Resolve ulang dengan client YouTube tertentu (mis. `android_vr,ios`)
    /// saat URL default ditolak 403. Default: jatuh ke `resolve`.
    async fn resolve_with_client(
        &self,
        video_id: &str,
        quality: Quality,
        _client: &str,
    ) -> AppResult<crate::models::ResolvedStream> {
        self.resolve(video_id, quality).await
    }

    /// Apakah ini resolver nyata (bukan mock). Dipakai UI untuk memberi tahu
    /// pengguna kalau pemutaran belum tersedia, dan test untuk fallback.
    fn is_live(&self) -> bool {
        true
    }

    /// True saat resolver sedang menahan diri (mis. cooldown bot-check InnerTube).
    ///
    /// Prefetch memakainya untuk melewati resolve diam-diam: menabrak endpoint
    /// saat cooldown hanya memperpanjang larangan dan memunculkan error.
    fn sedang_cooldown(&self) -> bool {
        false
    }

    /// Dipanggil saat pengguna memicu percobaan MANUAL (tombol "coba lagi"
    /// atau memilih lagu baru) sesudah resolve gagal.
    ///
    /// Resolver yang menyimpan keadaan gagal (cooldown, breaker, cache sesi,
    /// koneksi) harus membuangnya di sini supaya percobaan manual benar-benar
    /// mulai dari nol, bukan menabrak keadaan basi (mis. sesudah HP tidur
    /// semalaman). Harus murah dan aman dipanggil kapan saja: tanpa kegagalan
    /// sebelumnya ini tidak boleh melakukan apa-apa. Default: tidak ada.
    fn pulihkan(&self) {}
}
