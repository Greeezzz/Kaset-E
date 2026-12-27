//! Tipe data & helper murni UI desktop (tanpa GPUI): baris playlist/lagu, tampilan aktif,
//! toast, hasil kerja thread latar, dan helper sidebar/durasi.

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use kaset_core::db;
use kaset_core::models::{SearchResults, Track};
use kaset_core::state::AppState;

use crate::appdata;

pub(crate) const SIDEBAR_DEFAULT_WIDTH: f32 = 244.0;

pub(crate) const SIDEBAR_MIN_WIDTH: f32 = 200.0;

pub(crate) const SIDEBAR_MAX_WIDTH: f32 = 420.0;

pub(crate) const SETTING_SIDEBAR_WIDTH: &str = "ui.sidebar_width";

#[derive(Clone)]
pub(crate) struct PlaylistRow {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) track_count: i64,
    pub(crate) description: Option<String>,
    /// Nama file cover kustom di `playlist_covers/`, kalau ada.
    pub(crate) cover_path: Option<String>,
    /// `auto` / `custom` / `generative`.
    pub(crate) cover_mode: String,
    /// `video_id` lagu pertama (untuk cover mini bila tak ada cover kustom).
    pub(crate) first_video: Option<String>,
    /// Maksimal 4 cover berbeda, dihitung sekali saat playlist dimuat.
    pub(crate) cover_ids: Vec<String>,
    /// Sumber eksternal lokal (mis. `"youtube:LL"`).
    pub(crate) source_id: Option<String>,
}

/// Satu-satunya sumber kebenaran navigasi area utama.
///
/// Header, cover, deskripsi, dan daftar track semuanya diturunkan dari sini,
/// jadi tidak mungkin lagi header koleksi tampil sementara daftarnya playlist
/// (bug yang terjadi saat `Collection` lama tidak ikut diubah `select_playlist`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TrackSort {
    Original,
    Title,
    Artist,
    Duration,
}

impl TrackSort {
    pub(crate) fn label(self) -> &'static str {
        match self {
            TrackSort::Original => "ASLI",
            TrackSort::Title => "JUDUL",
            TrackSort::Artist => "ARTIS",
            TrackSort::Duration => "DURASI",
        }
    }

    /// Nilai stabil untuk settings SQLite (`ui.playlist_sort_mode`).
    pub(crate) fn kunci(self) -> &'static str {
        match self {
            TrackSort::Original => "asli",
            TrackSort::Title => "judul",
            TrackSort::Artist => "artis",
            TrackSort::Duration => "durasi",
        }
    }

    pub(crate) fn dari_kunci(v: &str) -> Option<Self> {
        match v {
            "asli" => Some(TrackSort::Original),
            "judul" => Some(TrackSort::Title),
            "artis" => Some(TrackSort::Artist),
            "durasi" => Some(TrackSort::Duration),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ActiveView {
    /// Ringkasan Home (default saat aplikasi dibuka).
    Home,
    /// Belum ada yang dipilih.
    Standby,
    Playlist(i64),
    Favorites,
    History,
    Settings,
    Stats,
    Profile,
    Kaset,
    /// Pustaka unduhan offline (Phase 4B-2B).
    Offline,
    /// Profil artis (v1.3.0). Datanya ada di `Root::artis` (varian ini sengaja
    /// tanpa isi supaya `ActiveView` tetap `Copy`).
    Artist,
    /// Halaman Sosial (feed, composer, cari pengguna).
    Social,
    /// Profil publik pengguna lain (`Root::social.viewing_profile`).
    PublicProfile,
}

impl ActiveView {
    pub(crate) fn is_playlist(&self) -> bool {
        matches!(self, ActiveView::Playlist(_))
    }

    pub(crate) fn is_favorites(&self) -> bool {
        matches!(self, ActiveView::Favorites)
    }

    pub(crate) fn is_history(&self) -> bool {
        matches!(self, ActiveView::History)
    }

    /// Kunci stabil untuk `uniform_list` per tampilan.
    pub(crate) fn list_key(self) -> &'static str {
        match self {
            ActiveView::Playlist(_) => "pl",
            ActiveView::Favorites => "fav",
            ActiveView::History => "hist",
            ActiveView::Offline => "off",
            ActiveView::Artist => "artist",
            ActiveView::Settings => "settings",
            ActiveView::Stats => "stats",
            ActiveView::Profile => "profile",
            ActiveView::Kaset => "kaset",
            ActiveView::Social => "social",
            ActiveView::PublicProfile => "public-profile",
            ActiveView::Home => "home",
            ActiveView::Standby => "none",
        }
    }
}

#[derive(Clone)]
pub(crate) struct TrackRow {
    pub(crate) video_id: String,
    pub(crate) title: String,
    pub(crate) artist: String,
    pub(crate) duration_ms: Option<u64>,
}

impl TrackRow {
    pub(crate) fn from_track(t: &Track) -> Self {
        Self {
            video_id: t.video_id.clone(),
            title: t.title.clone(),
            artist: t.artist.clone(),
            duration_ms: t.duration_ms,
        }
    }

    /// Bentuk `Track` utuh untuk masuk QueueManager/DB (cover diturunkan dari video_id).
    pub(crate) fn to_track(&self) -> Track {
        Track {
            video_id: self.video_id.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: None,
            duration_ms: self.duration_ms,
            cover_key: Track::cover_key_for(&self.video_id),
        }
    }
}

/// Status pencarian katalog. `Ready(vec![])` = pencarian selesai tanpa hasil.
pub(crate) enum SearchState {
    Idle,
    Loading,
    Ready(Vec<TrackRow>),
    Error(String),
}

/// Form inline di sidebar: buat playlist lokal atau impor tautan YouTube.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SidebarForm {
    None,
    NewPlaylist,
    ImportYt,
}

