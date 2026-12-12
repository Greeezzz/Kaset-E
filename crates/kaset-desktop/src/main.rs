#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

//! Kaset Desktop — UI native GPUI (Tahap 1B: Playlist, uniform_list & Audio Native).
mod anim;
mod appdata;
mod assets;
mod audio;
mod auth_sync;
mod covers;
mod discord_rpc;
mod files;
mod home_view;
mod import_dialog;
mod kaset_mode;
mod lyrics;
mod lyrics_fullscreen;
mod lyrics_view;
mod mix_dialog;
mod offline_manager;
mod os_integration;
mod otp_dialog;
mod overlay;
mod player_bar;
mod queue_panel;
mod right_panel;
mod scrollbar;
mod search_dropdown;
mod settings_view;
mod stats_view;
mod text_input;
mod theme;
mod top_bar;
mod ui;

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::{
    deferred, div, prelude::*, px, size, uniform_list, App, Application, Bounds, Context, Div,
    FocusHandle, KeyDownEvent, MouseButton, ScrollHandle, SharedString, Window, WindowBounds,
    WindowOptions,
};

use kaset_core::db;
use kaset_core::import;
use kaset_core::import::cocok::{pilih_terbaik, Kandidat, Keputusan};
use kaset_core::models::{Quality, RepeatMode, SearchResults, Track};
use kaset_core::state::AppState;

use crate::audio::{AudioEngine, AudioSnapshot, PlaybackStatus};
use crate::overlay::{EditField, Overlay};
use crate::queue_panel::PanelTab;

const SIDEBAR_DEFAULT_WIDTH: f32 = 244.0;
const SIDEBAR_MIN_WIDTH: f32 = 200.0;
const SIDEBAR_MAX_WIDTH: f32 = 420.0;
const SETTING_SIDEBAR_WIDTH: &str = "ui.sidebar_width";

fn clamp_sidebar_width(w: f32) -> f32 {
    if !w.is_finite() {
        SIDEBAR_DEFAULT_WIDTH
    } else {
        w.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
    }
}

fn parse_sidebar_width(raw: &str) -> Option<f32> {
    raw.trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .map(clamp_sidebar_width)
}

#[derive(Clone)]
struct PlaylistRow {
    id: i64,
    name: String,
    track_count: i64,
    description: Option<String>,
    /// Nama file cover kustom di `playlist_covers/`, kalau ada.
    cover_path: Option<String>,
    /// `auto` / `custom` / `generative`.
    cover_mode: String,
    /// `video_id` lagu pertama (untuk cover mini bila tak ada cover kustom).
    first_video: Option<String>,
    /// Maksimal 4 cover berbeda, dihitung sekali saat playlist dimuat.
    cover_ids: Vec<String>,
    /// Sumber eksternal lokal (mis. `"youtube:LL"`).
    source_id: Option<String>,
}

/// Satu-satunya sumber kebenaran navigasi area utama.
///
/// Header, cover, deskripsi, dan daftar track semuanya diturunkan dari sini,
/// jadi tidak mungkin lagi header koleksi tampil sementara daftarnya playlist
/// (bug yang terjadi saat `Collection` lama tidak ikut diubah `select_playlist`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TrackSort {
    Original,
    Title,
    Artist,
    Duration,
}

impl TrackSort {
    fn label(self) -> &'static str {
        match self {
            TrackSort::Original => "ASLI",
            TrackSort::Title => "JUDUL",
            TrackSort::Artist => "ARTIS",
            TrackSort::Duration => "DURASI",
        }
    }

    /// Nilai stabil untuk settings SQLite (`ui.playlist_sort_mode`).
    fn kunci(self) -> &'static str {
        match self {
            TrackSort::Original => "asli",
            TrackSort::Title => "judul",
            TrackSort::Artist => "artis",
            TrackSort::Duration => "durasi",
        }
    }

    fn dari_kunci(v: &str) -> Option<Self> {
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
enum ActiveView {
    /// Ringkasan Home (default saat aplikasi dibuka).
    Home,
    /// Belum ada yang dipilih.
    Standby,
    Playlist(i64),
    Favorites,
    History,
    Settings,
    Stats,
    Kaset,
    /// Pustaka unduhan offline (Phase 4B-2B).
    Offline,
}

impl ActiveView {
    fn is_playlist(&self) -> bool {
        matches!(self, ActiveView::Playlist(_))
    }

    fn is_favorites(&self) -> bool {
        matches!(self, ActiveView::Favorites)
    }

    fn is_history(&self) -> bool {
        matches!(self, ActiveView::History)
    }

    /// Kunci stabil untuk `uniform_list` per tampilan.
    fn list_key(self) -> &'static str {
        match self {
            ActiveView::Playlist(_) => "pl",
            ActiveView::Favorites => "fav",
            ActiveView::History => "hist",
            ActiveView::Offline => "off",
            ActiveView::Settings => "settings",
            ActiveView::Stats => "stats",
            ActiveView::Kaset => "kaset",
            ActiveView::Home => "home",
            ActiveView::Standby => "none",
        }
    }
}

#[derive(Clone)]
struct TrackRow {
    video_id: String,
    title: String,
    artist: String,
    duration_ms: Option<u64>,
}

impl TrackRow {
    fn from_track(t: &Track) -> Self {
        Self {
            video_id: t.video_id.clone(),
            title: t.title.clone(),
            artist: t.artist.clone(),
            duration_ms: t.duration_ms,
        }
    }

    /// Bentuk `Track` utuh untuk masuk QueueManager/DB (cover diturunkan dari video_id).
    fn to_track(&self) -> Track {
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
enum SearchState {
    Idle,
    Loading,
    Ready(Vec<TrackRow>),
    Error(String),
}

/// Form inline di sidebar: buat playlist lokal atau impor tautan YouTube.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SidebarForm {
    None,
    NewPlaylist,
    ImportYt,
}

/// Sama dengan `src/lib/kasetlyric.ts`; satu URL, tanpa konfigurasi.
const KASETLYRIC_URL: &str = "https://arimakaori.github.io/kasetlyric/";

/// Jenis warna strip toast.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ToastKind {
    Ok,
    Danger,
    Info,
}

struct Toast {
    message: String,
    kind: ToastKind,
    at: Instant,
}

/// Hasil pekerjaan pembaruan (thread tokio -> loop UI).
enum UpdateEvent {
    Cek(Box<Result<kaset_core::pembaruan_rilis::InfoPembaruan, String>>),
    Unduh(Result<String, String>),
}

/// Hasil pencarian dari thread tokio: (generasi, hasil).
type SlotPencarian = Arc<Mutex<Option<(u64, Result<SearchResults, String>)>>>;
/// Rekomendasi Home dari thread tokio: (generasi, daftar lagu).
type SlotRekomendasi = Arc<Mutex<Option<(u64, Vec<Track>)>>>;
/// Saran katalog dari thread tokio: (generasi, hasil).
type SlotSaran = Arc<Mutex<Option<(u64, Result<Vec<String>, String>)>>>;

/// Hasil pekerjaan form (dibaca loop UI dari thread tokio).
struct FormOutcome {
    ok: bool,
    message: String,
    /// Playlist yang harus dipilih otomatis setelah berhasil.
    playlist_id: Option<i64>,
}

struct LoadResult {
    playlists: Vec<PlaylistRow>,
    db_path: String,
    error: Option<String>,
}

/// Urutan tampil hasil filter+sort, dipakai ulang antar frame animasi.
struct TrackIndexCache {
    filter: String,
    sort: TrackSort,
    desc: bool,
    rev: u64,
    len: usize,
    ids: Rc<Vec<usize>>,
}

/// Muat `n` lagu terakhir (dedupe) dari riwayat. Dipakai cache Home.
fn muat_recent(state: &AppState, n: usize) -> Vec<TrackRow> {
    let mut sudah = HashSet::new();
    db::library::list_history(&state.db, 60)
        .unwrap_or_default()
        .into_iter()
        .filter(|t| sudah.insert(t.video_id.clone()))
        .take(n)
        .map(|t| TrackRow::from_track(&t))
        .collect()
}

fn format_duration(ms: Option<u64>) -> String {
    match ms {
        Some(ms) => {
            let total_secs = ms / 1000;
            let mins = total_secs / 60;
            let secs = total_secs % 60;
            format!("{mins:02}:{secs:02}")
        }
        None => "--:--".into(),
    }
}

/// Catat akumulasi waktu dengar ke DB, lalu nolkan akumulator.
fn flush_listen(root: &mut Root) {
    if root.listen_ms <= 0 {
        return;
    }
    let Some(vid) = root.listen_id.clone() else {
        root.listen_ms = 0;
        return;
    };
    let delta = root.listen_ms;
    let mulai = kaset_core::clock::trusted_now_ms(&root.state.db) - delta;
    if let Err(e) = db::listen::catat_delta(&root.state.db, &vid, delta, mulai) {
        tracing::warn!(error = %e, "gagal mencatat delta mendengar");
    } else {
        root.jadwalkan_auto_sync();
    }
    root.listen_ms = 0;
}

