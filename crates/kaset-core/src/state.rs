use std::sync::Arc;

use parking_lot::{Mutex, RwLock};

use crate::catalog::mock::MockCatalog;
use crate::catalog::youtube_music::YouTubeMusicCatalog;
use crate::catalog::{MusicCatalog, StreamResolver};
use crate::db::Db;
use crate::queue::QueueManager;
use crate::resolver::ResilientResolver;
#[cfg(not(target_os = "android"))]
use crate::resolver::{InnerTubeResolver, YtDlpResolver};

/// State global aplikasi yang dibagikan ke setiap command.
pub struct AppState {
    pub db: Arc<Db>,
    /// Katalog bisa ditukar saat runtime: aplikasi start instan dengan mock,
    /// lalu di-upgrade ke YouTube Music di background. Dengan begitu user tidak
    /// pernah menunggu jaringan saat membuka aplikasi.
    catalog: RwLock<Arc<dyn MusicCatalog>>,
    resolver: RwLock<Arc<dyn StreamResolver>>,
    /// Catatan error terakhir saat upgrade katalog/resolver di background,
    /// untuk diekspos ke panel DBG.
    pub last_catalog_error: RwLock<Option<String>>,
    /// `Arc` supaya bisa dibagi dengan proxy audio Android (yang berjalan di task
    /// terpisah) tanpa perlu memindahkan/meminjam `AppState`. Akses lama tetap
    /// sama: `Arc` otomatis di-deref ke `RwLock`.
    pub last_resolver_error: Arc<RwLock<Option<String>>>,
    /// Status proxy audio (Android). Di desktop tidak pernah diisi — dibiarkan
    /// ada supaya command pembacanya tidak perlu `cfg` dan tipenya seragam.
    pub status_proxy: Arc<RwLock<crate::audio_proxy::StatusProxy>>,
    /// Antrean pemutaran. Di belakang Mutex karena setiap mutasi harus
    /// serialisasi — dua mutation bersamaan bisa membuat cursor dan order
    /// tidak sinkron.
    pub queue: Mutex<QueueManager>,
    /// Direktori data aplikasi: database, cache cover, log.
    pub data_dir: std::path::PathBuf,
}

impl AppState {
    pub fn new(data_dir: std::path::PathBuf) -> anyhow::Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let db = Arc::new(Db::open(data_dir.join("kaset.db"))?);

        // Mulai dari mock; `upgrade_catalog` menukarnya dengan katalog nyata.
        let mock = Arc::new(MockCatalog::default());

        // Resolver: mulai dari mock supaya aplikasi langsung bisa dibuka, lalu
        // `upgrade_resolver` menukarnya dengan yt-dlp asli di background.
        // Yang asli SELALU dibungkus ResilientResolver supaya backoff + circuit
        // breaker berlaku apa pun implementasinya (RESILIENCE.md).
        let resolver: Arc<dyn StreamResolver> = mock.clone();

        // Pulihkan antrean yang tersimpan supaya app dibuka dengan keadaan
        // terakhir. Gagal memuat bukan error fatal: mulai dengan antrean kosong.
        let queue = match crate::db::queue::load(&db) {
            Ok(Some(q)) => {
                tracing::info!(items = q.len(), "antrean dipulihkan");
                q
            }
            Ok(None) => QueueManager::new(0),
            Err(e) => {
                tracing::warn!(error = %e, "gagal memulihkan antrean; mulai kosong");
                QueueManager::new(0)
            }
        };