/// Jenis warna strip toast.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToastKind {
    Ok,
    Danger,
    Info,
}

/// Aksi yang bisa dibalikkan lewat tombol URUNGKAN di toast (POLISH-UIUX B4).
///
/// Aksi yang bisa dipulihkan langsung dijalankan tanpa dialog konfirmasi;
/// dialog hanya untuk aksi permanen (hapus playlist, hapus unduhan).
pub(crate) enum Urungkan {
    /// Snapshot antrean sebelum aksi + lagu yang diputar saat itu. Kalau lagu
    /// sudah berganti saat URUNGKAN ditekan, snapshot tidak dipulihkan supaya
    /// kursor antrean tidak mundur ke lagu yang sudah lewat.
    Antrean {
        snapshot: Box<kaset_core::queue::QueueManager>,
        lagu: Option<String>,
    },
    /// Lagu yang dihapus dari playlist beserta posisinya semula.
    Playlist {
        pid: i64,
        track: Box<Track>,
        posisi: usize,
    },
    /// Banyak lagu sekaligus (Bersihkan Non-Musik YouTube Liked), lengkap dengan
    /// posisi aslinya agar urutan playlist kembali persis.
    PlaylistBanyak {
        pid: i64,
        entri: Vec<kaset_core::import::bersihkan::EntriDihapus>,
    },
}

pub(crate) struct Toast {
    pub(crate) message: String,
    pub(crate) kind: ToastKind,
    pub(crate) at: Instant,
    pub(crate) urungkan: Option<Urungkan>,
}

impl Toast {
    /// Toast ber-URUNGKAN tampil lebih lama supaya sempat diklik.
    pub(crate) fn durasi(&self) -> Duration {
        if self.urungkan.is_some() {
            Duration::from_secs(6)
        } else {
            Duration::from_secs(3)
        }
    }
}

/// Hasil pekerjaan pembaruan (thread tokio -> loop UI).
pub(crate) enum UpdateEvent {
    Cek(Box<Result<kaset_core::pembaruan_rilis::InfoPembaruan, String>>),
    Unduh(Result<String, String>),
}

/// Hasil pencarian dari thread tokio: (generasi, hasil).
pub(crate) type SlotPencarian = Arc<Mutex<Option<(u64, Result<SearchResults, String>)>>>;

/// Rekomendasi Home dari thread tokio: (generasi, daftar lagu).
pub(crate) type SlotRekomendasi = Arc<Mutex<Option<(u64, Vec<Track>)>>>;

/// Saran katalog dari thread tokio: (generasi, hasil).
pub(crate) type SlotSaran = Arc<Mutex<Option<(u64, Result<Vec<String>, String>)>>>;

/// Hasil pekerjaan form (dibaca loop UI dari thread tokio).
pub(crate) struct FormOutcome {
    pub(crate) ok: bool,
    pub(crate) message: String,
    /// Playlist yang harus dipilih otomatis setelah berhasil.
    pub(crate) playlist_id: Option<i64>,
}

pub(crate) struct LoadResult {
    pub(crate) playlists: Vec<PlaylistRow>,
    pub(crate) db_path: String,
    pub(crate) error: Option<String>,
}

/// Urutan tampil hasil filter+sort, dipakai ulang antar frame animasi.
pub(crate) struct TrackIndexCache {
    pub(crate) filter: String,
    pub(crate) sort: TrackSort,
    pub(crate) desc: bool,
    pub(crate) rev: u64,
    pub(crate) len: usize,
    pub(crate) ids: Rc<Vec<usize>>,
}

pub(crate) fn clamp_sidebar_width(w: f32) -> f32 {
    if !w.is_finite() {
        SIDEBAR_DEFAULT_WIDTH
    } else {
        w.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
    }
}