fn muat_playlist(state: &AppState) -> LoadResult {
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

struct Root {
    rt: Arc<tokio::runtime::Runtime>,
    state: Arc<AppState>,
    /// Unduhan offline (Phase 4B-2B): worker paralel maks 2 di runtime ini.
    offline: offline_manager::OfflineManager,
    /// Snapshot beku untuk render; diperbarui hanya saat versi berubah.
    offline_snap: offline_manager::OfflineSnapshot,
    offline_versi: u64,
    /// Konfirmasi 2-klik "HAPUS SEMUA UNDUHAN" (hindari salah pencet).
    offline_confirm: Option<Instant>,
    audio: Arc<AudioEngine>,
    play_gen: Arc<AtomicU64>,
    load: LoadResult,
    selected_playlist: Option<PlaylistRow>,
    tracks: Vec<TrackRow>,
    tracks_error: Option<String>,
    selected_track: Option<TrackRow>,
    current_index: Option<usize>,
    audio_snap: AudioSnapshot,
    /// Cermin status antrean untuk UI (dibaca dari QueueManager, di-cache agar
    /// tidak perlu meng-clone seluruh antrean tiap frame).
    shuffle_on: bool,
    repeat_mode: RepeatMode,
    /// Fokus keyboard untuk bar pencarian (GPUI 0.2.2 belum punya widget teks).
    search_focus: gpui::FocusHandle,
    search_query: String,
    /// Caret + anchor seleksi untuk input teks universal.
    search_caret: text_input::Caret,
    search_state: SearchState,
    /// Hasil dari thread tokio; diambil (poll) oleh loop UI di `new`.
    search_result: SlotPencarian,
    search_gen: Arc<AtomicU64>,
    search_note: Option<String>,
    /// Form sidebar (buat playlist / impor tautan YouTube).
    form_mode: SidebarForm,
    form_focus: gpui::FocusHandle,
    form_input: String,
    form_caret: text_input::Caret,
    form_status: Option<String>,
    form_ok: bool,
    form_loading: bool,
    form_result: Arc<Mutex<Option<FormOutcome>>>,
    // Panel kanan 2-tab (Tahap 5B).
    panel_open: bool,
    panel_tab: PanelTab,
    lyrics_state: lyrics::LyricsState,
    lyrics_gen: Arc<AtomicU64>,
    lyrics_result: Arc<Mutex<Option<(u64, lyrics::LyricsState)>>>,
    lyrics_active: Option<usize>,
    lyrics_scroll: ScrollHandle,
    /// User menggulir manual: auto-scroll berhenti sampai ia klik baris/kembali.
    lyrics_user_scrolled: bool,
    /// Tampilkan teks aksara asli; kalau false, baris latin jadi teks utama.
    lyrics_aksara: bool,
    /// Progres pencocokan CSV (selesai, total) — dipoll loop UI.
    form_progress: Arc<Mutex<(usize, usize)>>,
    // Tahap 5A: tema runtime, fokus root, mute, toast.
    theme_mode: theme::Mode,
    root_focus: FocusHandle,
    root_focused: bool,
    mute_last: f32,
    toast: Option<Toast>,
    // Tahap 5B: koleksi, favorit, antrean, overlay.
    view: ActiveView,
    fav_ids: HashSet<String>,
    /// Enam lagu terakhir (dedupe) untuk Home; di-cache agar render 30 fps
    /// tidak membaca SQLite tiap frame.
    home_recent: Vec<TrackRow>,
    queue_items: Vec<TrackRow>,
    user_queue_items: Vec<TrackRow>,
    queue_active: Option<usize>,
    overlay: Option<Overlay>,
    // Tahap 5C: cover, dialog native, lirik pro, layar penuh.
    covers: covers::CoverCache,
    /// Jendela baris yang terlihat; prefetch cover dibatasi ke sini.
    cover_window: (usize, usize),
    queue_window: (usize, usize),
    /// Scroll handler + draggable scrollbar antrean.
    queue_scroll: gpui::UniformListScrollHandle,
    queue_scroll_model: Rc<scrollbar::Model>,
    /// Cache urutan filter+sort; tick animasi 30 fps tidak boleh menghitung ulang 479 lagu.
    track_index_cache: RefCell<Option<TrackIndexCache>>,
    tracks_rev: u64,
    pick_queue: files::PickQueue,
    lyrics_offset: i64,
    lyrics_tools: bool,
    lyrics_roman: bool,
    lyrics_trans: bool,
    lyrics_trans_loading: bool,
    lyrics_roman_lines: Vec<Option<String>>,
    lyrics_trans_lines: Vec<Option<String>>,
    trans_result: lyrics::TranslationSlot,
    lyrics_search_open: bool,
    lyrics_search_input: String,
    lyrics_search_focus: FocusHandle,
    lyrics_search_loading: bool,
    lyrics_search_msg: Option<String>,
    lyrics_search_results: Vec<kaset_core::lyrics::lrclib::KandidatLirik>,
    lyrics_search_gen: Arc<AtomicU64>,
    lyrics_search_result: lyrics::SearchSlot,
    lyrics_fullscreen: bool,
    lyrics_fullscreen_scroll: ScrollHandle,
    /// Animasi gulir halus menuju baris aktif (cubic-out).
    lyrics_anim: Option<lyrics::LyricScrollAnim>,
    lyrics_anim_seq: u64,
    /// Scrollbar draggable untuk daftar lirik inline & layar penuh.
    lirik_scroll_model: Rc<scrollbar::FreeModel>,
    lirik_fs_scroll_model: Rc<scrollbar::FreeModel>,
    fs_seek_bounds: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    // Tahap 5D-1: settings, review impor, smart shuffle, sleep timer.
    accent_visual: bool,
    /// `GARIS AKSEN`: hairline kuning di atas judul halaman.
    accent_lines: bool,
    settings_diag: Option<settings_view::Diag>,
    /// Ringkasan statistik terakhir (dimuat saat halaman dibuka).
    stats: Option<kaset_core::db::stats::Statistik>,
    stats_range: kaset_core::db::stats::Rentang,
    stats_err: Option<String>,
    stats_reset_open: bool,
    stats_arsip_mode: bool,
    stats_bulan_arsip: Vec<String>,
    stats_bulan_aktif: Option<String>,
    stats_rekap: Option<kaset_core::db::stats::RekapBulanan>,
    recap_remote_cfg: kaset_core::remote_config::RecapRemoteConfig,
    /// Modal mix playlist aktif.
    mix: Option<mix_dialog::MixState>,
    /// View sebelum DEK KASET (untuk Esc/TUTUP).
    kaset_prev: ActiveView,
    /// Bridge tray/SMTC (None di OS non-Windows atau saat inisialisasi gagal).
    os: Option<os_integration::OsBridge>,
    /// Snapshot terakhir yang dikirim ke OS, supaya tidak spam update.
    os_last: Option<(String, String, os_integration::OsPlayback)>,
    /// Worker Discord Rich Presence (background thread, non-blocking).
    rpc: discord_rpc::DiscordRpc,
    rpc_enabled: bool,
    /// Riwayat pencarian (DB) untuk dropdown.
    /// Dropdown profil di top bar.
    profile_menu: bool,
    /// Sesi Google + status sinkronisasi Supabase (Tahap 7B).
    pub auth: auth_sync::AuthState,
    pub auth_rx: Option<std::sync::mpsc::Receiver<auth_sync::AuthEvent>>,
    /// Hasil hapus riwayat cloud: `None` = tidak ada job, `Some` = menunggu.
    hapus_riwayat_rx: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    auth_boot: bool,
    /// Klien HTTP bersama untuk unduh stream (reuse koneksi TCP/TLS antar lagu).
    http_client: reqwest::Client,
    /// Cache URL stream lagu berikutnya (D1: prefetch).
    prefetch: Arc<Mutex<kaset_core::prefetch::PrefetchCache>>,
    /// `video_id` yang terakhir dicoba di-prefetch (guard anti resolve ulang).
    prefetch_id: Option<String>,
    /// Prefetch tidak boleh jalan sebelum waktu ini (debounce 8 dtk per lagu).
    prefetch_siap_pada: Option<Instant>,
    /// Generasi prefetch: dinaikkan tiap ganti lagu/pause agar hasil yang
    /// masih terbang dibuang, bukan disimpan setelah konteksnya basi.
    prefetch_gen: Arc<AtomicU64>,
    /// Debounce + guard auto-sync Supabase (D1).
    sync_sched: kaset_core::sync_guard::SyncScheduler,
    /// Waktu terakhir auto-pull saat jendela kembali aktif (cooldown 60 dtk).
    last_focus_sync: Option<Instant>,
    /// Dialog login Email OTP 6 digit (D2).
    pub otp: Option<otp_dialog::OtpState>,
    /// Bahasa UI aktif (D3). Sumber tunggal: `kaset_core::i18n`.
    bahasa: kaset_core::i18n::Bahasa,
    /// Latar grid Endfield (D3).
    grid_bg: bool,
    /// Info rilis terbaru + status alur pembaruan.
    update_info: Option<kaset_core::pembaruan_rilis::InfoPembaruan>,
    update_status: Option<String>,
    update_busy: bool,
    update_manual: bool,
    update_rx: Option<std::sync::mpsc::Receiver<UpdateEvent>>,
    /// Backdrop popover ditutup paksa (dropdown cari disembunyikan).
    search_force_closed: bool,
    /// Popover create di header sidebar.
    create_menu: bool,
    /// Mode Lirik Lebar mengambil alih sidebar + area tengah.
    lyrics_open: bool,
    /// Drag volume aktif (dipantau handler root).
    vol_drag: bool,
    /// Lebar sidebar kiri (px), di-persist di SQLite settings (`ui.sidebar_width`).
    sidebar_width: f32,
    sidebar_resizing: bool,
    sidebar_handle_hover: bool,
    /// Rekomendasi Home (cache sesi).
    home_recs: Vec<TrackRow>,
    home_recs_loading: bool,
    home_recs_gen: Arc<AtomicU64>,
    home_recs_slot: SlotRekomendasi,
    /// Lagu yang sedang di-resolve (klik putar → audio Playing/gagal).
    resolving_track_id: Option<String>,
    /// Playlist sumber lagu aktif (untuk penanda equalizer di sidebar).
    playing_source: Option<i64>,
    /// Kursor di atas slider volume (label persen + hint ↑/↓).
    /// Hover baris lagu TIDAK lagi disimpan di sini: pakai `group_hover`
    /// GPUI supaya tidak ada state/`cx.notify()` khusus hover.
    vol_hover: bool,
    /// Fase denyut skeleton; naik tiap tick poll 250 ms.
    pulse_tick: u64,
    /// Animasi taktis Endfield (Tahap 7C).
    animations_enabled: bool,
    anim_phase: f32,
    anim_loop_alive: bool,
    /// Panel kanan menampilkan NOW PLAYING (bukan antrean/lirik).
    right_now_playing: bool,
    /// Cache `saved_track_ids` perlu dihitung ulang.
    saved_dirty: bool,
    /// Filter nama playlist (sidebar).
    pl_filter: String,
    pl_filter_caret: text_input::Caret,
    pl_filter_open: bool,
    /// Filter judul/artis di dalam halaman playlist.
    track_filter: String,
    track_filter_caret: text_input::Caret,
    track_filter_open: bool,
    track_filter_focus: gpui::FocusHandle,
    /// Urutan tampilan lagu di playlist/favorit.
    track_sort: TrackSort,
    track_sort_desc: bool,
    sort_menu_open: bool,
    sort_bounds: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    /// Klik fisik ditahan sesaat setelah overlay/popover ditutup supaya
    /// mouse-up tidak menembus ke baris di belakangnya.
    suppress_click_until: Option<Instant>,
    /// Toast sementara khusus fullscreen lirik (bukan toast global).
    lyrics_fs_toast: Option<(String, Instant)>,
    /// Bahasa terjemahan lirik (id/en) dan menu ⋯ lirik.
    lyrics_lang: String,
    lyrics_menu_open: bool,
    /// Ukuran teks fullscreen (0=S, 1=M, 2=L) dan mode redup.
    lyrics_fs_size: usize,
    lyrics_dim: bool,
    /// Urutkan playlist: true = terbaru diputar dulu.
    sort_recent: bool,
    /// Timestamp putar terakhir per playlist (persist di settings JSON).
    last_played: std::collections::HashMap<i64, i64>,
    /// `video_id` yang sudah ada di playlist mana pun (ikon + / ✓).
    saved_track_ids: std::collections::HashSet<String>,
    /// Bounds Search Bar (untuk klik-luar menutup dropdown).
    search_bounds: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    /// Bounds dropdown saran agar klik di dalamnya tidak dianggap "klik luar".
    search_drop_bounds: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    /// Scrollbar taktis daftar lagu + model drag-nya.
    pl_scroll: gpui::UniformListScrollHandle,
    pl_scroll_model: std::rc::Rc<scrollbar::Model>,
    /// Caret untuk input nama pada dialog Mix.
    mix_caret: text_input::Caret,
    seek_bounds: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    vol_bounds: std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    seek_drag: bool,
    seek_preview: Option<f64>,
    seek_hover: Option<f64>,
    search_hist: Vec<String>,
    hist_loaded: bool,
    /// Saran katalog untuk query yang sedang diketik.
    suggest_items: Vec<String>,
    suggest_gen: Arc<AtomicU64>,
    suggest_slot: SlotSaran,
    suggest_due: Option<Instant>,
    suggest_mark: String,
    /// Akumulator delta mendengar yang belum dicatat ke DB.
    listen_ms: i64,
    listen_id: Option<String>,
    listen_last: Instant,
    import: Option<import_dialog::ImportJob>,
    import_focus: FocusHandle,
    pub yt_liked_syncing: bool,
    pub yt_liked_music_only: bool,
    pub yt_liked_status: Option<String>,
    pub yt_liked_error: Option<String>,
    pub yt_liked_rx: Option<std::sync::mpsc::Receiver<auth_sync::AuthEvent>>,
    pub yt_liked_reauth_attempted: bool,
    shuffle_pintar: bool,
    saran_ids: HashSet<String>,
    sleep_deadline: Option<Instant>,
    sleep_end_of_track: bool,
    sleep_menu_open: bool,
}

impl Root {
    fn new(
        rt: Arc<tokio::runtime::Runtime>,
        state: Arc<AppState>,
        audio: Arc<AudioEngine>,
        load: LoadResult,
        cx: &mut Context<Self>,
    ) -> Self {
        // Pulihkan antrean terakhir dari SQLite (cursor + shuffle + repeat).
        match db::queue::load(&state.db) {
            Ok(Some(q)) => {
                tracing::info!(items = q.len(), "antrean dipulihkan dari database");
                state.with_queue(|cur| *cur = q);
            }
            Ok(None) => {}
            Err(e) => tracing::warn!(error = %e, "gagal memulihkan antrean"),
        }
        // Poll snapshot audio setiap 250ms; hanya render ulang saat ada perubahan.
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;

            let alive = this.update(cx, |root, cx| {
                root.pulse_tick = root.pulse_tick.wrapping_add(1);
                let animating = root.home_recs_loading
                    || matches!(root.search_state, SearchState::Loading)
                    || root.resolving_track_id.is_some();
                if animating {
                    // Denyut skeleton/titik MEMUAT memakai tick poll 250 ms ini.
                    cx.notify();
                }

                // Toast hilang sendiri setelah ~3 detik (tanpa timer baru).
                if let Some(t) = &root.toast {
                    if t.at.elapsed() >= Duration::from_secs(3) {
                        root.toast = None;
                        cx.notify();
                    }
                }
                if root
                    .lyrics_fs_toast
                    .as_ref()
                    .is_some_and(|(_, at)| at.elapsed() >= Duration::from_millis(3500))
                {
                    root.lyrics_fs_toast = None;
                    cx.notify();
                }

                // Sleep timer: jauhkan dari jalur render supaya tetap akurat.
                if let Some(deadline) = root.sleep_deadline {
                    if Instant::now() >= deadline {
                        root.sleep_deadline = None;
                        root.sleep_end_of_track = false;
                        root.pause_if_playing();
                        root.show_toast("Sleep timer selesai — pemutaran dijeda", ToastKind::Info);
                        cx.notify();
                    }
                }

                if root.offline.versi() != root.offline_versi {
                    root.offline_versi = root.offline.versi();
                    root.offline_snap = root.offline.snapshot();
                    // Tab UNDUHAN membaca snapshot langsung; segarkan daftarnya.
                    if root.view == ActiveView::Offline {
                        root.load_collection(cx);
                    }
                    cx.notify();
                }

                if import_dialog::poll(root) {
                    cx.notify();
                }

                if root.poll_auth(cx) {
                    cx.notify();
                }
                if root.poll_update(cx) {
                    cx.notify();
                }
                // Auto-sync: debounce 4 dtk + guard anti tumpang-tindih. Sync
                // manual sedang jalan → `mulai` menolak dan menandai pending.
                if root.auth.session.is_some() && root.sync_sched.siap(Instant::now()) {
                    root.sinkron_sekarang(cx);
                }

                // Delta mendengar: akumulasi lokal, flush tiap 15 dtk / pause /
                // ganti lagu supaya tidak menulis DB tiap tick.
                let kini = Instant::now();
                let berlalu = kini.saturating_duration_since(root.listen_last).as_millis() as i64;
                root.listen_last = kini;
                let id_aktif = root.selected_track.as_ref().map(|t| t.video_id.clone());
                if matches!(root.audio_snap.status, PlaybackStatus::Playing)
                    && root.listen_id.as_deref() == id_aktif.as_deref()
                {
                    root.listen_ms += berlalu;
                } else {
                    flush_listen(root);
                    root.listen_id = id_aktif;
                }
                if root.listen_ms >= 15_000 {
                    flush_listen(root);
                }

                if !root.hist_loaded {
                    root.hist_loaded = true;
                    root.muat_riwayat_cari();
                    root.muat_preferensi_koleksi();
                    if root.view == ActiveView::Home {
                        root.home_recs_muat(false);
                    }
                }
                if root.saved_dirty {
                    root.saved_dirty = false;
                    root.refresh_saved_ids();
                }

                // Integrasi OS: perintah tray/SMTC.
                let mut perintah = Vec::new();
                if let Some(os) = &root.os {
                    perintah = os.poll();
                }
                for ev in perintah {
                    root.tangani_os_event(ev, cx);
                }

                // Sinkron metadata ke tray/SMTC hanya saat berubah.
                let playback = match root.audio_snap.status {
                    PlaybackStatus::Playing => os_integration::OsPlayback::Playing,
                    PlaybackStatus::Paused => os_integration::OsPlayback::Paused,
                    _ => os_integration::OsPlayback::Stopped,
                };
                let (judul, artis) = root
                    .selected_track
                    .as_ref()
                    .map(|t| (t.title.clone(), t.artist.clone()))
                    .unwrap_or_else(|| ("Standby".into(), "Kaset".into()));
                let tooltip = match playback {
                    os_integration::OsPlayback::Stopped => "Kaset — Standby".to_string(),
                    _ => format!("Kaset — {judul} - {artis}"),
                };
                let kunci = (judul.clone(), artis.clone(), playback);
                if root.os_last.as_ref() != Some(&kunci) {
                    if let Some(os) = &root.os {
                        let cover = root.selected_track.as_ref().and_then(|t| {
                            let dir = kaset_core::paths::covers_dir()?;
                            let p = dir.join(format!("{}.jpg", t.video_id));
                            p.exists()
                                .then(|| format!("file:///{}", p.display()).replace('\\', "/"))
                        });
                        os.send(os_integration::OsUpdate {
                            title: judul,
                            artist: artis,
                            cover_path: cover,
                            duration_ms: root.selected_track.as_ref().and_then(|t| t.duration_ms),
                            playback,
                            position_ms: root.audio_snap.position_ms,
                            tooltip,
                        });
                    }
                    root.os_last = Some(kunci);
                }

                // Discord Rich Presence: worker thread, non-blocking. Worker
                // sendiri yang men-dedupe tick & seek < 2 dtk.
                if root.rpc_enabled {
                    match (&root.selected_track, &root.audio_snap.status) {
                        (Some(_), PlaybackStatus::Idle)
                        | (Some(_), PlaybackStatus::Error(_))
                        | (None, _) => root.rpc.clear(),
                        (Some(t), status) => root.rpc.update(discord_rpc::RpcTrackState {
                            video_id: t.video_id.clone(),
                            title: t.title.clone(),
                            artist: t.artist.clone(),
                            album: None,
                            cover_url: (!t.video_id.is_empty()).then(|| {
                                format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", t.video_id)
                            }),
                            is_playing: matches!(status, PlaybackStatus::Playing),
                            position_ms: root.audio_snap.position_ms,
                            duration_ms: t.duration_ms,
                        }),
                    }
                }

                // Saran pencarian: debounce 250-300 ms lewat generasi counter.
                if root.search_query != root.suggest_mark {
                    root.suggest_mark = root.search_query.clone();
                    root.suggest_items.clear();
                    root.suggest_due = Some(Instant::now());
                } else if let Some(due) = root.suggest_due {
                    if due.elapsed() >= Duration::from_millis(280) {
                        root.suggest_due = None;
                        root.mulai_saran_cari();
                    }
                }
                let saran = root.suggest_slot.lock().ok().and_then(|mut g| g.take());
                if let Some((gen, hasil)) = saran {
                    if gen == root.suggest_gen.load(Ordering::SeqCst) {
                        match hasil {
                            Ok(v) => {
                                root.suggest_items = v.into_iter().take(8).collect();
                                cx.notify();
                            }
                            Err(e) => tracing::warn!(error = %e, "saran pencarian gagal"),
                        }
                    }
                }

                let rekom = root.home_recs_slot.lock().ok().and_then(|mut g| g.take());
                if let Some((gen, items)) = rekom {
                    if gen == root.home_recs_gen.load(Ordering::SeqCst) {
                        root.home_recs_loading = false;
                        root.home_recs = items.iter().map(TrackRow::from_track).collect();
                        cx.notify();
                    }
                }

                let next_snap = root.audio.snapshot();
                // Resolving selesai saat audio benar-benar mulai (Playing),
                // gagal, atau kembali idle — bukan saat resolve selesai.
                if root.resolving_track_id.is_some()
                    && !matches!(next_snap.status, PlaybackStatus::Loading)
                {
                    root.resolving_track_id = None;
                    cx.notify();
                }
                let finished = root.audio.take_finished();

                let sec_changed =
                    (next_snap.position_ms / 1000) != (root.audio_snap.position_ms / 1000);
                let status_changed = next_snap.status != root.audio_snap.status
                    || next_snap.generation != root.audio_snap.generation;
                let volume_changed = (next_snap.volume - root.audio_snap.volume).abs() > 0.001;

                if status_changed {
                    if let PlaybackStatus::Error(err) = &next_snap.status {
                        root.show_toast(format!("Playback gagal: {err}"), ToastKind::Danger);
                    }
                }

                if sec_changed || status_changed || volume_changed {
                    root.audio_snap = next_snap;
                    cx.notify();
                }

                if finished {
                    if root.sleep_end_of_track {
                        root.sleep_end_of_track = false;
                        root.sleep_deadline = None;
                        root.pause_if_playing();
                        root.show_toast("Sleep timer selesai — pemutaran dijeda", ToastKind::Info);
                        cx.notify();
                    } else {
                        root.play_next(cx);
                    }
                }

                // Prefetch URL lagu berikutnya saat ambang tercapai.
                root.maybe_prefetch();

                // Hasil pencarian datang dari thread tokio; buang yang sudah usang.
                let outcome = root.search_result.lock().ok().and_then(|mut g| g.take());
                if let Some((gen, res)) = outcome {
                    if gen == root.search_gen.load(Ordering::SeqCst) {
                        root.search_state = match res {
                            Ok(s) => SearchState::Ready(
                                s.tracks.iter().map(TrackRow::from_track).collect(),
                            ),
                            Err(e) => {
                                tracing::warn!(error = %e, "pencarian katalog gagal");
                                SearchState::Error(e)
                            }
                        };
                        cx.notify();
                    }
                }

                // Progres pencocokan CSV (dibaca dari thread tokio).
                if root.form_loading {
                    let prog = root.form_progress.lock().ok().map(|p| *p);
                    if let Some((selesai, total)) = prog {
                        if total > 0 && selesai < total {
                            let msg = format!("Mencocokkan {selesai}/{total}…");
                            if root.form_status.as_deref() != Some(msg.as_str()) {
                                root.form_status = Some(msg);
                                cx.notify();
                            }
                        }
                    }
                }

                // Hasil lirik dari thread tokio (generation lama dibuang),
                // lalu baris aktif dari posisi audio yang sudah dipoll.
                let lyr = root.lyrics_result.lock().ok().and_then(|mut g| g.take());
                if let Some((gen, state)) = lyr {
                    if gen == root.lyrics_gen.load(Ordering::SeqCst) {
                        root.apply_lyrics(state, cx);
                    }
                }

                if let lyrics::LyricsState::Ready(p) = &root.lyrics_state {
                    let idx =
                        lyrics::baris_aktif(p, root.audio_snap.position_ms, root.lyrics_offset);
                    if idx != root.lyrics_active {
                        root.lyrics_active = idx;
                        if !root.lyrics_user_scrolled {
                            if let Some(i) = idx {
                                if root.lyrics_fullscreen {
                                    root.gulir_ke_baris(true, i, false, cx);
                                } else if root.lyrics_open {
                                    root.gulir_ke_baris(false, i, false, cx);
                                } else {
                                    root.lyrics_scroll.scroll_to_item(i);
                                }
                            }
                        }
                        cx.notify();
                    }
                }

                // Hasil form sidebar (buat/impor playlist).
                let form_done = root.form_result.lock().ok().and_then(|mut g| g.take());
                if let Some(o) = form_done {
                    root.form_loading = false;
                    root.show_toast(
                        o.message.clone(),
                        if o.ok {
                            ToastKind::Ok
                        } else {
                            ToastKind::Danger
                        },
                    );
                    root.form_status = Some(o.message);
                    root.form_ok = o.ok;
                    if o.ok {
                        root.load = muat_playlist(&root.state);
                        root.jadwalkan_auto_sync();
                    }
                    if let Some(id) = o.playlist_id {
                        let pl = root.load.playlists.iter().find(|p| p.id == id).cloned();
                        if let Some(pl) = pl {
                            root.form_mode = SidebarForm::None;
                            root.form_input.clear();
                            root.select_playlist(pl, cx);
                        }
                    }
                    cx.notify();
                }

                // Cover: hanya jendela yang terlihat + buffer kecil. Dulu semua
                // 479 id diantrekan, sehingga ratusan JPEG maxres ter-decode.
                let mut ids: Vec<String> = Vec::new();
                match root.view {
                    ActiveView::Playlist(_)
                    | ActiveView::Favorites
                    | ActiveView::History
                    | ActiveView::Offline => {
                        let tampil = root.track_indices();
                        let lo = root.cover_window.0.min(tampil.len());
                        let hi = (root.cover_window.1 + 8).min(tampil.len());
                        ids.extend(
                            tampil[lo..hi]
                                .iter()
                                .filter_map(|&i| root.tracks.get(i).map(|t| t.video_id.clone())),
                        );
                    }
                    ActiveView::Home => {
                        ids.extend(root.home_recs.iter().map(|t| t.video_id.clone()));
                        if let Ok(hist) = db::library::list_history(&root.state.db, 6) {
                            ids.extend(hist.into_iter().map(|t| t.video_id));
                        }
                        // Mosaik cukup dari cover pertama tiap playlist; jangan
                        // query 479 track per playlist di setiap poll.
                        ids.extend(
                            root.load
                                .playlists
                                .iter()
                                .filter_map(|p| p.first_video.clone()),
                        );
                    }
                    _ => {}
                }
                if root.panel_open && root.panel_tab == PanelTab::Queue {
                    let (lo, hi) = root.queue_window;
                    let lo = lo.min(root.queue_items.len());
                    let hi = (hi + 4).min(root.queue_items.len());
                    ids.extend(root.queue_items[lo..hi].iter().map(|t| t.video_id.clone()));
                }
                if let Some(t) = &root.selected_track {
                    ids.push(t.video_id.clone());
                }
                if let SearchState::Ready(items) = &root.search_state {
                    ids.extend(items.iter().take(12).map(|t| t.video_id.clone()));
                }
                root.covers.prefetch(&root.rt, &ids);
                if root.covers.drain() {
                    cx.notify();
                }

                // Hasil dialog file native (CSV / cover / .lrc).
                let picks: Vec<files::PickResult> = root
                    .pick_queue
                    .lock()
                    .map(|mut g| std::mem::take(&mut *g))
                    .unwrap_or_default();
                for pick in picks {
                    root.handle_pick(pick, cx);
                }

                // Terjemahan lirik selesai.
                let trans = root.trans_result.lock().ok().and_then(|mut g| g.take());
                if let Some((gen, res)) = trans {
                    if gen == root.lyrics_gen.load(Ordering::SeqCst) {
                        root.lyrics_trans_loading = false;
                        match res {
                            Ok(t) => {
                                root.lyrics_trans_lines = t.lines;
                                let bahasa = if root.lyrics_lang == "en" {
                                    "Inggris"
                                } else {
                                    "Indonesia"
                                };
                                root.show_fs_toast(format!("Lirik sudah dalam bahasa {bahasa}"));
                            }
                            Err(e) => {
                                root.show_fs_toast(format!("Terjemahan gagal: {e}"));
                                root.show_toast(format!("Terjemahan gagal: {e}"), ToastKind::Danger)
                            }
                        }
                        cx.notify();
                    }
                }

                // Kandidat pencarian lirik manual.
                let cari = root
                    .lyrics_search_result
                    .lock()
                    .ok()
                    .and_then(|mut g| g.take());
                if let Some((gen, res)) = cari {
                    if gen == root.lyrics_search_gen.load(Ordering::SeqCst) {
                        root.lyrics_search_loading = false;
                        match res {
                            Ok(v) => {
                                root.lyrics_search_msg = Some(if v.is_empty() {
                                    "Tidak ada kandidat.".to_string()
                                } else {
                                    format!("{} kandidat", v.len())
                                });
                                root.lyrics_search_results = v;
                            }
                            Err(e) => root.lyrics_search_msg = Some(e),
                        }
                        cx.notify();
                    }
                }

                // Bar toast menyusut mengikuti sisa durasi (tick 250 ms yang ada).
                if root.toast.is_some() {
                    cx.notify();
                }
                root.ensure_anim_loop(cx);
            });

            if alive.is_err() {
                break;
            }
        })
        .detach();

        // Cermin status antrean tersimpan (dipulihkan dari kaset.db saat start).
        let (shuffle_on, repeat_mode, shuffle_pintar) = {
            let q = state.queue_snapshot();
            (
                q.shuffle_enabled(),
                q.repeat(),
                q.shuffle_enabled() && q.shuffle_pintar(),
            )
        };

        // Preferensi tersimpan (tema, aksen visual) dipulihkan sebelum render.
        let mut tema_awal = theme::mode();
        let mut aksen = true;
        let mut aksen_garis = true;
        let mut anim_awal = true;
        if let Ok(Some(t)) = db::get_setting(&state.db, settings_view::KEY_TEMA) {
            match t.trim().to_ascii_lowercase().as_str() {
                "light" | "terang" => tema_awal = theme::Mode::Light,
                "dark" | "gelap" => tema_awal = theme::Mode::Dark,
                _ => {}
            }
        }
        if let Ok(Some(v)) = db::get_setting(&state.db, settings_view::KEY_AKSEN) {
            aksen = !matches!(v.trim(), "0" | "false" | "off");
        }
        if let Ok(Some(v)) = db::get_setting(&state.db, settings_view::KEY_GARIS) {
            aksen_garis = !matches!(v.trim(), "0" | "false" | "off");
        }
        if let Ok(Some(v)) = db::get_setting(&state.db, settings_view::KEY_ANIM) {
            anim_awal = !matches!(v.trim(), "0" | "false" | "off");
        }
        theme::set_mode(tema_awal);
        covers::set_ticks(aksen);

        // D3: preferensi bahasa/grid + cek rilis latar (silent bila offline).
        let bahasa_awal = kaset_core::i18n::muat(&state.db);
        let grid_awal = db::get_setting(&state.db, settings_view::KEY_GRID)
            .ok()
            .flatten()
            .map(|v| !matches!(v.trim(), "0" | "false" | "off"))
            .unwrap_or(true);
        let rpc_awal = db::get_setting(&state.db, settings_view::KEY_RPC)
            .ok()
            .flatten()
            .map(|v| !matches!(v.trim(), "0" | "false" | "off"))
            .unwrap_or(true);
        let sidebar_width_awal = db::get_setting(&state.db, SETTING_SIDEBAR_WIDTH)
            .ok()
            .flatten()
            .as_deref()
            .and_then(parse_sidebar_width)
            .unwrap_or(SIDEBAR_DEFAULT_WIDTH);
        let rpc = discord_rpc::DiscordRpc::mulai(
            std::env::var("KASET_DISCORD_CLIENT_ID")
                .unwrap_or_else(|_| discord_rpc::DEFAULT_CLIENT_ID.to_string()),
        );
        rpc.set_enabled(rpc_awal);
        let update_rx = Some(mulai_cek_rilis(&rt, env!("CARGO_PKG_VERSION")));

        let offline = offline_manager::OfflineManager::new(Arc::clone(&rt), Arc::clone(&state));
        let fav_ids: HashSet<String> = db::library::list_favorites(&state.db)
            .map(|v| v.into_iter().map(|t| t.video_id).collect())
            .unwrap_or_default();
        let home_recent = muat_recent(&state, 6);
        let yt_liked_music_only = db::get_setting(&state.db, "yt_liked_music_only")
            .ok()
            .flatten()
            .map(|v| v != "0")
            .unwrap_or(true);

        auth_sync::mulai_fetch_remote_config(state.db.clone());

        let mut root = Self {
            rt,
            state,
            offline,
            offline_snap: offline_manager::OfflineSnapshot::default(),
            offline_versi: u64::MAX,
            offline_confirm: None,
            audio,
            play_gen: Arc::new(AtomicU64::new(0)),
            load,
            selected_playlist: None,
            tracks: Vec::new(),
            tracks_error: None,
            selected_track: None,
            current_index: None,
            audio_snap: AudioSnapshot::default(),
            shuffle_on,
            repeat_mode,
            search_focus: cx.focus_handle(),
            search_query: String::new(),
            search_caret: text_input::Caret::default(),
            search_state: SearchState::Idle,
            search_result: Arc::new(Mutex::new(None)),
            search_gen: Arc::new(AtomicU64::new(0)),
            search_note: None,
            form_mode: SidebarForm::None,
            form_focus: cx.focus_handle(),
            form_input: String::new(),
            form_caret: text_input::Caret::default(),
            form_status: None,
            form_ok: true,
            form_loading: false,
            form_result: Arc::new(Mutex::new(None)),
            form_progress: Arc::new(Mutex::new((0, 0))),
            panel_open: true,
            panel_tab: PanelTab::Queue,
            lyrics_state: lyrics::LyricsState::Idle,
            lyrics_gen: Arc::new(AtomicU64::new(0)),
            lyrics_result: Arc::new(Mutex::new(None)),
            lyrics_active: None,
            lyrics_scroll: ScrollHandle::new(),
            lyrics_user_scrolled: false,
            lyrics_aksara: true,
            theme_mode: tema_awal,
            root_focus: cx.focus_handle(),
            root_focused: false,
            mute_last: 0.8,
            toast: None,
            view: ActiveView::Home,
            fav_ids,
            home_recent,
            queue_items: Vec::new(),
            user_queue_items: Vec::new(),
            queue_active: None,
            overlay: None,
            covers: covers::CoverCache::new(),
            cover_window: (0, 30),
            queue_window: (0, 20),
            queue_scroll: gpui::UniformListScrollHandle::new(),
            queue_scroll_model: scrollbar::Model::baru(),
            track_index_cache: RefCell::new(None),
            tracks_rev: 0,
            pick_queue: files::queue(),
            lyrics_offset: 0,
            lyrics_tools: false,
            lyrics_roman: false,
            lyrics_trans: false,
            lyrics_trans_loading: false,
            lyrics_roman_lines: Vec::new(),
            lyrics_trans_lines: Vec::new(),
            trans_result: Arc::new(Mutex::new(None)),
            lyrics_search_open: false,
            lyrics_search_input: String::new(),
            lyrics_search_focus: cx.focus_handle(),
            lyrics_search_loading: false,
            lyrics_search_msg: None,
            lyrics_search_results: Vec::new(),
            lyrics_search_gen: Arc::new(AtomicU64::new(0)),
            lyrics_search_result: Arc::new(Mutex::new(None)),
            lyrics_fullscreen: false,
            lyrics_fullscreen_scroll: ScrollHandle::new(),
            lyrics_anim: None,
            lyrics_anim_seq: 0,
            lirik_scroll_model: scrollbar::FreeModel::baru(),
            lirik_fs_scroll_model: scrollbar::FreeModel::baru(),
            fs_seek_bounds: player_bar::bounds_slot(),
            accent_visual: aksen,
            accent_lines: aksen_garis,
            settings_diag: None,
            stats: None,
            stats_range: kaset_core::db::stats::Rentang::Semua,
            stats_err: None,
            stats_reset_open: false,
            stats_arsip_mode: false,
            stats_bulan_arsip: Vec::new(),
            stats_bulan_aktif: None,
            stats_rekap: None,
            recap_remote_cfg: kaset_core::remote_config::RecapRemoteConfig::default(),
            mix: None,
            otp: None,
            bahasa: bahasa_awal,
            grid_bg: grid_awal,
            update_info: None,
            update_status: None,
            update_busy: false,
            update_manual: false,
            update_rx,
            kaset_prev: ActiveView::Standby,
            listen_ms: 0,
            listen_id: None,
            listen_last: Instant::now(),
            os: os_integration::start(),
            os_last: None,
            rpc,
            rpc_enabled: rpc_awal,
            profile_menu: false,
            auth: auth_sync::AuthState::load(),
            auth_rx: None,
            hapus_riwayat_rx: None,
            auth_boot: false,
            http_client: kaset_core::http_client::build_streaming_client(
                Some(Duration::from_secs(60)),
                Some(Duration::from_secs(10)),
            )
            .unwrap_or_else(|_| reqwest::Client::new()),
            prefetch: Arc::new(Mutex::new(kaset_core::prefetch::PrefetchCache::new())),
            prefetch_id: None,
            prefetch_siap_pada: None,
            prefetch_gen: Arc::new(AtomicU64::new(0)),
            sync_sched: kaset_core::sync_guard::SyncScheduler::default(),
            last_focus_sync: None,
            search_force_closed: false,
            create_menu: false,
            lyrics_open: false,
            vol_drag: false,
            sidebar_width: sidebar_width_awal,
            sidebar_resizing: false,
            sidebar_handle_hover: false,
            home_recs: Vec::new(),
            home_recs_loading: false,
            home_recs_gen: Arc::new(AtomicU64::new(0)),
            home_recs_slot: Arc::new(Mutex::new(None)),
            resolving_track_id: None,
            playing_source: None,
            vol_hover: false,
            pulse_tick: 0,
            animations_enabled: anim_awal,
            anim_phase: 0.0,
            anim_loop_alive: false,
            right_now_playing: true,
            pl_filter: String::new(),
            pl_filter_caret: text_input::Caret::default(),
            pl_filter_open: false,
            track_filter: String::new(),
            track_filter_caret: text_input::Caret::default(),
            track_filter_open: false,
            track_filter_focus: cx.focus_handle(),
            track_sort: TrackSort::Original,
            track_sort_desc: false,
            sort_menu_open: false,
            sort_bounds: player_bar::bounds_slot(),
            suppress_click_until: None,
            lyrics_fs_toast: None,
            lyrics_lang: "id".to_string(),
            lyrics_menu_open: false,
            lyrics_fs_size: 1,
            lyrics_dim: false,
            sort_recent: false,
            last_played: std::collections::HashMap::new(),
            saved_track_ids: std::collections::HashSet::new(),
            saved_dirty: true,
            search_bounds: player_bar::bounds_slot(),
            search_drop_bounds: player_bar::bounds_slot(),
            pl_scroll: gpui::UniformListScrollHandle::new(),
            pl_scroll_model: scrollbar::Model::baru(),
            mix_caret: text_input::Caret::default(),
            seek_bounds: player_bar::bounds_slot(),
            vol_bounds: player_bar::bounds_slot(),
            seek_drag: false,
            seek_preview: None,
            seek_hover: None,
            search_hist: Vec::new(),
            hist_loaded: false,
            suggest_items: Vec::new(),
            suggest_gen: Arc::new(AtomicU64::new(0)),
            suggest_slot: Arc::new(Mutex::new(None)),
            suggest_due: None,
            suggest_mark: String::new(),
            import: None,
            import_focus: cx.focus_handle(),
            yt_liked_syncing: false,
            yt_liked_music_only,
            yt_liked_status: None,
            yt_liked_error: None,
            yt_liked_rx: None,
            yt_liked_reauth_attempted: false,
            shuffle_pintar,
            saran_ids: HashSet::new(),
            sleep_deadline: None,
            sleep_end_of_track: false,
            sleep_menu_open: false,
        };
        if let Ok(Some(v)) = db::get_setting(&root.state.db, "lirik.ukuran_font") {
            if let Ok(i) = v.parse::<usize>() {
                root.lyrics_fs_size = i.min(2);
            }
        }
        if let Ok(Some(v)) = db::get_setting(&root.state.db, "ui.playlist_sort_mode") {
            if let Some(s) = TrackSort::dari_kunci(&v) {
                root.track_sort = s;
            }
        }
        if let Ok(Some(v)) = db::get_setting(&root.state.db, "ui.playlist_sort_rev") {
            root.track_sort_desc = v == "1";
        }
        if let Ok(Some(v)) = db::get_setting(&root.state.db, "ui.sidebar_sort_mode") {
            if let Some(recent) = parse_sidebar_sort(&v) {
                root.sort_recent = recent;
            }
        }
        root.refresh_queue();
        root
    }

    fn simpan_sort_lagu(&self) {
        let _ = db::set_setting(
            &self.state.db,
            "ui.playlist_sort_mode",
            self.track_sort.kunci(),
        );
        let _ = db::set_setting(
            &self.state.db,
            "ui.playlist_sort_rev",
            if self.track_sort_desc { "1" } else { "0" },
        );
    }

    /// Ada lapisan mengambang yang sedang menangkap input.
    fn overlay_aktif(&self) -> bool {
        self.overlay.is_some() || self.sort_menu_open || self.profile_menu || self.create_menu
    }

    /// Klik baru saja menutup lapisan; abaikan klik di belakangnya.
    fn klik_diblokir(&self) -> bool {
        self.overlay_aktif()
            || self
                .suppress_click_until
                .is_some_and(|t| Instant::now() < t)
    }

    fn tahan_klik(&mut self) {
        self.suppress_click_until = Some(Instant::now() + Duration::from_millis(120));
    }

    /// Jalankan pencarian katalog di runtime tokio; hasilnya di-poll loop UI.
    fn run_search(&mut self, cx: &mut Context<Self>) {
        let query = self.search_query.trim().to_string();
        self.search_note = None;
        if query.is_empty() {
            self.search_state = SearchState::Idle;
            cx.notify();
            return;
        }

        if let Err(e) = db::search_history::catat(&self.state.db, &query) {
            tracing::warn!(error = %e, "gagal menyimpan riwayat pencarian");
        }
        let _ = db::search_history::pangkas(&self.state.db, 200);
        self.muat_riwayat_cari();

        let gen = self.search_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.search_state = SearchState::Loading;
        cx.notify();

        let state = Arc::clone(&self.state);
        let slot = Arc::clone(&self.search_result);
        self.rt.spawn(async move {
            // Katalog live biasanya sudah siap dari startup; jaga kalau user
            // mengetik lebih cepat dari upgrade_catalog selesai.
            if !state.catalog_is_live() {
                state.upgrade_catalog().await;
            }
            let res = state
                .catalog()
                .search(&query)
                .await
                .map_err(|e| e.to_string());
            tracing::info!(query = %query, ok = res.is_ok(), "pencarian katalog selesai");
            if let Ok(mut g) = slot.lock() {
                *g = Some((gen, res));
            }
        });
    }

    /// Putar hasil pencarian: masukkan ke antrean (add_and_play) lalu mulai audio.
    fn play_search_track(&mut self, trk: TrackRow, cx: &mut Context<Self>) {
        let track = trk.to_track();
        self.state.with_queue(|q| q.add_and_play(track));
        self.start_playback(trk, cx);
    }

    /// Teks UI sesuai bahasa aktif. Layar baru WAJIB lewat sini.
    pub(crate) fn t(&self, k: kaset_core::i18n::Kunci) -> &'static str {
        kaset_core::i18n::teks(self.bahasa, k)
    }

    fn set_bahasa(&mut self, bahasa: kaset_core::i18n::Bahasa, cx: &mut Context<Self>) {
        if self.bahasa == bahasa {
            return;
        }
        if let Err(e) = kaset_core::i18n::simpan(&self.state.db, bahasa) {
            self.show_toast(
                format!("{}: {e}", self.t(kaset_core::i18n::Kunci::GagalMenyimpan)),
                ToastKind::Danger,
            );
        }
        self.bahasa = bahasa;
        cx.notify();
    }

    /// Tombol pintas KasetLyric: buka web lirik di browser default.
    pub(crate) fn buka_kasetlyric(&mut self, cx: &mut Context<Self>) {
        match open::that(KASETLYRIC_URL) {
            Ok(_) => self.show_toast(
                self.t(kaset_core::i18n::Kunci::KasetLyricTip),
                ToastKind::Info,
            ),
            Err(e) => self.show_toast(format!("Gagal membuka browser: {e}"), ToastKind::Danger),
        }
        cx.notify();
    }

    fn toggle_grid(&mut self, cx: &mut Context<Self>) {
        self.grid_bg = !self.grid_bg;
        let nilai = if self.grid_bg { "1" } else { "0" };
        if let Err(e) = db::set_setting(&self.state.db, settings_view::KEY_GRID, nilai) {
            self.show_toast(
                format!("{}: {e}", self.t(kaset_core::i18n::Kunci::GagalMenyimpan)),
                ToastKind::Danger,
            );
        }
        cx.notify();
    }

    /// Poll hasil cek/unduh pembaruan. `true` kalau UI berubah.
    fn poll_update(&mut self, _cx: &mut Context<Self>) -> bool {
        let Some(rx) = self.update_rx.take() else {
            return false;
        };
        let mut berubah = false;
        let mut selesai = false;
        loop {
            match rx.try_recv() {
                Ok(UpdateEvent::Cek(hasil)) => {
                    self.update_busy = false;
                    selesai = true;
                    berubah = true;
                    match *hasil {
                        Ok(info) => {
                            if !info.tersedia {
                                self.update_status = Some(
                                    self.t(kaset_core::i18n::Kunci::TidakAdaPembaruan)
                                        .to_string(),
                                );
                            } else {
                                self.update_status = None;
                            }
                            self.update_info = Some(info);
                        }
                        Err(e) => {
                            if self.update_manual {
                                self.update_status = Some(format!(
                                    "{} {e}",
                                    self.t(kaset_core::i18n::Kunci::GagalCekPembaruan)
                                ));
                            }
                        }
                    }
                    self.update_manual = false;
                }
                Ok(UpdateEvent::Unduh(hasil)) => {
                    self.update_busy = false;
                    selesai = true;
                    berubah = true;
                    match hasil {
                        Ok(path) => {
                            self.update_status = Some(format!(
                                "{} {}",
                                self.t(kaset_core::i18n::Kunci::VerifikasiBerhasil),
                                path
                            ));
                        }
                        Err(e) => self.update_status = Some(e),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    selesai = true;
                    break;
                }
            }
        }
        if !selesai {
            self.update_rx = Some(rx);
        }
        berubah
    }

    fn cek_pembaruan(&mut self, cx: &mut Context<Self>) {
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        self.update_manual = true;
        self.update_status = Some(
            self.t(kaset_core::i18n::Kunci::MemeriksaPembaruan)
                .to_string(),
        );
        self.update_rx = Some(mulai_cek_rilis(&self.rt, env!("CARGO_PKG_VERSION")));
        cx.notify();
    }

    /// Unduh installer, verifikasi SHA-256 di Rust, lalu buka. Checksum wajib:
    /// tanpa checksum tombol hanya menampilkan pesan jelas.
    fn unduh_pembaruan(&mut self, cx: &mut Context<Self>) {
        if self.update_busy {
            return;
        }
        let Some(info) = self.update_info.clone() else {
            return;
        };
        let (Some(aset), Some(cs)) = (info.aset.clone(), info.checksum.clone()) else {
            self.update_status =
                Some("Rilis ini tidak menyediakan checksum SHA-256; unduhan dibatalkan.".into());
            cx.notify();
            return;
        };
        self.update_busy = true;
        self.update_status = Some(self.t(kaset_core::i18n::Kunci::SedangMengunduh).to_string());
        let (tx, rx) = std::sync::mpsc::channel();
        let rt = Arc::clone(&self.rt);
        rt.spawn(async move {
            let dir = std::env::temp_dir().join("kaset-pembaruan");
            let hasil = async {
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let nama = kaset_core::pembaruan::nama_berkas_aman(&aset.browser_download_url)
                    .ok_or_else(|| "nama berkas aset tidak aman".to_string())?;
                let tujuan = dir.join(nama);
                kaset_core::pembaruan::unduh_terverifikasi(
                    &aset.browser_download_url,
                    &cs.browser_download_url,
                    &tujuan,
                    kaset_core::pembaruan::MAKS_UNDUHAN,
                )
                .await
                .map_err(|e| e.to_string())?;
                let path = tujuan.display().to_string();
                let _ = open::that(&path);
                Ok::<String, String>(path)
            }
            .await;
            let _ = tx.send(UpdateEvent::Unduh(hasil));
        });
        self.update_rx = Some(rx);
        cx.notify();
    }

    fn show_toast(&mut self, message: impl Into<String>, kind: ToastKind) {
        self.toast = Some(Toast {
            message: message.into(),
            kind,
            at: Instant::now(),
        });
    }

    fn show_fs_toast(&mut self, message: impl Into<String>) {
        self.lyrics_fs_toast = Some((message.into(), Instant::now()));
    }

    /// Ganti tema Terminal Malam <-> Terminal Kertas tanpa restart.
    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.set_theme(theme::toggle_mode(), cx);
        self.jadwalkan_auto_sync();
        tracing::info!(?self.theme_mode, "tema diganti");
    }

    /// Mute menyimpan volume terakhir supaya `M` kedua memulihkannya.
    fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        if self.audio_snap.volume > 0.001 {
            self.mute_last = self.audio_snap.volume;
            self.audio.set_volume(0.0);
            self.show_toast("Audio di-mute", ToastKind::Info);
        } else {
            let v = if self.mute_last > 0.001 {
                self.mute_last
            } else {
                0.8
            };
            self.audio.set_volume(v);
            self.show_toast("Audio aktif kembali", ToastKind::Info);
        }
        self.audio_snap = self.audio.snapshot();
        cx.notify();
    }

    /// Naik/turunkan volume relatif (shortcut ↑/↓, langkah 5%).
    fn nudge_volume(&mut self, delta: f32, cx: &mut Context<Self>) {
        let v = (self.audio_snap.volume + delta).clamp(0.0, 1.0);
        self.audio.set_volume(v);
        self.audio_snap = self.audio.snapshot();
        cx.notify();
    }

    /// Geser posisi relatif (shortcut ←/→).
    fn seek_delta(&mut self, delta_ms: i64, cx: &mut Context<Self>) {
        let total = self
            .selected_track
            .as_ref()
            .and_then(|t| t.duration_ms)
            .unwrap_or(0) as i64;
        let next = (self.audio_snap.position_ms as i64 + delta_ms).max(0);
        let next = if total > 0 { next.min(total) } else { next };
        self.seek_to_ms(next, cx);
    }

    /// Buka/tutup panel kanan pada tab tertentu.
    pub(crate) fn buka_lirik_lebar(&mut self, cx: &mut Context<Self>) {
        self.lyrics_open = true;
        self.lyrics_user_scrolled = false;
        if let Some(i) = self.lyrics_active {
            // Buka di tengah lagu = langsung posisikan baris aktif ~32% layar.
            self.gulir_ke_baris(false, i, false, cx);
        }
        if let Some(track) = self.selected_track.clone() {
            if matches!(self.lyrics_state, lyrics::LyricsState::Idle) {
                self.muat_lirik(&track, cx);
            }
        }
        cx.notify();
    }

    fn tutup_lirik_lebar(&mut self, cx: &mut Context<Self>) {
        self.lyrics_open = false;
        cx.notify();
    }

    fn play_playlist(&mut self, pl: PlaylistRow, cx: &mut Context<Self>) {
        self.playing_source = Some(pl.id);
        self.select_playlist(pl, cx);
        if let Some(&first) = self.full_sorted_indices().first() {
            self.play_view_track(first, cx);
        }
    }

    fn home_recs_muat(&mut self, paksa: bool) {
        if !paksa && !self.home_recs.is_empty() {
            return;
        }
        let gen = self.home_recs_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.home_recs_loading = true;
        let state = Arc::clone(&self.state);
        let slot = Arc::clone(&self.home_recs_slot);
        let saved = self.saved_track_ids.clone();
        self.rt.spawn(async move {
            let mut artis: Vec<String> = Vec::new();
            if let Ok(hist) = db::library::list_history(&state.db, 120) {
                let mut freq: std::collections::HashMap<String, usize> =
                    std::collections::HashMap::new();
                for t in &hist {
                    if !t.artist.trim().is_empty() {
                        *freq.entry(t.artist.clone()).or_insert(0) += 1;
                    }
                }
                artis = freq.keys().cloned().collect();
            }
            artis.truncate(3);
            let mut hasil: Vec<Track> = Vec::new();
            let mut sudah = std::collections::HashSet::new();
            if !state.catalog_is_live() {
                state.upgrade_catalog().await;
            }
            for a in artis {
                if let Ok(res) = state.catalog().search(&a).await {
                    for t in res.tracks {
                        if sudah.insert(t.video_id.clone()) && !saved.contains(&t.video_id) {
                            hasil.push(t);
                        }
                    }
                }
                if hasil.len() >= 10 {
                    break;
                }
            }
            hasil.truncate(10);
            if let Ok(mut g) = slot.lock() {
                *g = Some((gen, hasil));
            }
        });
    }

    fn toggle_lyrics(&mut self, cx: &mut Context<Self>) {
        if self.lyrics_open {
            self.tutup_lirik_lebar(cx);
        } else {
            self.buka_lirik_lebar(cx);
        }
    }

    fn toggle_queue_panel(&mut self, cx: &mut Context<Self>) {
        if self.panel_open && !self.right_now_playing && self.panel_tab == PanelTab::Queue {
            self.right_now_playing = true;
            cx.notify();
            return;
        }
        self.refresh_queue();
        self.panel_open = true;
        self.right_now_playing = false;
        self.panel_tab = PanelTab::Queue;
        cx.notify();
    }

    /// Muat lirik di background; hasil dibaca loop poll lewat `lyrics_result`.
    fn muat_lirik(&mut self, track: &TrackRow, cx: &mut Context<Self>) {
        let gen = lyrics::gen_naik(&self.lyrics_gen);
        self.lyrics_state = lyrics::LyricsState::Loading;
        self.lyrics_active = None;
        // Offset sinkronisasi tersimpan per lagu.
        self.lyrics_offset = db::lyrics::get_lyrics(&self.state.db, &track.video_id)
            .ok()
            .flatten()
            .map(|l| l.offset_ms)
            .unwrap_or(0);
        cx.notify();

        let state = Arc::clone(&self.state);
        let slot = Arc::clone(&self.lyrics_result);
        let video_id = track.video_id.clone();
        let title = track.title.clone();
        let artist = track.artist.clone();
        let durasi = track.duration_ms.map(|d| d as f64 / 1000.0);
        self.rt.spawn(async move {
            let hasil = lyrics::muat(&state, &video_id, &title, &artist, durasi).await;
            if let Ok(mut g) = slot.lock() {
                *g = Some((gen, hasil));
            }
        });
    }

    /// Seek dari klik baris lirik (milidetik).
    fn seek_to_ms(&mut self, ms: i64, cx: &mut Context<Self>) {
        self.audio.seek_ms(ms.max(0));
        self.audio_snap = self.audio.snapshot();
        cx.notify();
    }

    fn render_search(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let focused = self.search_focus.is_focused(window);
        let placeholder = "[CTRL+K] Cari lagu di YouTube Music…";

        let mut isi = div()
            .flex()
            .flex_row()
            .items_center()
            .flex_1()
            .min_w(px(0.0))
            .overflow_hidden();
        for span in
            text_input::tampilan(&self.search_query, &self.search_caret, focused, placeholder)
        {
            isi = isi.child(span);
        }

        let input = div()
            .id("search-input")
            .track_focus(&self.search_focus)
            .flex_1()
            .min_w(px(0.0))
            .h(px(36.0))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_3()
            .text_size(theme::ts_body())
            .font_family(theme::font_body())
            .cursor_text()
            .rounded(theme::r_micro())
            .bg(theme::panel_2())
            .border_1()
            .border_color(if focused {
                theme::accent()
            } else {
                theme::line()
            })
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.search_force_closed = false;
                    this.track_filter_open = false;
                    this.pl_filter_open = false;
                    this.search_focus.focus(window);
                    this.search_caret.koreksi(&this.search_query);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                cx.stop_propagation();
                use text_input::Aksi;
                let prev_query = this.search_query.clone();
                match text_input::kunci(
                    &mut this.search_query,
                    &mut this.search_caret,
                    &ev.keystroke,
                    160,
                ) {
                    Aksi::Berubah => {
                        if this.search_query != prev_query {
                            this.suggest_items.clear();
                            this.mulai_saran_cari();
                        }
                        cx.notify();
                    }
                    Aksi::Kirim => {
                        this.run_search(cx);
                        // Lepas fokus supaya Space/panah global langsung aktif.
                        this.root_focus.focus(window);
                        cx.notify();
                    }
                    Aksi::Batal => {
                        this.search_state = SearchState::Idle;
                        this.search_note = None;
                        this.search_force_closed = true;
                        this.root_focus.focus(window);
                        cx.notify();
                    }
                    Aksi::Salin(t) => {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                    }
                    Aksi::Potong(t) => {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                        cx.notify();
                    }
                    Aksi::Tempel => {
                        if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                            text_input::sisip(
                                &mut this.search_query,
                                &mut this.search_caret,
                                t.trim(),
                                160,
                            );
                            this.suggest_items.clear();
                            this.mulai_saran_cari();
                        }
                        cx.notify();
                    }
                    Aksi::Diam => {}
                }
            }))
            .child(assets::icon("search", 14.0, theme::dim()))
            .child(isi)
            .when(!self.search_query.is_empty(), |row| {
                row.child(
                    div()
                        .id("search-clear")
                        .flex_none()
                        .w(px(18.0))
                        .h(px(18.0))
                        .rounded(theme::r_micro())
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(theme::panel_3())
                        .cursor_pointer()
                        .text_size(theme::ts_label())
                        .text_color(theme::muted())
                        .hover(|s| s.text_color(theme::ink()))
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.search_query.clear();
                            this.search_caret = text_input::Caret::default();
                            this.search_state = SearchState::Idle;
                            this.search_note = None;
                            cx.notify();
                        }))
                        .child("×"),
                )
            });

        let bar = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(input)
            .child(ui::cta("search-submit", "CARI").on_click(cx.listener(
                |this, _, window, cx| {
                    this.run_search(cx);
                    this.root_focus.focus(window);
                },
            )));

        let slot = self.search_bounds.clone();
        div()
            .w_full()
            .relative()
            .on_children_prepainted(move |b, _w, _cx| {
                if let Some(first) = b.first() {
                    slot.set(*first);
                }
            })
            .child(bar)
    }

    fn render_search_skeleton(&self) -> Div {
        let alpha = if self.pulse_tick % 2 == 0 { 0.55 } else { 0.9 };
        let mut list = div().w_full().flex().flex_col().gap_1();
        for i in 0..6 {
            list = list.child(
                div()
                    .id(SharedString::from(format!("search-skeleton-{i}")))
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_2()
                    .border_b_1()
                    .border_color(theme::line())
                    .opacity(alpha)
                    .child(
                        div()
                            .size(px(36.0))
                            .flex_none()
                            .rounded(theme::r_micro())
                            .bg(theme::panel_2()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .h(px(10.0))
                                    .w(gpui::relative(0.62))
                                    .rounded(theme::r_micro())
                                    .bg(theme::panel_2()),
                            )
                            .child(
                                div()
                                    .h(px(8.0))
                                    .w(gpui::relative(0.38))
                                    .rounded(theme::r_micro())
                                    .bg(theme::panel_2()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(34.0))
                            .h(px(8.0))
                            .rounded(theme::r_micro())
                            .bg(theme::panel_2()),
                    ),
            );
        }
        list
    }

    fn render_search_results(&self, cx: &mut Context<Self>) -> Div {
        let mut list = div().w_full().flex().flex_col().gap_1();

        match &self.search_state {
            SearchState::Idle => {
                return list.child(
                    div()
                        .text_xs()
                        .text_color(theme::muted())
                        .child("Ketik judul/artis lalu tekan Enter untuk mencari."),
                );
            }
            SearchState::Loading => {
                return self.render_search_skeleton();
            }
            SearchState::Error(err) => {
                return list.child(
                    div()
                        .text_sm()
                        .text_color(theme::danger())
                        .child(SharedString::from(format!("Pencarian gagal: {err}"))),
                );
            }
            SearchState::Ready(items) if items.is_empty() => {
                return list.child(ui::empty_state("NO RESULTS", "Coba kata kunci lain."));
            }
            SearchState::Ready(items) => {
                for trk in items {
                    let play_row = trk.clone();
                    let pick_row = trk.clone();
                    let menu_row = trk.clone();
                    let fav_row = trk.clone();
                    let is_fav = self.fav_ids.contains(&trk.video_id);
                    let is_resolving =
                        self.resolving_track_id.as_deref() == Some(trk.video_id.as_str());

                    list = list.child(
                        div()
                            .id(SharedString::from(format!("res-{}", trk.video_id)))
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .mx_1()
                            .px_2()
                            .py_1()
                            .rounded(theme::r_micro())
                            .hover(|s| s.bg(theme::panel_2()))
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener({
                                    let menu_row = trk.clone();
                                    move |this, ev: &gpui::MouseDownEvent, _window, cx| {
                                        let pos =
                                            (f32::from(ev.position.x), f32::from(ev.position.y));
                                        this.open_track_menu_at(&menu_row, None, pos, cx);
                                    }
                                }),
                            )
                            .child(covers::art(36.0, &trk.video_id, &trk.title, &self.covers))
                            .child(
                                div()
                                    .id(SharedString::from(format!("res-body-{}", trk.video_id)))
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .overflow_hidden()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        this.play_search_track(play_row.clone(), cx);
                                    }))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_family(theme::font_body())
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_color(if is_resolving {
                                                theme::accent_text()
                                            } else {
                                                theme::ink()
                                            })
                                            .child(SharedString::from(trk.title.clone())),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(theme::font_body())
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_color(theme::muted())
                                            .child(SharedString::from(trk.artist.clone())),
                                    ),
                            )
                            .child(
                                div()
                                    .w(px(56.0))
                                    .text_right()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .text_color(theme::muted())
                                    .child(SharedString::from(format_duration(trk.duration_ms))),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("res-fav-{}", trk.video_id)))
                                    .cursor_pointer()
                                    .flex_none()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(theme::r_micro())
                                    .hover(|s| s.bg(theme::panel_2()))
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        this.toggle_favorite(&fav_row, cx)
                                    }))
                                    .child(assets::icon(
                                        if is_fav { "heart-filled" } else { "heart" },
                                        15.0,
                                        if is_fav {
                                            theme::heart()
                                        } else {
                                            theme::muted()
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("add-{}", trk.video_id)))
                                    .cursor_pointer()
                                    .px_2()
                                    .py_1()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .border_1()
                                    .border_color(theme::line())
                                    .text_color(theme::ink())
                                    .hover(|s| {
                                        s.bg(theme::accent()).text_color(theme::accent_ink())
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_picker(pick_row.clone(), window, cx)
                                    }))
                                    .child("+PL"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("res-more-{}", trk.video_id)))
                                    .cursor_pointer()
                                    .flex_none()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(theme::r_micro())
                                    .hover(|s| s.bg(theme::panel_2()))
                                    .on_click(cx.listener(
                                        move |this, ev: &gpui::ClickEvent, _window, cx| {
                                            let pos = match ev {
                                                gpui::ClickEvent::Mouse(m) => (
                                                    f32::from(m.down.position.x),
                                                    f32::from(m.down.position.y),
                                                ),
                                                gpui::ClickEvent::Keyboard(_) => (24.0, 96.0),
                                            };
                                            this.open_track_menu_at(&menu_row, None, pos, cx)
                                        },
                                    ))
                                    .child(assets::icon("more", 15.0, theme::muted())),
                            ),
                    );
                }
            }
        }

        list
    }
    fn open_form(&mut self, mode: SidebarForm, cx: &mut Context<Self>) {
        tracing::debug!(?mode, "form sidebar dibuka");
        self.form_mode = mode;
        self.form_input.clear();
        self.form_status = None;
        self.form_ok = true;
        self.form_loading = false;
        if let Ok(mut p) = self.form_progress.lock() {
            *p = (0, 0);
        }
        cx.notify();
    }

    fn submit_form(&mut self, cx: &mut Context<Self>) {
        match self.form_mode {
            SidebarForm::None => {}
            SidebarForm::NewPlaylist => {
                let name = self.form_input.trim().to_string();
                if name.is_empty() {
                    self.form_ok = false;
                    self.form_status = Some("Nama playlist belum diisi.".into());
                    cx.notify();
                    return;
                }
                match db::playlist::create(&self.state.db, &name) {
                    Ok(pl) => {
                        tracing::info!(playlist_id = pl.id, name = %pl.name, "playlist dibuat");
                        self.load = muat_playlist(&self.state);
                        self.saved_dirty = true;
                        self.jadwalkan_auto_sync();
                        let row = self.load.playlists.iter().find(|p| p.id == pl.id).cloned();
                        self.form_status = Some(format!("Playlist \"{}\" dibuat.", pl.name));
                        self.form_ok = true;
                        self.form_mode = SidebarForm::None;
                        self.form_input.clear();
                        if let Some(row) = row {
                            self.select_playlist(row, cx);
                        }
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "gagal membuat playlist");
                        self.form_ok = false;
                        self.form_status = Some(format!("Gagal membuat playlist: {e}"));
                    }
                }
                cx.notify();
            }
            SidebarForm::ImportYt => {
                let input = self.form_input.trim().to_string();
                if input.is_empty() {
                    self.form_ok = false;
                    self.form_status = Some("Tempel tautan playlist YouTube dulu.".into());
                    cx.notify();
                    return;
                }
                // Validasi tautan sinkron: cepat, tanpa I/O, pesannya jelas.
                let tautan = match import::tautan::parse(&input) {
                    Ok(t) => t,
                    Err(e) => {
                        self.form_ok = false;
                        self.form_status = Some(format!("{e}"));
                        cx.notify();
                        return;
                    }
                };

                self.form_loading = true;
                self.form_ok = true;
                self.form_status = Some("Mengambil daftar lagu dari YouTube…".into());
                cx.notify();

                let state = Arc::clone(&self.state);
                let slot = Arc::clone(&self.form_result);
                self.rt.spawn(async move {
                    let outcome = async {
                        let hasil = import::ytplaylist::ambil(&tautan.url).await?;
                        if hasil.lagu.is_empty() {
                            return Err(kaset_core::error::AppError::invalid(
                                "playlist itu tidak berisi lagu yang bisa diimpor",
                            ));
                        }
                        let nama = hasil.judul.trim();
                        let nama = if nama.is_empty() {
                            "Playlist YouTube"
                        } else {
                            nama
                        };
                        // Pakai playlist yang namanya sudah ada (impor ulang = gabung,
                        // bukan bikin duplikat dengan nama sama).
                        let target = db::playlist::list(&state.db)
                            .ok()
                            .and_then(|v| v.into_iter().find(|p| p.name.eq_ignore_ascii_case(nama)))
                            .map(|p| p.id);
                        let simpan =
                            db::playlist::impor_lagu(&state.db, target, nama, &hasil.lagu)?;
                        Ok::<_, kaset_core::error::AppError>((
                            simpan.playlist_id,
                            format!(
                                "\"{nama}\" diimpor: {} lagu ({} dobel, {} dilewati).",
                                simpan.ditambahkan,
                                simpan.dobel + hasil.dobel,
                                hasil.dilewati
                            ),
                        ))
                    }
                    .await;

                    let out = match outcome {
                        Ok((id, message)) => {
                            tracing::info!(playlist_id = id, "impor playlist YouTube selesai");
                            FormOutcome {
                                ok: true,
                                message,
                                playlist_id: Some(id),
                            }
                        }
                        Err(e) => {
                            tracing::warn!(error = %e, "impor playlist YouTube gagal");
                            FormOutcome {
                                ok: false,
                                message: format!("Impor gagal: {e}"),
                                playlist_id: None,
                            }
                        }
                    };
                    if let Ok(mut g) = slot.lock() {
                        *g = Some(out);
                    }
                });
            }
        }
    }

    fn render_sidebar_form(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let placeholder = match self.form_mode {
            SidebarForm::ImportYt => "Tempel tautan YouTube (Ctrl+V)",
            _ => "Nama playlist baru",
        };
        let focused = self.form_focus.is_focused(window);
        let submit_label = match self.form_mode {
            SidebarForm::ImportYt => "IMPOR",
            _ => "BUAT",
        };

        div()
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .min_w(px(0.0))
            .overflow_hidden()
            .child(
                div()
                    .id("sidebar-form-input")
                    .track_focus(&self.form_focus)
                    .w_full()
                    .h(px(34.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .px_2()
                    .gap_1()
                    .text_xs()
                    .cursor_text()
                    .rounded(theme::r_micro())
                    .bg(theme::panel_2())
                    .border_1()
                    .border_color(if focused {
                        theme::accent()
                    } else {
                        theme::line()
                    })
                    .overflow_hidden()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.form_focus.focus(window);
                            this.form_caret.koreksi(&this.form_input);
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        cx.stop_propagation();
                        use text_input::Aksi;
                        let aksi = text_input::kunci(
                            &mut this.form_input,
                            &mut this.form_caret,
                            &ev.keystroke,
                            400,
                        );
                        match aksi {
                            Aksi::Kirim => this.submit_form(cx),
                            Aksi::Batal => {
                                this.form_mode = SidebarForm::None;
                                this.form_input.clear();
                                this.form_caret = text_input::Caret::default();
                                cx.notify();
                            }
                            Aksi::Salin(t) | Aksi::Potong(t) => {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                                this.form_ok = true;
                                cx.notify();
                            }
                            Aksi::Tempel => {
                                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                                    text_input::sisip(
                                        &mut this.form_input,
                                        &mut this.form_caret,
                                        t.trim(),
                                        400,
                                    );
                                    this.form_ok = true;
                                }
                                cx.notify();
                            }
                            Aksi::Berubah => {
                                this.form_ok = true;
                                cx.notify();
                            }
                            Aksi::Diam => {
                                let _ = window;
                            }
                        }
                    }))
                    .children(text_input::tampilan(
                        &self.form_input,
                        &self.form_caret,
                        focused,
                        placeholder,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_1()
                    .child(
                        div()
                            .id("sidebar-form-submit")
                            .cursor_pointer()
                            .flex_1()
                            .py_1()
                            .text_xs()
                            .text_center()
                            .bg(theme::accent())
                            .text_color(theme::accent_ink())
                            .on_click(cx.listener(|this, _, _window, cx| this.submit_form(cx)))
                            .child(submit_label),
                    )
                    .child(
                        div()
                            .id("sidebar-form-cancel")
                            .cursor_pointer()
                            .px_2()
                            .py_1()
                            .text_xs()
                            .border_1()
                            .border_color(theme::line())
                            .text_color(theme::muted())
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.form_mode = SidebarForm::None;
                                this.form_input.clear();
                                cx.notify();
                            }))
                            .child("BATAL"),
                    ),
            )
            .when(self.form_mode == SidebarForm::ImportYt, |el| {
                let busy = self.yt_liked_syncing;
                el.child(
                    div()
                        .pt_1()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .id("sidebar-yt-liked-sync")
                                .cursor_pointer()
                                .flex_1()
                                .py_1()
                                .px_2()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_center()
                                .border_1()
                                .border_color(theme::accent())
                                .text_color(theme::accent_text())
                                .hover(|s| s.bg(theme::panel_2()))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.mulai_sync_youtube_liked(cx);
                                }))
                                .child(if busy {
                                    "MENYINKRONKAN LIKED…"
                                } else {
                                    "SYNC YOUTUBE LIKED"
                                }),
                        )
                        .child(
                            div()
                                .id("sidebar-yt-liked-music-only")
                                .cursor_pointer()
                                .px_2()
                                .py_1()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .border_1()
                                .border_color(if self.yt_liked_music_only {
                                    theme::accent()
                                } else {
                                    theme::line()
                                })
                                .text_color(if self.yt_liked_music_only {
                                    theme::accent_text()
                                } else {
                                    theme::muted()
                                })
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.toggle_yt_liked_music_only(cx);
                                }))
                                .child(if self.yt_liked_music_only {
                                    "MUSIK: ON"
                                } else {
                                    "MUSIK: OFF"
                                }),
                        ),
                )
            })
    }
    /// Satu-satunya pintu masuk perubahan tampilan utama.
    ///
    /// Semua jalur (sidebar, koleksi, settings) lewat sini supaya `view`,
    /// `selected_playlist`, daftar track, dan pencarian tidak pernah berbeda.
    fn set_view(&mut self, view: ActiveView, cx: &mut Context<Self>) {
        // Klik item sidebar harus keluar dari hasil pencarian.
        self.search_state = SearchState::Idle;
        self.search_query.clear();
        self.search_note = None;

        self.lyrics_open = false;
        self.view = view;
        match view {
            ActiveView::Home => {
                self.selected_playlist = None;
                self.tracks.clear();
                self.tracks_error = None;
                self.home_recent = muat_recent(&self.state, 6);
                self.home_recs_muat(false);
                cx.notify();
            }
            ActiveView::Playlist(id) => {
                let row = self.load.playlists.iter().find(|p| p.id == id).cloned();
                match row {
                    Some(row) => {
                        self.selected_playlist = Some(row.clone());
                        self.load_playlist_tracks(&row, cx);
                    }
                    None => {
                        self.selected_playlist = None;
                        self.tracks.clear();
                        self.tracks_error =
                            Some("Playlist tidak ditemukan (mungkin baru dihapus).".into());
                        cx.notify();
                    }
                }
            }
            ActiveView::Favorites | ActiveView::History | ActiveView::Offline => {
                self.selected_playlist = None;
                self.load_collection(cx);
            }
            ActiveView::Settings => {
                self.selected_playlist = None;
                settings_view::siapkan(self, cx);
            }
            ActiveView::Stats => {
                self.selected_playlist = None;
                self.tracks.clear();
                self.stats_reset_open = false;
                stats_view::muat(self);
                cx.notify();
            }
            ActiveView::Kaset => {
                cx.notify();
            }
            ActiveView::Standby => {
                self.selected_playlist = None;
                self.tracks.clear();
                self.tracks_error = None;
                cx.notify();
            }
        }
    }

    /// Muat lagu satu playlist dan jadikan isinya antrean aktif.
    fn load_playlist_tracks(&mut self, pl: &PlaylistRow, cx: &mut Context<Self>) {
        self.view = ActiveView::Playlist(pl.id);
        self.selected_playlist = Some(pl.clone());
        match db::playlist::tracks(&self.state.db, pl.id) {
            Ok(items) => {
                tracing::info!(playlist = %pl.name, count = items.len(), "lagu playlist dimuat");
                self.tracks = items.iter().map(TrackRow::from_track).collect();
                self.tracks_rev += 1;
                self.tracks_error = None;
            }
            Err(e) => {
                tracing::warn!(playlist = %pl.name, error = %e, "gagal memuat lagu playlist");
                self.tracks.clear();
                self.tracks_error = Some(format!("Gagal membaca lagu playlist: {e}"));
            }
        }
        self.current_index = None;
        self.refresh_queue();
        cx.notify();
    }

    fn select_playlist(&mut self, pl: PlaylistRow, cx: &mut Context<Self>) {
        if self.klik_diblokir() {
            return;
        }
        self.set_view(ActiveView::Playlist(pl.id), cx);
    }

    // --------------------------------------------------------- offline 4B-2B

    fn permintaan_unduh(trk: &TrackRow) -> offline_manager::UnduhPermintaan {
        offline_manager::UnduhPermintaan {
            video_id: trk.video_id.clone(),
            title: trk.title.clone(),
            artist: trk.artist.clone(),
            album: String::new(),
            duration_secs: (trk.duration_ms.unwrap_or(0) / 1000) as i64,
            cover_url: format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", trk.video_id),
        }
    }

    fn unduh_track(&mut self, trk: &TrackRow, cx: &mut Context<Self>) {
        self.offline.unduh(Self::permintaan_unduh(trk));
        self.show_toast(format!("Mengunduh: {}", trk.title), ToastKind::Info);
        cx.notify();
    }

    fn batal_unduh_track(&mut self, trk: &TrackRow, cx: &mut Context<Self>) {
        self.offline.batal(&trk.video_id);
        self.show_toast(
            format!("Unduhan dibatalkan: {}", trk.title),
            ToastKind::Info,
        );
        cx.notify();
    }

    fn hapus_unduhan_track(&mut self, trk: &TrackRow, cx: &mut Context<Self>) {
        self.offline.hapus(&trk.video_id);
        self.show_toast(format!("Unduhan dihapus: {}", trk.title), ToastKind::Info);
        cx.notify();
    }

    fn unduh_playlist(&mut self, cx: &mut Context<Self>) {
        let daftar: Vec<TrackRow> = self.tracks.clone();
        for trk in &daftar {
            if !self.offline_snap.offline_ids.contains(&trk.video_id) {
                self.offline.unduh(Self::permintaan_unduh(trk));
            }
        }
        self.show_toast("Antrean unduhan playlist dimulai", ToastKind::Info);
        cx.notify();
    }

    fn batal_unduh_playlist(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<String> = offline_manager::OfflineManager::ids_unik(
            &self
                .tracks
                .iter()
                .map(|t| t.video_id.clone())
                .collect::<Vec<_>>(),
        );
        self.offline.batal_banyak(&ids);
        self.show_toast("Antrean unduhan playlist dibatalkan", ToastKind::Info);
        cx.notify();
    }

    /// Konfirmasi dua klik khas GPUI untuk hapus seluruh unduhan.
    pub(crate) fn hapus_semua_unduhan_konfirmasi(&mut self, cx: &mut Context<Self>) {
        if self.offline_snap.jumlah() == 0 {
            return;
        }
        let kini = Instant::now();
        let lanjut = self
            .offline_confirm
            .is_some_and(|t| kini.duration_since(t) < Duration::from_secs(4));
        if lanjut {
            self.offline_confirm = None;
            self.offline.hapus_semua();
            self.show_toast("Semua unduhan dihapus", ToastKind::Ok);
        } else {
            self.offline_confirm = Some(kini);
            self.show_toast(
                "Tekan HAPUS SEMUA UNDUHAN sekali lagi untuk konfirmasi",
                ToastKind::Danger,
            );
        }
        cx.notify();
    }

    /// Ikon penanda offline kecil: `download` = sedang/antre diunduh,
    /// `offline` = sudah tersimpan. Warna ikut aksen teks.
    pub(crate) fn penanda_offline(&self, video_id: &str, size: f32) -> Option<gpui::Svg> {
        let nama = if self.offline_snap.downloading_ids.contains(video_id)
            || self.offline_snap.queued_ids.contains(video_id)
        {
            "download"
        } else if self.offline_snap.offline_ids.contains(video_id) {
            "offline"
        } else {
            return None;
        };
        Some(assets::icon(nama, size, theme::accent_text()).flex_none())
    }

    /// Label artis + penanda offline (ikon SVG). Gaya teks (ukuran, font,
    /// warna) diwarisi dari elemen induk pemanggil.
    pub(crate) fn artis_dengan_penanda(&self, trk: &TrackRow) -> Div {
        div()
            .min_w(px(0.0))
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(
                div()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(SharedString::from(trk.artist.clone())),
            )
            .when_some(self.penanda_offline(&trk.video_id, 11.0), |el, ikon| {
                el.child(ikon)
            })
    }

    pub(crate) fn offline_snap_ref(&self) -> &offline_manager::OfflineSnapshot {
        &self.offline_snap
    }

    fn status_offline_track(&self, video_id: &str) -> offline_manager::StatusTrack {
        if self.offline_snap.downloading_ids.contains(video_id)
            || self.offline_snap.queued_ids.contains(video_id)
        {
            offline_manager::StatusTrack::Mengunduh
        } else if self.offline_snap.offline_ids.contains(video_id) {
            offline_manager::StatusTrack::Tersimpan
        } else {
            offline_manager::StatusTrack::Belum
        }
    }

    /// Mulai memutar `track`. Tidak menyentuh cursor antrean — pemanggil yang
    /// mengatur, supaya navigasi NEXT/PREV dari QueueManager tidak di-jump ulang.
    fn start_playback(&mut self, track: TrackRow, cx: &mut Context<Self>) {
        let gen = self.play_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.current_index = self
            .tracks
            .iter()
            .position(|t| t.video_id == track.video_id);
        self.selected_track = Some(track.clone());
        self.resolving_track_id = Some(track.video_id.clone());
        // Prefetch berlaku per lagu aktif; lagu baru boleh memicu prefetch lagi
        // setelah jeda 8 detik, dan hasil prefetch yang masih terbang dibuang.
        self.prefetch_id = None;
        self.prefetch_siap_pada = Some(Instant::now() + kaset_core::prefetch::JEDA_PREFETCH);
        self.prefetch_gen.fetch_add(1, Ordering::SeqCst);
        // URL lagu ini mungkin sudah disiapkan prefetch — pakai kalau masih valid
        // supaya perpindahan lagu tidak menunggu InnerTube.
        let prefetched = self
            .prefetch
            .lock()
            .ok()
            .and_then(|mut c| c.ambil(&track.video_id, db::now_ms()));
        // Ganti lagu = lirik lama tidak berlaku.
        self.lyrics_state = lyrics::LyricsState::Idle;
        self.lyrics_active = None;
        self.lyrics_user_scrolled = false;
        if self.lyrics_open
            || self.lyrics_fullscreen
            || (self.panel_open && self.right_now_playing)
        {
            self.muat_lirik(&track, cx);
        }

        if let ActiveView::Playlist(id) = self.view {
            self.last_played.insert(id, db::now_ms());
            self.simpan_preferensi_koleksi();
        }

        // Riwayat putar + cermin antrean (tab QUEUE langsung akurat).
        if let Err(e) = db::library::record_play(&self.state.db, &track.to_track()) {
            tracing::warn!(error = %e, "gagal mencatat riwayat");
        }
        self.home_recent = muat_recent(&self.state, 6);
        self.refresh_queue();
        if self.view.is_history() {
            self.load_collection(cx);
        }
        self.audio.set_loading(gen);
        self.audio_snap = self.audio.snapshot();
        cx.notify();

        let state = Arc::clone(&self.state);
        let audio = Arc::clone(&self.audio);
        let play_gen = Arc::clone(&self.play_gen);
        let client = self.http_client.clone();
        let video_id = track.video_id.clone();
        let title = track.title.clone();
        let artist = track.artist.clone();
        let durasi_asli = track.duration_ms;

        self.rt.spawn(async move {
            // Local-first: file unduhan diputar langsung dari disk (0 request
            // audio), tetap jalan saat PC offline / mode pesawat.
            if let Some(dir) = kaset_core::paths::downloads_dir() {
                if let Some(file) =
                    kaset_core::offline::resolusi_file_offline(&state.db, &dir, &video_id)
                {
                    match tokio::fs::read(&file.path).await {
                        Ok(bytes) if !bytes.is_empty() => {
                            if play_gen.load(Ordering::SeqCst) != gen {
                                return;
                            }
                            tracing::info!(
                                video_id = %video_id,
                                path = %file.path.display(),
                                bytes = bytes.len(),
                                "memutar file offline lokal"
                            );
                            audio.play_bytes(gen, bytes);
                            return;
                        }
                        Ok(_) => {
                            tracing::warn!(video_id = %video_id, "file offline kosong; fallback streaming")
                        }
                        Err(e) => {
                            tracing::warn!(video_id = %video_id, error = %e, "gagal baca file offline; fallback streaming")
                        }
                    }
                }
            }

            tracing::info!(video_id = %video_id, title = %title, "resolve stream dimulai");

            // Pastikan resolver asli sudah siap kalau user klik cepat saat startup.
            if prefetched.is_none() && !state.resolver_is_live() {
                state.upgrade_resolver_prefer_aac().await;
            }

            if play_gen.load(Ordering::SeqCst) != gen {
                return;
            }

            let mut resolved = match prefetched {
                Some(r) => {
                    tracing::info!(
                        video_id = %video_id,
                        "prefetch valid; resolve InnerTube dilewati"
                    );
                    r
                }
                None => match state.resolver().resolve(&video_id, Quality::High).await {
                Ok(r) => r,
                Err(e) => {
                    let pesan = e.to_string();
                    if pesan.to_lowercase().contains("sign in") {
                        tracing::warn!(
                            video_id = %video_id,
                            error = %pesan,
                            "video dibatasi login; mencari audio mirror"
                        );
                        match resolve_mirror(&state, &title, &artist, durasi_asli, &video_id).await {
                            Ok(r) => r,
                            Err(m) => {
                                tracing::warn!(video_id = %video_id, error = %m, "mirror audio gagal");
                                audio.set_error(
                                    gen,
                                    "Video dibatasi YouTube (wajib login), tidak dapat diputar"
                                        .to_string(),
                                );
                                return;
                            }
                        }
                    } else {
                        tracing::warn!(video_id = %video_id, error = %pesan, "resolve stream gagal");
                        audio.set_error(gen, format!("Resolve gagal: {pesan}"));
                        return;
                    }
                }
                },
            };

            if play_gen.load(Ordering::SeqCst) != gen {
                return;
            }

            tracing::info!(
                video_id = %video_id,
                mime = %resolved.mime,
                bitrate = ?resolved.bitrate_kbps,
                "mengunduh stream audio (sliding window 3 menit + sparse seek)"
            );

            /// Ambil satu rentang; mengembalikan (status, total_len, body, via_query_range).
            async fn ambil_rentang(
                client: &reqwest::Client,
                url: &str,
                ua: Option<&str>,
                start: u64,
                end: u64,
            ) -> Result<(reqwest::StatusCode, Option<u64>, Vec<u8>, bool), String> {
                if is_googlevideo_url(url) {
                    let ranged_url = with_range_query(url, start, end);
                    let mut req = client.get(&ranged_url);
                    if let Some(ua) = ua {
                        req = req.header(reqwest::header::USER_AGENT, ua);
                    }
                    let resp = req
                        .send()
                        .await
                        .map_err(|e| format!("koneksi gagal: {e}"))?;
                    let status = resp.status();
                    if status != reqwest::StatusCode::NOT_FOUND
                        && status != reqwest::StatusCode::BAD_REQUEST
                    {
                        let total = extract_clen_from_url(url);
                        let bytes = if status.is_success() {
                            resp.bytes()
                                .await
                                .map(|b| b.to_vec())
                                .map_err(|e| format!("baca potongan terputus: {e}"))?
                        } else {
                            Vec::new()
                        };
                        return Ok((status, total, bytes, true));
                    }
                }

                let mut req = client
                    .get(url)
                    .header(reqwest::header::RANGE, format!("bytes={start}-{end}"));
                if let Some(ua) = ua {
                    req = req.header(reqwest::header::USER_AGENT, ua);
                }
                let resp = req
                    .send()
                    .await
                    .map_err(|e| format!("koneksi gagal: {e}"))?;
                let status = resp.status();
                let total = if status == reqwest::StatusCode::PARTIAL_CONTENT {
                    resp.headers()
                        .get(reqwest::header::CONTENT_RANGE)
                        .and_then(|v| v.to_str().ok())
                        .and_then(|cr| cr.rsplit('/').next())
                        .and_then(|s| s.trim().parse::<u64>().ok())
                        .filter(|t| *t > 0)
                } else {
                    resp.content_length().filter(|cl| *cl > 0)
                };
                let bytes = if status.is_success() {
                    resp.bytes()
                        .await
                        .map(|b| b.to_vec())
                        .map_err(|e| format!("baca potongan terputus: {e}"))?
                } else {
                    Vec::new()
                };
                Ok((status, total, bytes, false))
            }

            enum PageFetchOutcome {
                Complete(Vec<u8>),
                RangeNotSatisfiable,
                Forbidden,
                HttpStatus(reqwest::StatusCode),
                Error(String),
                Aborted,
            }

            #[allow(clippy::too_many_arguments)]
            async fn ambil_halaman_penuh(
                client: &reqwest::Client,
                url: &str,
                ua: Option<&str>,
                start: u64,
                end: u64,
                initial: Option<Vec<u8>>,
                play_gen: &AtomicU64,
                gen: u64,
                sb: Option<&audio::PagedSparseBuffer>,
            ) -> PageFetchOutcome {
                let expected = (end.saturating_sub(start) + 1) as usize;
                let mut acc = initial.unwrap_or_default();
                const MAX_SUB_REQ: usize = 16;
                for _ in 0..MAX_SUB_REQ {
                    if acc.len() >= expected {
                        return PageFetchOutcome::Complete(acc);
                    }
                    if play_gen.load(Ordering::SeqCst) != gen
                        || sb.is_some_and(|b| b.is_aborted())
                    {
                        return PageFetchOutcome::Aborted;
                    }
                    let sub_start = start + acc.len() as u64;
                    match ambil_rentang(client, url, ua, sub_start, end).await {
                        Ok((reqwest::StatusCode::RANGE_NOT_SATISFIABLE, _, _, _)) => {
                            if acc.is_empty() {
                                return PageFetchOutcome::RangeNotSatisfiable;
                            }
                            return PageFetchOutcome::Complete(acc);
                        }
                        Ok((reqwest::StatusCode::FORBIDDEN, _, _, _)) => {
                            return PageFetchOutcome::Forbidden;
                        }
                        Ok((s, _, bytes, _)) if s.is_success() => {
                            if bytes.is_empty() {
                                if acc.is_empty() {
                                    return PageFetchOutcome::Error(
                                        "Potongan stream kosong".into(),
                                    );
                                }
                                return PageFetchOutcome::Complete(acc);
                            }
                            let take = bytes.len().min(expected - acc.len());
                            acc.extend_from_slice(&bytes[..take]);
                        }
                        Ok((s, _, _, _)) => return PageFetchOutcome::HttpStatus(s),
                        Err(e) => return PageFetchOutcome::Error(e),
                    }
                }
                if acc.is_empty() {
                    PageFetchOutcome::Error("Melebihi batas sub-request potongan halaman".into())
                } else {
                    PageFetchOutcome::Complete(acc)
                }
            }

            let page_u64 = audio::PAGE_SIZE as u64;
            let mut retry_403_awal = false;

            // Jalur cepat startup: jika URL googlevideo sudah memuat `clen`,
            // unduh halaman 0 (256 KiB) lewat `&range=`, lalu mulai playback seketika;
            // halaman 1..window_pages diisi oleh background downloader paralel.
            let (sb, total_len) = if is_googlevideo_url(&resolved.url)
                && extract_clen_from_url(&resolved.url).is_some()
            {
                loop {
                    if play_gen.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    let Some(total_len) = extract_clen_from_url(&resolved.url) else {
                        audio.set_error(gen, "Panjang stream clen hilang setelah re-resolve".into());
                        return;
                    };
                    if total_len == 0 {
                        audio.set_error(gen, "Stream kosong (clen=0)".into());
                        return;
                    }
                    let p0_end = (page_u64 - 1).min(total_len - 1);
                    match ambil_halaman_penuh(
                        &client,
                        &resolved.url,
                        resolved.user_agent.as_deref(),
                        0,
                        p0_end,
                        None,
                        &play_gen,
                        gen,
                        None,
                    )
                    .await
                    {
                        PageFetchOutcome::Complete(b0) => {
                            let sb = audio::PagedSparseBuffer::new(Some(total_len), durasi_asli);
                            sb.insert_page(0, b0);
                            if total_len <= page_u64 {
                                sb.finish();
                                audio.play_stream(gen, sb);
                                return;
                            }
                            tracing::info!(
                                video_id = %video_id,
                                total_kb = total_len / 1024,
                                "mulai streaming audio progresif (startup cepat halaman 0)"
                            );
                            audio.play_stream(gen, Arc::clone(&sb));
                            break (sb, total_len);
                        }
                        PageFetchOutcome::Forbidden if !retry_403_awal => {
                            retry_403_awal = true;
                            tracing::warn!(
                                video_id = %video_id,
                                "startup halaman 0 403; resolve ulang dengan android_vr,ios"
                            );
                            match state
                                .resolver()
                                .resolve_with_client(&video_id, Quality::High, "android_vr,ios")
                                .await
                            {
                                Ok(r) => {
                                    resolved = r;
                                    continue;
                                }
                                Err(e) => {
                                    audio.set_error(gen, format!("Stream HTTP 403 (retry gagal: {e})"));
                                    return;
                                }
                            }
                        }
                        PageFetchOutcome::Aborted => return,
                        PageFetchOutcome::Forbidden => {
                            audio.set_error(gen, "Stream HTTP 403".into());
                            return;
                        }
                        PageFetchOutcome::HttpStatus(s) => {
                            audio.set_error(gen, format!("Stream HTTP {s}"));
                            return;
                        }
                        PageFetchOutcome::RangeNotSatisfiable => {
                            audio.set_error(gen, "Stream HTTP 416".into());
                            return;
                        }
                        PageFetchOutcome::Error(e) => {
                            audio.set_error(gen, format!("Unduh stream gagal: {e}"));
                            return;
                        }
                    }
                }
            } else {
                // 1) Jalur umum bila `clen` tidak tersedia: unduh halaman 0 untuk deteksi total_len.
                let (first_status, total, mut first_bytes, via_query_range) = loop {
                    if play_gen.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    let res = ambil_rentang(
                        &client,
                        &resolved.url,
                        resolved.user_agent.as_deref(),
                        0,
                        page_u64 - 1,
                    )
                    .await;
                    let (status, total, bytes, via_qr) = match res {
                        Ok(v) => v,
                        Err(e) => {
                            tracing::warn!(video_id = %video_id, error = %e, "unduh halaman awal gagal");
                            audio.set_error(gen, format!("Unduh stream gagal: {e}"));
                            return;
                        }
                    };
                    if status == reqwest::StatusCode::FORBIDDEN && !retry_403_awal {
                        retry_403_awal = true;
                        tracing::warn!(
                            video_id = %video_id,
                            "unduh pertama 403; resolve ulang dengan android_vr,ios"
                        );
                        match state
                            .resolver()
                            .resolve_with_client(&video_id, Quality::High, "android_vr,ios")
                            .await
                        {
                            Ok(r) => {
                                resolved = r;
                                continue;
                            }
                            Err(e) => {
                                tracing::warn!(video_id = %video_id, error = %e, "retry 403 gagal");
                                audio.set_error(gen, format!("Stream HTTP 403 (retry gagal: {e})"));
                                return;
                            }
                        }
                    }
                    if !status.is_success() {
                        tracing::warn!(video_id = %video_id, %status, "unduh awal HTTP gagal");
                        audio.set_error(gen, format!("Stream HTTP {status}"));
                        return;
                    }
                    break (status, total, bytes, via_qr);
                };

                if first_bytes.is_empty() {
                    audio.set_error(gen, "Stream kosong (tidak ada byte diterima)".into());
                    return;
                }
                if play_gen.load(Ordering::SeqCst) != gen {
                    return;
                }

                // Server mengabaikan header Range (200 utuh): masukkan seluruh body lalu selesai.
                if !via_query_range && first_status == reqwest::StatusCode::OK {
                    let sb =
                        audio::PagedSparseBuffer::new(Some(first_bytes.len() as u64), durasi_asli);
                    sb.insert_sequential(&first_bytes);
                    sb.finish();
                    audio.play_stream(gen, sb);
                    return;
                }

                // 2) Jika total_len tidak diketahui: fallback sekuensial aman
                let Some(total_len) = total else {
                    let sb = audio::PagedSparseBuffer::new(None, durasi_asli);
                    let mut offset = first_bytes.len() as u64;
                    let mut pending = first_bytes;
                    let mut next_page_idx: usize = 0;
                    let mut started = false;
                    let mut retried_403 = false;

                    while pending.len() >= audio::PAGE_SIZE {
                        let page_data: Vec<u8> = pending.drain(..audio::PAGE_SIZE).collect();
                        sb.insert_page(next_page_idx, page_data);
                        next_page_idx += 1;
                        if !started {
                            started = true;
                            audio.play_stream(gen, Arc::clone(&sb));
                        }
                    }

                    loop {
                        if play_gen.load(Ordering::SeqCst) != gen || sb.is_aborted() {
                            sb.abort();
                            return;
                        }
                        let res = ambil_rentang(
                            &client,
                            &resolved.url,
                            resolved.user_agent.as_deref(),
                            offset,
                            offset + page_u64 - 1,
                        )
                        .await;
                        match res {
                            Ok((reqwest::StatusCode::RANGE_NOT_SATISFIABLE, _, _, _)) => {
                                if !pending.is_empty() {
                                    sb.insert_page(next_page_idx, std::mem::take(&mut pending));
                                }
                                sb.finish();
                                if !started {
                                    audio.play_stream(gen, Arc::clone(&sb));
                                }
                                return;
                            }
                            Ok((reqwest::StatusCode::FORBIDDEN, _, _, _)) if !retried_403 => {
                                retried_403 = true;
                                if let Ok(r) = state.resolver().resolve(&video_id, Quality::High).await
                                {
                                    resolved = r;
                                    continue;
                                }
                                sb.set_error("Stream HTTP 403".into());
                                audio.set_error(gen, "Stream HTTP 403".into());
                                return;
                            }
                            Ok((s, _, bytes, _)) if s.is_success() => {
                                if bytes.is_empty() {
                                    if !pending.is_empty() {
                                        sb.insert_page(next_page_idx, std::mem::take(&mut pending));
                                    }
                                    sb.finish();
                                    if !started {
                                        audio.play_stream(gen, Arc::clone(&sb));
                                    }
                                    return;
                                }
                                let n = bytes.len() as u64;
                                pending.extend_from_slice(&bytes);
                                offset += n;
                                retried_403 = false;
                                while pending.len() >= audio::PAGE_SIZE {
                                    let page_data: Vec<u8> =
                                        pending.drain(..audio::PAGE_SIZE).collect();
                                    sb.insert_page(next_page_idx, page_data);
                                    next_page_idx += 1;
                                    if !started {
                                        started = true;
                                        audio.play_stream(gen, Arc::clone(&sb));
                                    }
                                }
                                if n < page_u64 {
                                    if !pending.is_empty() {
                                        sb.insert_page(next_page_idx, std::mem::take(&mut pending));
                                    }
                                    sb.finish();
                                    if !started {
                                        audio.play_stream(gen, Arc::clone(&sb));
                                    }
                                    return;
                                }
                            }
                            Ok((s, _, _, _)) => {
                                let msg = format!("Stream HTTP {s}");
                                sb.set_error(msg.clone());
                                audio.set_error(gen, msg);
                                return;
                            }
                            Err(e) => {
                                let msg = format!("Unduh stream gagal: {e}");
                                sb.set_error(msg.clone());
                                audio.set_error(gen, msg);
                                return;
                            }
                        }
                    }
                };

                // Lengkapi halaman 0 jika server mengirim short 206 (< total_len.min(PAGE_SIZE)).
                let page0_end = (page_u64 - 1).min(total_len - 1);
                let page0_expected = (page0_end + 1) as usize;
                if first_bytes.len() < page0_expected {
                    match ambil_halaman_penuh(
                        &client,
                        &resolved.url,
                        resolved.user_agent.as_deref(),
                        0,
                        page0_end,
                        Some(first_bytes),
                        &play_gen,
                        gen,
                        None,
                    )
                    .await
                    {
                        PageFetchOutcome::Complete(full) => first_bytes = full,
                        PageFetchOutcome::Aborted => return,
                        PageFetchOutcome::Forbidden => {
                            audio.set_error(gen, "Stream HTTP 403 saat melengkapi halaman 0".into());
                            return;
                        }
                        PageFetchOutcome::HttpStatus(s) => {
                            audio.set_error(gen, format!("Stream HTTP {s}"));
                            return;
                        }
                        PageFetchOutcome::RangeNotSatisfiable => {
                            audio.set_error(gen, "Stream HTTP 416 saat melengkapi halaman 0".into());
                            return;
                        }
                        PageFetchOutcome::Error(e) => {
                            audio.set_error(gen, format!("Unduh stream gagal: {e}"));
                            return;
                        }
                    }
                }

                let first_len = first_bytes.len() as u64;
                let sb = audio::PagedSparseBuffer::new(Some(total_len), durasi_asli);
                sb.insert_page(0, first_bytes);

                tracing::info!(
                    video_id = %video_id,
                    awal_kb = first_len / 1024,
                    total_kb = total_len / 1024,
                    "mulai streaming audio progresif"
                );
                audio.play_stream(gen, Arc::clone(&sb));
                (sb, total_len)
            };

            // 3) Loop on-demand: prioritas urgent_page (sparse seek) & paralel 2 halaman dalam jendela ~3 menit.
            let mut retried_403_mid = false;
            loop {
                if play_gen.load(Ordering::SeqCst) != gen || sb.is_aborted() {
                    sb.abort();
                    return;
                }

                let pages = sb.next_pages_to_fetch(2);
                if pages.is_empty() {
                    sb.wait_for_demand().await;
                    continue;
                }

                let make_range = |page_idx: usize| -> (u64, u64) {
                    let start = (page_idx as u64) * page_u64;
                    let end = (start + page_u64 - 1).min(total_len - 1);
                    (start, end)
                };

                let outcomes: Vec<(usize, PageFetchOutcome)> = if pages.len() == 2 {
                    let p0 = pages[0];
                    let p1 = pages[1];
                    let (s0, e0) = make_range(p0);
                    let (s1, e1) = make_range(p1);
                    let (o0, o1) = tokio::join!(
                        ambil_halaman_penuh(
                            &client,
                            &resolved.url,
                            resolved.user_agent.as_deref(),
                            s0,
                            e0,
                            None,
                            &play_gen,
                            gen,
                            Some(&sb),
                        ),
                        ambil_halaman_penuh(
                            &client,
                            &resolved.url,
                            resolved.user_agent.as_deref(),
                            s1,
                            e1,
                            None,
                            &play_gen,
                            gen,
                            Some(&sb),
                        ),
                    );
                    vec![(p0, o0), (p1, o1)]
                } else {
                    let p0 = pages[0];
                    let (s0, e0) = make_range(p0);
                    let o0 = ambil_halaman_penuh(
                        &client,
                        &resolved.url,
                        resolved.user_agent.as_deref(),
                        s0,
                        e0,
                        None,
                        &play_gen,
                        gen,
                        Some(&sb),
                    )
                    .await;
                    vec![(p0, o0)]
                };

                let mut need_reresolve = false;
                for (page_idx, outcome) in outcomes {
                    match outcome {
                        PageFetchOutcome::Complete(bytes) => {
                            sb.insert_page(page_idx, bytes);
                            retried_403_mid = false;
                        }
                        PageFetchOutcome::Aborted => {
                            sb.abort();
                            return;
                        }
                        PageFetchOutcome::RangeNotSatisfiable => {
                            sb.finish();
                            return;
                        }
                        PageFetchOutcome::Forbidden => {
                            need_reresolve = true;
                        }
                        PageFetchOutcome::HttpStatus(s) => {
                            let msg = format!("Stream HTTP {s}");
                            tracing::warn!(video_id = %video_id, %s, page_idx, "unduh halaman HTTP gagal");
                            sb.set_error(msg.clone());
                            audio.set_error(gen, msg);
                            return;
                        }
                        PageFetchOutcome::Error(e) => {
                            let msg = format!("Unduh stream gagal: {e}");
                            tracing::warn!(video_id = %video_id, page_idx, error = %e, "unduh halaman gagal");
                            sb.set_error(msg.clone());
                            audio.set_error(gen, msg);
                            return;
                        }
                    }
                }

                if need_reresolve {
                    if !retried_403_mid {
                        retried_403_mid = true;
                        tracing::warn!(
                            video_id = %video_id,
                            "halaman lanjutan 403 (URL mungkin kedaluwarsa); resolve ulang"
                        );
                        match state.resolver().resolve(&video_id, Quality::High).await {
                            Ok(r) => {
                                resolved = r;
                                continue;
                            }
                            Err(e) => {
                                let msg = format!("Stream HTTP 403 (re-resolve gagal: {e})");
                                sb.set_error(msg.clone());
                                audio.set_error(gen, msg);
                                return;
                            }
                        }
                    } else {
                        let msg = "Stream HTTP 403 setelah re-resolve".to_string();
                        sb.set_error(msg.clone());
                        audio.set_error(gen, msg);
                        return;
                    }
                }
            }
        });
    }

    fn play_next(&mut self, cx: &mut Context<Self>) {
        // Repeat One: ulangi lagu aktif. Selain itu, `advance` menangani
        // Repeat All (bungkus ke awal) dan Off (berhenti).
        let next = self.state.with_queue(|q| {
            if q.repeat() == RepeatMode::One {
                q.current().map(|it| TrackRow::from_track(&it.track))
            } else {
                q.advance().map(|it| TrackRow::from_track(&it.track))
            }
        });
        match next {
            Some(track) => self.start_playback(track, cx),
            None => {
                // Antrean habis (Repeat Off): berhenti dengan bersih.
                self.audio.stop();
                self.audio_snap = self.audio.snapshot();
                self.current_index = None;
                cx.notify();
            }
        }
    }

    fn play_prev(&mut self, cx: &mut Context<Self>) {
        let prev = self
            .state
            .with_queue(|q| q.retreat().map(|it| TrackRow::from_track(&it.track)));
        if let Some(track) = prev {
            self.start_playback(track, cx);
        }
    }

    /// Siapkan URL lagu berikutnya saat lagu aktif ≥75% atau sisa <20 detik.
    ///
    /// `peek_next` sudah menghormati urutan aktif (termasuk shuffle/SMART) dan
    /// mengembalikan `None` untuk repeat-one / akhir antrean, jadi di sini tidak
    /// perlu logika pemilihan lagu sendiri.
    fn maybe_prefetch(&mut self) {
        if !matches!(self.audio_snap.status, PlaybackStatus::Playing) {
            return;
        }
        let durasi = self
            .selected_track
            .as_ref()
            .and_then(|t| t.duration_ms)
            .unwrap_or(0);
        if !kaset_core::prefetch::saatnya_prefetch(self.audio_snap.position_ms, durasi) {
            return;
        }
        // Debounce: jangan sentuh jaringan sebelum lagu baru berumur 8 detik.
        // Skip cepat beruntun = nol request prefetch.
        let debounce_lewat = self
            .prefetch_siap_pada
            .map(|siap| Instant::now() >= siap)
            .unwrap_or(true);
        let cooldown = self.state.resolver().sedang_cooldown();
        if !kaset_core::prefetch::boleh_prefetch(cooldown, debounce_lewat) {
            tracing::debug!(
                cooldown,
                debounce_lewat,
                "prefetch dilewati (debounce/cooldown)"
            );
            return;
        }
        let Some(berikut) = self
            .state
            .with_queue(|q| q.peek_next().map(|it| it.track.clone()))
        else {
            return;
        };
        if self.prefetch_id.as_deref() == Some(berikut.video_id.as_str()) {
            return;
        }
        let sekarang = db::now_ms();
        if self
            .prefetch
            .lock()
            .map(|c| c.ada(&berikut.video_id, sekarang))
            .unwrap_or(false)
        {
            self.prefetch_id = Some(berikut.video_id.clone());
            return;
        }
        self.prefetch_id = Some(berikut.video_id.clone());

        let state = Arc::clone(&self.state);
        let cache = Arc::clone(&self.prefetch);
        let gen_ref = Arc::clone(&self.prefetch_gen);
        let gen = gen_ref.load(Ordering::SeqCst);
        let video_id = berikut.video_id.clone();
        self.rt.spawn(async move {
            if !state.resolver_is_live() {
                state.upgrade_resolver_prefer_aac().await;
            }
            match state.resolver().resolve(&video_id, Quality::High).await {
                Ok(stream) => {
                    // Ganti lagu/pause sejak request ini dimulai → hasil basi.
                    if gen_ref.load(Ordering::SeqCst) != gen {
                        tracing::debug!(video_id = %video_id, "prefetch basi; dibuang");
                        return;
                    }
                    let sekarang = db::now_ms();
                    if stream.is_expired(sekarang) {
                        tracing::warn!(video_id = %video_id, "prefetch kedaluwarsa; dibuang");
                        return;
                    }
                    if let Ok(mut c) = cache.lock() {
                        c.simpan(stream, &video_id, sekarang);
                    }
                    tracing::info!(video_id = %video_id, "prefetch siap");
                }
                Err(_) if state.resolver().sedang_cooldown() => {
                    // Cooldown bot-check: skip diam-diam, bukan error ke UI.
                    tracing::debug!(video_id = %video_id, "prefetch dilewati: cooldown InnerTube");
                }
                Err(e) => tracing::warn!(video_id = %video_id, error = %e, "prefetch gagal"),
            }
        });
    }

    /// Catat mutasi lokal yang ikut disinkronkan ke Supabase (debounce 4 dtk).
    fn jadwalkan_auto_sync(&mut self) {
        if self.auth.session.is_some() {
            self.sync_sched.catat_mutasi(Instant::now());
        }
    }

    fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        self.audio.toggle_pause();
        self.audio_snap = self.audio.snapshot();
        if !matches!(self.audio_snap.status, PlaybackStatus::Playing) {
            // Pause: batalkan jendela prefetch + buang hasil yang masih terbang.
            self.prefetch_siap_pada = None;
            self.prefetch_gen.fetch_add(1, Ordering::SeqCst);
        }
        cx.notify();
    }

    /// Shuffle ON/OFF lewat QueueManager (urutan asli tetap aman).
    /// Siklus shuffle: OFF → SHUF (acak rata) → SMART (berbobot riwayat) → OFF.
    fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        let (shuf, pintar) = (self.shuffle_on, self.shuffle_pintar);
        if !shuf {
            // OFF -> SHUF
            self.siapkan_riwayat_shuffle();
            self.state.with_queue(|q| {
                q.set_shuffle_pintar(false);
                q.set_shuffle(true);
            });
            self.shuffle_on = true;
            self.shuffle_pintar = false;
            self.show_toast("Shuffle: acak rata", ToastKind::Info);
        } else if !pintar {
            // SHUF -> SMART
            self.siapkan_riwayat_shuffle();
            self.state.with_queue(|q| q.set_shuffle_pintar(true));
            self.shuffle_pintar = true;
            self.show_toast("Smart shuffle aktif (berbobot riwayat)", ToastKind::Ok);
        } else {
            // SMART -> OFF
            self.state.with_queue(|q| {
                q.set_shuffle_pintar(false);
                q.set_shuffle(false);
            });
            self.shuffle_on = false;
            self.shuffle_pintar = false;
            self.show_toast("Shuffle mati", ToastKind::Info);
        }
        self.simpan_queue();
        self.refresh_queue();
        cx.notify();
    }

    /// Isi riwayat mendengar ke QueueManager (dipakai smart shuffle).
    fn siapkan_riwayat_shuffle(&mut self) {
        match db::listen::riwayat_untuk_shuffle(&self.state.db) {
            Ok(map) => {
                tracing::info!(lagu = map.len(), "riwayat smart shuffle dimuat");
                self.state.with_queue(|q| q.set_riwayat(map));
            }
            Err(e) => tracing::warn!(error = %e, "gagal memuat riwayat shuffle"),
        }
    }

    /// Muat urutan simpan + daftar putar terakhir dari settings (JSON map).
    fn muat_preferensi_koleksi(&mut self) {
        if let Ok(Some(raw)) = db::get_setting(&self.state.db, "last_played") {
            if let Ok(map) = serde_json::from_str::<std::collections::HashMap<i64, i64>>(&raw) {
                self.last_played = map;
            }
        }
        if let Ok(Some(v)) = db::get_setting(&self.state.db, "ui.sidebar_sort_mode") {
            if let Some(recent) = parse_sidebar_sort(&v) {
                self.sort_recent = recent;
            }
        } else if let Ok(Some(v)) = db::get_setting(&self.state.db, "pl_sort_recent") {
            // Migrasi dari kunci lama (sebelum Tahap 8E).
            self.sort_recent = v == "1";
        }
        if let Ok(Some(raw)) = db::get_setting(&self.state.db, SETTING_SIDEBAR_WIDTH) {
            if let Some(w) = parse_sidebar_width(&raw) {
                self.sidebar_width = w;
            }
        }
    }

    fn simpan_sidebar_width(&self) {
        let clamped = clamp_sidebar_width(self.sidebar_width);
        let _ = db::set_setting(
            &self.state.db,
            SETTING_SIDEBAR_WIDTH,
            &format!("{clamped:.1}"),
        );
    }

    fn simpan_preferensi_koleksi(&self) {
        if let Ok(teks) = serde_json::to_string(&self.last_played) {
            let _ = db::set_setting(&self.state.db, "last_played", &teks);
        }
        let _ = db::set_setting(
            &self.state.db,
            "pl_sort_recent",
            if self.sort_recent { "1" } else { "0" },
        );
    }

    /// `video_id` yang sudah ada di playlist mana pun (union semua playlist).
    fn refresh_saved_ids(&mut self) {
        let mut set = std::collections::HashSet::new();
        if let Ok(daftar) = db::playlist::list(&self.state.db) {
            for p in daftar {
                if let Ok(lagu) = db::playlist::tracks(&self.state.db, p.id) {
                    for t in lagu {
                        set.insert(t.video_id);
                    }
                }
            }
        }
        self.saved_track_ids = set;
    }

    /// Commit seek setelah drag/klik selesai.
    fn seek_frac_commit(&mut self, frac: f64, cx: &mut Context<Self>) {
        self.seek_fraction(frac, cx);
    }

    fn muat_riwayat_cari(&mut self) {
        match db::search_history::daftar(&self.state.db, 8) {
            Ok(items) => self.search_hist = items.into_iter().map(|i| i.query).collect(),
            Err(e) => tracing::warn!(error = %e, "gagal membaca riwayat pencarian"),
        }
    }

    /// Ambil saran katalog di background untuk query saat ini (debounce sudah
    /// dilakukan pemanggil lewat `suggest_due`).
    fn mulai_saran_cari(&mut self) {
        let query = self.search_query.trim().to_string();
        if query.is_empty() {
            return;
        }
        let gen = self.suggest_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let state = Arc::clone(&self.state);
        let slot = Arc::clone(&self.suggest_slot);
        self.rt.spawn(async move {
            if !state.catalog_is_live() {
                state.upgrade_catalog().await;
            }
            let res = state
                .catalog()
                .suggestions(&query)
                .await
                .map_err(|e| e.to_string());
            if let Ok(mut g) = slot.lock() {
                *g = Some((gen, res));
            }
        });
    }

    fn tangani_os_event(&mut self, ev: os_integration::OsEvent, cx: &mut Context<Self>) {
        use os_integration::OsEvent as E;
        match ev {
            E::PlayPause => self.toggle_pause(cx),
            E::Play => {
                if !matches!(self.audio_snap.status, PlaybackStatus::Playing) {
                    self.toggle_pause(cx);
                }
            }
            E::Pause => {
                if matches!(self.audio_snap.status, PlaybackStatus::Playing) {
                    self.toggle_pause(cx);
                }
            }
            E::Next => self.play_next(cx),
            E::Previous => self.play_prev(cx),
            E::Stop => {
                self.audio.stop();
                self.audio_snap = self.audio.snapshot();
                cx.notify();
            }
            E::ShowWindow => os_integration::bring_to_front(),
            E::Quit => {
                self.audio.stop();
                tracing::info!("keluar dari tray — aplikasi ditutup");
                cx.quit();
            }
        }
    }

    /// Buka DEK KASET, mengingat view sebelumnya untuk tombol TUTUP/Esc.
    fn buka_kaset(&mut self, cx: &mut Context<Self>) {
        if self.view != ActiveView::Kaset {
            self.kaset_prev = self.view;
        }
        self.view = ActiveView::Kaset;
        self.search_state = SearchState::Idle;
        cx.notify();
    }

    fn tutup_kaset(&mut self, cx: &mut Context<Self>) {
        let balik = self.kaset_prev;
        self.kaset_prev = ActiveView::Standby;
        self.set_view(balik, cx);
    }

    fn mix_close(&mut self, cx: &mut Context<Self>) {
        self.mix = None;
        cx.notify();
    }

    /// Putar lagu dari daftar statistik (Top Lagu) walau tidak ada di antrean.
    fn putar_video_id(&mut self, vid: &str, cx: &mut Context<Self>) {
        let dari_stat = self
            .stats
            .as_ref()
            .and_then(|st| st.lagu_teratas.iter().find(|l| l.video_id == vid))
            .or_else(|| {
                self.stats_rekap
                    .as_ref()
                    .and_then(|r| r.top_lagu.iter().find(|l| l.video_id == vid))
            })
            .map(|l| TrackRow {
                video_id: l.video_id.clone(),
                title: l.judul.clone(),
                artist: l.artis.clone(),
                duration_ms: self
                    .tracks
                    .iter()
                    .find(|t| t.video_id == l.video_id)
                    .and_then(|t| t.duration_ms),
            });
        match dari_stat {
            Some(row) => {
                self.start_playback(row, cx);
                cx.notify();
            }
            None => self.show_toast("Lagu tidak ditemukan", ToastKind::Danger),
        }
    }

    pub(crate) fn putar_top_arsip(&mut self, cx: &mut Context<Self>) {
        let daftar: Vec<TrackRow> = self
            .stats_rekap
            .as_ref()
            .map(|r| {
                r.top_lagu
                    .iter()
                    .map(|l| TrackRow {
                        video_id: l.video_id.clone(),
                        title: l.judul.clone(),
                        artist: l.artis.clone(),
                        duration_ms: self
                            .tracks
                            .iter()
                            .find(|t| t.video_id == l.video_id)
                            .and_then(|t| t.duration_ms),
                    })
                    .collect()
            })
            .unwrap_or_default();
        if daftar.is_empty() {
            self.show_toast("Belum ada top lagu di bulan ini", ToastKind::Danger);
            cx.notify();
            return;
        }
        let pertama = daftar[0].clone();
        self.tracks = daftar;
        self.current_index = Some(0);
        self.start_playback(pertama, cx);
        cx.notify();
    }

    pub(crate) fn simpan_playlist_arsip(&mut self, nama: String, cx: &mut Context<Self>) {
        let daftar: Vec<TrackRow> = self
            .stats_rekap
            .as_ref()
            .map(|r| {
                r.top_lagu
                    .iter()
                    .map(|l| TrackRow {
                        video_id: l.video_id.clone(),
                        title: l.judul.clone(),
                        artist: l.artis.clone(),
                        duration_ms: None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        if daftar.is_empty() {
            self.show_toast("Belum ada top lagu untuk disimpan", ToastKind::Danger);
            cx.notify();
            return;
        }
        match db::playlist::create(&self.state.db, &nama) {
            Ok(pl) => {
                let mut masuk = 0usize;
                for row in &daftar {
                    let t = row.to_track();
                    if db::playlist::add_track(&self.state.db, pl.id, &t).is_ok() {
                        masuk += 1;
                    }
                }
                self.load = muat_playlist(&self.state);
                self.saved_dirty = true;
                self.jadwalkan_auto_sync();
                self.show_toast(
                    format!("Playlist \"{nama}\" disimpan ({masuk} lagu)"),
                    ToastKind::Ok,
                );
                cx.notify();
            }
            Err(e) => {
                self.show_toast(format!("Gagal membuat playlist: {e}"), ToastKind::Danger);
                cx.notify();
            }
        }
    }

    fn pause_if_playing(&mut self) {
        if matches!(self.audio_snap.status, PlaybackStatus::Playing) {
            self.audio.toggle_pause();
            self.audio_snap = self.audio.snapshot();
            // Pause = batalkan prefetch yang sedang berjalan (tidak ada request
            // yang menumpuk saat user berhenti mendengarkan).
            self.prefetch_siap_pada = None;
            self.prefetch_gen.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn set_sleep_minutes(&mut self, menit: u64, cx: &mut Context<Self>) {
        self.sleep_end_of_track = false;
        self.sleep_deadline = Some(Instant::now() + Duration::from_secs(menit * 60));
        self.sleep_menu_open = false;
        self.show_toast(format!("Sleep timer {menit} menit"), ToastKind::Ok);
        cx.notify();
    }

    fn set_sleep_akhir_lagu(&mut self, cx: &mut Context<Self>) {
        self.sleep_deadline = None;
        self.sleep_end_of_track = true;
        self.sleep_menu_open = false;
        self.show_toast("Sleep timer: akhir lagu ini", ToastKind::Ok);
        cx.notify();
    }

    fn clear_sleep(&mut self, cx: &mut Context<Self>) {
        self.sleep_deadline = None;
        self.sleep_end_of_track = false;
        self.sleep_menu_open = false;
        self.show_toast("Sleep timer dimatikan", ToastKind::Info);
        cx.notify();
    }

    /// Sisa waktu untuk label player bar (`MM:SS`).
    fn sleep_label(&self) -> Option<String> {
        if self.sleep_end_of_track {
            return Some("AKHIR LAGU".into());
        }
        let d = self.sleep_deadline?;
        let sisa = d.saturating_duration_since(Instant::now()).as_secs();
        Some(format!("{:02}:{:02}", sisa / 60, sisa % 60))
    }

    fn render_sleep_menu(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let aktif = self.sleep_label();
        let mut card = div()
            .id("sleep-card")
            .w(px(280.0))
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .bg(theme::panel())
            .border_1()
            .border_color(theme::line())
            .child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::accent_text())
                    .child("SLEEP TIMER"),
            )
            .child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::muted())
                    .child(SharedString::from(match aktif {
                        Some(s) => format!("AKTIF · {s}"),
                        None => "Tidak aktif".to_string(),
                    })),
            );

        for (menit, label) in [
            (15u64, "15 MENIT"),
            (30, "30 MENIT"),
            (45, "45 MENIT"),
            (60, "60 MENIT"),
        ] {
            card = card.child(
                ui::ghost(SharedString::from(format!("sleep-{menit}")), label)
                    .w_full()
                    .on_click(
                        cx.listener(move |this, _, _w, cx| this.set_sleep_minutes(menit, cx)),
                    ),
            );
        }
        card = card.child(
            ui::ghost("sleep-eot", "AKHIR LAGU INI")
                .w_full()
                .on_click(cx.listener(|this, _, _w, cx| this.set_sleep_akhir_lagu(cx))),
        );
        card.child(
            ui::ghost("sleep-off", "MATIKAN TIMER")
                .w_full()
                .on_click(cx.listener(|this, _, _w, cx| this.clear_sleep(cx))),
        )
    }

    /// Siklus repeat: Off → All → One → Off.
    fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        let next = match self.repeat_mode {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        };
        self.state.with_queue(|q| q.set_repeat(next));
        self.repeat_mode = next;
        cx.notify();
    }

    /// Seek ke fraksi (0.0..=1.0) dari durasi lagu aktif.
    fn seek_fraction(&mut self, frac: f64, cx: &mut Context<Self>) {
        let Some(total) = self.selected_track.as_ref().and_then(|t| t.duration_ms) else {
            return;
        };
        if total == 0 {
            return;
        }
        let target = (total as f64 * frac.clamp(0.0, 1.0)) as i64;
        self.audio.seek_ms(target);
        self.audio_snap = self.audio.snapshot();
        cx.notify();
    }

    /// Kunci transisi halaman; berubah saat view/search/lirik berganti.
    fn view_key(&self) -> String {
        if self.lyrics_open {
            "lyrics".to_string()
        } else if !matches!(self.search_state, SearchState::Idle) {
            "search".to_string()
        } else {
            format!("{:?}", self.view)
        }
    }

    /// Frame tick 30 fps hanya hidup saat ada animasi kontinu yang bermakna.
    fn anim_should_run(&self) -> bool {
        let playing = matches!(self.audio_snap.status, PlaybackStatus::Playing);
        anim::should_tick(
            self.animations_enabled,
            playing,
            self.resolving_track_id.is_some(),
            self.auth.syncing,
        )
    }

    pub(crate) fn ensure_anim_loop(&mut self, cx: &mut Context<Self>) {
        if !self.anim_should_run() || self.anim_loop_alive {
            return;
        }
        self.anim_loop_alive = true;
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(anim::FRAME_MS))
                .await;
            let lanjut = this
                .update(cx, |root, cx| {
                    if !root.anim_should_run() {
                        root.anim_loop_alive = false;
                        cx.notify();
                        return false;
                    }
                    root.anim_phase = (root.anim_phase + 0.033).fract();
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !lanjut {
                break;
            }
        })
        .detach();
    }

    fn render_sidebar(&self, _window: &Window, cx: &mut Context<Self>) -> Div {
        if self.lyrics_open {
            return div().w(px(0.0)).h_full();
        }
        let mut panel = div()
            .w(px(self.sidebar_width))
            .flex_shrink_0()
            .min_w(px(0.0))
            .h_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(theme::panel());

        panel = panel.child(
            div()
                .w_full()
                .min_w(px(0.0))
                .px_3()
                .pt_3()
                .pb_2()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .w_full()
                        .min_w(px(0.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::accent_text())
                                .child("KOLEKSI"),
                        )
                        .child(
                            div()
                                .relative()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .id("pl-filter-btn")
                                        .w(px(26.0))
                                        .h(px(26.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(theme::r_micro())
                                        .cursor_pointer()
                                        .when(self.pl_filter_open, |el| el.bg(theme::panel_2()))
                                        .hover(|s| s.bg(theme::panel_2()))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(cx.listener(|this, _, _w, cx| {
                                            this.pl_filter_open = !this.pl_filter_open;
                                            if !this.pl_filter_open {
                                                this.pl_filter.clear();
                                            }
                                            cx.notify();
                                        }))
                                        .child(assets::icon(
                                            "search",
                                            15.0,
                                            if self.pl_filter_open {
                                                theme::accent_text()
                                            } else {
                                                theme::muted()
                                            },
                                        )),
                                )
                                .child(
                                    div()
                                        .id("pl-sort-btn")
                                        .h(px(26.0))
                                        .px_2()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .gap_1()
                                        .rounded(theme::r_micro())
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme::panel_2()))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(cx.listener(|this, _, _w, cx| {
                                            this.sort_recent = !this.sort_recent;
                                            let _ = db::set_setting(
                                                &this.state.db,
                                                "ui.sidebar_sort_mode",
                                                if this.sort_recent { "terbaru" } else { "az" },
                                            );
                                            this.simpan_preferensi_koleksi();
                                            cx.notify();
                                        }))
                                        .child(assets::icon(
                                            "sort",
                                            13.0,
                                            if self.sort_recent {
                                                theme::accent_text()
                                            } else {
                                                theme::muted()
                                            },
                                        ))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_family(theme::font_mono())
                                                .text_color(if self.sort_recent {
                                                    theme::accent_text()
                                                } else {
                                                    theme::muted()
                                                })
                                                .child(if self.sort_recent {
                                                    "TERBARU"
                                                } else {
                                                    "A–Z"
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("pl-plus-btn")
                                        .w(px(26.0))
                                        .h(px(26.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(theme::r_micro())
                                        .cursor_pointer()
                                        .hover(|s| s.bg(theme::panel_2()))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(cx.listener(|this, _, _w, cx| {
                                            this.create_menu = !this.create_menu;
                                            cx.notify();
                                        }))
                                        .child(assets::icon("plus", 15.0, theme::accent_text())),
                                ),
                        ),
                )
                .when(self.pl_filter_open, |el| {
                    el.child(
                        div()
                            .px_2()
                            .py_1()
                            .bg(theme::bg())
                            .border_1()
                            .border_color(theme::line())
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .text_sm()
                            .font_family(theme::font_body())
                            .text_color(if self.pl_filter.is_empty() {
                                theme::muted()
                            } else {
                                theme::ink()
                            })
                            .child(SharedString::from(if self.pl_filter.is_empty() {
                                "Filter playlist…".to_string()
                            } else {
                                format!("{}|", self.pl_filter)
                            })),
                    )
                }),
        );
        panel = panel.child(ui::divider());

        panel = panel.child(ui::divider());

        // Koleksi: favorit + riwayat.
        let fav_active = self.view.is_favorites();
        panel = panel.child(
            div()
                .id("nav-favorites")
                .cursor_pointer()
                .mx_2()
                .min_w(px(0.0))
                .overflow_hidden()
                .px_3()
                .py_2()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .border_l(px(3.0))
                .border_color(if fav_active {
                    theme::accent()
                } else {
                    theme::panel()
                })
                .when(fav_active, |el| el.bg(theme::panel_2()))
                .when(!fav_active, |el| el.hover(|s| s.bg(theme::panel_2())))
                .on_click(cx.listener(|this, _, _window, cx| {
                    this.open_collection(ActiveView::Favorites, cx)
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_sm()
                        .font_family(theme::font_body())
                        .text_color(theme::ink())
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(assets::icon(
                            "heart-filled",
                            13.0,
                            if fav_active {
                                theme::accent_text()
                            } else {
                                theme::heart()
                            },
                        ))
                        .child("FAVORIT"),
                )
                .child(
                    div()
                        .flex_none()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(SharedString::from(format!("{}", self.fav_ids.len()))),
                ),
        );

        panel = panel.child(ui::divider());

        if self.form_mode != SidebarForm::None {
            panel = panel.child(self.render_sidebar_form(_window, cx));
        }

        if let Some(status) = &self.form_status {
            panel = panel.child(
                div()
                    .px_4()
                    .pb_2()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(if self.form_ok {
                        theme::muted()
                    } else {
                        theme::danger()
                    })
                    .child(SharedString::from(status.clone())),
            );
        }

        if self.form_loading {
            panel = panel.child(
                div()
                    .px_4()
                    .pb_2()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::accent_text())
                    .child("BEKERJA…"),
            );
        }

        panel = panel.child(div().px_4().pt_2().pb_1().child(ui::label(format!(
            "PLAYLIST // {}",
            self.load.playlists.len()
        ))));

        match &self.load.error {
            Some(err) => panel.child(
                div()
                    .p_4()
                    .text_xs()
                    .text_color(theme::danger())
                    .child(SharedString::from(format!("DB error: {err}"))),
            ),
            None => {
                if self.load.playlists.is_empty() {
                    panel.child(ui::empty_state(
                        "NO PLAYLIST",
                        "Buat playlist baru atau impor dari YouTube.",
                    ))
                } else {
                    let selected_id = if self.view.is_playlist() {
                        self.selected_playlist.as_ref().map(|p| p.id)
                    } else {
                        None
                    };
                    let mut list = div()
                        .id("playlist-list")
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .pb_2();

                    let mut daftar: Vec<PlaylistRow> = self
                        .load
                        .playlists
                        .iter()
                        .filter(|p| {
                            self.pl_filter.is_empty()
                                || p.name
                                    .to_lowercase()
                                    .contains(&self.pl_filter.to_lowercase())
                        })
                        .cloned()
                        .collect();
                    if self.sort_recent {
                        daftar.sort_by(|a, b| {
                            let la = self.last_played.get(&a.id).copied().unwrap_or(0);
                            let lb = self.last_played.get(&b.id).copied().unwrap_or(0);
                            lb.cmp(&la).then_with(|| b.id.cmp(&a.id))
                        });
                    } else {
                        daftar.sort_by_key(|a| a.name.to_lowercase());
                    }

                    for pl in &daftar {
                        let is_selected = selected_id == Some(pl.id);
                        let is_source = self.playing_source == Some(pl.id);
                        let source_playing =
                            is_source && matches!(self.audio_snap.status, PlaybackStatus::Playing);
                        let is_yt_liked = pl.source_id.as_deref() == Some("youtube:LL");
                        let pl_clone = pl.clone();
                        let pl_menu = pl.clone();
                        let pl_menu2 = pl.clone();

                        list = list.child(
                            div()
                                .id(SharedString::from(format!("pl-{}", pl.id)))
                                .mx_2()
                                .mb_1()
                                .relative()
                                .flex()
                                .flex_row()
                                .items_center()
                                .rounded(theme::r_micro())
                                .border_1()
                                .border_color(if is_selected {
                                    theme::line_strong()
                                } else {
                                    gpui::transparent_black()
                                })
                                .when(is_selected, |el| el.bg(theme::panel_2()))
                                .when(!is_selected, |el| {
                                    el.hover(|s| {
                                        s.bg(theme::panel_2()).border_color(theme::line())
                                    })
                                })
                                .when(is_selected || source_playing, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .left(px(0.0))
                                            .top(px(7.0))
                                            .bottom(px(7.0))
                                            .w(px(3.0))
                                            .rounded(px(2.0))
                                            .bg(theme::accent()),
                                    )
                                })
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(
                                        move |this, ev: &gpui::MouseDownEvent, _window, cx| {
                                            let pos = (
                                                f32::from(ev.position.x),
                                                f32::from(ev.position.y),
                                            );
                                            this.open_playlist_menu_at(&pl_menu, pos, cx)
                                        },
                                    ),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("pl-open-{}", pl.id)))
                                        .cursor_pointer()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .pl_3()
                                        .pr_1p5()
                                        .py_2()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2p5()
                                        .on_click(cx.listener(move |this, _, _window, cx| {
                                            this.select_playlist(pl_clone.clone(), cx);
                                        }))
                                        .child(
                                            div()
                                                .flex_none()
                                                .rounded(theme::r_micro())
                                                .overflow_hidden()
                                                .border_1()
                                                .border_color(theme::line())
                                                .child(covers::playlist_cover(
                                                    38.0,
                                                    pl.id,
                                                    &pl.name,
                                                    pl.cover_path.as_deref(),
                                                    &pl.cover_ids,
                                                    &pl.cover_mode,
                                                    &self.covers,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .text_sm()
                                                .font_family(theme::font_body())
                                                .font_weight(if is_selected {
                                                    gpui::FontWeight::SEMIBOLD
                                                } else {
                                                    gpui::FontWeight::NORMAL
                                                })
                                                .text_color(if is_selected {
                                                    theme::ink()
                                                } else {
                                                    theme::ink()
                                                })
                                                .child(SharedString::from(pl.name.clone())),
                                        )
                                        .when(is_yt_liked, |el| {
                                            el.child(
                                                div()
                                                    .flex_none()
                                                    .px_1()
                                                    .py(px(1.0))
                                                    .rounded(px(3.0))
                                                    .bg(theme::accent_soft())
                                                    .border_1()
                                                    .border_color(theme::line_strong())
                                                    .text_size(theme::ts_label())
                                                    .font_family(theme::font_mono())
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(theme::accent_text())
                                                    .child("YT"),
                                            )
                                        })
                                        .when(is_source, |el| {
                                            el.child(anim::equalizer_bars(
                                                self.anim_phase,
                                                source_playing && self.animations_enabled,
                                                theme::accent(),
                                            ))
                                        })
                                        .child(
                                            div()
                                                .flex_none()
                                                .px_1p5()
                                                .py(px(1.0))
                                                .rounded(theme::r_micro())
                                                .bg(theme::bg())
                                                .border_1()
                                                .border_color(theme::line())
                                                .text_size(theme::ts_label())
                                                .font_family(theme::font_mono())
                                                .text_color(if is_selected || is_source {
                                                    theme::accent_text()
                                                } else {
                                                    theme::muted()
                                                })
                                                .child(SharedString::from(format!(
                                                    "{}",
                                                    pl.track_count
                                                ))),
                                        ),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("pl-menu-{}", pl.id)))
                                        .cursor_pointer()
                                        .flex_none()
                                        .w(px(22.0))
                                        .h(px(24.0))
                                        .mr_1()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(theme::r_micro())
                                        .text_xs()
                                        .font_family(theme::font_mono())
                                        .text_color(theme::muted())
                                        .hover(|s| s.bg(theme::panel_3()).text_color(theme::ink()))
                                        .on_click(cx.listener(
                                            move |this, ev: &gpui::ClickEvent, _window, cx| {
                                                let pos = match ev {
                                                    gpui::ClickEvent::Mouse(m) => (
                                                        f32::from(m.down.position.x),
                                                        f32::from(m.down.position.y),
                                                    ),
                                                    gpui::ClickEvent::Keyboard(_) => (24.0, 96.0),
                                                };
                                                this.open_playlist_menu_at(&pl_menu2, pos, cx)
                                            },
                                        ))
                                        .child(assets::icon("more", 14.0, theme::muted())),
                                ),
                        );
                    }
                    panel.child(list)
                }
            }
        }
        .child(ui::divider())
        .child(
            div()
                .px_4()
                .py_2()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .child(SharedString::from(format!(
                    "{} PLAYLIST · {} FAV",
                    self.load.playlists.len(),
                    self.fav_ids.len()
                ))),
        )
    }

    fn render_library(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let (label, title, subtitle) = match self.view {
            ActiveView::Playlist(_) | ActiveView::Standby => match &self.selected_playlist {
                Some(pl) => (
                    "01 // PLAYLIST  +".to_string(),
                    pl.name.to_uppercase(),
                    pl.description.clone(),
                ),
                None => {
                    return div()
                        .flex_1()
                        .h_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .child(ui::empty_state(
                            "NO DATA // STANDBY",
                            "Pilih playlist di sidebar, atau tekan Ctrl+K untuk mencari lagu.",
                        ))
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::muted())
                                .child(SharedString::from(format!(
                                    "{} PLAYLIST · DB {}",
                                    self.load.playlists.len(),
                                    self.load.db_path
                                ))),
                        );
                }
            },
            ActiveView::Favorites => (
                "KOLEKSI // FAVORIT".to_string(),
                "FAVORIT".to_string(),
                None,
            ),
            ActiveView::History => (
                "KOLEKSI // RIWAYAT".to_string(),
                "RIWAYAT PUTAR".to_string(),
                None,
            ),
            ActiveView::Offline => (
                "KOLEKSI // UNDUHAN".to_string(),
                "UNDUHAN".to_string(),
                Some(format!(
                    "{} LAGU · {}",
                    self.offline_snap.jumlah(),
                    offline_manager::format_ukuran(self.offline_snap.total_bytes)
                )),
            ),
            ActiveView::Home => ("HOME".to_string(), "HOME".to_string(), None),
            // Halaman dengan render sendiri; ini hanya jaring aman.
            ActiveView::Settings => ("PENGATURAN".to_string(), "PENGATURAN".to_string(), None),
            ActiveView::Stats => ("STATISTIK".to_string(), "STATISTIK".to_string(), None),
            ActiveView::Kaset => ("DEK KASET".to_string(), "DEK KASET".to_string(), None),
        };

        let mut container = div().flex_1().min_h(px(0.0)).flex().flex_col().gap_2();
        let pl_id = self.selected_playlist.as_ref().map(|p| p.id);
        let bio = self
            .selected_playlist
            .as_ref()
            .and_then(|p| p.description.clone())
            .unwrap_or_default();
        let kosong = bio.trim().is_empty();

        let mut head = div()
            .flex()
            .flex_row()
            .items_end()
            .justify_between()
            .pb_3()
            .border_b_1()
            .border_color(theme::line())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .text_color(theme::accent_text())
                                    .child(SharedString::from(label)),
                            )
                            .when(self.view.is_playlist() && pl_id.is_some(), |el| {
                                el.child(
                                    div()
                                        .id("pl-edit-icon")
                                        .cursor_pointer()
                                        .px_1()
                                        .text_xs()
                                        .font_family(theme::font_mono())
                                        .text_color(theme::muted())
                                        .hover(|s| s.text_color(theme::accent_text()))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            if let Some(id) = pl_id {
                                                this.open_edit_playlist(id, window, cx);
                                            }
                                        }))
                                        .child("EDIT"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(38.0))
                            .line_height(px(44.0))
                            .font_family(theme::font_display())
                            .text_color(theme::ink())
                            .child(SharedString::from(title.clone())),
                    )
                    .when(self.view.is_playlist() && pl_id.is_some(), |el| {
                        el.child(
                            div()
                                .id("pl-bio")
                                .max_w(px(560.0))
                                .cursor_pointer()
                                .rounded(theme::r_micro())
                                .px_1()
                                .py_1()
                                .text_sm()
                                .font_family(theme::font_body())
                                .text_color(if kosong { theme::muted() } else { theme::ink() })
                                .hover(|s| s.bg(theme::panel_2()))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if let Some(id) = pl_id {
                                        this.open_edit_playlist(id, window, cx);
                                    }
                                }))
                                .child(SharedString::from(if kosong {
                                    "+ Tambah bio / deskripsi...".to_string()
                                } else {
                                    bio.clone()
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(ui::badge("pl-count", format!("{} LAGU", self.tracks.len())))
                    .when(self.view.is_history(), |el| {
                        el.child(ui::ghost("hist-clear", "BERSIHKAN").on_click(cx.listener(
                            |this, _, _window, cx| {
                                this.overlay = Some(Overlay::ConfirmClearHistory);
                                cx.notify();
                            },
                        )))
                    }),
            );

        if !self.view.is_playlist() {
            if let Some(desc) = subtitle {
                if !desc.trim().is_empty() {
                    head = head.child(
                        div()
                            .w_full()
                            .pt_2()
                            .text_sm()
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .child(SharedString::from(desc)),
                    );
                }
            }
        }

        let cover = match self.view {
            ActiveView::Playlist(_) if self.selected_playlist.is_some() => {
                let ids: Vec<String> = self
                    .tracks
                    .iter()
                    .take(4)
                    .map(|t| t.video_id.clone())
                    .collect();
                match self.selected_playlist.as_ref() {
                    Some(pl) => covers::playlist_cover(
                        152.0,
                        pl.id,
                        &pl.name,
                        pl.cover_path.as_deref(),
                        &ids,
                        &pl.cover_mode,
                        &self.covers,
                    ),
                    None => covers::placeholder(152.0, &title),
                }
            }
            _ => covers::placeholder(152.0, &title),
        };
        container = container.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_4()
                .pb_2()
                .child(
                    div()
                        .flex_none()
                        .rounded(theme::r_micro())
                        .overflow_hidden()
                        .child(cover),
                )
                .child(div().flex_1().min_w(px(0.0)).child(head)),
        );

        if matches!(
            self.view,
            ActiveView::Playlist(_) | ActiveView::Favorites | ActiveView::History
        ) && !self.tracks.is_empty()
            && matches!(self.view, ActiveView::Playlist(_) | ActiveView::Favorites)
        {
            let ids_unduh: Vec<String> = self.tracks.iter().map(|t| t.video_id.clone()).collect();
            let prog_unduh = offline_manager::progres_playlist(
                &ids_unduh,
                &self.offline_snap.offline_ids,
                &self.offline_snap.downloading_ids,
                &self.offline_snap.queued_ids,
            );
            let baris_aksi = div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .id("pl-play-all")
                        .cursor_pointer()
                        .h(px(38.0))
                        .px_4()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .rounded(px(3.0))
                        .bg(theme::accent())
                        .text_color(theme::accent_ink())
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .font_weight(gpui::FontWeight::BOLD)
                        .hover(|s| s.opacity(0.86))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            if this.klik_diblokir() {
                                return;
                            }
                            if let Some(&first) = this.full_sorted_indices().first() {
                                this.play_view_track(first, cx);
                            }
                        }))
                        .child(assets::icon("play", 14.0, theme::accent_ink()))
                        .child("PUTAR"),
                )
                .child(
                    div()
                        .id("pl-shuffle-all")
                        .cursor_pointer()
                        .w(px(40.0))
                        .h(px(40.0))
                        .rounded(theme::r_micro())
                        .flex()
                        .items_center()
                        .justify_center()
                        .border_1()
                        .border_color(if self.shuffle_on {
                            theme::accent()
                        } else {
                            theme::line()
                        })
                        .when(self.shuffle_on, |el| el.bg(theme::accent().opacity(0.15)))
                        .hover(|s| s.bg(theme::panel_2()))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            if this.klik_diblokir() {
                                return;
                            }
                            if !this.shuffle_on {
                                this.toggle_shuffle(cx);
                            }
                            let order = this.full_sorted_indices();
                            if !order.is_empty() {
                                let jitter = std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.subsec_nanos() as usize)
                                    .unwrap_or(0);
                                let start = order[jitter % order.len()];
                                this.play_order(order, start, cx);
                            }
                        }))
                        .child(assets::icon(
                            "shuffle",
                            16.0,
                            if self.shuffle_on {
                                theme::accent_text()
                            } else {
                                theme::muted()
                            },
                        )),
                )
                .child(
                    div()
                        .id("pl-download")
                        .cursor_pointer()
                        .h(px(34.0))
                        .px_3()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(
                            if prog_unduh.status() == offline_manager::StatusPlaylist::Selesai {
                                theme::accent()
                            } else {
                                theme::line()
                            },
                        )
                        .when(
                            prog_unduh.status() == offline_manager::StatusPlaylist::Mengunduh,
                            |el| el.bg(theme::accent().opacity(0.15)),
                        )
                        .hover(|s| s.bg(theme::panel_2()))
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(theme::accent_text())
                        .on_click(cx.listener(|this, _, _w, cx| {
                            let ids: Vec<String> =
                                this.tracks.iter().map(|t| t.video_id.clone()).collect();
                            let prog = offline_manager::progres_playlist(
                                &ids,
                                &this.offline_snap.offline_ids,
                                &this.offline_snap.downloading_ids,
                                &this.offline_snap.queued_ids,
                            );
                            if prog.aktif > 0 {
                                this.batal_unduh_playlist(cx);
                            } else {
                                this.unduh_playlist(cx);
                            }
                        }))
                        .child(assets::icon("download", 13.0, theme::accent_text()))
                        .child(SharedString::from(prog_unduh.label())),
                )
                .child(div().flex_1())
                .child({
                    let slot = self.sort_bounds.clone();
                    div()
                        .relative()
                        .on_children_prepainted(move |b, _w, _cx| {
                            if let Some(first) = b.first() {
                                slot.set(*first);
                            }
                        })
                        .child(
                            ui::pill(
                                "sort-menu-btn",
                                format!("URUTKAN: {}", self.track_sort.label()),
                                self.sort_menu_open,
                            )
                            .h(px(34.0))
                            .px_3()
                            .gap_1()
                            .child(assets::icon(
                                if self.track_sort_desc {
                                    "arrow-down"
                                } else {
                                    "arrow-up"
                                },
                                12.0,
                                if self.sort_menu_open {
                                    theme::accent_ink()
                                } else {
                                    theme::muted()
                                },
                            ))
                            .child(assets::icon(
                                "chevron-down",
                                12.0,
                                if self.sort_menu_open {
                                    theme::accent_ink()
                                } else {
                                    theme::muted()
                                },
                            ))
                            .on_click(cx.listener(
                                |this, _, _w, cx| {
                                    this.profile_menu = false;
                                    this.create_menu = false;
                                    this.sort_menu_open = !this.sort_menu_open;
                                    cx.notify();
                                },
                            )),
                        )
                })
                .child({
                    let filter_focused =
                        self.track_filter_focus.is_focused(window) || self.track_filter_open;
                    div()
                        .id("track-filter")
                        .track_focus(&self.track_filter_focus)
                        .w(px(240.0))
                        .h(px(34.0))
                        .cursor_text()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .rounded(theme::r_micro())
                        .bg(theme::panel_2())
                        .border_1()
                        .border_color(if filter_focused {
                            theme::accent()
                        } else {
                            theme::line()
                        })
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.track_filter_open = true;
                                this.track_filter_focus.focus(window);
                                this.track_filter_caret.koreksi(&this.track_filter);
                                cx.notify();
                            }),
                        )
                        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                            cx.stop_propagation();
                            use text_input::Aksi;
                            match text_input::kunci(
                                &mut this.track_filter,
                                &mut this.track_filter_caret,
                                &ev.keystroke,
                                120,
                            ) {
                                Aksi::Batal => {
                                    this.track_filter_open = false;
                                    this.track_filter.clear();
                                    this.track_filter_caret = text_input::Caret::default();
                                    this.root_focus.focus(window);
                                }
                                Aksi::Kirim => {
                                    this.track_filter_open = false;
                                    this.root_focus.focus(window);
                                }
                                Aksi::Salin(t) | Aksi::Potong(t) => {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                                }
                                Aksi::Tempel => {
                                    if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text())
                                    {
                                        text_input::sisip(
                                            &mut this.track_filter,
                                            &mut this.track_filter_caret,
                                            t.trim(),
                                            120,
                                        );
                                    }
                                }
                                Aksi::Berubah | Aksi::Diam => {}
                            }
                            cx.notify();
                        }))
                        .child(assets::icon("search", 14.0, theme::accent_text()))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .overflow_hidden()
                                .text_sm()
                                .font_family(theme::font_body())
                                .children(text_input::tampilan(
                                    &self.track_filter,
                                    &self.track_filter_caret,
                                    filter_focused,
                                    "Cari di playlist ini…",
                                )),
                        )
                        .when(!self.track_filter.is_empty(), |el| {
                            el.child(
                                div()
                                    .id("track-filter-clear")
                                    .cursor_pointer()
                                    .px_1()
                                    .text_sm()
                                    .font_family(theme::font_mono())
                                    .text_color(theme::muted())
                                    .hover(|s| s.text_color(theme::ink()))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.track_filter.clear();
                                        this.track_filter_caret = text_input::Caret::default();
                                        cx.notify();
                                    }))
                                    .child("×"),
                            )
                        })
                });
            container = container.child(baris_aksi);
        }

        if let Some(err) = &self.tracks_error {
            return container.child(
                div()
                    .p_4()
                    .text_sm()
                    .text_color(theme::danger())
                    .child(SharedString::from(err.clone())),
            );
        }

        if self.tracks.is_empty() {
            let (t, h) = match self.view {
                ActiveView::Favorites => (
                    "BELUM ADA FAVORIT",
                    "Tekan ikon hati pada baris lagu untuk menyimpannya di sini.",
                ),
                ActiveView::History => ("RIWAYAT KOSONG", "Lagu yang diputar akan muncul di sini."),
                ActiveView::Offline => (
                    "BELUM ADA UNDUHAN",
                    "Unduh lagu dari menu titik tiga agar bisa diputar tanpa internet.",
                ),
                _ => (
                    "NO TRACKS // STANDBY",
                    "Playlist ini masih kosong. Cari lagu (Ctrl+K) lalu tambahkan.",
                ),
            };
            return container.child(ui::empty_state(t, h));
        }

        container = container.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .px_3()
                .py_1()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .gap_3()
                .child(div().w(px(32.0)).child("#"))
                .child(div().flex_1().child("TITLE / ARTIST"))
                .child(div().w(px(28.0)))
                .child(div().w(px(28.0)))
                .child(div().w(px(56.0)).text_right().child("TIME")),
        );

        let list_id = SharedString::from(format!(
            "track-list-{}-{}",
            self.selected_playlist.as_ref().map(|p| p.id).unwrap_or(0),
            self.view.list_key()
        ));
        let tampil = self.track_indices();
        let item_count = tampil.len();
        let playlist_id = if self.view.is_playlist() {
            self.selected_playlist.as_ref().map(|p| p.id)
        } else {
            None
        };

        let list = uniform_list(
            list_id,
            item_count,
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                this.cover_window = (range.start, range.end);
                let active_vid = this.selected_track.as_ref().map(|t| t.video_id.clone());
                let mut items = Vec::with_capacity(range.len());

                for slot in range {
                    let Some(&idx) = tampil.get(slot) else {
                        continue;
                    };
                    let Some(trk) = this.tracks.get(idx) else {
                        continue;
                    };
                    let is_active = active_vid.as_deref() == Some(trk.video_id.as_str());
                    let playing = this.animations_enabled
                        && matches!(this.audio_snap.status, PlaybackStatus::Playing);
                    let is_resolving =
                        this.resolving_track_id.as_deref() == Some(trk.video_id.as_str());
                    // Grup hover per baris: overlay play muncul lewat `group_hover`
                    // (gaya murni GPUI), bukan state `Root` + `cx.notify()`.
                    let grup_baris = SharedString::from(format!("trk-row-{idx}"));
                    let is_fav = this.fav_ids.contains(&trk.video_id);
                    let is_offline = this.offline_snap.offline_ids.contains(&trk.video_id);
                    let is_unduh = this.offline_snap.downloading_ids.contains(&trk.video_id)
                        || this.offline_snap.queued_ids.contains(&trk.video_id);
                    let trk_fav = trk.clone();
                    let trk_menu = trk.clone();
                    let trk_rmenu = trk.clone();

                    items.push(
                        div()
                            .id(SharedString::from(format!("trk-{idx}-{}", trk.video_id)))
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &gpui::MouseDownEvent, _window, cx| {
                                    let pos = (f32::from(ev.position.x), f32::from(ev.position.y));
                                    this.open_track_menu_at(&trk_rmenu, playlist_id, pos, cx);
                                }),
                            )
                            .group(grup_baris.clone())
                            .w_full()
                            .h(px(48.0))
                            .relative()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .pl_3()
                            .pr_3()
                            .rounded(theme::r_micro())
                            .when(is_active || is_resolving, |el| el.bg(theme::accent_soft()))
                            .when(!is_active && !is_resolving, |el| {
                                el.hover(|s| s.bg(theme::panel_2()))
                            })
                            .when(is_active, |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .left(px(0.0))
                                        .top(px(8.0))
                                        .bottom(px(8.0))
                                        .w(px(2.5))
                                        .rounded(px(3.0))
                                        .bg(theme::accent()),
                                )
                            })
                            .child(
                                div()
                                    .id(SharedString::from(format!("trk-play-{idx}")))
                                    .cursor_pointer()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_3()
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        this.play_view_track(idx, cx);
                                    }))
                                    .child(
                                        div()
                                            .w(px(32.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_family(theme::font_mono())
                                                    .text_color(if is_active {
                                                        theme::accent_text()
                                                    } else {
                                                        theme::muted()
                                                    })
                                                    .child(if is_active {
                                                        anim::equalizer_bars(
                                                            this.anim_phase,
                                                            playing,
                                                            theme::accent(),
                                                        )
                                                        .into_any_element()
                                                    } else {
                                                        div()
                                                            .child(SharedString::from(format!(
                                                                "{:02}",
                                                                idx + 1
                                                            )))
                                                            .into_any_element()
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .relative()
                                            .flex_none()
                                            .child(covers::art(
                                                36.0,
                                                &trk.video_id,
                                                &trk.title,
                                                &this.covers,
                                            ))
                                            .child(
                                                div()
                                                    .absolute()
                                                    .top(px(8.0))
                                                    .left(px(8.0))
                                                    .size(px(20.0))
                                                    .rounded(theme::r_micro())
                                                    .bg(theme::accent())
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    // Selalu ada di tree; tampil saat baris
                                                    // di-hover (grup) atau sedang di-resolve.
                                                    .when(!is_resolving, |el| {
                                                        el.invisible()
                                                            .group_hover(grup_baris.clone(), |s| {
                                                                s.visible()
                                                            })
                                                    })
                                                    .child(assets::icon(
                                                        "play",
                                                        11.0,
                                                        theme::accent_ink(),
                                                    )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_family(theme::font_body())
                                                    .whitespace_nowrap()
                                                    .overflow_hidden()
                                                    .text_color(if is_active || is_resolving {
                                                        theme::accent_text()
                                                    } else {
                                                        theme::ink()
                                                    })
                                                    .child(SharedString::from(trk.title.clone())),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_family(theme::font_body())
                                                            .whitespace_nowrap()
                                                            .overflow_hidden()
                                                            .text_color(theme::muted())
                                                            .child(SharedString::from(
                                                                trk.artist.clone(),
                                                            )),
                                                    )
                                                    .when(is_offline && !is_unduh, |el| {
                                                        el.child(
                                                            assets::icon(
                                                                "offline",
                                                                11.0,
                                                                theme::accent_text(),
                                                            )
                                                            .flex_none(),
                                                        )
                                                    })
                                                    .when(is_unduh, |el| {
                                                        el.child(
                                                            assets::icon(
                                                                "download",
                                                                11.0,
                                                                theme::accent_text(),
                                                            )
                                                            .flex_none(),
                                                        )
                                                    }),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("trk-fav-{idx}")))
                                    .cursor_pointer()
                                    .flex_none()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(theme::r_micro())
                                    .hover(|s| s.bg(theme::panel_3()))
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        this.toggle_favorite(&trk_fav, cx)
                                    }))
                                    .child(assets::icon(
                                        if is_fav { "heart-filled" } else { "heart" },
                                        15.0,
                                        if is_fav {
                                            theme::heart()
                                        } else {
                                            theme::muted()
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("trk-more-{idx}")))
                                    .cursor_pointer()
                                    .flex_none()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(theme::r_micro())
                                    .hover(|s| s.bg(theme::panel_3()))
                                    .on_click(cx.listener(
                                        move |this, ev: &gpui::ClickEvent, _window, cx| {
                                            let pos = match ev {
                                                gpui::ClickEvent::Mouse(m) => (
                                                    f32::from(m.down.position.x),
                                                    f32::from(m.down.position.y),
                                                ),
                                                gpui::ClickEvent::Keyboard(_) => (24.0, 96.0),
                                            };
                                            this.open_track_menu_at(&trk_menu, playlist_id, pos, cx)
                                        },
                                    ))
                                    .child(assets::icon("more", 15.0, theme::muted())),
                            )
                            .child(
                                div()
                                    .w(px(56.0))
                                    .text_right()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .text_color(theme::muted())
                                    .child(SharedString::from(format_duration(trk.duration_ms))),
                            ),
                    );
                }
                items
            }),
        )
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .track_scroll(self.pl_scroll.clone());

        self.pl_scroll_model
            .atur_total(item_count, self.cover_window.0);

        container.child(
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify()))
                .child(list)
                .child(scrollbar::render(
                    &self.pl_scroll_model,
                    &self.pl_scroll,
                    cx,
                )),
        )
    }

    /// Tombol `CSV` di sidebar: langsung buka file picker native.
    fn pick_csv_file(&mut self, cx: &mut Context<Self>) {
        files::pick_csv(Arc::clone(&self.pick_queue));
        self.form_ok = true;
        self.form_status = Some("Pilih berkas CSV/JSON di jendela dialog...".into());
        cx.notify();
    }

    /// Semua hasil dialog file native mendarat di sini.
    fn handle_pick(&mut self, pick: files::PickResult, cx: &mut Context<Self>) {
        match pick {
            files::PickResult::Csv(Some(path)) => import_dialog::buka(self, path, cx),
            files::PickResult::Csv(None) => {}
            files::PickResult::Lrc(Some(path)) => self.impor_lrc_path(path, cx),
            files::PickResult::Lrc(None) => {}
            files::PickResult::SavedText(hasil) => match hasil {
                Ok(path) => self.show_toast(format!("Disimpan: {}", path.display()), ToastKind::Ok),
                Err(e) => self.show_toast(e, ToastKind::Danger),
            },
            files::PickResult::OpenedText { path, content } => {
                self.terapkan_backup(path, content, cx)
            }
            files::PickResult::StatsText { content } => match content {
                Ok(isi) => {
                    stats_view::impor(self, &isi);
                    cx.notify();
                }
                Err(e) => {
                    self.show_toast(e, ToastKind::Danger);
                    cx.notify();
                }
            },
            files::PickResult::Cover {
                playlist_id,
                name,
                error,
            } => match (name, error) {
                (Some(name), _) => self.terapkan_cover_playlist(playlist_id, name, cx),
                (None, Some(err)) => {
                    self.show_toast(format!("Cover gagal: {err}"), ToastKind::Danger);
                    cx.notify();
                }
                _ => {}
            },
            files::PickResult::Avatar(hasil) => match hasil {
                Ok(jpeg_bytes) => {
                    if let Err(e) = auth_sync::simpan_avatar_lokal(&jpeg_bytes) {
                        self.show_toast(format!("Gagal simpan avatar: {e}"), ToastKind::Danger);
                    } else {
                        let _ = db::set_setting(&self.state.db, "profil_avatar_pending_upload", "1");
                        let _ = db::set_setting(&self.state.db, "profil_avatar_reset_google", "0");
                        self.jadwalkan_auto_sync();
                        self.show_toast("Foto profil diperbarui", ToastKind::Ok);
                    }
                    cx.notify();
                }
                Err(err) => {
                    if !err.is_empty() {
                        self.show_toast(format!("Avatar gagal: {err}"), ToastKind::Danger);
                        cx.notify();
                    }
                }
            },
        }
    }

    /// Kembalikan foto profil ke foto bawaan akun Google.
    fn reset_avatar_google(&mut self, cx: &mut Context<Self>) {
        let _ = db::set_setting(&self.state.db, "profil_avatar_pending_upload", "0");
        let _ = db::set_setting(&self.state.db, "profil_avatar_reset_google", "1");
        let _ = db::set_setting(&self.state.db, "profil_avatar_cached_url", "");
        self.jadwalkan_auto_sync();
        self.show_toast("Foto profil direset ke Google", ToastKind::Info);
        cx.notify();
    }

    /// Pasang cover kustom hasil dialog pada playlist.
    fn terapkan_cover_playlist(&mut self, id: i64, name: String, cx: &mut Context<Self>) {
        let lama = self
            .load
            .playlists
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.cover_path.clone());

        if let Err(e) = db::playlist::update_details(
            &self.state.db,
            id,
            None,
            None,
            Some("custom"),
            Some(Some(&name)),
        ) {
            self.show_toast(format!("Gagal menyimpan cover: {e}"), ToastKind::Danger);
            cx.notify();
            return;
        }
        // Kosongkan cover_url lama agar sync berikutnya mengunggah cover baru ke Supabase Storage.
        let _ = db::playlist::set_cover_url(&self.state.db, id, None);
        if let (Some(old), Some(dir)) = (lama, kaset_core::paths::playlist_covers_dir()) {
            if old != name {
                kaset_core::playlist_cover::remove(&dir, &old);
            }
        }
        self.selesaikan_cover(id, cx);
        self.jadwalkan_auto_sync();
        self.show_toast("Cover playlist diperbarui", ToastKind::Ok);
    }

    /// Tombol `PILIH COVER` di modal edit: dialog gambar native.
    pub(crate) fn pick_playlist_cover(&mut self, id: i64, cx: &mut Context<Self>) {
        files::pick_cover(Arc::clone(&self.pick_queue), id);
        cx.notify();
    }

    /// Hapus cover kustom → kembali ke mosaik/generatif.
    pub(crate) fn hapus_cover_playlist(&mut self, id: i64, cx: &mut Context<Self>) {
        let lama = self
            .load
            .playlists
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.cover_path.clone());
        if let Err(e) =
            db::playlist::update_details(&self.state.db, id, None, None, Some("auto"), Some(None))
        {
            self.show_toast(format!("Gagal menghapus cover: {e}"), ToastKind::Danger);
            cx.notify();
            return;
        }
        if let (Some(old), Some(dir)) = (lama, kaset_core::paths::playlist_covers_dir()) {
            kaset_core::playlist_cover::remove(&dir, &old);
        }
        self.selesaikan_cover(id, cx);
        self.jadwalkan_auto_sync();
        self.show_toast("Cover dihapus", ToastKind::Info);
    }

    fn selesaikan_cover(&mut self, id: i64, cx: &mut Context<Self>) {
        self.load = muat_playlist(&self.state);
        self.saved_dirty = true;
        if self.view.is_playlist() && self.selected_playlist.as_ref().map(|p| p.id) == Some(id) {
            if let Some(row) = self.load.playlists.iter().find(|p| p.id == id).cloned() {
                self.selected_playlist = Some(row);
            }
        }
        cx.notify();
    }

    fn toggle_fullscreen_lyrics(&mut self, cx: &mut Context<Self>) {
        self.lyrics_fullscreen = !self.lyrics_fullscreen;
        self.lyrics_user_scrolled = false;
        if self.lyrics_fullscreen {
            if let (Some(i), lyrics::LyricsState::Ready(p)) =
                (self.lyrics_active, &self.lyrics_state)
            {
                if i < p.lines.len() {
                    self.gulir_ke_baris(true, i, false, cx);
                }
            }
            if let Some(t) = self.selected_track.clone() {
                if matches!(self.lyrics_state, lyrics::LyricsState::Idle) {
                    self.muat_lirik(&t, cx);
                }
            }
        }
        cx.notify();
    }
}