        Ok(Self {
            db,
            catalog: RwLock::new(mock),
            resolver: RwLock::new(resolver),
            last_catalog_error: RwLock::new(None),
            last_resolver_error: Arc::new(RwLock::new(None)),
            status_proxy: Arc::new(RwLock::new(crate::audio_proxy::StatusProxy::default())),
            queue: Mutex::new(queue),
            data_dir,
        })
    }

    /// Jalankan closure dengan antrean terkunci, lalu simpan perubahannya.
    ///
    /// Semua command antrean lewat sini supaya persistensi tidak bisa lupa —
    /// inilah yang membuat "queue tersimpan setelah app ditutup" dijamin, bukan
    /// kebetulan. Snapshot diambil di dalam lock yang sama supaya tidak ada
    /// jendela waktu di mana state berubah antara mutasi dan penyimpanan.
    pub fn with_queue<T>(&self, f: impl FnOnce(&mut QueueManager) -> T) -> T {
        let (out, snapshot) = {
            let mut q = self.queue.lock();
            let out = f(&mut q);
            (out, q.clone())
        };
        // I/O dilakukan di luar lock supaya tidak menahan pembaca lain.
        if let Err(e) = crate::db::queue::save(&self.db, &snapshot) {
            tracing::warn!(error = %e, "gagal menyimpan antrean");
        }
        out
    }

    /// Baca antrean tanpa menyimpan (untuk query).
    pub fn queue_snapshot(&self) -> QueueManager {
        self.queue.lock().clone()
    }

    /// Pegangan `last_resolver_error` yang bisa dibagi dengan modul yang berjalan
    /// di task terpisah — dipakai proxy audio Android untuk mencatat kegagalan
    /// upstream agar terlihat di panel DBG. Mengembalikan `Arc` clone, jadi
    /// peminjam tidak terikat pada lifetime `&self`.
    pub fn resolver_error_sink(&self) -> Arc<parking_lot::RwLock<Option<String>>> {
        Arc::clone(&self.last_resolver_error)
    }

    /// Pegangan status proxy audio untuk dibagi ke task proxy.
    pub fn status_proxy_sink(&self) -> Arc<parking_lot::RwLock<crate::audio_proxy::StatusProxy>> {
        Arc::clone(&self.status_proxy)
    }

    /// Resolver yang sedang aktif.
    pub fn resolver(&self) -> Arc<dyn StreamResolver> {
        self.resolver.read().clone()
    }

    /// Ambil katalog saat ini. Clone `Arc`-nya supaya lock tidak ditahan selama
    /// menunggu jaringan — penting, karena pencarian bisa makan 1-2 detik.
    pub fn catalog(&self) -> Arc<dyn MusicCatalog> {
        self.catalog.read().clone()
    }

    /// True kalau katalog nyata sudah aktif (bukan mock).
    pub fn catalog_is_live(&self) -> bool {
        self.catalog.read().is_live()
    }

    /// Mencoba memakai katalog nyata. Aman dipanggil di background: kalau
    /// jaringan gagal, mock tetap dipakai dan aplikasi tetap jalan.
    ///
    /// Ini bukan error fatal — PRD menjanjikan library tetap bisa dibuka offline.
    pub async fn upgrade_catalog(&self) -> bool {
        match YouTubeMusicCatalog::new().await {
            Ok(yt) => {
                *self.catalog.write() = Arc::new(yt);
                *self.last_catalog_error.write() = None;
                tracing::info!("katalog YouTube Music aktif");
                true
            }
            Err(e) => {
                let err_str = e.to_string();
                tracing::warn!(error = %err_str, "katalog nyata gagal dibuat; tetap memakai mock");
                *self.last_catalog_error.write() = Some(err_str);
                false
            }
        }
    }

    /// Mengupayakan yt-dlp tersedia, lalu TUKAR resolver mock dengan yang asli.
    ///
    /// Dipanggil di background saat startup. Kalau belum ada, binary diunduh ke
    /// folder data aplikasi (supaya pengguna tidak perlu memasang apa pun).
    /// Kalau gagal — mis. offline — aplikasi tetap jalan dengan resolver mock,
    /// dan statusnya terlihat lewat command `resolver_status`.
    pub async fn upgrade_resolver(&self) -> bool {
        #[cfg(target_os = "android")]
        {
            match crate::resolver::InnerTubeResolver::with_sink(Some(
                self.last_resolver_error.clone(),
            )) {
                Ok(inner) => {
                    let real: Arc<dyn StreamResolver> =
                        Arc::new(ResilientResolver::new(Box::new(inner)));
                    *self.resolver.write() = real;
                    *self.last_resolver_error.write() = None;
                    tracing::info!("resolver InnerTube murni Rust aktif untuk Android");
                    true
                }
                Err(e) => {
                    let err_str = e.to_string();
                    tracing::warn!(error = %err_str, "resolver InnerTube Android gagal dibuat");
                    *self.last_resolver_error.write() = Some(err_str);
                    false
                }
            }
        }

        #[cfg(not(target_os = "android"))]
        match crate::resolver::ytdlp::ensure_available().await {
            Ok(path) => {
                let real: Arc<dyn StreamResolver> = Arc::new(ResilientResolver::new(Box::new(
                    YtDlpResolver::with_binary(path.clone()),
                )));
                *self.resolver.write() = real;
                *self.last_resolver_error.write() = None;
                tracing::info!(path = %path.display(), "resolver yt-dlp aktif");

                // Setelah resolver hidup, periksa versi baru di background.
                #[cfg(windows)]
                {
                    let db = self.db.clone();
                    // `tokio::spawn`, bukan `tauri::async_runtime::spawn`: crate
                    // ini tidak boleh mengenal framework UI. Tauri menjalankan
                    // runtime-nya di atas tokio multi-thread, jadi perilakunya
                    // identik. Konsekuensinya: `upgrade_resolver` harus dipanggil
                    // dari dalam konteks runtime tokio (Tauri `spawn` dan GPUI
                    // keduanya memenuhinya).
                    tokio::spawn(async move {
                        crate::resolver::ytdlp::cek_pembaruan_latar(&db).await;
                    });
                }
                true
            }
            Err(e) => {
                let ytdlp_err = e.to_string();
                tracing::warn!(error = %ytdlp_err, "yt-dlp belum tersedia; mencoba fallback InnerTube murni Rust");
                match crate::resolver::InnerTubeResolver::with_sink(Some(
                    self.last_resolver_error.clone(),
                )) {
                    Ok(inner) => {
                        let fallback: Arc<dyn StreamResolver> =
                            Arc::new(ResilientResolver::new(Box::new(inner)));
                        *self.resolver.write() = fallback;
                        *self.last_resolver_error.write() = None;
                        tracing::info!("fallback resolver InnerTube murni Rust aktif");
                        true
                    }
                    Err(ie) => {
                        let err_str = format!("yt-dlp: {ytdlp_err}; innertube: {ie}");
                        tracing::warn!(error = %err_str, "fallback resolver InnerTube gagal dibuat");
                        *self.last_resolver_error.write() = Some(err_str);
                        false
                    }
                }
            }
        }
    }

    /// Seperti `upgrade_resolver`, tapi memakai varian yt-dlp yang
    /// memprioritaskan audio AAC/M4A — paling kompatibel di WebView Android.
    /// Kalau yt-dlp tidak tersedia, jatuh ke `upgrade_resolver` biasa.
    #[cfg(not(target_os = "android"))]
    pub async fn upgrade_resolver_prefer_aac(&self) -> bool {
        let fallback_slot: Arc<RwLock<Option<Arc<YtDlpResolver>>>> = Arc::new(RwLock::new(None));

        match InnerTubeResolver::with_sink(Some(self.last_resolver_error.clone())) {
            Ok(primary) => {
                let hybrid = DesktopHybridResolver {
                    primary,
                    fallback: Arc::clone(&fallback_slot),
                };
                let real: Arc<dyn StreamResolver> =
                    Arc::new(ResilientResolver::new(Box::new(hybrid)));
                *self.resolver.write() = real;
                *self.last_resolver_error.write() = None;
                tracing::info!(
                    "resolver desktop aktif instan (InnerTube primary; yt-dlp fallback disiapkan di background)"
                );

                tokio::spawn(async move {
                    if let Ok(bin) = crate::resolver::ytdlp::ensure_available().await {
                        *fallback_slot.write() =
                            Some(Arc::new(YtDlpResolver::with_binary_prefer_aac(bin)));
                        tracing::info!("yt-dlp fallback desktop siap di background");
                    }
                });
                true
            }
            Err(e) => {
                tracing::warn!(error = %e, "InnerTube primary gagal dibuat; jatuh ke upgrade_resolver");
                self.upgrade_resolver().await
            }
        }
    }

    /// True kalau resolver nyata (yt-dlp) sudah aktif.
    pub fn resolver_is_live(&self) -> bool {
        self.resolver.read().is_live()
    }

    /// Folder cache cover: <data_dir>/covers.
    pub fn covers_dir(&self) -> std::path::PathBuf {
        self.data_dir.join("covers")
    }

    /// Tarik playlist Liked YouTube (`LL`) memakai `provider_token` Google OAuth
    /// lalu sinkronkan secara aditif ke playlist lokal `"YouTube Liked"`.
    ///
    /// `music_only = true` setara mode `Seimbang`; pakai
    /// [`AppState::sync_youtube_liked_mode`] untuk memilih `Ketat`.
    pub async fn sync_youtube_liked(
        &self,
        provider_token: &str,
        music_only: bool,
    ) -> Result<
        crate::db::playlist::YouTubeLikedSyncReport,
        crate::import::youtube_liked::YouTubeLikedError,
    > {
        self.sync_youtube_liked_mode(
            provider_token,
            crate::import::filter_musik::ModeFilter::dari_pengaturan(music_only, None),
        )
        .await
    }

    /// Seperti [`AppState::sync_youtube_liked`] dengan mode filter eksplisit.
    /// Mode aktif (`Seimbang`/`Ketat`) juga memangkas entri lama yang tidak
    /// lagi lolos (soft-delete); mode `Mati` hanya menambah.
    pub async fn sync_youtube_liked_mode(
        &self,
        provider_token: &str,
        mode: crate::import::filter_musik::ModeFilter,
    ) -> Result<
        crate::db::playlist::YouTubeLikedSyncReport,
        crate::import::youtube_liked::YouTubeLikedError,
    > {
        let fetched =
            crate::import::youtube_liked::fetch_youtube_liked_mode(provider_token, mode).await?;
        crate::db::playlist::sync_source_playlist_with_prune(
            &self.db,
            crate::import::youtube_liked::YOUTUBE_LIKED_SOURCE_ID,
            "YouTube Liked",
            &fetched.tracks,
            fetched.total_scanned,
            fetched.skipped_filtered,
            mode.aktif(),
        )
        .map_err(|e| crate::import::youtube_liked::YouTubeLikedError::Storage(e.to_string()))
    }
}

