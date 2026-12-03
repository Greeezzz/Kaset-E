//! Kaset Desktop — UI native GPUI (Tahap 1B: Playlist, uniform_list & Audio Native).
mod appdata;
mod audio;
mod lyrics;
mod theme;
mod ui;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::{
    div, prelude::*, px, size, uniform_list, App, Application, Bounds, Context, Div, FocusHandle,
    KeyDownEvent, MouseButton, ScrollHandle, SharedString, Window, WindowBounds, WindowOptions,
};

use kaset_core::db;
use kaset_core::import;
use kaset_core::import::cocok::{pilih_terbaik, Kandidat, Keputusan};
use kaset_core::models::{Quality, RepeatMode, SearchResults, Track};
use kaset_core::state::AppState;

use crate::audio::{AudioEngine, AudioSnapshot, PlaybackStatus};

#[derive(Clone)]
struct PlaylistRow {
    id: i64,
    name: String,
    track_count: i64,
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
    ImportCsv,
}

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

fn format_ms(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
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
                .map(|p| PlaylistRow {
                    id: p.id,
                    name: p.name,
                    track_count: p.track_count,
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
    search_state: SearchState,
    /// Hasil dari thread tokio; diambil (poll) oleh loop UI di `new`.
    search_result: Arc<Mutex<Option<(u64, Result<SearchResults, String>)>>>,
    search_gen: Arc<AtomicU64>,
    search_note: Option<String>,
    /// Form sidebar (buat playlist / impor tautan YouTube).
    form_mode: SidebarForm,
    form_focus: gpui::FocusHandle,
    form_input: String,
    form_status: Option<String>,
    form_ok: bool,
    form_loading: bool,
    form_result: Arc<Mutex<Option<FormOutcome>>>,
    // Panel lirik (Tahap 4).
    lyrics_visible: bool,
    lyrics_state: lyrics::LyricsState,
    lyrics_gen: Arc<AtomicU64>,
    lyrics_result: Arc<Mutex<Option<(u64, lyrics::LyricsState)>>>,
    lyrics_active: Option<usize>,
    lyrics_scroll: ScrollHandle,
    /// Progres pencocokan CSV (selesai, total) — dipoll loop UI.
    form_progress: Arc<Mutex<(usize, usize)>>,
    // Tahap 5A: tema runtime, fokus root, mute, toast.
    theme_mode: theme::Mode,
    root_focus: FocusHandle,
    root_focused: bool,
    mute_last: f32,
    toast: Option<Toast>,
}

impl Root {
    fn new(
        rt: Arc<tokio::runtime::Runtime>,
        state: Arc<AppState>,
        audio: Arc<AudioEngine>,
        load: LoadResult,
        cx: &mut Context<Self>,
    ) -> Self {
        // Poll snapshot audio setiap 250ms; hanya render ulang saat ada perubahan.
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;

            let alive = this.update(cx, |root, cx| {
                // Toast hilang sendiri setelah ~3 detik (tanpa timer baru).
                if let Some(t) = &root.toast {
                    if t.at.elapsed() >= Duration::from_secs(3) {
                        root.toast = None;
                        cx.notify();
                    }
                }

                let next_snap = root.audio.snapshot();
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
                    root.play_next(cx);
                }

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
                        root.lyrics_active = None;
                        root.lyrics_state = state;
                        if let lyrics::LyricsState::Ready(p) = &root.lyrics_state {
                            if let Some(i) = lyrics::baris_aktif(p, root.audio_snap.position_ms, 0)
                            {
                                root.lyrics_active = Some(i);
                                root.lyrics_scroll.scroll_to_item(i);
                            }
                        }
                        cx.notify();
                    }
                }

                if let lyrics::LyricsState::Ready(p) = &root.lyrics_state {
                    let idx = lyrics::baris_aktif(p, root.audio_snap.position_ms, 0);
                    if idx != root.lyrics_active {
                        root.lyrics_active = idx;
                        if let Some(i) = idx {
                            root.lyrics_scroll.scroll_to_item(i);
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
            });

            if alive.is_err() {
                break;
            }
        })
        .detach();

        // Cermin status antrean tersimpan (dipulihkan dari kaset.db saat start).
        let (shuffle_on, repeat_mode) = {
            let q = state.queue_snapshot();
            (q.shuffle_enabled(), q.repeat())
        };

        Self {
            rt,
            state,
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
            search_state: SearchState::Idle,
            search_result: Arc::new(Mutex::new(None)),
            search_gen: Arc::new(AtomicU64::new(0)),
            search_note: None,
            form_mode: SidebarForm::None,
            form_focus: cx.focus_handle(),
            form_input: String::new(),
            form_status: None,
            form_ok: true,
            form_loading: false,
            form_result: Arc::new(Mutex::new(None)),
            form_progress: Arc::new(Mutex::new((0, 0))),
            lyrics_visible: false,
            lyrics_state: lyrics::LyricsState::Idle,
            lyrics_gen: Arc::new(AtomicU64::new(0)),
            lyrics_result: Arc::new(Mutex::new(None)),
            lyrics_active: None,
            lyrics_scroll: ScrollHandle::new(),
            theme_mode: theme::mode(),
            root_focus: cx.focus_handle(),
            root_focused: false,
            mute_last: 0.8,
            toast: None,
        }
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

    /// Tambah hasil pencarian ke playlist yang sedang dipilih.
    fn add_search_track(&mut self, trk: &TrackRow, cx: &mut Context<Self>) {
        let Some(pl) = self.selected_playlist.clone() else {
            self.search_note = Some("Pilih playlist di sidebar dulu.".into());
            cx.notify();
            return;
        };

        let track = trk.to_track();
        match db::playlist::add_track(&self.state.db, pl.id, &track) {
            Ok(()) => {
                tracing::info!(playlist = %pl.name, video_id = %track.video_id, "lagu ditambahkan");
                self.search_note = Some(format!("Ditambahkan ke {}", pl.name));
                self.show_toast(format!("Ditambahkan ke {}", pl.name), ToastKind::Ok);
                self.load = muat_playlist(&self.state);
                // Segarkan daftar lagu kalau playlist itu sedang terbuka.
                if let Ok(items) = db::playlist::tracks(&self.state.db, pl.id) {
                    self.tracks = items.iter().map(TrackRow::from_track).collect();
                }
                if let Some(sel) = self.selected_playlist.as_mut() {
                    sel.track_count = self.tracks.len() as i64;
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "gagal menambahkan lagu ke playlist");
                self.search_note = Some(format!("Gagal menambahkan: {e}"));
                self.show_toast(format!("Gagal menambahkan: {e}"), ToastKind::Danger);
            }
        }
        cx.notify();
    }

    fn show_toast(&mut self, message: impl Into<String>, kind: ToastKind) {
        self.toast = Some(Toast {
            message: message.into(),
            kind,
            at: Instant::now(),
        });
    }

    /// Ganti tema Terminal Malam <-> Terminal Kertas tanpa restart.
    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.theme_mode = theme::toggle_mode();
        tracing::info!(?self.theme_mode, "tema diganti");
        cx.notify();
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

    /// Toggle panel lirik; saat dinyalakan, muat lirik lagu yang sedang aktif.
    fn toggle_lyrics(&mut self, cx: &mut Context<Self>) {
        self.lyrics_visible = !self.lyrics_visible;
        tracing::info!(visible = self.lyrics_visible, "toggle panel lirik");
        if self.lyrics_visible {
            if matches!(self.lyrics_state, lyrics::LyricsState::Idle) {
                if let Some(track) = self.selected_track.clone() {
                    self.muat_lirik(&track, cx);
                }
            }
        }
        cx.notify();
    }

    /// Muat lirik di background; hasil dibaca loop poll lewat `lyrics_result`.
    fn muat_lirik(&mut self, track: &TrackRow, cx: &mut Context<Self>) {
        let gen = lyrics::gen_naik(&self.lyrics_gen);
        self.lyrics_state = lyrics::LyricsState::Loading;
        self.lyrics_active = None;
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
        let shown = if self.search_query.is_empty() && !focused {
            "[CTRL+K] Cari lagu di YouTube Music…".to_string()
        } else {
            format!("{}{}", self.search_query, if focused { "|" } else { "" })
        };
        let text_color = if self.search_query.is_empty() {
            theme::muted()
        } else {
            theme::ink()
        };

        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id("search-input")
                    .track_focus(&self.search_focus)
                    .flex_1()
                    .min_w(px(0.0))
                    .h(px(40.0))
                    .flex()
                    .items_center()
                    .px_3()
                    .text_sm()
                    .font_family(theme::font_body())
                    .cursor_text()
                    .bg(theme::panel())
                    .border_1()
                    .border_color(if focused {
                        theme::accent()
                    } else {
                        theme::line()
                    })
                    .text_color(text_color)
                    .overflow_hidden()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            this.search_focus.focus(window);
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        let ks = &ev.keystroke;
                        if ks.modifiers.control && ks.key == "v" {
                            if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
                                let text = text.trim();
                                if !text.is_empty() {
                                    this.search_query.push_str(text);
                                    this.run_search(cx);
                                }
                            }
                            cx.notify();
                            return;
                        }
                        match ks.key.as_str() {
                            "enter" => {
                                this.run_search(cx);
                                // Lepas fokus input supaya shortcut global
                                // (Space, panah, M) langsung aktif lagi.
                                this.root_focus.focus(window);
                                cx.notify();
                            }
                            "backspace" => {
                                this.search_query.pop();
                                cx.notify();
                            }
                            "escape" => {
                                this.search_query.clear();
                                this.search_state = SearchState::Idle;
                                this.search_note = None;
                                this.root_focus.focus(window);
                                cx.notify();
                            }
                            _ => {
                                if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform
                                {
                                    return;
                                }
                                let ch = match ks.key_char.as_deref() {
                                    Some(c) if !c.is_empty() => Some(c.to_string()),
                                    _ if ks.key == "space" => Some(" ".to_string()),
                                    _ if ks.key.len() == 1
                                        && ks.key.chars().all(|c| c.is_ascii_graphic()) =>
                                    {
                                        Some(ks.key.clone())
                                    }
                                    _ => None,
                                };
                                if let Some(ch) = ch {
                                    if !ch.chars().any(char::is_control) {
                                        this.search_query.push_str(&ch);
                                        cx.notify();
                                    }
                                }
                            }
                        }
                    }))
                    .child(SharedString::from(shown)),
            )
            .when(!self.search_query.is_empty(), |row| {
                row.child(
                    div()
                        .id("search-clear")
                        .cursor_pointer()
                        .px_2()
                        .py_2()
                        .text_sm()
                        .text_color(theme::muted())
                        .hover(|s| s.text_color(theme::ink()))
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.search_query.clear();
                            this.search_state = SearchState::Idle;
                            this.search_note = None;
                            cx.notify();
                        }))
                        .child("×"),
                )
            })
            .child(
                ui::primary("search-submit", "CARI")
                    .on_click(cx.listener(|this, _, _window, cx| this.run_search(cx))),
            )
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
                return list.child(
                    div()
                        .text_sm()
                        .text_color(theme::accent())
                        .child("Mencari di katalog…"),
                );
            }
            SearchState::Error(err) => {
                return list.child(
                    div()
                        .text_sm()
                        .text_color(theme::accent())
                        .child(SharedString::from(format!("Pencarian gagal: {err}"))),
                );
            }
            SearchState::Ready(items) if items.is_empty() => {
                return list.child(
                    div()
                        .text_sm()
                        .text_color(theme::muted())
                        .child("Tidak ada hasil."),
                );
            }
            SearchState::Ready(items) => {
                if let Some(note) = &self.search_note {
                    list = list.child(
                        div()
                            .text_xs()
                            .text_color(theme::accent())
                            .child(SharedString::from(note.clone())),
                    );
                }
                for trk in items {
                    let play_row = trk.clone();
                    let add_row = trk.clone();
                    list = list.child(
                        div()
                            .id(SharedString::from(format!("res-{}", trk.video_id)))
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .px_2()
                            .py_1()
                            .border_b_1()
                            .border_color(theme::line())
                            .hover(|s| s.bg(theme::panel_2()))
                            .child(
                                div()
                                    .id(SharedString::from(format!("res-body-{}", trk.video_id)))
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .overflow_hidden()
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .text_sm()
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_color(theme::ink())
                                            .child(SharedString::from(trk.title.clone())),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_color(theme::muted())
                                            .child(SharedString::from(trk.artist.clone())),
                                    )
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        this.play_search_track(play_row.clone(), cx);
                                    })),
                            )
                            .child(
                                div()
                                    .w(px(56.0))
                                    .text_xs()
                                    .text_color(theme::muted())
                                    .child(SharedString::from(format_duration(trk.duration_ms))),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("add-{}", trk.video_id)))
                                    .cursor_pointer()
                                    .px_2()
                                    .py_1()
                                    .text_xs()
                                    .border_1()
                                    .border_color(theme::line())
                                    .text_color(theme::ink())
                                    .hover(|s| {
                                        s.bg(theme::accent()).text_color(theme::accent_ink())
                                    })
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        this.add_search_track(&add_row, cx);
                                    }))
                                    .child("+PL"),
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
            SidebarForm::ImportCsv => {
                let raw = self.form_input.trim().trim_matches('"').to_string();
                if raw.is_empty() {
                    self.form_ok = false;
                    self.form_status = Some("Tempel path berkas .csv dulu.".into());
                    cx.notify();
                    return;
                }
                let path = std::path::PathBuf::from(&raw);
                let isi = match std::fs::read_to_string(&path) {
                    Ok(s) => s,
                    Err(e) => {
                        self.form_ok = false;
                        self.form_status = Some(format!("Tidak bisa membaca berkas: {e}"));
                        cx.notify();
                        return;
                    }
                };
                let lagu = match import::parse_csv(&isi) {
                    Ok(l) => import::dedupe(l),
                    Err(e) => {
                        self.form_ok = false;
                        self.form_status = Some(format!("CSV tidak dikenali: {e}"));
                        cx.notify();
                        return;
                    }
                };
                if lagu.is_empty() {
                    self.form_ok = false;
                    self.form_status = Some("Tidak ada lagu di berkas itu.".into());
                    cx.notify();
                    return;
                }

                let nama = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Impor Spotify")
                    .to_string();
                self.form_loading = true;
                self.form_ok = true;
                self.form_status = Some(format!("Mencocokkan {} lagu...", lagu.len()));
                if let Ok(mut p) = self.form_progress.lock() {
                    *p = (0, lagu.len());
                }
                cx.notify();

                let state = Arc::clone(&self.state);
                let slot = Arc::clone(&self.form_result);
                let progress = Arc::clone(&self.form_progress);
                self.rt.spawn(async move {
                    let out = jalankan_impor_csv(&state, &nama, &lagu, Some(progress)).await;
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
            SidebarForm::ImportCsv => "Tempel path file .csv Spotify",
            _ => "Nama playlist baru",
        };
        let shown = if self.form_input.is_empty() && !self.form_focus.is_focused(window) {
            placeholder.to_string()
        } else {
            format!("{}{}", self.form_input, "|")
        };
        let submit_label = match self.form_mode {
            SidebarForm::ImportYt | SidebarForm::ImportCsv => "IMPOR",
            _ => "BUAT",
        };
        let color = if self.form_input.is_empty() {
            theme::muted()
        } else {
            theme::ink()
        };

        div()
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .child(
                div()
                    .id("sidebar-form-input")
                    .track_focus(&self.form_focus)
                    .w_full()
                    .h(px(32.0))
                    .flex()
                    .items_center()
                    .px_2()
                    .text_xs()
                    .cursor_text()
                    .bg(theme::bg())
                    .border_1()
                    .border_color(if self.form_focus.is_focused(window) {
                        theme::accent()
                    } else {
                        theme::line()
                    })
                    .text_color(color)
                    .overflow_hidden()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            tracing::debug!("form sidebar diklik; fokus dipindah");
                            this.form_focus.focus(window);
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| {
                        let ks = &ev.keystroke;
                        tracing::debug!(key = %ks.key, key_char = ?ks.key_char, "keystroke form sidebar");
                        if ks.modifiers.control && ks.key == "v" {
                            // GPUI 0.2.2 belum punya widget teks: paste manual.
                            if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
                                let text = text.trim();
                                if !text.is_empty() {
                                    this.form_input.push_str(text);
                                    this.form_ok = true;
                                }
                            }
                            cx.notify();
                            return;
                        }
                        match ks.key.as_str() {
                            "enter" => this.submit_form(cx),
                            "escape" => {
                                this.form_mode = SidebarForm::None;
                                this.form_input.clear();
                                cx.notify();
                            }
                            "backspace" => {
                                this.form_input.pop();
                                cx.notify();
                            }
                            _ => {
                                if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform
                                {
                                    return;
                                }
                                let ch = match ks.key_char.as_deref() {
                                    Some(c) if !c.is_empty() => Some(c.to_string()),
                                    _ if ks.key == "space" => Some(" ".to_string()),
                                    _ if ks.key.len() == 1
                                        && ks.key.chars().all(|c| c.is_ascii_graphic()) =>
                                    {
                                        Some(ks.key.clone())
                                    }
                                    _ => None,
                                };
                                if let Some(ch) = ch {
                                    if !ch.chars().any(char::is_control) {
                                        this.form_input.push_str(&ch);
                                        cx.notify();
                                    }
                                }
                            }
                        }
                    }))
                    .child(SharedString::from(shown)),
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
    }
    fn select_playlist(&mut self, pl: PlaylistRow, cx: &mut Context<Self>) {
        match db::playlist::tracks(&self.state.db, pl.id) {
            Ok(items) => {
                tracing::info!(playlist = %pl.name, count = items.len(), "lagu playlist dimuat");
                // Sinkronkan antrean ke AppState (dipersist ke kaset.db) supaya
                // PREV/NEXT/SHUFFLE/REPEAT bekerja di atas QueueManager, bukan
                // indeks lokal. Mulai dari lagu pertama urutan tampilan.
                self.state.with_queue(|q| q.replace(items.clone(), 0));
                self.tracks = items.iter().map(TrackRow::from_track).collect();
                self.tracks_error = None;
            }
            Err(e) => {
                tracing::warn!(playlist = %pl.name, error = %e, "gagal memuat lagu playlist");
                self.tracks.clear();
                self.tracks_error = Some(format!("Gagal membaca lagu playlist: {e}"));
            }
        }

        self.selected_playlist = Some(pl);
        self.current_index = None;
        cx.notify();
    }

    fn play_track_at(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(track) = self.tracks.get(index).cloned() else {
            return;
        };
        // Klik lagu = jadikan lagu ini titik aktif antrean, supaya NEXT lanjut
        // dari sini. `play_order` dipakai agar benar walau shuffle aktif.
        self.jump_queue_to(&track.video_id);
        self.start_playback(track, cx);
    }

    /// Set cursor antrean ke lagu `video_id` (berdasar urutan main saat ini).
    fn jump_queue_to(&self, video_id: &str) {
        self.state.with_queue(|q| {
            if let Some(pos) = q
                .play_order()
                .iter()
                .position(|it| it.track.video_id == video_id)
            {
                q.jump_to(pos);
            }
        });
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
        // Ganti lagu = lirik lama tidak berlaku.
        self.lyrics_state = lyrics::LyricsState::Idle;
        self.lyrics_active = None;
        if self.lyrics_visible {
            self.muat_lirik(&track, cx);
        }
        self.audio.set_loading(gen);
        self.audio_snap = self.audio.snapshot();
        cx.notify();

        let state = Arc::clone(&self.state);
        let audio = Arc::clone(&self.audio);
        let play_gen = Arc::clone(&self.play_gen);
        let video_id = track.video_id.clone();
        let title = track.title.clone();

        self.rt.spawn(async move {
            tracing::info!(video_id = %video_id, title = %title, "resolve stream dimulai");

            // Pastikan resolver asli sudah siap kalau user klik cepat saat startup.
            if !state.resolver_is_live() {
                state.upgrade_resolver_prefer_aac().await;
            }

            if play_gen.load(Ordering::SeqCst) != gen {
                return;
            }

            let resolved = match state.resolver().resolve(&video_id, Quality::High).await {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!(video_id = %video_id, error = %e, "resolve stream gagal");
                    audio.set_error(gen, format!("Resolve gagal: {e}"));
                    return;
                }
            };

            if play_gen.load(Ordering::SeqCst) != gen {
                return;
            }

            tracing::info!(
                video_id = %video_id,
                mime = %resolved.mime,
                bitrate = ?resolved.bitrate_kbps,
                "mengunduh stream audio"
            );

            let mut client_builder = reqwest::Client::builder().timeout(Duration::from_secs(60));
            if let Some(ref ua) = resolved.user_agent {
                client_builder = client_builder.user_agent(ua.clone());
            }
            let client = match client_builder.build() {
                Ok(c) => c,
                Err(e) => {
                    audio.set_error(gen, format!("HTTP client gagal: {e}"));
                    return;
                }
            };

            // googlevideo.com men-throttle satu GET besar TANPA Range. Unduh
            // per-potongan (Range) supaya tiap request kecil & cepat, dan
            // progresnya terlihat di log. 512 KiB per potong sudah cukup cepat
            // tanpa terlalu banyak round-trip.
            const CHUNK: u64 = 512 * 1024;
            let mut buf: Vec<u8> = Vec::new();
            let mut start: u64 = 0;
            let mut total: Option<u64> = None;

            loop {
                if play_gen.load(Ordering::SeqCst) != gen {
                    return; // user ganti lagu / stop di tengah unduh
                }

                let end = start.saturating_add(CHUNK - 1);
                let resp = match client
                    .get(&resolved.url)
                    .header(reqwest::header::RANGE, format!("bytes={start}-{end}"))
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        tracing::warn!(
                            video_id = %video_id, start, error = %e,
                            "unduh potongan gagal (jaringan)"
                        );
                        audio.set_error(gen, format!("Unduh stream gagal: {e}"));
                        return;
                    }
                };

                let status = resp.status();

                // Ukuran total: utamakan Content-Range ("bytes a-b/TOTAL"),
                // fallback ke Content-Length (mis. server mengabaikan Range
                // dan mengirim 200 utuh).
                if total.is_none() {
                    if let Some(cr) = resp
                        .headers()
                        .get(reqwest::header::CONTENT_RANGE)
                        .and_then(|v| v.to_str().ok())
                    {
                        if let Some(t) = cr
                            .rsplit('/')
                            .next()
                            .and_then(|s| s.trim().parse::<u64>().ok())
                        {
                            if t > 0 {
                                total = Some(t);
                            }
                        }
                    } else if let Some(cl) = resp.content_length() {
                        if cl > 0 {
                            total = Some(cl);
                        }
                    }
                }

                if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
                    // start sudah melewati akhir berkas: selesai.
                    break;
                }
                if !status.is_success() {
                    tracing::warn!(
                        video_id = %video_id, %status, start,
                        "unduh potongan HTTP gagal"
                    );
                    audio.set_error(gen, format!("Stream HTTP {status}"));
                    return;
                }

                let chunk = match resp.bytes().await {
                    Ok(b) => b,
                    Err(e) => {
                        tracing::warn!(
                            video_id = %video_id, start, error = %e,
                            "baca potongan stream terputus"
                        );
                        audio.set_error(gen, format!("Baca stream terputus: {e}"));
                        return;
                    }
                };

                let got = chunk.len() as u64;
                if got == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk);
                start += got;

                tracing::debug!(
                    video_id = %video_id,
                    unduh_kb = buf.len() / 1024,
                    total_kb = total.map(|t| t / 1024),
                    "progres unduh potongan"
                );

                match total {
                    Some(t) if start >= t => break,
                    Some(_) => {}
                    // Total tak diketahui: berhenti saat potongan terakhir
                    // lebih kecil dari yang diminta (server habis data).
                    None if got < CHUNK => break,
                    None => {}
                }
            }

            if buf.is_empty() {
                audio.set_error(gen, "Stream kosong (tidak ada byte diterima)".into());
                return;
            }

            if play_gen.load(Ordering::SeqCst) != gen {
                return;
            }

            let bytes = buf;

            if play_gen.load(Ordering::SeqCst) != gen {
                return;
            }

            tracing::info!(
                video_id = %video_id,
                kb = bytes.len() / 1024,
                "memutar audio native"
            );
            audio.play_bytes(gen, bytes);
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

    fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        self.audio.toggle_pause();
        self.audio_snap = self.audio.snapshot();
        cx.notify();
    }

    /// Shuffle ON/OFF lewat QueueManager (urutan asli tetap aman).
    fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        let on = !self.shuffle_on;
        self.state.with_queue(|q| q.set_shuffle(on));
        self.shuffle_on = on;
        cx.notify();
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

    /// Ubah volume dengan langkah (mis. +0.1 / -0.1).
    fn volume_step(&mut self, delta: f32, cx: &mut Context<Self>) {
        let v = (self.audio_snap.volume + delta).clamp(0.0, 1.0);
        self.audio.set_volume(v);
        self.audio_snap = self.audio.snapshot();
        cx.notify();
    }

    fn render_sidebar(&self, _window: &Window, cx: &mut Context<Self>) -> Div {
        let mut panel = div()
            .w(px(268.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::panel())
            .border_r_1()
            .border_color(theme::line());

        // Header: branding + toggle tema. Dipisah garis supaya tidak sesak.
        panel = panel.child(
            div()
                .px_4()
                .pt_4()
                .pb_3()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_2xl()
                                .font_family(theme::font_display())
                                .text_color(theme::ink())
                                .child("KASET"),
                        )
                        .child(ui::label("ENDFIELD // NATIVE")),
                )
                .child(
                    div()
                        .id("btn-theme")
                        .cursor_pointer()
                        .px_2()
                        .py_1()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .border_1()
                        .border_color(theme::line())
                        .text_color(theme::muted())
                        .hover(|s| s.bg(theme::panel_2()).text_color(theme::ink()))
                        .on_click(cx.listener(|this, _, _window, cx| this.toggle_theme(cx)))
                        .child(SharedString::from(self.theme_mode.label())),
                ),
        );
        panel = panel.child(ui::divider());

        // Aksi playlist: tiga tombol rata (bukan lagi berdesakan di header).
        panel = panel.child(
            div()
                .px_3()
                .py_2()
                .flex()
                .flex_row()
                .gap_2()
                .child(
                    ui::ghost("pl-new", "+ BARU")
                        .flex_1()
                        .flex()
                        .justify_center()
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.open_form(SidebarForm::NewPlaylist, cx)
                        })),
                )
                .child(
                    ui::ghost("pl-import", "IMPOR YT")
                        .flex_1()
                        .flex()
                        .justify_center()
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.open_form(SidebarForm::ImportYt, cx)
                        })),
                )
                .child(
                    ui::ghost("pl-import-csv", "CSV")
                        .flex_1()
                        .flex()
                        .justify_center()
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.open_form(SidebarForm::ImportCsv, cx)
                        })),
                ),
        );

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
                    .text_color(theme::accent())
                    .child("BEKERJA…"),
            );
        }

        panel = panel.child(ui::divider());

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
                    let selected_id = self.selected_playlist.as_ref().map(|p| p.id);
                    let mut list = div()
                        .id("playlist-list")
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .py_2();

                    for pl in &self.load.playlists {
                        let is_selected = selected_id == Some(pl.id);
                        let pl_clone = pl.clone();

                        list = list.child(
                            div()
                                .id(SharedString::from(format!("pl-{}", pl.id)))
                                .cursor_pointer()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .mx_2()
                                .px_3()
                                .py_2()
                                .border_l(px(3.0))
                                .border_color(if is_selected {
                                    theme::accent()
                                } else {
                                    theme::panel()
                                })
                                .when(is_selected, |el| el.bg(theme::panel_2()))
                                .when(!is_selected, |el| el.hover(|s| s.bg(theme::panel_2())))
                                .on_click(cx.listener(move |this, _, _window, cx| {
                                    this.select_playlist(pl_clone.clone(), cx);
                                }))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_sm()
                                        .font_family(theme::font_body())
                                        .text_color(if is_selected {
                                            theme::ink()
                                        } else {
                                            theme::ink()
                                        })
                                        .child(SharedString::from(pl.name.clone())),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme::font_mono())
                                        .text_color(theme::accent())
                                        .child(SharedString::from(format!("{}", pl.track_count))),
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
                    "{} PLAYLIST",
                    self.load.playlists.len()
                ))),
        )
    }

    fn render_library(&self, cx: &mut Context<Self>) -> Div {
        let Some(pl) = &self.selected_playlist else {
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
        };

        let mut container = div().flex_1().min_h(px(0.0)).flex().flex_col().gap_2();

        container = container.child(
            div()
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
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::accent())
                                .child("01 // PLAYLIST  +"),
                        )
                        .child(
                            div()
                                .text_2xl()
                                .font_family(theme::font_display())
                                .text_color(theme::ink())
                                .child(SharedString::from(pl.name.to_uppercase())),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(SharedString::from(format!("{} TRACKS", self.tracks.len()))),
                ),
        );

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
            return container.child(ui::empty_state(
                "NO TRACKS // STANDBY",
                "Playlist ini masih kosong. Cari lagu (Ctrl+K) lalu tekan +PL.",
            ));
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
                .child(div().w(px(56.0)).text_right().child("TIME")),
        );

        let list_id = SharedString::from(format!("track-list-{}", pl.id));
        let item_count = self.tracks.len();

        let list = uniform_list(
            list_id,
            item_count,
            cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                let active_vid = this.selected_track.as_ref().map(|t| t.video_id.clone());
                let mut items = Vec::with_capacity(range.len());

                for idx in range {
                    let Some(trk) = this.tracks.get(idx) else {
                        continue;
                    };
                    let is_active = active_vid.as_deref() == Some(trk.video_id.as_str());

                    items.push(
                        div()
                            .id(SharedString::from(format!("trk-{idx}-{}", trk.video_id)))
                            .w_full()
                            .h(px(52.0))
                            .cursor_pointer()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .pr_3()
                            .border_b_1()
                            .border_color(theme::line())
                            .when(is_active, |el| el.bg(theme::panel_2()))
                            .when(!is_active, |el| el.hover(|s| s.bg(theme::panel_2())))
                            .on_click(cx.listener(move |this, _, _window, cx| {
                                this.play_track_at(idx, cx);
                            }))
                            // Bar aksen 3px khusus kiri; border_color akan ikut
                            // mewarnai semua sisi kalau dipasang di baris.
                            .child(div().w(px(3.0)).h_full().flex_none().bg(if is_active {
                                theme::accent()
                            } else {
                                theme::line()
                            }))
                            .child(
                                div()
                                    .w(px(32.0))
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .text_color(if is_active {
                                        theme::accent()
                                    } else {
                                        theme::muted()
                                    })
                                    .child(SharedString::from(if is_active {
                                        "▶".to_string()
                                    } else {
                                        format!("{:02}", idx + 1)
                                    })),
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
                                            .text_color(if is_active {
                                                theme::accent()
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
                            ),
                    );
                }
                items
            }),
        )
        .flex_1()
        .min_h(px(0.0))
        .w_full();

        container.child(list)
    }

    fn render_player_bar(&self, cx: &mut Context<Self>) -> Div {
        let (title, artist, status_label, status_color) = match &self.selected_track {
            Some(t) => {
                let (label, color) = match &self.audio_snap.status {
                    PlaybackStatus::Loading => ("LOADING", theme::accent()),
                    PlaybackStatus::Playing => ("PLAYING", theme::ok()),
                    PlaybackStatus::Paused => ("PAUSED", theme::muted()),
                    PlaybackStatus::Error(_) => ("ERROR", theme::danger()),
                    PlaybackStatus::Idle => ("READY", theme::muted()),
                };
                (t.title.clone(), t.artist.clone(), label, color)
            }
            None => (
                "Belum ada lagu".to_string(),
                "Pilih playlist lalu klik lagu".to_string(),
                "STANDBY",
                theme::muted(),
            ),
        };

        let play_label = match self.audio_snap.status {
            PlaybackStatus::Playing => "PAUSE",
            PlaybackStatus::Loading => "...",
            _ => "PLAY",
        };

        let total_ms = self
            .selected_track
            .as_ref()
            .and_then(|t| t.duration_ms)
            .unwrap_or(0);
        let frac = if total_ms > 0 {
            (self.audio_snap.position_ms as f64 / total_ms as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // Seek bar menerus di tepi atas bar: 40 segmen tanpa celah, klik = seek.
        const SEEK_SEG: usize = 40;
        let mut seek_bar = div().w_full().h(px(6.0)).flex().flex_row();
        for i in 0..SEEK_SEG {
            let frac_at = (i as f64 + 1.0) / SEEK_SEG as f64;
            let filled = ((i as f64 + 0.5) / SEEK_SEG as f64) <= frac;
            let color = if filled {
                theme::seg_fill()
            } else {
                theme::seg_empty()
            };
            seek_bar = seek_bar.child(
                div()
                    .id(SharedString::from(format!("seek-{i}")))
                    .flex_1()
                    .h_full()
                    .bg(color)
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.75))
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.seek_fraction(frac_at, cx);
                    })),
            );
        }

        let vol_pct = (self.audio_snap.volume * 100.0).round() as i32;
        let muted = self.audio_snap.volume <= 0.001;
        let repeat_label = match self.repeat_mode {
            RepeatMode::Off => "REP",
            RepeatMode::All => "REP ALL",
            RepeatMode::One => "REP ONE",
        };

        div()
            .h(px(88.0))
            .w_full()
            .flex()
            .flex_col()
            .bg(theme::panel())
            .border_t_1()
            .border_color(theme::line())
            .child(seek_bar)
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .px_4()
                    .py_2()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_4()
                    // Kiri: judul + artis + status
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
                                    .text_color(theme::ink())
                                    .child(SharedString::from(title)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .text_color(theme::muted())
                                            .child(SharedString::from(artist)),
                                    )
                                    .child(div().text_color(theme::line_strong()).child("//"))
                                    .child(div().text_color(status_color).child(status_label)),
                            ),
                    )
                    // Tengah: transport
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(ui::toggle("btn-shuffle", "SHUF", self.shuffle_on).on_click(
                                cx.listener(|this, _, _window, cx| this.toggle_shuffle(cx)),
                            ))
                            .child(
                                ui::ghost("btn-prev", "PREV").on_click(
                                    cx.listener(|this, _, _window, cx| this.play_prev(cx)),
                                ),
                            )
                            .child(
                                div()
                                    .id("btn-play-pause")
                                    .cursor_pointer()
                                    .px_6()
                                    .py_2()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .bg(theme::accent())
                                    .text_color(theme::accent_ink())
                                    .hover(|s| s.opacity(0.85))
                                    .on_click(
                                        cx.listener(|this, _, _window, cx| this.toggle_pause(cx)),
                                    )
                                    .child(play_label),
                            )
                            .child(
                                ui::ghost("btn-next", "NEXT").on_click(
                                    cx.listener(|this, _, _window, cx| this.play_next(cx)),
                                ),
                            )
                            .child(
                                ui::toggle(
                                    "btn-repeat",
                                    repeat_label,
                                    self.repeat_mode != RepeatMode::Off,
                                )
                                .on_click(
                                    cx.listener(|this, _, _window, cx| this.cycle_repeat(cx)),
                                ),
                            ),
                    )
                    // Kanan: lirik, mute, volume
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::toggle("btn-lyrics", "LIRIK", self.lyrics_visible).on_click(
                                    cx.listener(|this, _, _window, cx| this.toggle_lyrics(cx)),
                                ),
                            )
                            .child(
                                ui::toggle("btn-mute", "MUTE", muted).on_click(
                                    cx.listener(|this, _, _window, cx| this.toggle_mute(cx)),
                                ),
                            )
                            .child(ui::ghost("btn-vol-down", "-").on_click(
                                cx.listener(|this, _, _window, cx| this.volume_step(-0.05, cx)),
                            ))
                            .child(
                                div()
                                    .min_w(px(44.0))
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .text_color(theme::muted())
                                    .child(SharedString::from(format!("{vol_pct}%"))),
                            )
                            .child(ui::ghost("btn-vol-up", "+").on_click(
                                cx.listener(|this, _, _window, cx| this.volume_step(0.05, cx)),
                            ))
                            .child(
                                div()
                                    .min_w(px(80.0))
                                    .text_right()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .text_color(theme::muted())
                                    .child(SharedString::from(format!(
                                        "{} / {}",
                                        format_ms(self.audio_snap.position_ms),
                                        format_ms(total_ms)
                                    ))),
                            ),
                    ),
            )
    }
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
                let typing =
                    this.search_focus.is_focused(window) || this.form_focus.is_focused(window);

                if ks.modifiers.control && ks.key == "k" {
                    this.search_state = SearchState::Idle;
                    this.search_focus.focus(window);
                    cx.notify();
                    return;
                }
                if ks.modifiers.control && ks.key == "l" {
                    this.toggle_lyrics(cx);
                    return;
                }
                if ks.key == "escape" {
                    if this.form_mode != SidebarForm::None {
                        this.form_mode = SidebarForm::None;
                        this.form_input.clear();
                    } else {
                        this.search_query.clear();
                        this.search_state = SearchState::Idle;
                        this.search_note = None;
                    }
                    this.root_focus.focus(window);
                    cx.notify();
                    return;
                }
                if typing || ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
                    return;
                }
                match ks.key.as_str() {
                    "space" => this.toggle_pause(cx),
                    "left" => this.seek_delta(-5000, cx),
                    "right" => this.seek_delta(5000, cx),
                    "m" => this.toggle_mute(cx),
                    _ => {}
                }
            }))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .min_h(px(0.0))
                    .child(self.render_sidebar(window, cx))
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
                            .child(self.render_search(window, cx))
                            .child(if matches!(self.search_state, SearchState::Idle) {
                                self.render_library(cx).into_any_element()
                            } else {
                                div()
                                    .id("search-results-scroll")
                                    .flex_1()
                                    .min_h(px(0.0))
                                    .overflow_y_scroll()
                                    .child(self.render_search_results(cx))
                                    .into_any_element()
                            }),
                    )
                    .when(self.lyrics_visible, |el| {
                        el.child(lyrics::render_panel(self, cx))
                    }),
            )
            .child(self.render_player_bar(cx));

        if let Some(t) = &self.toast {
            let color = match t.kind {
                ToastKind::Ok => theme::ok(),
                ToastKind::Danger => theme::danger(),
                ToastKind::Info => theme::accent(),
            };
            root = root.child(
                div()
                    .absolute()
                    .top(px(12.0))
                    .right(px(12.0))
                    .child(ui::toast(&t.message, color)),
            );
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

    Application::new().run(move |cx: &mut App| {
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
                cx.new(|cx| {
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