impl Root {
    // ===== Overlay =====
    fn close_overlay(&mut self, cx: &mut Context<Self>) {
        self.overlay = None;
        self.tahan_klik();
        cx.notify();
    }

    fn open_playlist_menu_at(&mut self, pl: &PlaylistRow, pos: (f32, f32), cx: &mut Context<Self>) {
        self.overlay = Some(Overlay::PlaylistMenu {
            id: pl.id,
            name: pl.name.clone(),
            pos: Some(pos),
        });
        cx.notify();
    }

    fn open_track_menu_at(
        &mut self,
        trk: &TrackRow,
        playlist_id: Option<i64>,
        pos: (f32, f32),
        cx: &mut Context<Self>,
    ) {
        self.overlay = Some(Overlay::TrackMenu {
            track: trk.clone(),
            playlist_id,
            pos: Some(pos),
        });
        cx.notify();
    }

    fn open_picker(&mut self, trk: TrackRow, window: &mut Window, cx: &mut Context<Self>) {
        let focus = cx.focus_handle();
        focus.focus(window);
        self.overlay = Some(Overlay::Picker {
            track: trk,
            new_name: String::new(),
            new_caret: text_input::Caret::default(),
            focus,
            creating: false,
        });
        cx.notify();
    }

    fn picker_start_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Overlay::Picker {
            creating,
            focus,
            new_caret,
            new_name,
            ..
        }) = &mut self.overlay
        {
            *creating = true;
            *new_caret = text_input::Caret::di_akhir(new_name);
            focus.focus(window);
        }
        cx.notify();
    }

    fn picker_key(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        use text_input::Aksi;
        let aksi = {
            let Some(Overlay::Picker {
                new_name,
                new_caret,
                creating,
                ..
            }) = &mut self.overlay
            else {
                return;
            };
            if !*creating {
                return;
            }
            text_input::kunci(new_name, new_caret, &ev.keystroke, 80)
        };
        match aksi {
            Aksi::Kirim => self.picker_create(cx),
            Aksi::Batal => self.close_overlay(cx),
            Aksi::Salin(t) | Aksi::Potong(t) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                cx.notify();
            }
            Aksi::Tempel => {
                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    if let Some(Overlay::Picker {
                        new_name,
                        new_caret,
                        ..
                    }) = &mut self.overlay
                    {
                        text_input::sisip(new_name, new_caret, t.trim(), 80);
                    }
                }
                cx.notify();
            }
            _ => cx.notify(),
        }
    }

    fn pick_playlist(&mut self, pid: i64, trk: &TrackRow, cx: &mut Context<Self>) {
        let track = trk.to_track();
        match db::playlist::add_track(&self.state.db, pid, &track) {
            Ok(()) => {
                self.load = muat_playlist(&self.state);
                self.saved_dirty = true;
                self.jadwalkan_auto_sync();
                if let Some(pl) = self.load.playlists.iter().find(|p| p.id == pid) {
                    self.show_toast(format!("Ditambahkan ke {}", pl.name), ToastKind::Ok);
                }
                self.close_overlay(cx);
            }
            Err(e) => {
                self.show_toast(format!("Gagal: {e}"), ToastKind::Danger);
                cx.notify();
            }
        }
    }

    fn picker_create(&mut self, cx: &mut Context<Self>) {
        let Some(Overlay::Picker {
            track, new_name, ..
        }) = &self.overlay
        else {
            return;
        };
        let name = new_name.trim().to_string();
        if name.is_empty() {
            self.show_toast("Nama playlist belum diisi", ToastKind::Danger);
            cx.notify();
            return;
        }
        let trk = track.clone();
        match db::playlist::create(&self.state.db, &name) {
            Ok(pl) => {
                let t = trk.to_track();
                if let Err(e) = db::playlist::add_track(&self.state.db, pl.id, &t) {
                    self.show_toast(format!("Gagal: {e}"), ToastKind::Danger);
                } else {
                    self.show_toast(format!("Dibuat & ditambahkan ke {name}"), ToastKind::Ok);
                }
                self.load = muat_playlist(&self.state);
                self.saved_dirty = true;
                self.jadwalkan_auto_sync();
                self.close_overlay(cx);
            }
            Err(e) => {
                self.show_toast(format!("Gagal membuat playlist: {e}"), ToastKind::Danger);
                cx.notify();
            }
        }
    }

    // ===== Edit playlist =====
    fn open_edit_playlist(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pl) = self.load.playlists.iter().find(|p| p.id == id) else {
            return;
        };
        let name = pl.name.clone();
        let desc = pl.description.clone().unwrap_or_default();
        let name_focus = cx.focus_handle();
        let desc_focus = cx.focus_handle();
        self.track_filter_open = false;
        self.pl_filter_open = false;
        name_focus.focus(window);
        self.overlay = Some(Overlay::EditPlaylist {
            id,
            name_caret: text_input::Caret::di_akhir(&name),
            desc_caret: text_input::Caret::di_akhir(&desc),
            name,
            desc,
            mode: pl.cover_mode.clone(),
            field: EditField::Name,
            name_focus,
            desc_focus,
        });
        cx.notify();
    }

    fn edit_focus(
        &mut self,
        field: EditField,
        handle: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        handle.focus(window);
        if let Some(Overlay::EditPlaylist { field: f, .. }) = &mut self.overlay {
            *f = field;
        }
        cx.notify();
    }

    fn edit_key(
        &mut self,
        field: EditField,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ev.keystroke.key == "tab" {
            if let Some(Overlay::EditPlaylist {
                field: active,
                name_focus,
                desc_focus,
                ..
            }) = &mut self.overlay
            {
                let next = match field {
                    EditField::Name => EditField::Desc,
                    EditField::Desc => EditField::Name,
                };
                *active = next;
                match next {
                    EditField::Name => name_focus.focus(window),
                    EditField::Desc => desc_focus.focus(window),
                }
                cx.notify();
            }
            return;
        }
        use text_input::Aksi;
        let aksi = {
            let Some(Overlay::EditPlaylist {
                name,
                desc,
                name_caret,
                desc_caret,
                ..
            }) = &mut self.overlay
            else {
                return;
            };
            match field {
                EditField::Name => text_input::kunci(name, name_caret, &ev.keystroke, 60),
                EditField::Desc => text_input::kunci(desc, desc_caret, &ev.keystroke, 180),
            }
        };
        match aksi {
            Aksi::Kirim => {
                if let Some(Overlay::EditPlaylist { id, .. }) = &self.overlay {
                    let id = *id;
                    self.save_edit_playlist(id, cx);
                }
            }
            Aksi::Batal => self.close_overlay(cx),
            Aksi::Salin(t) | Aksi::Potong(t) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                cx.notify();
            }
            Aksi::Tempel => {
                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    if let Some(Overlay::EditPlaylist {
                        name,
                        desc,
                        name_caret,
                        desc_caret,
                        ..
                    }) = &mut self.overlay
                    {
                        match field {
                            EditField::Name => {
                                text_input::sisip(name, name_caret, t.trim(), 60);
                            }
                            EditField::Desc => {
                                text_input::sisip(desc, desc_caret, t.trim(), 180);
                            }
                        }
                    }
                }
                cx.notify();
            }
            _ => cx.notify(),
        }
    }

    fn save_edit_playlist(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(Overlay::EditPlaylist { name, desc, .. }) = &self.overlay else {
            return;
        };
        if name.trim().is_empty() {
            self.show_toast("Nama playlist tidak boleh kosong", ToastKind::Danger);
            cx.notify();
            return;
        }
        let name = name.clone();
        let desc = desc.clone();
        match overlay::simpan_detail(self, id, &name, &desc) {
            Ok(()) => {
                self.load = muat_playlist(&self.state);
                self.saved_dirty = true;
                self.jadwalkan_auto_sync();
                if let Some(sel) = self.selected_playlist.as_mut() {
                    if sel.id == id {
                        sel.name = name.clone();
                        sel.description = if desc.trim().is_empty() {
                            None
                        } else {
                            Some(desc.clone())
                        };
                    }
                }
                self.show_toast("Playlist diperbarui", ToastKind::Ok);
                self.close_overlay(cx);
            }
            Err(e) => {
                self.show_toast(format!("Gagal menyimpan: {e}"), ToastKind::Danger);
                cx.notify();
            }
        }
    }

    fn open_confirm_delete(&mut self, id: i64, cx: &mut Context<Self>) {
        let name = self
            .load
            .playlists
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Playlist".into());
        self.overlay = Some(Overlay::ConfirmDelete { id, name });
        cx.notify();
    }

    fn delete_playlist(&mut self, id: i64, cx: &mut Context<Self>) {
        match db::playlist::delete(&self.state.db, id) {
            Ok(()) => {
                self.load = muat_playlist(&self.state);
                self.saved_dirty = true;
                self.jadwalkan_auto_sync();
                if self.selected_playlist.as_ref().map(|p| p.id) == Some(id) {
                    self.selected_playlist = None;
                    self.tracks.clear();
                    self.view = ActiveView::Standby;
                }
                self.show_toast("Playlist dihapus", ToastKind::Ok);
            }
            Err(e) => self.show_toast(format!("Gagal menghapus: {e}"), ToastKind::Danger),
        }
        self.close_overlay(cx);
    }

    // ===== Favorit & riwayat =====
    fn toggle_favorite(&mut self, trk: &TrackRow, cx: &mut Context<Self>) {
        self.saved_dirty = true;
        let track = trk.to_track();
        let hasil = if self.fav_ids.contains(&trk.video_id) {
            db::library::remove_favorite(&self.state.db, &trk.video_id)
                .map(|_| false)
                .map_err(|e| e.to_string())
        } else {
            db::library::add_favorite(&self.state.db, &track)
                .map(|_| true)
                .map_err(|e| e.to_string())
        };
        match hasil {
            Ok(now_fav) => {
                self.jadwalkan_auto_sync();
                if now_fav {
                    self.fav_ids.insert(trk.video_id.clone());
                    self.show_toast("Ditambahkan ke favorit", ToastKind::Ok);
                } else {
                    self.fav_ids.remove(&trk.video_id);
                    self.show_toast("Dihapus dari favorit", ToastKind::Info);
                }
                if self.view.is_favorites() {
                    self.load_collection(cx);
                } else {
                    cx.notify();
                }
            }
            Err(e) => {
                self.show_toast(format!("Gagal favorit: {e}"), ToastKind::Danger);
                cx.notify();
            }
        }
    }

    fn open_collection(&mut self, view: ActiveView, cx: &mut Context<Self>) {
        self.set_view(view, cx);
    }

    fn load_collection(&mut self, cx: &mut Context<Self>) {
        self.tracks_error = None;
        let items = match self.view {
            ActiveView::Playlist(id) => {
                db::playlist::tracks(&self.state.db, id).map_err(|e| e.to_string())
            }
            ActiveView::Favorites => {
                db::library::list_favorites(&self.state.db).map_err(|e| e.to_string())
            }
            ActiveView::History => {
                db::library::list_history(&self.state.db, 200).map_err(|e| e.to_string())
            }
            ActiveView::Offline => Ok(self
                .offline_snap
                .tracks
                .iter()
                .map(|o| Track {
                    video_id: o.video_id.clone(),
                    title: o.title.clone(),
                    artist: o.artist.clone(),
                    album: (!o.album.is_empty()).then(|| o.album.clone()),
                    duration_ms: (o.duration_secs > 0).then_some((o.duration_secs * 1000) as u64),
                    cover_key: Track::cover_key_for(&o.video_id),
                })
                .collect()),
            ActiveView::Home
            | ActiveView::Settings
            | ActiveView::Stats
            | ActiveView::Kaset
            | ActiveView::Standby => Ok(Vec::new()),
        };
        match items {
            Ok(v) => {
                self.tracks = v.iter().map(TrackRow::from_track).collect();
                self.tracks_rev += 1;
            }
            Err(e) => {
                self.tracks.clear();
                self.tracks_rev += 1;
                self.tracks_error = Some(e);
            }
        }
        self.fav_ids = db::library::list_favorites(&self.state.db)
            .map(|v| v.into_iter().map(|t| t.video_id).collect())
            .unwrap_or_default();
        cx.notify();
    }

    fn clear_history(&mut self, cx: &mut Context<Self>) {
        let sesi = self.auth.session.clone();
        match db::library::clear_history_dan_stats(&self.state.db) {
            Ok((n, _)) => {
                self.show_toast(format!("{n} riwayat dihapus"), ToastKind::Ok);
                self.home_recent.clear();
                if self.view.is_history() {
                    self.load_collection(cx);
                }
                // Lokal sudah bersih; cloud menyusul supaya sync berikutnya
                // tidak memulihkan riwayat. Hasilnya dipantau `poll_auth`.
                if let Some(sesi) = sesi {
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.hapus_riwayat_rx = Some(rx);
                    auth_sync::mulai_hapus_riwayat_cloud(sesi, tx);
                }
            }
            Err(e) => self.show_toast(format!("Gagal: {e}"), ToastKind::Danger),
        }
        self.close_overlay(cx);
    }

    // ===== Aksi baris lagu =====
    fn remove_track_from_playlist(&mut self, pid: i64, trk: &TrackRow, cx: &mut Context<Self>) {
        match db::playlist::remove_track(&self.state.db, pid, &trk.video_id) {
            Ok(_) => {
                self.load = muat_playlist(&self.state);
                self.saved_dirty = true;
                self.jadwalkan_auto_sync();
                self.load_collection(cx);
                self.show_toast("Lagu dihapus dari playlist", ToastKind::Ok);
            }
            Err(e) => {
                self.show_toast(format!("Gagal: {e}"), ToastKind::Danger);
                cx.notify();
            }
        }
    }

    /// Indeks `tracks` dalam urutan tampilan aktif: filter teks lalu sort.
    ///
    /// Hasil di-cache; tick animasi 30 fps hanya meng-clone `Rc`, tidak
    /// menjalankan ulang lowercase+sort untuk 479 baris.
    fn track_indices(&self) -> Rc<Vec<usize>> {
        if let Some(c) = self.track_index_cache.borrow().as_ref() {
            if c.filter == self.track_filter
                && c.sort == self.track_sort
                && c.desc == self.track_sort_desc
                && c.rev == self.tracks_rev
                && c.len == self.tracks.len()
            {
                return Rc::clone(&c.ids);
            }
        }

        let filter = self.track_filter.to_lowercase();
        let mut out: Vec<usize> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                filter.is_empty()
                    || t.title.to_lowercase().contains(&filter)
                    || t.artist.to_lowercase().contains(&filter)
            })
            .map(|(i, _)| i)
            .collect();
        self.urutkan_indeks(&mut out);

        let ids = Rc::new(out);
        *self.track_index_cache.borrow_mut() = Some(TrackIndexCache {
            filter: self.track_filter.clone(),
            sort: self.track_sort,
            desc: self.track_sort_desc,
            rev: self.tracks_rev,
            len: self.tracks.len(),
            ids: Rc::clone(&ids),
        });
        ids
    }

    /// Urutkan indeks sesuai `track_sort` aktif (tanpa filter teks).
    fn urutkan_indeks(&self, out: &mut [usize]) {
        match self.track_sort {
            TrackSort::Original => {}
            TrackSort::Title => out.sort_by(|&a, &b| {
                self.tracks[a]
                    .title
                    .to_lowercase()
                    .cmp(&self.tracks[b].title.to_lowercase())
            }),
            TrackSort::Artist => out.sort_by(|&a, &b| {
                let aa = self.tracks[a].artist.to_lowercase();
                let bb = self.tracks[b].artist.to_lowercase();
                aa.cmp(&bb).then_with(|| {
                    self.tracks[a]
                        .title
                        .to_lowercase()
                        .cmp(&self.tracks[b].title.to_lowercase())
                })
            }),
            TrackSort::Duration => out.sort_by_key(|&i| self.tracks[i].duration_ms.unwrap_or(0)),
        }
        if self.track_sort_desc && self.track_sort != TrackSort::Original {
            out.reverse();
        }
    }

    /// Urutan penuh playlist (sort saja, TANPA filter teks) — sumber antrean.
    ///
    /// Memutar dari hasil filter tidak boleh memangkas antrean jadi beberapa
    /// lagu saja: seluruh isi playlist tetap ikut, mulai dari baris yang diklik.
    fn full_sorted_indices(&self) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.tracks.len()).collect();
        self.urutkan_indeks(&mut out);
        out
    }

    fn set_track_sort(&mut self, sort: TrackSort, cx: &mut Context<Self>) {
        if self.track_sort == sort {
            self.track_sort_desc = !self.track_sort_desc;
        } else {
            self.track_sort = sort;
            self.track_sort_desc = false;
        }
        self.simpan_sort_lagu();
        cx.notify();
    }

    fn render_sort_menu(&self, cx: &mut Context<Self>) -> Div {
        let opsi = [
            ("sort-menu-asli", "Urutan Asli", TrackSort::Original),
            ("sort-menu-judul", "Judul (A–Z)", TrackSort::Title),
            ("sort-menu-artis", "Artis (A–Z)", TrackSort::Artist),
            ("sort-menu-durasi", "Durasi", TrackSort::Duration),
        ];
        let mut menu = div()
            .p_1()
            .flex()
            .flex_col()
            .gap_1()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .bg(theme::panel())
            .border_1()
            .border_color(theme::accent())
            .shadow_lg();
        for (id, label, sort) in opsi {
            menu = menu.child(sort_chip_menu(id, label, self.track_sort == sort, sort, cx));
        }
        menu.child(
            div()
                .flex()
                .flex_row()
                .gap_1()
                .p_1()
                .child(
                    div()
                        .id("sort-asc")
                        .flex_1()
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap_1()
                        .py_1()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .when(!self.track_sort_desc, |el| {
                            el.bg(theme::accent()).text_color(theme::accent_ink())
                        })
                        .when(self.track_sort_desc, |el| {
                            el.text_color(theme::muted())
                                .hover(|s| s.bg(theme::panel_2()))
                        })
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.track_sort_desc = false;
                            this.simpan_sort_lagu();
                            cx.notify();
                        }))
                        .child("Naik")
                        .child(assets::icon(
                            "arrow-up",
                            11.0,
                            if !self.track_sort_desc {
                                theme::accent_ink()
                            } else {
                                theme::muted()
                            },
                        )),
                )
                .child(
                    div()
                        .id("sort-desc")
                        .flex_1()
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap_1()
                        .py_1()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .when(self.track_sort_desc, |el| {
                            el.bg(theme::accent()).text_color(theme::accent_ink())
                        })
                        .when(!self.track_sort_desc, |el| {
                            el.text_color(theme::muted())
                                .hover(|s| s.bg(theme::panel_2()))
                        })
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.track_sort_desc = true;
                            this.simpan_sort_lagu();
                            cx.notify();
                        }))
                        .child("Turun")
                        .child(assets::icon(
                            "arrow-down",
                            11.0,
                            if self.track_sort_desc {
                                theme::accent_ink()
                            } else {
                                theme::muted()
                            },
                        )),
                ),
        )
    }

    /// Putar satu baris daftar playlist/favorit berdasarkan indeks aslinya.
    /// Antrean SELALU dibangun dari urutan penuh playlist — filter teks hanya
    /// memengaruhi tampilan, bukan isi antrean.
    fn play_view_track(&mut self, idx: usize, cx: &mut Context<Self>) {
        if self.klik_diblokir() {
            return;
        }
        let order = self.full_sorted_indices();
        self.play_order(order, idx, cx);
    }

    /// Pasang antrean dari `order` (indeks asli `tracks`) lalu mulai dari `idx`.
    fn play_order(&mut self, order: Vec<usize>, idx: usize, cx: &mut Context<Self>) {
        let Some(trk) = self.tracks.get(idx).cloned() else {
            return;
        };
        let pos = order.iter().position(|&i| i == idx).unwrap_or(0);
        self.playing_source = match self.view {
            ActiveView::Playlist(id) => Some(id),
            _ => None,
        };
        let tracks: Vec<Track> = order.iter().map(|&i| self.tracks[i].to_track()).collect();
        self.state.with_queue(|q| q.replace(tracks, pos));
        let snap = self.state.queue_snapshot();
        if let Err(e) = db::queue::save(&self.state.db, &snap) {
            tracing::warn!(error = %e, "gagal menyimpan antrean");
        }
        self.start_playback(trk, cx);
    }
}