#[cfg(not(target_os = "android"))]
fn is_symphonia_compatible_mime(mime: &str) -> bool {
    let lower = mime.to_ascii_lowercase();
    lower.contains("audio/mp4")
        || lower.contains("video/mp4")
        || lower.contains("audio/mpeg")
        || lower.contains("audio/mp3")
}

#[cfg(not(target_os = "android"))]
struct DesktopHybridResolver {
    primary: InnerTubeResolver,
    fallback: Arc<RwLock<Option<Arc<YtDlpResolver>>>>,
}

#[cfg(not(target_os = "android"))]
#[async_trait::async_trait]
impl StreamResolver for DesktopHybridResolver {
    async fn resolve(
        &self,
        video_id: &str,
        quality: crate::models::Quality,
    ) -> crate::error::AppResult<crate::models::ResolvedStream> {
        let mut last_err = None;
        // Loudness dari InnerTube tetap berlaku walau audionya diambil yt-dlp.
        let mut loudness = None;
        let mut durasi = None;
        if !self.primary.sedang_cooldown() {
            match self.primary.resolve(video_id, quality).await {
                Ok(stream) if is_symphonia_compatible_mime(&stream.mime) => {
                    return Ok(stream);
                }
                Ok(stream) => {
                    tracing::warn!(
                        video_id,
                        mime = %stream.mime,
                        "InnerTube mengembalikan format non-MP4/MP3; fallback ke yt-dlp"
                    );
                    loudness = stream.loudness_db;
                    durasi = stream.duration_ms;
                    last_err = Some(crate::error::AppError::invalid(format!(
                        "mime tidak didukung desktop: {}",
                        stream.mime
                    )));
                }
                Err(e) => {
                    tracing::warn!(
                        video_id,
                        error = %e,
                        "InnerTube primary gagal; fallback ke yt-dlp"
                    );
                    last_err = Some(e);
                }
            }
        }
        let yd = self.fallback.read().clone();
        if let Some(yd) = yd {
            return yd.resolve(video_id, quality).await.map(|mut s| {
                s.loudness_db = s.loudness_db.or(loudness);
                s.duration_ms = s.duration_ms.or(durasi);
                s
            });
        }
        Err(last_err.unwrap_or_else(|| {
            crate::error::AppError::invalid("InnerTube cooldown dan yt-dlp belum tersedia")
        }))
    }

