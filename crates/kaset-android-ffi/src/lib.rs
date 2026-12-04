//! Jembatan UniFFI antara `kaset-core` dan UI native Android (Kotlin/Compose).
//!
//! Aturan yang sama seperti crate UI lain: TIDAK ada logika bisnis di sini.
//! Setiap fungsi hanya memvalidasi input, memanggil `kaset-core`, lalu memetakan
//! tipe Rust ke record UniFFI. Kalau sebuah perilaku perlu diubah, ubah di
//! `kaset-core` supaya desktop dan Android tidak menyimpang.
//!
//! Semua method bersifat blocking dari sisi Kotlin. Pemanggil WAJIB menjalankan
//! di `Dispatchers.IO`; jembatan ini punya runtime tokio sendiri untuk
//! menyelesaikan future `kaset-core`.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use kaset_core::catalog::StreamResolver;
use kaset_core::db::playlist::{self, Playlist};
use kaset_core::error::AppError;
use kaset_core::lyrics::lrclib;
use kaset_core::models::{Quality, Track};
use kaset_core::resolver::{InnerTubeResolver, ResilientResolver};
use kaset_core::state::AppState;

uniffi::setup_scaffolding!();

/// Batas panjang kata kunci, sama dengan jalur Tauri (`commands/search.rs`).
const MAX_QUERY_LEN: usize = 256;

/// Error yang dilempar ke Kotlin sebagai exception.
///
/// Field sengaja bernama `detail`, bukan `message`: UniFFI memetakan field enum
/// menjadi properti Kotlin, dan `message` bentrok dengan `Throwable.message`
/// (Kotlin menolak deklarasi yang menutupi member supertype tanpa `override`).
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiError {
    #[error("{detail}")]
    Core { detail: String },
}

impl FfiError {
    fn baru(detail: impl Into<String>) -> Self {
        Self::Core {
            detail: detail.into(),
        }
    }
}

impl From<AppError> for FfiError {
    fn from(e: AppError) -> Self {
        Self::baru(e.to_string())
    }
}

/// Satu lagu untuk UI Android. Nama field di Kotlin menjadi camelCase.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidTrack {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: Option<i64>,
    pub cover_key: String,
    /// URL thumbnail YouTube siap pakai Coil/MediaSession.
    pub cover_url: String,
}

/// URL audio hasil resolve. Jangan disimpan ke disk: berisi token sesi.
#[derive(Debug, Clone, uniffi::Record)]
pub struct AndroidStream {
    pub url: String,
    pub mime_type: String,
    pub user_agent: Option<String>,
    pub client: Option<String>,
    /// Header yang wajib dikirim saat streaming (mis. `User-Agent`).
    pub headers: std::collections::HashMap<String, String>,
    pub expires_at_ms: i64,
    pub duration_ms: Option<i64>,
    pub bitrate_kbps: Option<i64>,
}

/// Ringkasan playlist untuk daftar di UI.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidPlaylist {
    pub id: String,
    pub name: String,
    pub track_count: i64,
    pub description: Option<String>,
    pub cover_mode: String,
    pub cover_keys: Vec<String>,
}

/// Satu baris lirik siap render. `time_ms` = 0 untuk lirik non-sinkron.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidLyricLine {
    pub time_ms: i64,
    pub text: String,
    pub romanized: Option<String>,
}

/// Lirik siap tampil. `synced` menandakan teks memuat timestamp LRC.
/// `lines` sudah diparsing supaya Compose bisa auto-scroll tanpa parser LRC lagi.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidLyrics {
    pub video_id: String,
    pub text: String,
    pub synced: bool,
    pub source: String,
    pub lines: Vec<AndroidLyricLine>,
}

/// Antrean tersimpan, dipakai service saat aplikasi dibuka lagi.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidQueue {
    pub tracks: Vec<AndroidTrack>,
    pub current_index: i64,
    pub shuffle: bool,
    pub repeat: String,
}

fn cover_url(video_id: &str) -> String {
    format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")
}

fn peta_track(t: &Track) -> AndroidTrack {
    AndroidTrack {
        video_id: t.video_id.clone(),
        title: t.title.clone(),
        artist: t.artist.clone(),
        album: t.album.clone(),
        duration_ms: t.duration_ms.map(|d| d as i64),
        cover_key: t.cover_key.clone(),
        cover_url: cover_url(&t.video_id),
    }
}