fn sort_chip_menu(
    id: &'static str,
    label: &'static str,
    active: bool,
    sort: TrackSort,
    cx: &mut Context<Root>,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .occlude()
        .w_full()
        .px_3()
        .py_2()
        .text_xs()
        .font_family(theme::font_mono())
        .when(active, |el| {
            el.bg(theme::accent()).text_color(theme::accent_ink())
        })
        .when(!active, |el| {
            el.text_color(theme::muted())
                .hover(|s| s.bg(theme::panel_2()).text_color(theme::ink()))
        })
        .on_click(cx.listener(move |this, _, _w, cx| {
            cx.stop_propagation();
            this.set_track_sort(sort, cx);
            this.sort_menu_open = false;
            this.tahan_klik();
            cx.notify();
        }))
        .child(label)
}

/// Latar grid taktis dengan *soft top-fade*: garis hanya di 260 px atas dan
/// memudar lewat gradien warna `bg`, bukan garis yang menabrak teks.
fn latar_grid(aktif: bool) -> Div {
    let mut g = div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .w_full()
        .h(px(260.0))
        .overflow_hidden();
    if !aktif {
        return g;
    }
    const LANGKAH: f32 = 28.0;
    let warna = theme::grid_line();

    let mut i = 0;
    while i as f32 * LANGKAH <= 260.0 {
        g = g.child(
            div()
                .absolute()
                .top(px(i as f32 * LANGKAH))
                .left(px(0.0))
                .w_full()
                .h(px(1.0))
                .bg(warna),
        );
        i += 1;
    }
    let mut j = 0;
    while j as f32 * LANGKAH <= 2400.0 {
        g = g.child(
            div()
                .absolute()
                .left(px(j as f32 * LANGKAH))
                .top(px(0.0))
                .w(px(1.0))
                .h_full()
                .bg(warna),
        );
        j += 1;
    }

    // Fade ke warna latar: transparan di atas, solid di bawah 260 px.
    let mut pudar = theme::bg();
    pudar.a = 0.0;
    g.child(
        div()
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .w_full()
            .h_full()
            .bg(gpui::linear_gradient(
                180.0,
                gpui::linear_color_stop(pudar, 0.0),
                gpui::linear_color_stop(theme::bg(), 1.0),
            )),
    )
}