    async fn resolve_with_client(
        &self,
        video_id: &str,
        quality: crate::models::Quality,
        client: &str,
    ) -> crate::error::AppResult<crate::models::ResolvedStream> {
        let mut last_err = None;
        let mut loudness = None;
        let mut durasi = None;
        if !self.primary.sedang_cooldown() {
            match self
                .primary
                .resolve_with_client(video_id, quality, client)
                .await
            {
                Ok(stream) if is_symphonia_compatible_mime(&stream.mime) => {
                    return Ok(stream);
                }
                Ok(stream) => {
                    tracing::warn!(
                        video_id,
                        client,
                        mime = %stream.mime,
                        "InnerTube resolve_with_client non-MP4/MP3; fallback ke yt-dlp"
                    );
                    loudness = stream.loudness_db;
                    durasi = stream.duration_ms;
                    last_err = Some(crate::error::AppError::invalid(format!(
                        "mime tidak didukung desktop: {}",
                        stream.mime
                    )));
                }
                Err(e) => {
                    tracing::warn!(
                        video_id,
                        client,
                        error = %e,
                        "InnerTube resolve_with_client gagal; fallback ke yt-dlp"
                    );
                    last_err = Some(e);
                }
            }
        }
        let yd = self.fallback.read().clone();
        if let Some(yd) = yd {
            // Jangan teruskan sintaks `exclude:...` milik InnerTube ke yt-dlp;
            // biarkan yt-dlp memakai rantai fallback sehatnya sendiri.
            let hasil = if client.trim().starts_with("exclude:") {
                yd.resolve(video_id, quality).await
            } else {
                yd.resolve_with_client(video_id, quality, client).await
            };
            return hasil.map(|mut s| {
                s.loudness_db = s.loudness_db.or(loudness);
                s.duration_ms = s.duration_ms.or(durasi);
                s
            });
        }
        Err(last_err.unwrap_or_else(|| {
            crate::error::AppError::invalid("InnerTube cooldown dan yt-dlp belum tersedia")
        }))
    }

    fn sedang_cooldown(&self) -> bool {
        self.primary.sedang_cooldown() && self.fallback.read().is_none()
    }

    fn pulihkan(&self) {
        self.primary.pulihkan();
    }
}