fn peta_ke_track(a: &AndroidTrack) -> Track {
    Track {
        video_id: a.video_id.clone(),
        title: a.title.clone(),
        artist: a.artist.clone(),
        album: a.album.clone(),
        duration_ms: a.duration_ms.map(|d| d.max(0) as u64),
        cover_key: Track::cover_key_for(&a.video_id),
    }
}

fn repeat_dari_str(s: &str) -> kaset_core::models::RepeatMode {
    use kaset_core::models::RepeatMode;
    match s.trim().to_ascii_lowercase().as_str() {
        "one" => RepeatMode::One,
        "all" => RepeatMode::All,
        _ => RepeatMode::Off,
    }
}

fn repeat_ke_str(m: kaset_core::models::RepeatMode) -> &'static str {
    use kaset_core::models::RepeatMode;
    match m {
        RepeatMode::One => "one",
        RepeatMode::All => "all",
        RepeatMode::Off => "off",
    }
}

fn peta_playlist(p: &Playlist) -> AndroidPlaylist {
    AndroidPlaylist {
        id: p.id.to_string(),
        name: p.name.clone(),
        track_count: p.track_count,
        description: p.description.clone(),
        cover_mode: p.cover_mode.clone(),
        cover_keys: p.cover_keys.clone(),
    }
}

#[cfg(test)]
fn terlihat_tersinkron(teks: &str) -> bool {
    teks.lines().any(|l| {
        let l = l.trim_start();
        l.starts_with('[') && l.contains(':')
    })
}

/// Handle tunggal yang dipegang UI Android.
///
/// Dibuat sekali lewat [`KasetCoreHandle::init`], lalu dipakai ulang. Semua
/// method mengambil `&self`; UniFFI membungkusnya dalam `Arc` sehingga aman
/// dipanggil dari beberapa coroutine.
#[derive(uniffi::Object)]
pub struct KasetCoreHandle {
    state: Arc<AppState>,
    resolver: Arc<dyn StreamResolver>,
    runtime: tokio::runtime::Runtime,
}

#[uniffi::export]
impl KasetCoreHandle {
    /// Inisialisasi database, katalog, dan resolver.
    ///
    /// Sengaja TIDAK memanggil jaringan: aplikasi harus bisa dibuka offline.
    /// Katalog nyata di-upgrade malas saat pencarian pertama.
    #[uniffi::constructor]
    pub fn init(data_dir: String) -> Result<Arc<Self>, FfiError> {
        let dir = PathBuf::from(data_dir.trim());
        if dir.as_os_str().is_empty() {
            return Err(FfiError::baru("data_dir kosong"));
        }

        // Sama seperti GPUI: pilih provider rustls secara eksplisit supaya
        // tidak bergantung pada auto-detect yang rapuh di workspace ini.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

        kaset_core::paths::set_data_dir(dir.clone());
        let state = AppState::new(dir)
            .map_err(|e| FfiError::baru(format!("gagal membuka state kaset: {e}")))?;

        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|e| FfiError::baru(format!("gagal membuat runtime tokio: {e}")))?;

        let inner = InnerTubeResolver::new().map_err(FfiError::from)?;
        let resolver: Arc<dyn StreamResolver> = Arc::new(ResilientResolver::new(Box::new(inner)));