/// Jalankan cek rilis di runtime tanpa memblokir render.
fn mulai_cek_rilis(
    rt: &Arc<tokio::runtime::Runtime>,
    versi: &str,
) -> std::sync::mpsc::Receiver<UpdateEvent> {
    let (tx, rx) = std::sync::mpsc::channel();
    let versi = versi.to_string();
    rt.spawn(async move {
        let hasil = kaset_core::pembaruan_rilis::cek_rilis_terbaru(
            &versi,
            kaset_core::pembaruan_rilis::Platform::Windows,
        )
        .await
        .map_err(|e| e.to_string());
        let _ = tx.send(UpdateEvent::Cek(Box::new(hasil)));
    });
    rx
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.root_focused {
            self.root_focus.focus(window);
            self.root_focused = true;
        }

        let mut root = div()
            .id("root")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::bg())
            .text_color(theme::ink())
            .track_focus(&self.root_focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                let ks = &ev.keystroke;

                if ks.key == "f11" || (ks.modifiers.alt && ks.key == "enter") {
                    window.toggle_fullscreen();
                    return;
                }

                if this.lyrics_fullscreen {
                    match ks.key.as_str() {
                        "escape" => {
                            this.toggle_fullscreen_lyrics(cx);
                            return;
                        }
                        "space" => {
                            this.toggle_pause(cx);
                            return;
                        }
                        _ => {}
                    }
                }

                if this.mix.is_some() {
                    use text_input::Aksi;
                    let mut nama = this
                        .mix
                        .as_ref()
                        .map(|m| m.nama.clone())
                        .unwrap_or_default();
                    let aksi = text_input::kunci(&mut nama, &mut this.mix_caret, ks, 80);
                    match aksi {
                        Aksi::Batal => {
                            this.mix_close(cx);
                            return;
                        }
                        Aksi::Kirim => {
                            if let Some(m) = this.mix.as_mut() {
                                m.nama = nama;
                            }
                            mix_dialog::buat(this, cx);
                            return;
                        }
                        Aksi::Salin(t) | Aksi::Potong(t) => {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                        }
                        Aksi::Tempel => {
                            if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                                text_input::sisip(&mut nama, &mut this.mix_caret, t.trim(), 80);
                            }
                        }
                        _ => {}
                    }
                    if let Some(m) = this.mix.as_mut() {
                        m.nama = nama;
                    }
                    cx.notify();
                    return;
                }

                if this.otp.is_some() {
                    otp_dialog::ketik(this, ks, cx);
                    return;
                }

                if this.import.is_some() {
                    if ks.key == "escape" {
                        this.import_close(cx);
                    }
                    return;
                }

                if this.sleep_menu_open {
                    if ks.key == "escape" {
                        this.sleep_menu_open = false;
                        cx.notify();
                    }
                    return;
                }

                // Overlay aktif: Esc menutup, tombol lain ditangani input overlay.
                if this.overlay.is_some() {
                    if ks.key == "escape" {
                        this.close_overlay(cx);
                    }
                    return;
                }

                let typing = this.search_focus.is_focused(window)
                    || this.form_focus.is_focused(window)
                    || this.lyrics_search_focus.is_focused(window)
                    || this.import_focus.is_focused(window)
                    || this.track_filter_focus.is_focused(window);

                if !typing && this.track_filter_open {
                    use text_input::Aksi;
                    match text_input::kunci(
                        &mut this.track_filter,
                        &mut this.track_filter_caret,
                        ks,
                        120,
                    ) {
                        Aksi::Batal => {
                            this.track_filter_open = false;
                            this.track_filter.clear();
                            this.track_filter_caret = text_input::Caret::default();
                        }
                        Aksi::Salin(t) | Aksi::Potong(t) => {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                        }
                        Aksi::Tempel => {
                            if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                                text_input::sisip(
                                    &mut this.track_filter,
                                    &mut this.track_filter_caret,
                                    t.trim(),
                                    120,
                                );
                            }
                        }
                        _ => {}
                    }
                    cx.notify();
                    return;
                }

                if !typing && this.pl_filter_open {
                    use text_input::Aksi;
                    match text_input::kunci(&mut this.pl_filter, &mut this.pl_filter_caret, ks, 120)
                    {
                        Aksi::Batal => {
                            this.pl_filter_open = false;
                            this.pl_filter.clear();
                            this.pl_filter_caret = text_input::Caret::default();
                        }
                        Aksi::Salin(t) | Aksi::Potong(t) => {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                        }
                        Aksi::Tempel => {
                            if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                                text_input::sisip(
                                    &mut this.pl_filter,
                                    &mut this.pl_filter_caret,
                                    t.trim(),
                                    120,
                                );
                            }
                        }
                        _ => {}
                    }
                    cx.notify();
                    return;
                }

                if ks.modifiers.control && ks.key == "q" {
                    this.toggle_queue_panel(cx);
                    return;
                }
                if ks.modifiers.control && ks.key == "k" {
                    this.search_force_closed = false;
                    this.search_state = SearchState::Idle;
                    this.search_focus.focus(window);
                    cx.notify();
                    return;
                }
                if ks.modifiers.control && ks.key == "l" {
                    this.toggle_lyrics(cx);
                    return;
                }
                if ks.key == "escape"
                    && (this.profile_menu || this.create_menu || this.sort_menu_open)
                {
                    this.profile_menu = false;
                    this.create_menu = false;
                    this.sort_menu_open = false;
                    cx.notify();
                    return;
                }
                if ks.key == "escape" && this.lyrics_fullscreen {
                    this.toggle_fullscreen_lyrics(cx);
                    return;
                }
                if ks.key == "escape" && this.lyrics_open {
                    this.tutup_lirik_lebar(cx);
                    return;
                }
                if ks.key == "escape" && this.view == ActiveView::Kaset {
                    this.tutup_kaset(cx);
                    return;
                }
                if ks.key == "escape" {
                    if this.form_mode != SidebarForm::None {
                        this.form_mode = SidebarForm::None;
                        this.form_input.clear();
                    } else if !this.search_query.is_empty() {
                        this.search_query.clear();
                        this.search_state = SearchState::Idle;
                        this.search_note = None;
                    } else if window.is_fullscreen() {
                        window.toggle_fullscreen();
                        return;
                    } else {
                        this.search_query.clear();
                        this.search_state = SearchState::Idle;
                        this.search_note = None;
                    }
                    this.root_focus.focus(window);
                    cx.notify();
                    return;
                }
                if ks.modifiers.control && ks.key == "f" {
                    if !typing
                        && matches!(this.view, ActiveView::Playlist(_) | ActiveView::Favorites)
                    {
                        this.track_filter_open = true;
                        this.track_filter_focus.focus(window);
                        this.track_filter_caret.koreksi(&this.track_filter);
                        cx.notify();
                    }
                    return;
                }
                if ks.modifiers.shift && ks.key == "left" {
                    if !typing {
                        this.play_prev(cx);
                    }
                    return;
                }
                if ks.modifiers.shift && ks.key == "right" {
                    if !typing {
                        this.play_next(cx);
                    }
                    return;
                }
                if typing || ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
                    return;
                }
                // Hint shortcut ini juga tampil di tooltip player bar
                // (`player_bar.rs`) — ubah keduanya bersamaan.
                match ks.key.as_str() {
                    "space" => this.toggle_pause(cx),
                    "left" => this.seek_delta(-5000, cx),
                    "right" => this.seek_delta(5000, cx),
                    "up" => this.nudge_volume(0.05, cx),
                    "down" => this.nudge_volume(-0.05, cx),
                    "m" => this.toggle_mute(cx),
                    "s" => this.toggle_shuffle(cx),
                    "r" => this.cycle_repeat(cx),
                    "l" => this.toggle_lyrics(cx),
                    "q" => this.toggle_queue_panel(cx),
                    _ => {}
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &gpui::MouseDownEvent, window, cx| {
                    // Lepas fokus input aktif saat klik di luar elemen input.
                    if this.search_focus.is_focused(window) {
                        let bar = this.search_bounds.get();
                        let drop = this.search_drop_bounds.get();
                        if !bar.contains(&ev.position) && !drop.contains(&ev.position) {
                            this.search_force_closed = true;
                            this.root_focus.focus(window);
                            cx.notify();
                        }
                    }
                    if this.form_focus.is_focused(window)
                        || this.lyrics_search_focus.is_focused(window)
                        || this.track_filter_focus.is_focused(window)
                    {
                        this.root_focus.focus(window);
                        cx.notify();
                    }
                    if this.track_filter_open || this.pl_filter_open {
                        this.track_filter_open = false;
                        this.pl_filter_open = false;
                        cx.notify();
                    }
                    // Seret scrollbar taktis daftar lagu.
                    if this.pl_scroll_model.aktif() {
                        this.pl_scroll_model
                            .seret(&this.pl_scroll, f32::from(ev.position.y));
                        cx.notify();
                    }
                    // Seret scrollbar lirik (inline / layar penuh).
                    if this.seret_scrollbar_lirik(f32::from(ev.position.y)) {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &gpui::MouseMoveEvent, _w, cx| {
                if ev.pressed_button != Some(MouseButton::Left) {
                    let was_resizing = this.sidebar_resizing;
                    let any_active = was_resizing
                        || this.pl_scroll_model.aktif()
                        || this.queue_scroll_model.aktif()
                        || this.lirik_scroll_model.aktif()
                        || this.lirik_fs_scroll_model.aktif();
                    this.sidebar_resizing = false;
                    this.pl_scroll_model.lepas();
                    this.queue_scroll_model.lepas();
                    this.lirik_scroll_model.lepas();
                    this.lirik_fs_scroll_model.lepas();
                    if was_resizing {
                        this.simpan_sidebar_width();
                    }
                    if any_active {
                        cx.notify();
                        return;
                    }
                }
                if this.sidebar_resizing {
                    let baru = clamp_sidebar_width(f32::from(ev.position.x));
                    if (baru - this.sidebar_width).abs() > 0.25 {
                        this.sidebar_width = baru;
                        cx.notify();
                    }
                    return;
                }
                if this.pl_scroll_model.aktif() {
                    this.pl_scroll_model
                        .seret(&this.pl_scroll, f32::from(ev.position.y));
                    cx.notify();
                    return;
                }
                if this.queue_scroll_model.aktif() {
                    this.queue_scroll_model
                        .seret(&this.queue_scroll, f32::from(ev.position.y));
                    cx.notify();
                    return;
                }
                if this.seret_scrollbar_lirik(f32::from(ev.position.y)) {
                    cx.notify();
                    return;
                }
                if this.vol_drag {
                    let f = player_bar::frac_di(this.vol_bounds.get(), ev.position) as f32;
                    this.audio.set_volume(f);
                    this.audio_snap = this.audio.snapshot();
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _w, cx| {
                    this.vol_drag = false;
                    if this.sidebar_resizing {
                        this.sidebar_resizing = false;
                        this.simpan_sidebar_width();
                    }
                    this.pl_scroll_model.lepas();
                    this.queue_scroll_model.lepas();
                    this.lirik_scroll_model.lepas();
                    this.lirik_fs_scroll_model.lepas();
                    player_bar::selesaikan_seek(this, cx);
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _w, cx| {
                    this.vol_drag = false;
                    if this.sidebar_resizing {
                        this.sidebar_resizing = false;
                        this.simpan_sidebar_width();
                    }
                    this.pl_scroll_model.lepas();
                    this.queue_scroll_model.lepas();
                    this.lirik_scroll_model.lepas();
                    this.lirik_fs_scroll_model.lepas();
                    player_bar::selesaikan_seek(this, cx);
                    cx.notify();
                }),
            )
            .child(latar_grid(self.grid_bg))
            .child(top_bar::render(self, window, cx))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .min_h(px(0.0))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &gpui::MouseDownEvent, window, cx| {
                            let b = this.search_bounds.get();
                            if this.search_focus.is_focused(window) && !b.contains(&ev.position) {
                                this.root_focus.focus(window);
                                cx.notify();
                            }
                        }),
                    )
                    .child(if self.lyrics_open {
                        div().into_any_element()
                    } else {
                        self.render_sidebar(window, cx).into_any_element()
                    })
                    .child(if self.lyrics_open {
                        div().into_any_element()
                    } else {
                        let menyala = self.sidebar_resizing || self.sidebar_handle_hover;
                        div()
                            .id("sidebar-resize-handle")
                            .w(px(6.0))
                            .h_full()
                            .flex_shrink_0()
                            .cursor_col_resize()
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_hover(cx.listener(|this, hovered: &bool, _w, cx| {
                                if this.sidebar_handle_hover != *hovered {
                                    this.sidebar_handle_hover = *hovered;
                                    cx.notify();
                                }
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, ev: &gpui::MouseDownEvent, _w, cx| {
                                    cx.stop_propagation();
                                    if ev.click_count >= 2 {
                                        this.sidebar_width = SIDEBAR_DEFAULT_WIDTH;
                                        this.sidebar_resizing = false;
                                        this.simpan_sidebar_width();
                                    } else {
                                        this.sidebar_resizing = true;
                                    }
                                    cx.notify();
                                }),
                            )
                            .child(
                                div()
                                    .w(px(if menyala { 2.0 } else { 1.0 }))
                                    .h_full()
                                    .bg(if menyala {
                                        theme::accent()
                                    } else {
                                        theme::line()
                                    }),
                            )
                            .into_any_element()
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .px_4()
                            .pt_3()
                            .pb_2()
                            .gap_3()
                            .child(anim::enter(
                                div()
                                    .w_full()
                                    .flex_1()
                                    .min_h(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .child(if self.lyrics_open {
                                        anim::enter(
                                            div()
                                                .w_full()
                                                .h_full()
                                                .flex()
                                                .flex_col()
                                                .child(lyrics_view::render(self, window, cx)),
                                            SharedString::from("lyrics-wide"),
                                            self.animations_enabled,
                                            anim::TRANSITION_MS,
                                            4.0,
                                        )
                                    } else if self.view == ActiveView::Home
                                        && matches!(self.search_state, SearchState::Idle)
                                    {
                                        home_view::render(self, cx).into_any_element()
                                    } else if self.view == ActiveView::Kaset {
                                        kaset_mode::render(self, cx).into_any_element()
                                    } else if self.view == ActiveView::Stats {
                                        stats_view::render(self, cx).into_any_element()
                                    } else if self.view == ActiveView::Settings {
                                        settings_view::render(self, cx).into_any_element()
                                    } else if matches!(self.search_state, SearchState::Idle) {
                                        self.render_library(window, cx).into_any_element()
                                    } else {
                                        div()
                                            .id("search-results-scroll")
                                            .flex_1()
                                            .min_h(px(0.0))
                                            .overflow_y_scroll()
                                            .child(self.render_search_results(cx))
                                            .into_any_element()
                                    }),
                                SharedString::from(self.view_key()),
                                self.animations_enabled,
                                160,
                                6.0,
                            )),
                    )
                    .when(self.panel_open, |el| {
                        el.child(right_panel::render(self, window, cx))
                    }),
            )
            .child(player_bar::render(self, cx));

        // Layer popover teratas: backdrop hanya untuk menu. Dropdown cari tidak
        // memakai backdrop supaya klik di mana pun tetap sampai ke targetnya
        // (fokus search dilepas oleh handler root `on_mouse_down`).
        let menu_open = self.profile_menu || self.create_menu || self.sort_menu_open;
        let drop = search_dropdown::render(self, window, cx);
        if menu_open || drop.is_some() {
            let mut layer = div()
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .w_full()
                .h_full();
            if menu_open {
                layer = layer.child(
                    div()
                        .id("popover-backdrop")
                        .absolute()
                        .top(px(0.0))
                        .left(px(0.0))
                        .w_full()
                        .h_full()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, _w, cx| {
                            cx.stop_propagation();
                            this.profile_menu = false;
                            this.create_menu = false;
                            this.sort_menu_open = false;
                            this.tahan_klik();
                            cx.notify();
                        })),
                );
            }
            if self.profile_menu {
                layer = layer.child(
                    div()
                        .id("profile-popover")
                        .absolute()
                        .top(px(54.0))
                        .left(px(12.0))
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                        .child(top_bar::profile_menu(self, cx)),
                );
            }
            if self.create_menu {
                layer = layer.child(
                    div()
                        .id("create-popover")
                        .absolute()
                        .top(px(150.0))
                        .left(px(16.0))
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                        .child(top_bar::menu_buat(self, cx)),
                );
            }
            if let Some(drop) = drop {
                let b = self.search_bounds.get();
                let slot = self.search_drop_bounds.clone();
                layer = layer.child(
                    div()
                        .on_children_prepainted(move |bb, _w, _cx| {
                            if let Some(first) = bb.first() {
                                slot.set(*first);
                            }
                        })
                        .id("search-popover")
                        .absolute()
                        .top(b.origin.y + b.size.height + px(6.0))
                        .left(b.origin.x)
                        .w(b.size.width)
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                        .child(drop),
                );
            } else {
                self.search_drop_bounds.set(gpui::Bounds::default());
            }
            if self.sort_menu_open {
                let b = self.sort_bounds.get();
                layer = layer.child(
                    div()
                        .id("sort-popover")
                        .absolute()
                        .top(b.origin.y + b.size.height + px(6.0))
                        .left(b.origin.x)
                        .w(px(220.0))
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                        .child(self.render_sort_menu(cx)),
                );
            }
            root = root.child(deferred(layer).with_priority(10));
        }

        if self.lyrics_fullscreen {
            root = root.child(
                deferred(
                    div()
                        .id("lyrics-fs-layer")
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .occlude()
                        .child(anim::enter(
                            lyrics_fullscreen::render(self, cx),
                            SharedString::from("lyrics-fs"),
                            self.animations_enabled,
                            anim::TRANSITION_MS,
                            4.0,
                        )),
                )
                .with_priority(30),
            );
        }

        if self.otp.is_some() {
            root = root.child(deferred(otp_dialog::render(self, cx)).with_priority(26));
        }

        if self.mix.is_some() {
            root = root.child(deferred(mix_dialog::render(self, cx)).with_priority(25));
        }

        if self.import.is_some() {
            root = root.child(deferred(import_dialog::render(self, cx)).with_priority(25));
        }

        if self.sleep_menu_open {
            root = root.child(
                deferred(
                    div()
                        .id("sleep-popover")
                        .absolute()
                        .bottom(px(104.0))
                        .right(px(16.0))
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                        .child(self.render_sleep_menu(cx)),
                )
                .with_priority(15),
            );
        }

        if self.overlay.is_some() {
            root = root.child(deferred(overlay::render(self, window, cx)).with_priority(20));
        }

        if let Some(t) = &self.toast {
            let color = match t.kind {
                ToastKind::Ok => theme::ok(),
                ToastKind::Danger => theme::danger(),
                ToastKind::Info => theme::accent(),
            };
            let sisa = (1.0 - t.at.elapsed().as_millis() as f32 / 3000.0).clamp(0.0, 1.0);
            let kartu = ui::toast(&t.message, color).relative().child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .h(px(2.0))
                    .w(gpui::relative(sisa))
                    .bg(color),
            );
            root = root.child(div().absolute().bottom(px(12.0)).right(px(12.0)).child(
                anim::enter(
                    kartu,
                    SharedString::from("toast-in"),
                    self.animations_enabled,
                    anim::MODAL_MS,
                    8.0,
                ),
            ));
        }

        root
    }
}