pub(crate) fn parse_sidebar_width(raw: &str) -> Option<f32> {
    raw.trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .map(clamp_sidebar_width)
}

/// Muat `n` lagu terakhir (dedupe) dari riwayat. Dipakai cache Home.
pub(crate) fn muat_recent(state: &AppState, n: usize) -> Vec<TrackRow> {
    let mut sudah = HashSet::new();
    db::library::list_history(&state.db, 60)
        .unwrap_or_default()
        .into_iter()
        .filter(|t| sudah.insert(t.video_id.clone()))
        .take(n)
        .map(|t| TrackRow::from_track(&t))
        .collect()
}

pub(crate) fn format_duration(ms: Option<u64>) -> String {
    match ms.filter(|&ms| ms > 0) {
        Some(ms) => {
            let total_secs = ms / 1000;
            let mins = total_secs / 60;
            let secs = total_secs % 60;
            format!("{mins:02}:{secs:02}")
        }
        None => "--:--".into(),
    }
}

pub(crate) fn muat_playlist(state: &AppState) -> LoadResult {
    // Pakai helper appdata supaya nama berkas & folder tetap satu sumber
    // kebenaran dengan yang dipakai saat startup (dan penjaga regresi di
    // appdata::tests tetap bermakna). Fallback ke data_dir sebagai jaring aman.
    let db_path = appdata::db_path()
        .unwrap_or_else(|| state.data_dir.join("kaset.db"))
        .display()
        .to_string();
    match db::playlist::list(&state.db) {
        Ok(items) => {
            let playlists = items
                .into_iter()
                .map(|p| {
                    let tracks = db::playlist::tracks(&state.db, p.id).unwrap_or_default();
                    let mut sudah = HashSet::new();
                    let cover_ids: Vec<String> = tracks
                        .iter()
                        .filter(|t| sudah.insert(t.video_id.clone()))
                        .take(4)
                        .map(|t| t.video_id.clone())
                        .collect();
                    PlaylistRow {
                        first_video: cover_ids.first().cloned(),
                        cover_ids,
                        id: p.id,
                        name: p.name,
                        track_count: p.track_count,
                        description: p.description,
                        cover_path: p.cover_path,
                        cover_mode: p.cover_mode,
                        source_id: p.source_id,
                    }
                })
                .collect();
            LoadResult {
                playlists,
                db_path,
                error: None,
            }
        }
        Err(e) => LoadResult {
            playlists: vec![],
            db_path,
            error: Some(format!("Gagal membaca daftar playlist: {e}")),
        },
    }
}

/// Nilai sidebar yang dikenal; `None` = pakai default (A–Z) saat invalid.
pub(crate) fn parse_sidebar_sort(v: &str) -> Option<bool> {
    match v {
        "terbaru" => Some(true),
        "az" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests_preferensi {
    use super::*;

    #[test]
    fn sort_lagu_bolak_balik_dan_invalid() {
        for s in [
            TrackSort::Original,
            TrackSort::Title,
            TrackSort::Artist,
            TrackSort::Duration,
        ] {
            assert_eq!(TrackSort::dari_kunci(s.kunci()), Some(s));
        }
        assert_eq!(TrackSort::dari_kunci("drag"), None);
        assert_eq!(TrackSort::dari_kunci(""), None);
        assert_eq!(TrackSort::dari_kunci("JUDUL"), None);
    }

    #[test]
    fn sort_sidebar_dikenal_dan_invalid_diabaikan() {
        assert_eq!(parse_sidebar_sort("terbaru"), Some(true));
        assert_eq!(parse_sidebar_sort("az"), Some(false));
        assert_eq!(parse_sidebar_sort("lama"), None);
        assert_eq!(parse_sidebar_sort(""), None);
    }

    #[test]
    fn sidebar_width_diclamp_dan_diparse_aman() {
        assert_eq!(clamp_sidebar_width(244.0), 244.0);
        assert_eq!(clamp_sidebar_width(120.0), SIDEBAR_MIN_WIDTH);
        assert_eq!(clamp_sidebar_width(900.0), SIDEBAR_MAX_WIDTH);
        assert_eq!(clamp_sidebar_width(f32::NAN), SIDEBAR_DEFAULT_WIDTH);
        assert_eq!(clamp_sidebar_width(f32::INFINITY), SIDEBAR_DEFAULT_WIDTH);

        assert_eq!(parse_sidebar_width("310.5"), Some(310.5));
        assert_eq!(parse_sidebar_width(" 150 "), Some(SIDEBAR_MIN_WIDTH));
        assert_eq!(parse_sidebar_width("500"), Some(SIDEBAR_MAX_WIDTH));
        assert_eq!(parse_sidebar_width("abc"), None);
        assert_eq!(parse_sidebar_width("NaN"), None);
    }
}