        Ok(Arc::new(Self {
            state: Arc::new(state),
            resolver,
            runtime,
        }))
    }

    /// Smoke test A1: versi core + jumlah track/playlist + status katalog.
    pub fn ping(&self) -> String {
        let tracks = kaset_core::db::tracks::track_count(&self.state.db).unwrap_or(-1);
        let playlists = playlist::list(&self.state.db)
            .map(|p| p.len() as i64)
            .unwrap_or(-1);
        let katalog = if self.state.catalog_is_live() {
            "live"
        } else {
            "mock"
        };
        format!(
            "kaset-core {} | tracks={tracks} | playlists={playlists} | katalog={katalog}",
            env!("CARGO_PKG_VERSION")
        )
    }

    /// Cari lagu di YouTube Music. Hasil ikut ditulis ke tabel `tracks` supaya
    /// bisa diputar/difavoritkan tanpa langkah tambahan.
    pub fn search_tracks(&self, query: String) -> Result<Vec<AndroidTrack>, FfiError> {
        let q = query.trim().to_string();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        if q.chars().count() > MAX_QUERY_LEN {
            return Err(FfiError::baru("kata kunci terlalu panjang"));
        }

        self.pastikan_katalog();

        let katalog = self.state.catalog();
        let hasil = self
            .runtime
            .block_on(async move { katalog.search(&q).await })
            .map_err(FfiError::from)?;

        if let Err(e) = kaset_core::db::tracks::ensure_tracks(&self.state.db, &hasil.tracks) {
            tracing::warn!(error = %e, "gagal menyimpan metadata hasil pencarian (Android)");
        }

        Ok(hasil.tracks.iter().map(peta_track).collect())
    }

    /// Resolve URL audio untuk satu video.
    ///
    /// Metadata lagu diambil lebih dulu agar durasi bisa dikembalikan ke
    /// ExoPlayer; kegagalan metadata tidak menggagalkan resolve.
    pub fn resolve_stream(&self, video_id: String) -> Result<AndroidStream, FfiError> {
        let id = video_id.trim().to_string();
        if id.is_empty() {
            return Err(FfiError::baru("video_id kosong"));
        }

        let katalog = self.state.catalog();
        let track = self
            .runtime
            .block_on(async { katalog.track(&id).await })
            .ok();
        if let Some(t) = &track {
            if let Err(e) = kaset_core::db::tracks::ensure_track(&self.state.db, t) {
                tracing::warn!(error = %e, "gagal menyimpan metadata lagu (Android)");
            }
        }

        let resolver = Arc::clone(&self.resolver);
        // Batas keras: jaringan lambat tidak boleh menggantung UI/notification
        // selamanya. Resolver punya retry internal; 25 dtk cukup untuk 2 percobaan.
        let stream = self
            .runtime
            .block_on(async move {
                match tokio::time::timeout(
                    Duration::from_secs(25),
                    resolver.resolve(&id, Quality::High),
                )
                .await
                {
                    Ok(hasil) => hasil,
                    Err(_) => Err(AppError::stream("resolve stream timeout (25 dtk)", true)),
                }
            })
            .map_err(FfiError::from)?;

        let mut headers = std::collections::HashMap::new();
        if let Some(ua) = &stream.user_agent {
            headers.insert("User-Agent".to_string(), ua.clone());
        }

        Ok(AndroidStream {
            url: stream.url,
            mime_type: stream.mime,
            user_agent: stream.user_agent,
            client: stream.client,
            headers,
            expires_at_ms: stream.expires_at_ms,
            duration_ms: track.and_then(|t| t.duration_ms).map(|d| d as i64),
            bitrate_kbps: stream.bitrate_kbps.map(|b| b as i64),
        })
    }

    pub fn list_playlists(&self) -> Result<Vec<AndroidPlaylist>, FfiError> {
        let daftar = playlist::list(&self.state.db).map_err(FfiError::from)?;
        Ok(daftar.iter().map(peta_playlist).collect())
    }

    pub fn get_playlist_tracks(&self, playlist_id: String) -> Result<Vec<AndroidTrack>, FfiError> {
        let id: i64 = playlist_id
            .trim()
            .parse()
            .map_err(|_| FfiError::baru("playlist_id bukan angka"))?;
        let lagu = playlist::tracks(&self.state.db, id).map_err(FfiError::from)?;
        Ok(lagu.iter().map(peta_track).collect())
    }

    /// Simpan antrean lewat `kaset-core` supaya skema DB tetap satu.
    pub fn save_queue(
        &self,
        tracks: Vec<AndroidTrack>,
        current_index: i64,
        shuffle: bool,
        repeat: String,
    ) -> Result<(), FfiError> {
        let lagu: Vec<Track> = tracks.iter().map(peta_ke_track).collect();
        kaset_core::db::tracks::ensure_tracks(&self.state.db, &lagu).map_err(FfiError::from)?;

        let mut q = kaset_core::queue::QueueManager::new(0);
        q.replace(lagu, current_index.max(0) as usize);
        q.set_shuffle(shuffle);
        q.set_repeat(repeat_dari_str(&repeat));
        kaset_core::db::queue::save(&self.state.db, &q).map_err(FfiError::from)?;
        Ok(())
    }

    /// Muat antrean terakhir. `None` kalau belum ada yang tersimpan.
    pub fn load_queue(&self) -> Result<Option<AndroidQueue>, FfiError> {
        let Some(q) = kaset_core::db::queue::load(&self.state.db).map_err(FfiError::from)? else {
            return Ok(None);
        };
        Ok(Some(AndroidQueue {
            tracks: q.items().iter().map(|i| peta_track(&i.track)).collect(),
            current_index: q.active_item_index() as i64,
            shuffle: q.shuffle_enabled(),
            repeat: repeat_ke_str(q.repeat()).to_string(),
        }))
    }

    /// Catat satu putaran ke riwayat (`history` + `listen_events` lewat core).
    pub fn record_play(&self, track: AndroidTrack) -> Result<(), FfiError> {
        let t = peta_ke_track(&track);
        kaset_core::db::tracks::ensure_track(&self.state.db, &t).map_err(FfiError::from)?;
        kaset_core::db::library::record_play(&self.state.db, &t).map_err(FfiError::from)?;
        Ok(())
    }

    /// Ambil lirik dari cache SQLite; kalau kosong, ambil dari LRCLIB lalu simpan.
    pub fn get_or_fetch_lyrics(
        &self,
        video_id: String,
        title: String,
        artist: String,
        duration_secs: Option<f64>,
    ) -> Result<Option<AndroidLyrics>, FfiError> {
        let id = video_id.trim().to_string();
        if id.is_empty() {
            return Err(FfiError::baru("video_id kosong"));
        }

        if let Some(cache) =
            kaset_core::db::lyrics::get_lyrics(&self.state.db, &id).map_err(FfiError::from)?
        {
            return Ok(Some(peta_lirik(cache.video_id, &cache.lrc, &cache.sumber)));
        }

        let hasil = self
            .runtime
            .block_on(async move { lrclib::fetch_lrclib(&title, &artist, duration_secs).await })
            .map_err(FfiError::baru)?;

        let Some(teks) = hasil else {
            return Ok(None);
        };

        if let Err(e) =
            kaset_core::db::lyrics::set_lyrics_text(&self.state.db, &id, &teks, "lrclib", None)
        {
            tracing::warn!(error = %e, "gagal menyimpan lirik (Android)");
        }

        Ok(Some(peta_lirik(id, &teks, "lrclib")))
    }

    // ------------------------------------------------------------ pustaka A3

    /// Riwayat putar terbaru (paling baru dulu), maksimal `limit` lagu.
    pub fn get_recent_tracks(&self, limit: u32) -> Result<Vec<AndroidTrack>, FfiError> {
        let n = (limit as usize).clamp(1, 200);
        let lagu =
            kaset_core::db::library::list_history(&self.state.db, n).map_err(FfiError::from)?;
        Ok(lagu.iter().map(peta_track).collect())
    }

    /// Semua lagu yang difavoritkan.
    pub fn list_liked_tracks(&self) -> Result<Vec<AndroidTrack>, FfiError> {
        let lagu =
            kaset_core::db::library::list_favorites(&self.state.db).map_err(FfiError::from)?;
        Ok(lagu.iter().map(peta_track).collect())
    }

    pub fn is_liked(&self, video_id: String) -> Result<bool, FfiError> {
        kaset_core::db::library::is_favorite(&self.state.db, video_id.trim())
            .map_err(FfiError::from)
    }

    /// Balik status favorit. Mengembalikan status baru (`true` = disukai).
    pub fn toggle_like(&self, track: AndroidTrack) -> Result<bool, FfiError> {
        let t = peta_ke_track(&track);
        let sudah = kaset_core::db::library::is_favorite(&self.state.db, &t.video_id)
            .map_err(FfiError::from)?;
        if sudah {
            kaset_core::db::library::remove_favorite(&self.state.db, &t.video_id)
                .map_err(FfiError::from)?;
            Ok(false)
        } else {
            kaset_core::db::library::add_favorite(&self.state.db, &t).map_err(FfiError::from)?;
            Ok(true)
        }
    }

    pub fn create_playlist(&self, name: String) -> Result<AndroidPlaylist, FfiError> {
        let nama = name.trim();
        if nama.is_empty() {
            return Err(FfiError::baru("nama playlist kosong"));
        }
        let pl = playlist::create(&self.state.db, nama).map_err(FfiError::from)?;
        Ok(peta_playlist(&pl))
    }

    pub fn rename_playlist(
        &self,
        playlist_id: String,
        name: String,
    ) -> Result<AndroidPlaylist, FfiError> {
        let id = parse_id(&playlist_id)?;
        let nama = name.trim();
        if nama.is_empty() {
            return Err(FfiError::baru("nama playlist kosong"));
        }
        let pl = playlist::rename(&self.state.db, id, nama).map_err(FfiError::from)?;
        Ok(peta_playlist(&pl))
    }

    pub fn delete_playlist(&self, playlist_id: String) -> Result<(), FfiError> {
        let id = parse_id(&playlist_id)?;
        playlist::delete(&self.state.db, id).map_err(FfiError::from)
    }

    pub fn add_track_to_playlist(
        &self,
        playlist_id: String,
        track: AndroidTrack,
    ) -> Result<(), FfiError> {
        let id = parse_id(&playlist_id)?;
        let t = peta_ke_track(&track);
        playlist::add_track(&self.state.db, id, &t).map_err(FfiError::from)
    }

    pub fn remove_track_from_playlist(
        &self,
        playlist_id: String,
        video_id: String,
    ) -> Result<bool, FfiError> {
        let id = parse_id(&playlist_id)?;
        playlist::remove_track(&self.state.db, id, video_id.trim()).map_err(FfiError::from)
    }
}