/// Cocokkan lagu hasil CSV ke katalog YouTube lalu simpan ke playlist.
///
/// Dipakai UI sidebar dan `--import-csv` di CLI supaya dua jalur itu tidak
/// pernah berbeda perilaku. Playlist dengan nama sama digabung, bukan diduplikasi.
async fn jalankan_impor_csv(
    state: &Arc<AppState>,
    nama: &str,
    lagu: &[import::LaguImport],
    progress: Option<Arc<Mutex<(usize, usize)>>>,
) -> FormOutcome {
    let mut dipilih: Vec<Track> = Vec::new();
    let mut review = 0usize;
    let mut tidak = 0usize;
    let total = lagu.len();

    for (i, l) in lagu.iter().enumerate() {
        let kueri = format!("{} {}", l.judul, l.artis);
        let kueri: String = kueri.chars().take(120).collect();
        let hasil = tokio::time::timeout(
            std::time::Duration::from_secs(15),
            state.catalog().search(&kueri),
        )
        .await
        .ok()
        .and_then(|r| r.ok());

        let kandidat: Vec<Kandidat> = hasil
            .as_ref()
            .map(|r| {
                r.tracks
                    .iter()
                    .take(8)
                    .map(|t| Kandidat {
                        video_id: t.video_id.clone(),
                        judul: t.title.clone(),
                        artis: t.artist.clone(),
                        durasi_ms: t.duration_ms.map(|d| d as i64),
                    })
                    .collect()
            })
            .unwrap_or_default();

        match pilih_terbaik(&l.judul, &l.artis, &l.artis_lengkap, l.durasi_ms, &kandidat) {
            Some((k, p)) if p.keputusan == Keputusan::Otomatis => {
                dipilih.push(Track {
                    cover_key: Track::cover_key_for(&k.video_id),
                    video_id: k.video_id,
                    title: k.judul,
                    artist: k.artis,
                    album: l.album.clone(),
                    duration_ms: k.durasi_ms.map(|d| d.max(0) as u64),
                });
            }
            Some((_, p)) if p.keputusan == Keputusan::Review => review += 1,
            _ => tidak += 1,
        }

        if (i + 1) % 5 == 0 || i + 1 == total {
            if let Some(p) = &progress {
                if let Ok(mut p) = p.lock() {
                    *p = (i + 1, total);
                }
            }
        }
    }

    if dipilih.is_empty() {
        return FormOutcome {
            ok: false,
            message: format!(
                "Tidak ada lagu yang cocok otomatis ({} perlu review, {} tidak ditemukan).",
                review, tidak
            ),
            playlist_id: None,
        };
    }

    let target = db::playlist::list(&state.db)
        .ok()
        .and_then(|v| v.into_iter().find(|p| p.name.eq_ignore_ascii_case(nama)))
        .map(|p| p.id);

    match db::playlist::impor_lagu(&state.db, target, nama, &dipilih) {
        Ok(simpan) => {
            tracing::info!(
                playlist_id = simpan.playlist_id,
                ditambahkan = simpan.ditambahkan,
                review,
                tidak,
                "impor CSV Spotify selesai"
            );
            FormOutcome {
                ok: true,
                message: format!(
                    "\"{nama}\": {} lagu disimpan ({} perlu review, {} tidak ditemukan).",
                    simpan.ditambahkan, review, tidak
                ),
                playlist_id: Some(simpan.playlist_id),
            }
        }
        Err(e) => FormOutcome {
            ok: false,
            message: format!("Gagal menyimpan: {e}"),
            playlist_id: None,
        },
    }
}

/// Pilih kandidat mirror: video berbeda, durasi terdekat, toleransi 20 detik.
fn pilih_kandidat_mirror<'a>(
    kandidat: &'a [Track],
    asli: &str,
    durasi: Option<u64>,
) -> Option<&'a Track> {
    let mut terbaik: Option<(&Track, u64)> = None;
    for t in kandidat {
        if t.video_id == asli {
            continue;
        }
        let selisih = match (durasi, t.duration_ms) {
            (Some(a), Some(b)) => a.abs_diff(b),
            (None, _) => 0,
            _ => continue,
        };
        if durasi.is_some() && selisih > 20_000 {
            continue;
        }
        if terbaik.map(|(_, d)| selisih < d).unwrap_or(true) {
            terbaik = Some((t, selisih));
        }
    }
    terbaik.map(|(t, _)| t)
}

/// Cari audio pengganti saat video asli terkunci login YouTube.
async fn resolve_mirror(
    state: &Arc<AppState>,
    title: &str,
    artist: &str,
    durasi: Option<u64>,
    asli: &str,
) -> Result<kaset_core::models::ResolvedStream, String> {
    let query = format!("{title} {artist} audio");
    let hasil = state
        .catalog()
        .search(&query)
        .await
        .map_err(|e| e.to_string())?;
    let pilih = pilih_kandidat_mirror(&hasil.tracks, asli, durasi)
        .ok_or_else(|| "tidak ada kandidat audio yang cocok".to_string())?;
    tracing::info!(asli, mirror = %pilih.video_id, selisih_ms = ?pilih.duration_ms, "memakai audio mirror");
    state
        .resolver()
        .resolve(&pilih.video_id, Quality::High)
        .await
        .map_err(|e| e.to_string())
}