fn parse_id(raw: &str) -> Result<i64, FfiError> {
    raw.trim()
        .parse()
        .map_err(|_| FfiError::baru("playlist_id bukan angka"))
}

/// Parse LRC sekali di sini; Kotlin cukup membaca `lines`.
fn peta_lirik(video_id: String, teks: &str, sumber: &str) -> AndroidLyrics {
    let parsed = kaset_core::lyrics::lrc::parse_lrc(teks);
    AndroidLyrics {
        video_id,
        text: teks.to_string(),
        synced: parsed.is_synced,
        source: sumber.to_string(),
        lines: parsed
            .lines
            .into_iter()
            .map(|l| AndroidLyricLine {
                time_ms: l.time_ms,
                text: l.text,
                romanized: l.romanized,
            })
            .collect(),
    }
}

impl KasetCoreHandle {
    /// Upgrade katalog nyata sekali. Gagal jaringan bukan error fatal: pencarian
    /// tetap memakai mock dan pengguna melihat hasil terbatas.
    fn pastikan_katalog(&self) {
        if self.state.catalog_is_live() {
            return;
        }
        let _ = self.runtime.block_on(self.state.upgrade_catalog());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contoh_track() -> Track {
        Track {
            video_id: "abc123".to_string(),
            title: "Contoh Lagu".to_string(),
            artist: "Artis".to_string(),
            album: Some("Album".to_string()),
            duration_ms: Some(245_000),
            cover_key: Track::cover_key_for("abc123"),
        }
    }

    fn contoh_android_track(id: &str) -> AndroidTrack {
        AndroidTrack {
            video_id: id.to_string(),
            title: format!("Lagu {id}"),
            artist: "Artis".to_string(),
            album: Some("Album".to_string()),
            duration_ms: Some(245_000),
            cover_key: Track::cover_key_for(id),
            cover_url: cover_url(id),
        }
    }

    #[test]
    fn peta_track_mempertahankan_seluruh_field() {
        let t = contoh_track();
        let a = peta_track(&t);
        assert_eq!(a.video_id, "abc123");
        assert_eq!(a.title, "Contoh Lagu");
        assert_eq!(a.artist, "Artis");
        assert_eq!(a.album.as_deref(), Some("Album"));
        assert_eq!(a.duration_ms, Some(245_000));
        assert_eq!(a.cover_key, "v:abc123");
        assert_eq!(a.cover_url, "https://i.ytimg.com/vi/abc123/hqdefault.jpg");
    }

    #[test]
    fn init_membuat_handle_dan_ping_membaca_db_kosong() {
        let dir = tempfile::tempdir().expect("tempdir");
        let handle =
            KasetCoreHandle::init(dir.path().to_string_lossy().to_string()).expect("init handle");
        let ping = handle.ping();
        assert!(ping.contains("tracks=0"), "ping tak terduga: {ping}");
        assert!(ping.contains("playlists=0"), "ping tak terduga: {ping}");
        assert!(ping.contains("kaset-core"), "ping tak terduga: {ping}");
        assert!(handle.list_playlists().expect("playlist").is_empty());
    }

    #[test]
    fn simpan_dan_muat_antrean_bolak_balik() {
        let dir = tempfile::tempdir().expect("tempdir");
        let handle =
            KasetCoreHandle::init(dir.path().to_string_lossy().to_string()).expect("init handle");

        let lagu = vec![contoh_android_track("aaa"), contoh_android_track("bbb")];
        handle
            .save_queue(lagu.clone(), 1, false, "all".to_string())
            .expect("simpan antrean");

        let q = handle.load_queue().expect("muat antrean").expect("ada");
        assert_eq!(q.tracks.len(), 2);
        assert_eq!(q.tracks[1].video_id, "bbb");
        assert_eq!(q.current_index, 1);
        assert_eq!(q.repeat, "all");

        handle
            .record_play(contoh_android_track("aaa"))
            .expect("catat riwayat");
    }

    #[test]
    fn terlihat_tersinkron_hanya_untuk_lrc_bertimestamp() {
        assert!(terlihat_tersinkron("[00:12.34] baris lirik"));
        assert!(!terlihat_tersinkron("baris lirik biasa"));
    }

    #[test]
    fn crud_playlist_lewat_ffi() {
        let dir = tempfile::tempdir().expect("tempdir");
        let handle =
            KasetCoreHandle::init(dir.path().to_string_lossy().to_string()).expect("init handle");

        let pl = handle
            .create_playlist("  Mix Malam ".to_string())
            .expect("buat");
        assert_eq!(pl.name, "Mix Malam");
        assert_eq!(pl.track_count, 0);

        handle
            .add_track_to_playlist(pl.id.clone(), contoh_android_track("aaa"))
            .expect("tambah lagu");
        handle
            .add_track_to_playlist(pl.id.clone(), contoh_android_track("bbb"))
            .expect("tambah lagu 2");

        let daftar = handle.list_playlists().expect("daftar");
        assert_eq!(daftar.len(), 1);
        assert_eq!(daftar[0].track_count, 2);

        let lagu = handle
            .get_playlist_tracks(pl.id.clone())
            .expect("isi playlist");
        assert_eq!(lagu.len(), 2);

        assert!(handle
            .remove_track_from_playlist(pl.id.clone(), "aaa".to_string())
            .expect("hapus lagu"));
        assert_eq!(
            handle
                .get_playlist_tracks(pl.id.clone())
                .expect("isi")
                .len(),
            1
        );

        let diubah = handle
            .rename_playlist(pl.id.clone(), "Mix Pagi".to_string())
            .expect("rename");
        assert_eq!(diubah.name, "Mix Pagi");

        handle.delete_playlist(pl.id).expect("hapus playlist");
        assert!(handle.list_playlists().expect("daftar").is_empty());

        assert!(handle.create_playlist("   ".to_string()).is_err());
        assert!(handle.delete_playlist("bukan-angka".to_string()).is_err());
    }

    #[test]
    fn suka_dan_riwayat_lewat_ffi() {
        let dir = tempfile::tempdir().expect("tempdir");
        let handle =
            KasetCoreHandle::init(dir.path().to_string_lossy().to_string()).expect("init handle");

        let lagu = contoh_android_track("aaa");
        assert!(!handle.is_liked("aaa".to_string()).expect("cek suka"));

        assert!(handle.toggle_like(lagu.clone()).expect("suka"));
        assert!(handle.is_liked("aaa".to_string()).expect("cek suka"));
        assert_eq!(handle.list_liked_tracks().expect("daftar suka").len(), 1);

        assert!(!handle.toggle_like(lagu.clone()).expect("batal suka"));
        assert!(handle.list_liked_tracks().expect("daftar suka").is_empty());

        handle.record_play(lagu.clone()).expect("catat putar");
        let riwayat = handle.get_recent_tracks(10).expect("riwayat");
        assert_eq!(riwayat.len(), 1);
        assert_eq!(riwayat[0].video_id, "aaa");
    }

    #[test]
    fn peta_lirik_memecah_baris_bertimestamp() {
        let lirik = peta_lirik(
            "abc123".to_string(),
            "[00:01.00]Satu\n[00:03.50]Dua\n\nTeks polos",
            "lrclib",
        );
        assert!(lirik.synced);
        assert_eq!(lirik.lines.len(), 2);
        assert_eq!(lirik.lines[0].time_ms, 1000);
        assert_eq!(lirik.lines[1].text, "Dua");
        assert_eq!(lirik.lines[1].time_ms, 3500);

        let polos = peta_lirik("x".to_string(), "tanpa waktu", "manual");
        assert!(!polos.synced);
        assert_eq!(polos.lines.len(), 1);
        assert_eq!(polos.lines[0].time_ms, 0);
    }
}