/// Nilai sidebar yang dikenal; `None` = pakai default (A–Z) saat invalid.
fn parse_sidebar_sort(v: &str) -> Option<bool> {
    match v {
        "terbaru" => Some(true),
        "az" => Some(false),
        _ => None,
    }
}

/// Pasang ikon resource `.exe` (ID 1) langsung ke HWND. GPUI membuat window
/// class sendiri dan tidak selalu mewarisi ikon executable, jadi titlebar,
/// Alt+Tab, dan taskbar perlu `WM_SETICON` eksplisit.
#[cfg(target_os = "windows")]
fn pasang_icon_jendela(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED,
        WM_SETICON,
    };

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(w) = handle.as_raw() else {
        return;
    };
    let hwnd = w.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    // MAKEINTRESOURCEW(1): resource ikon pertama di app.rc.
    let nama = std::ptr::without_provenance::<u16>(1);
    unsafe {
        for (tipe, ukuran) in [(ICON_BIG, 0), (ICON_SMALL, 0)] {
            let icon = LoadImageW(
                std::ptr::null_mut(),
                nama,
                IMAGE_ICON,
                ukuran,
                ukuran,
                LR_DEFAULTSIZE | LR_SHARED,
            );
            if !icon.is_null() {
                SendMessageW(hwnd, WM_SETICON, tipe as usize, icon as isize);
            }
        }
    }
}

/// Subclass Win32 WndProc untuk memperbaiki bug gpui 0.2.2 di Windows 10:
/// gpui mencegat `WM_NCLBUTTONDOWN` untuk `HTMINBUTTON`/`HTMAXBUTTON`/`HTCLOSE`
/// bahkan pada titlebar native (`hide_title_bar == false`), sehingga tombol
/// minimize/maximize/close tidak merespons klik. Meneruskannya langsung ke
/// `DefWindowProcW` mengembalikan perilaku tombol native Windows 10.
#[cfg(target_os = "windows")]
static ORIG_WNDPROC: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

#[cfg(target_os = "windows")]
unsafe extern "system" fn wndproc_titlebar_fix(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, WM_NCLBUTTONDOWN,
        WNDPROC,
    };

    if msg == WM_NCLBUTTONDOWN
        && matches!(wparam as u32, HTMINBUTTON | HTMAXBUTTON | HTCLOSE)
    {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let orig = ORIG_WNDPROC.load(Ordering::SeqCst);
    let my_proc = wndproc_titlebar_fix as *const () as isize;
    if orig != 0 && orig != my_proc {
        let proc_fn: WNDPROC = unsafe { std::mem::transmute(orig) };
        unsafe { CallWindowProcW(proc_fn, hwnd, msg, wparam, lparam) }
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

#[cfg(target_os = "windows")]
fn pasang_hook_titlebar_win10(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowLongPtrW, GWLP_WNDPROC};

    if ORIG_WNDPROC.load(Ordering::SeqCst) != 0 {
        return;
    }
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(w) = handle.as_raw() else {
        return;
    };
    let hwnd = w.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    let my_proc = wndproc_titlebar_fix as *const () as isize;
    let prev = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, my_proc) };
    if prev != 0 && prev != my_proc {
        ORIG_WNDPROC.store(prev, Ordering::SeqCst);
    }
}

fn main() {
    // WAJIB paling awal: dua provider rustls (ring + aws-lc-rs) terkompilasi di
    // workspace ini, jadi rustls tak bisa menebak default dan panic di worker
    // tokio ("Could not automatically determine the process-level
    // CryptoProvider"). Pilih aws-lc-rs — sama dengan yang dipakai reqwest di
    // kaset-core. `let _ =` karena error hanya berarti sudah dipasang duluan.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "kaset_desktop=debug,kaset_core=info,warn".into()),
        )
        .with_writer(std::io::stderr)
        .init();

    let rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("gagal memulai runtime tokio"),
    );

    let data_dir = appdata::data_dir().expect("folder APPDATA/HOME tidak ditemukan");
    // WAJIB sebelum AppState/upgrade_resolver: resolver yt-dlp mencari (dan
    // mengunduh) binary ke folder data lewat `kaset_core::paths`. Di aplikasi
    // Tauri ini di-set di setup plugin (lihat src-tauri/src/lib.rs); di GPUI
    // kita set di sini. Tanpa ini, yt-dlp gagal dengan "tidak bisa menentukan
    // folder data aplikasi".
    kaset_core::paths::set_data_dir(data_dir.clone());
    let state = Arc::new(AppState::new(data_dir).expect("gagal inisialisasi AppState"));
    let load = muat_playlist(&state);

    // Upgrade resolver yt-dlp (prefer AAC) di background segera saat startup.
    {
        let state_bg = Arc::clone(&state);
        rt.spawn(async move {
            state_bg.upgrade_resolver_prefer_aac().await;
        });
    }

    // Katalog YouTube Music live juga di-upgrade di background (Tahap 3).
    // Tidak memblokir UI; pencarian akan menunggu kalau masih mock.
    {
        let state_bg = Arc::clone(&state);
        rt.spawn(async move {
            let live = state_bg.upgrade_catalog().await;
            tracing::info!(live, "katalog YouTube Music siap");
        });
    }

    // Jalur CLI untuk menguji pipeline lirik tanpa GUI:
    // `kaset-desktop --lyrics <video_id> <judul> <artis>`.
    if let Some(pos) = std::env::args().position(|a| a == "--lyrics") {
        let args: Vec<String> = std::env::args().collect();
        let video_id = args.get(pos + 1).expect("butuh video_id").clone();
        let judul = args.get(pos + 2).expect("butuh judul").clone();
        let artis = args.get(pos + 3).expect("butuh artis").clone();
        if !state.catalog_is_live() {
            rt.block_on(state.upgrade_catalog());
        }
        match rt.block_on(lyrics::muat(&state, &video_id, &judul, &artis, None)) {
            lyrics::LyricsState::Ready(p) => {
                println!(
                    "siap synced={} baris={} offset={}",
                    p.is_synced,
                    p.lines.len(),
                    p.file_offset_ms
                );
                let idx = p.active_index(30_000, 0);
                println!(
                    "contoh baris aktif @30s: {:?}",
                    idx.map(|i| p.lines[i].text.clone())
                );
            }
            lyrics::LyricsState::Empty(m) => println!("kosong: {m}"),
            _ => println!("state tak terduga"),
        }
        return;
    }

    // Jalur CLI untuk impor CSV tanpa GUI (dipakai untuk uji cepat / otomasi):
    // `kaset-desktop --import-csv <path>`. Keluar setelah selesai.
    if let Some(pos) = std::env::args().position(|a| a == "--import-csv") {
        let path = std::env::args()
            .nth(pos + 1)
            .expect("pakai: kaset-desktop --import-csv <path.csv>");
        let isi = std::fs::read_to_string(&path).expect("gagal membaca berkas CSV");
        let daftar = import::dedupe(import::parse_csv(&isi).expect("CSV tidak dikenali"));
        let nama = std::path::Path::new(&path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Impor Spotify")
            .to_string();
        if !state.catalog_is_live() {
            rt.block_on(state.upgrade_catalog());
        }
        println!("mencocokkan {} lagu dari {nama}...", daftar.len());
        let out = rt.block_on(jalankan_impor_csv(&state, &nama, &daftar, None));
        println!("ok={} {}", out.ok, out.message);
        return;
    }

    let audio = Arc::new(AudioEngine::new());

    Application::new()
        .with_assets(assets::KasetAssets)
        .run(move |cx: &mut App| {
            theme::register_fonts(cx);
            let bounds = Bounds::centered(None, size(px(1100.0), px(720.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |window, cx| {
                    // Judul window = nama app di taskbar + target yang bisa dikenali
                    // alat otomasi (window gpui default-nya tanpa judul).
                    window.set_window_title("Kaset");
                    #[cfg(target_os = "windows")]
                    pasang_icon_jendela(window);
                    #[cfg(target_os = "windows")]
                    pasang_hook_titlebar_win10(window);
                    cx.new(|cx| {
                        // Auto-pull saat jendela kembali fokus (cooldown 60 dtk).
                        cx.observe_window_activation(window, |this: &mut Root, window, cx| {
                            if !window.is_window_active()
                                || this.auth.session.is_none()
                                || !this.auth_boot
                            {
                                return;
                            }
                            let now = Instant::now();
                            let boleh = this
                                .last_focus_sync
                                .map(|t| now.saturating_duration_since(t) >= Duration::from_secs(60))
                                .unwrap_or(true);
                            if boleh {
                                this.last_focus_sync = Some(now);
                                this.sinkron_sekarang(cx);
                            }
                        })
                        .detach();
                        Root::new(
                            Arc::clone(&rt),
                            Arc::clone(&state),
                            Arc::clone(&audio),
                            load,
                            cx,
                        )
                    })
                },
            )
            .unwrap();
            cx.activate(true);
        });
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

#[cfg(test)]
mod tests_mirror {
    use super::*;

    fn trk(id: &str, durasi: Option<u64>) -> Track {
        Track {
            video_id: id.to_string(),
            title: "Judul".into(),
            artist: "Artis".into(),
            album: None,
            duration_ms: durasi,
            cover_key: String::new(),
        }
    }

    #[test]
    fn mirror_memilih_durasi_terdekat_di_bawah_toleransi() {
        let k = vec![
            trk("aaaaaaaaaaa", Some(200_000)),
            trk("bbbbbbbbbbb", Some(215_000)),
            trk("ccccccccccc", Some(260_000)),
        ];
        let pilih = pilih_kandidat_mirror(&k, "zzzzzzzzzzz", Some(210_000)).unwrap();
        assert_eq!(pilih.video_id, "bbbbbbbbbbb");
    }

    #[test]
    fn mirror_menolak_selisih_lebih_20_detik_dan_video_sama() {
        let k = vec![
            trk("aaaaaaaaaaa", Some(210_000)),
            trk("bbbbbbbbbbb", Some(300_000)),
        ];
        assert!(pilih_kandidat_mirror(&k, "aaaaaaaaaaa", Some(210_000)).is_none());
        let k2 = vec![trk("ddddddddddd", Some(260_000))];
        assert!(pilih_kandidat_mirror(&k2, "zzzzzzzzzzz", Some(210_000)).is_none());
    }

    #[test]
    fn mirror_tanpa_durasi_asli_memakai_kandidat_pertama_beda_id() {
        let k = vec![trk("aaaaaaaaaaa", None), trk("bbbbbbbbbbb", Some(100))];
        let pilih = pilih_kandidat_mirror(&k, "aaaaaaaaaaa", None).unwrap();
        assert_eq!(pilih.video_id, "bbbbbbbbbbb");
    }
}

fn is_googlevideo_url(url_str: &str) -> bool {
    url::Url::parse(url_str)
        .ok()
        .and_then(|u| {
            u.host_str().map(|h| {
                h.eq_ignore_ascii_case("googlevideo.com") || h.ends_with(".googlevideo.com")
            })
        })
        .unwrap_or(false)
}

fn extract_clen_from_url(url_str: &str) -> Option<u64> {
    let u = url::Url::parse(url_str).ok()?;
    u.query_pairs()
        .find(|(k, _)| k == "clen")
        .and_then(|(_, v)| v.trim().parse::<u64>().ok())
        .filter(|&n| n > 0)
}

fn with_range_query(url_str: &str, start: u64, end: u64) -> String {
    let Ok(mut u) = url::Url::parse(url_str) else {
        let sep = if url_str.contains('?') { '&' } else { '?' };
        return format!("{url_str}{sep}range={start}-{end}");
    };
    let pairs: Vec<(String, String)> = u
        .query_pairs()
        .filter(|(k, _)| k != "range")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    {
        let mut q = u.query_pairs_mut();
        q.clear();
        for (k, v) in pairs {
            q.append_pair(&k, &v);
        }
        q.append_pair("range", &format!("{start}-{end}"));
    }
    u.into()
}

#[cfg(test)]
mod tests_stream_url {
    use super::{extract_clen_from_url, is_googlevideo_url, with_range_query};

    #[test]
    fn deteksi_host_googlevideo() {
        assert!(is_googlevideo_url("https://rr3---sn-4g5e6nsz.googlevideo.com/videoplayback?itag=140"));
        assert!(is_googlevideo_url("https://googlevideo.com/videoplayback"));
        assert!(!is_googlevideo_url("https://example.com/audio.m4a"));
    }

    #[test]
    fn ekstrak_clen_dari_url() {
        assert_eq!(
            extract_clen_from_url("https://rr1.googlevideo.com/videoplayback?itag=140&clen=3449447&mime=audio%2Fmp4"),
            Some(3_449_447)
        );
        assert_eq!(
            extract_clen_from_url("https://rr1.googlevideo.com/videoplayback?itag=140"),
            None
        );
        assert_eq!(
            extract_clen_from_url("https://rr1.googlevideo.com/videoplayback?clen=0"),
            None
        );
    }

    #[test]
    fn with_range_query_tambah_dan_ganti_param_range() {
        let u1 = "https://rr1.googlevideo.com/videoplayback?itag=140&clen=1000";
        let r1 = with_range_query(u1, 0, 524287);
        assert!(r1.contains("itag=140"));
        assert!(r1.contains("clen=1000"));
        assert!(r1.contains("range=0-524287"));

        let u2 = "https://rr1.googlevideo.com/videoplayback?itag=140&range=0-100&clen=1000";
        let r2 = with_range_query(u2, 524288, 1048575);
        assert!(r2.contains("range=524288-1048575"));
        assert!(!r2.contains("range=0-100"));
    }
}
