//! State & controller latar untuk Debar (Dengar Bareng Real-Time) di Kaset Desktop.
//!
//! Aturan wajib:
//! - 0 network / SQLite call di dalam `render()`.
//! - Semua panggilan HTTP Supabase berjalan di runtime Tokio dan mengirim hasil
//!   lewat `mpsc::channel`, dipoll oleh timer 250 ms di `init.rs`.
//! - Setiap event membawa `auth_gen` sehingga hasil sesi lama otomatis dibuang.

use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use gpui::{Context, FocusHandle};
use kaset_core::debar::{
    self, DebarError, DebarMember, DebarMessage, DebarRoom, DebarSnapshot, DebarTrack, DriftAction,
    HostPlaybackPayload, RateGuard,
};

use crate::audio::PlaybackStatus;
use crate::model::{ToastKind, TrackRow};
use crate::{auth_sync, bidang_teks, text_input, Root};

/// Interval poll ruang aktif (ms).
const POLL_INTERVAL: Duration = Duration::from_millis(2_000);
/// Interval detak presence anggota.
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(10);
/// Interval detak sinkronisasi Host bila tidak ada perubahan mendadak.
const HOST_HEARTBEAT_INTERVAL: Duration = Duration::from_secs(4);
/// Jeda minimum antar koreksi seek otomatis pendengar agar tidak stuttering.
const AUTO_SEEK_COOLDOWN: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DebarConn {
    Sync,
    Drift(i64),
    HostPaused,
    Reconnecting,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DebarSubTab {
    Chat,
    Queue,
    Members,
}

pub enum DebarEvent {
    SessionRefreshed {
        auth_gen: u64,
        session: Box<auth_sync::Session>,
    },
    RoomCreated {
        auth_gen: u64,
        result: Result<DebarRoom, String>,
    },
    RoomJoined {
        auth_gen: u64,
        result: Result<DebarSnapshot, String>,
    },
    SnapshotPolled {
        auth_gen: u64,
        room_code: String,
        result: Result<DebarSnapshot, String>,
    },
    HostPushed {
        auth_gen: u64,
        room_code: String,
        result: Result<(), String>,
    },
    QueueUpdated {
        auth_gen: u64,
        room_code: String,
        result: Result<Vec<DebarTrack>, String>,
    },
    MessageSent {
        auth_gen: u64,
        room_code: String,
        result: Result<DebarMessage, String>,
    },
    QueueSearchResult {
        gen: u64,
        result: Result<Vec<TrackRow>, String>,
    },
}

pub struct DebarState {
    tx: Sender<DebarEvent>,
    rx: Receiver<DebarEvent>,
    /// Ruang aktif (`None` = di lobi).
    pub room: Option<DebarRoom>,
    /// Peserta aktif di ruang (presence 35 detik terakhir).
    pub members: Vec<DebarMember>,
    /// Log obrolan ephemeral (ring buffer RAM maks 100 pesan).
    pub messages: Vec<DebarMessage>,
    /// ID pesan terakhir yang sudah diterima (untuk poll inkremental).
    pub last_msg_id: i64,
    /// Apakah pengguna saat ini adalah Host ruang.
    pub is_host: bool,
    /// Status sinkronisasi terkini.
    pub conn: DebarConn,
    /// Drift terakhir (ms, bertanda).
    pub last_drift_ms: i64,
    /// Sub-tab aktif di dalam panel Debar.
    pub sub_tab: DebarSubTab,
    /// Sibuk membuat / bergabung ruang.
    pub busy: bool,
    /// Pesan galat terakhir di lobi/ruang.
    pub error: Option<String>,
    /// Input kode ruang untuk Gabung (di lobi).
    pub join_input: String,
    pub join_caret: text_input::Caret,
    pub join_focus: FocusHandle,
    pub join_tampil: Rc<bidang_teks::Keadaan>,
    /// Input obrolan singkat di ruang aktif.
    pub chat_input: String,
    pub chat_caret: text_input::Caret,
    pub chat_focus: FocusHandle,
    pub chat_tampil: Rc<bidang_teks::Keadaan>,
    /// Pencarian lagu cepat di dalam sub-tab Antrean Debar.
    pub queue_search_input: String,
    pub queue_search_caret: text_input::Caret,
    pub queue_search_focus: FocusHandle,
    pub queue_search_tampil: Rc<bidang_teks::Keadaan>,
    pub queue_search_results: Vec<TrackRow>,
    pub queue_search_loading: bool,
    queue_search_gen: u64,
    /// Jumlah pesan obrolan baru yang belum dilihat (badge pada tab Debar).
    pub unread_count: usize,
    /// Penjaga rate-limit chat & antrean.
    pub rate: RateGuard,
    // Penjadwal internal (tanpa spam jaringan).
    poll_in_flight: bool,
    push_in_flight: bool,
    last_poll: Option<Instant>,
    last_heartbeat: Option<Instant>,
    last_host_push: Option<Instant>,
    last_host_sig: Option<(Option<String>, bool, u64)>,
    last_auto_seek: Option<Instant>,
    host_seq: i64,
}

impl DebarState {
    pub fn new(cx: &mut Context<Root>) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            room: None,
            members: Vec::new(),
            messages: Vec::new(),
            last_msg_id: 0,
            is_host: false,
            conn: DebarConn::Sync,
            last_drift_ms: 0,
            sub_tab: DebarSubTab::Chat,
            busy: false,
            error: None,
            join_input: String::new(),
            join_caret: text_input::Caret::default(),
            join_focus: cx.focus_handle(),
            join_tampil: Default::default(),
            chat_input: String::new(),
            chat_caret: text_input::Caret::default(),
            chat_focus: cx.focus_handle(),
            chat_tampil: Default::default(),
            queue_search_input: String::new(),
            queue_search_caret: text_input::Caret::default(),
            queue_search_focus: cx.focus_handle(),
            queue_search_tampil: Default::default(),
            queue_search_results: Vec::new(),
            queue_search_loading: false,
            queue_search_gen: 0,
            unread_count: 0,
            rate: RateGuard::default(),
            poll_in_flight: false,
            push_in_flight: false,
            last_poll: None,
            last_heartbeat: None,
            last_host_push: None,
            last_host_sig: None,
            last_auto_seek: None,
            host_seq: 1,
        }
    }

    pub fn active_code(&self) -> Option<&str> {
        self.room.as_ref().map(|r| r.code.as_str())
    }

    pub fn listener_count(&self) -> usize {
        self.members.len().max(usize::from(self.room.is_some()))
    }

    pub fn reset_room(&mut self) {
        self.room = None;
        self.members.clear();
        self.messages.clear();
        self.last_msg_id = 0;
        self.is_host = false;
        self.conn = DebarConn::Sync;
        self.last_drift_ms = 0;
        self.busy = false;
        self.error = None;
        self.poll_in_flight = false;
        self.push_in_flight = false;
        self.last_poll = None;
        self.last_heartbeat = None;
        self.last_host_push = None;
        self.last_host_sig = None;
        self.last_auto_seek = None;
        self.host_seq = 1;
        self.queue_search_input.clear();
        self.queue_search_caret = text_input::Caret::default();
        self.queue_search_results.clear();
        self.queue_search_loading = false;
        self.unread_count = 0;
    }

    /// Ringkasan singkat untuk Discord RPC saat berada di ruang Debar aktif.
    pub fn rpc_badge(&self) -> Option<String> {
        let code = self.active_code()?;
        let n = self.listener_count();
        Some(format!("Debar {code} · {n} pendengar"))
    }
}

async fn token_segar(
    sesi: &mut auth_sync::Session,
    auth_gen: u64,
    tx: &Sender<DebarEvent>,
) -> Result<String, DebarError> {
    let lama = sesi.access_token.clone();
    match auth_sync::pastikan_token_segar(sesi, auth_gen, false).await {
        Ok(tok) => {
            if tok != lama {
                let _ = tx.send(DebarEvent::SessionRefreshed {
                    auth_gen,
                    session: Box::new(sesi.clone()),
                });
            }
            Ok(tok)
        }
        Err(_) => Err(DebarError::Unauthorized),
    }
}

fn format_debar_err(err: DebarError, bahasa: kaset_core::i18n::Bahasa) -> String {
    match err {
        DebarError::Unauthorized => crate::ui::bi(
            bahasa,
            "Masuk dengan akun Kaset terlebih dahulu untuk memakai Debar.",
            "Please sign in to your Kaset account first to use Debar.",
        )
        .to_string(),
        DebarError::InvalidCode => crate::ui::bi(
            bahasa,
            "Kode ruang tidak valid (contoh: KST-7X9).",
            "Invalid room code (example: KST-7X9).",
        )
        .to_string(),
        DebarError::RoomNotFound => crate::ui::bi(
            bahasa,
            "Ruang Debar tidak ditemukan atau sudah ditutup.",
            "Debar room not found or already closed.",
        )
        .to_string(),
        DebarError::QueueLocked => crate::ui::bi(
            bahasa,
            "Antrean dikunci oleh Host.",
            "Queue is locked by the Host.",
        )
        .to_string(),
        DebarError::QueueFull => crate::ui::bi(
            bahasa,
            "Antrean bersama sudah penuh (maks 50 lagu).",
            "Shared queue is full (max 50 tracks).",
        )
        .to_string(),
        DebarError::Validation(s) => s,
        DebarError::Network(_) => crate::ui::bi(
            bahasa,
            "Koneksi ke server Debar bermasalah. Cek internetmu.",
            "Network error connecting to Debar. Check your connection.",
        )
        .to_string(),
        DebarError::Api { status, message } => {
            if message.contains("debar_rooms") || status == 404 {
                crate::ui::bi(
                    bahasa,
                    "Tabel Debar belum aktif di Supabase (jalankan migrasi 20261231_debar_rooms.sql).",
                    "Debar tables not initialized in Supabase (apply 20261231_debar_rooms.sql).",
                )
                .to_string()
            } else {
                format!("Server ({status}): {message}")
            }
        }
        DebarError::Payload(e) => format!("Respons server tidak valid: {e}"),
    }
}

impl Root {
    fn debar_callsign(&self) -> String {
        if let Some(p) = &self.social.my_profile {
            if !p.display_name.trim().is_empty() {
                return p.display_name.clone();
            }
        }
        if let Some(n) = &self.profile_display_name {
            if !n.trim().is_empty() {
                return n.clone();
            }
        }
        self.auth.nama().to_string()
    }

    fn debar_border_and_dev(&self) -> (String, bool) {
        if let Some(p) = &self.social.my_profile {
            return (p.equipped_border.clone(), p.is_dev);
        }
        (
            self.profile_rewards
                .equipped_border
                .clone()
                .unwrap_or_else(|| "default".into()),
            false,
        )
    }

    fn build_host_payload(
        &self,
        queue_open: bool,
        queue: Vec<DebarTrack>,
        seq: i64,
    ) -> HostPlaybackPayload {
        let now_ms = kaset_core::clock::trusted_now_ms(&self.state.db);
        let is_playing = matches!(self.audio_snap.status, PlaybackStatus::Playing);
        HostPlaybackPayload {
            video_id: self.selected_track.as_ref().map(|t| t.video_id.clone()),
            track_title: self.selected_track.as_ref().map(|t| t.title.clone()),
            track_artist: self.selected_track.as_ref().map(|t| t.artist.clone()),
            track_duration_ms: self.selected_track.as_ref().and_then(|t| t.duration_ms),
            is_playing,
            host_pos_ms: self.audio_snap.position_ms,
            host_sent_at_ms: now_ms,
            queue_open,
            queue,
            seq,
        }
    }

    /// Buka ruang Debar baru sebagai Host.
    pub(crate) fn debar_create_room(&mut self, cx: &mut Context<Self>) {
        if self.debar.busy {
            return;
        }
        let Some(mut sesi) = self.auth.session.clone() else {
            self.show_toast(
                self.bi(
                    "Masuk ke akun Kaset dulu untuk membuat ruang Debar.",
                    "Sign in to your Kaset account first to host a Debar room.",
                ),
                ToastKind::Info,
            );
            return;
        };
        let auth_gen = auth_sync::auth_gen_sekarang();
        let bahasa = self.bahasa_aktif();
        let callsign = self.debar_callsign();
        let (border_id, is_dev) = self.debar_border_and_dev();
        let initial = self.build_host_payload(true, Vec::new(), 1);
        let tx = self.debar.tx.clone();
        self.debar.busy = true;
        self.debar.error = None;
        cx.notify();

        self.rt.spawn(async move {
            let res = async {
                let tok = token_segar(&mut sesi, auth_gen, &tx).await?;
                let room = debar::create_room(
                    &tok,
                    &sesi.user_id,
                    &callsign,
                    &format!("Ruang {callsign}"),
                    &initial,
                )
                .await?;
                let _ = debar::heartbeat_member(
                    &tok,
                    &room.code,
                    &sesi.user_id,
                    &callsign,
                    &border_id,
                    is_dev,
                )
                .await;
                let _ = debar::send_message(
                    &tok,
                    &room.code,
                    &sesi.user_id,
                    "SYS",
                    "sys",
                    None,
                    &format!("Ruang {} dibuka oleh {callsign}.", room.code),
                )
                .await;
                Ok::<_, DebarError>(room)
            }
            .await
            .map_err(|e| format_debar_err(e, bahasa));
            let _ = tx.send(DebarEvent::RoomCreated {
                auth_gen,
                result: res,
            });
        });
    }

    /// Gabung ke ruang Debar memakai kode 6 karakter (`KST-7X9`) atau tautan.
    pub(crate) fn debar_join_room(&mut self, cx: &mut Context<Self>) {
        if self.debar.busy {
            return;
        }
        let raw = self.debar.join_input.clone();
        let code = match debar::normalize_room_code(&raw) {
            Ok(c) => c,
            Err(e) => {
                let msg = format_debar_err(e, self.bahasa_aktif());
                self.debar.error = Some(msg.clone());
                self.show_toast(msg, ToastKind::Danger);
                cx.notify();
                return;
            }
        };
        let Some(mut sesi) = self.auth.session.clone() else {
            self.show_toast(
                self.bi(
                    "Masuk ke akun Kaset dulu untuk bergabung ke ruang Debar.",
                    "Sign in to your Kaset account first to join a Debar room.",
                ),
                ToastKind::Info,
            );
            return;
        };
        let auth_gen = auth_sync::auth_gen_sekarang();
        let bahasa = self.bahasa_aktif();
        let callsign = self.debar_callsign();
        let (border_id, is_dev) = self.debar_border_and_dev();
        let tx = self.debar.tx.clone();
        self.debar.busy = true;
        self.debar.error = None;
        cx.notify();

        self.rt.spawn(async move {
            let res = async {
                let tok = token_segar(&mut sesi, auth_gen, &tx).await?;
                let snap = debar::fetch_snapshot(&tok, &code, 0).await?;
                if !snap.room.is_active {
                    return Err(DebarError::RoomNotFound);
                }
                let _ = debar::heartbeat_member(
                    &tok,
                    &snap.room.code,
                    &sesi.user_id,
                    &callsign,
                    &border_id,
                    is_dev,
                )
                .await;
                let _ = debar::send_message(
                    &tok,
                    &snap.room.code,
                    &sesi.user_id,
                    "SYS",
                    "sys",
                    None,
                    &format!("{callsign} bergabung ke ruang."),
                )
                .await;
                debar::fetch_snapshot(&tok, &snap.room.code, 0).await
            }
            .await
            .map_err(|e| format_debar_err(e, bahasa));
            let _ = tx.send(DebarEvent::RoomJoined {
                auth_gen,
                result: res,
            });
        });
    }

    /// Keluar dari ruang Debar (menutup ruang bila pengguna adalah Host).
    pub(crate) fn debar_leave_room(&mut self, cx: &mut Context<Self>) {
        let Some(room) = self.debar.room.clone() else {
            return;
        };
        let is_host = self.debar.is_host;
        self.debar.reset_room();
        self.show_toast(
            if is_host {
                self.bi("Ruang Debar ditutup.", "Debar room closed.")
            } else {
                self.bi("Keluar dari ruang Debar.", "Left the Debar room.")
            },
            ToastKind::Info,
        );
        cx.notify();

        if let Some(mut sesi) = self.auth.session.clone() {
            let auth_gen = auth_sync::auth_gen_sekarang();
            let tx = self.debar.tx.clone();
            let code = room.code;
            self.rt.spawn(async move {
                if let Ok(tok) = token_segar(&mut sesi, auth_gen, &tx).await {
                    let _ = debar::leave_room(&tok, &code, &sesi.user_id, is_host).await;
                }
            });
        }
    }

    /// Toggle izin penambahan antrean oleh pendengar (khusus Host).
    pub(crate) fn debar_toggle_queue_open(&mut self, cx: &mut Context<Self>) {
        if !self.debar.is_host {
            return;
        }
        if let Some(room) = self.debar.room.as_mut() {
            room.queue_open = !room.queue_open;
            self.debar.last_host_push = None;
            cx.notify();
        }
    }

    /// Apakah pengguna saat ini diizinkan menambah lagu ke antrean bersama Debar.
    pub(crate) fn debar_can_enqueue(&self) -> bool {
        self.debar
            .room
            .as_ref()
            .is_some_and(|r| self.debar.is_host || r.queue_open)
    }

    /// Tambahkan lagu tertentu (dari pencarian Debar, quick-pick, atau menu `•••`)
    /// ke antrean bersama Debar tanpa mengganggu lagu yang sedang diputar.
    pub(crate) fn debar_enqueue_track(&mut self, trk: TrackRow, cx: &mut Context<Self>) {
        let Some(room) = self.debar.room.clone() else {
            return;
        };
        if !self.debar.is_host && !room.queue_open {
            self.show_toast(
                self.bi("Antrean dikunci oleh Host.", "Queue is locked by the Host."),
                ToastKind::Info,
            );
            cx.notify();
            return;
        }
        if !self.debar.rate.allow_queue(Instant::now()) {
            self.show_toast(
                self.bi(
                    "Tunggu 3 detik sebelum menambah lagu lagi.",
                    "Wait 3 seconds before queuing another track.",
                ),
                ToastKind::Info,
            );
            cx.notify();
            return;
        }
        let Some(mut sesi) = self.auth.session.clone() else {
            return;
        };
        let auth_gen = auth_sync::auth_gen_sekarang();
        let bahasa = self.bahasa_aktif();
        let added_by = self.debar_callsign();
        let item = DebarTrack {
            uid: debar::new_item_uid(),
            video_id: trk.video_id.clone(),
            title: trk.title.clone(),
            artist: trk.artist.clone(),
            duration_ms: trk.duration_ms,
            added_by,
        };
        let code = room.code;
        let tx = self.debar.tx.clone();
        self.rt.spawn(async move {
            let res = async {
                let tok = token_segar(&mut sesi, auth_gen, &tx).await?;
                debar::enqueue_track(&tok, &code, &item).await
            }
            .await
            .map_err(|e| format_debar_err(e, bahasa));
            let _ = tx.send(DebarEvent::QueueUpdated {
                auth_gen,
                room_code: code,
                result: res,
            });
        });
        cx.notify();
    }

    /// Tambahkan lagu yang sedang dipilih/diputar ke antrean bersama Debar.
    #[allow(dead_code)]
    pub(crate) fn debar_enqueue_current_track(&mut self, cx: &mut Context<Self>) {
        let Some(trk) = self.selected_track.clone() else {
            self.show_toast(
                self.bi(
                    "Pilih atau putar lagu dulu untuk ditambahkan ke antrean Debar.",
                    "Select or play a track first to add to the Debar queue.",
                ),
                ToastKind::Info,
            );
            cx.notify();
            return;
        };
        self.debar_enqueue_track(trk, cx);
    }

    /// Cari lagu cepat langsung dari dalam tab Antrean Debar.
    pub(crate) fn debar_search_queue_tracks(&mut self, cx: &mut Context<Self>) {
        let q = self.debar.queue_search_input.trim().to_string();
        if q.is_empty() {
            self.debar.queue_search_results.clear();
            self.debar.queue_search_loading = false;
            cx.notify();
            return;
        }
        self.debar.queue_search_gen = self.debar.queue_search_gen.wrapping_add(1);
        let gen = self.debar.queue_search_gen;
        self.debar.queue_search_loading = true;
        let state = std::sync::Arc::clone(&self.state);
        let tx = self.debar.tx.clone();
        cx.notify();

        self.rt.spawn(async move {
            if !state.catalog_is_live() {
                state.upgrade_catalog().await;
            }
            let res = state
                .catalog()
                .search(&q)
                .await
                .map(|r| {
                    r.tracks
                        .into_iter()
                        .take(6)
                        .map(|t| TrackRow::from_track(&t))
                        .collect()
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(DebarEvent::QueueSearchResult { gen, result: res });
        });
    }

    /// Host mengambil lagu teratas dari antrean bersama Debar (dipakai auto-next).
    pub(crate) fn debar_host_pop_next_queued(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<TrackRow> {
        if !self.debar.is_host {
            return None;
        }
        let item = self.debar.room.as_mut().and_then(|r| {
            if r.queue.is_empty() {
                None
            } else {
                Some(r.queue.remove(0))
            }
        })?;
        self.debar.last_host_push = None;
        cx.notify();
        Some(TrackRow {
            video_id: item.video_id,
            title: item.title,
            artist: item.artist,
            duration_ms: item.duration_ms,
        })
    }

    /// Host memutar langsung satu lagu dari antrean bersama lalu menghapusnya dari antrean.
    pub(crate) fn debar_host_play_queued(&mut self, uid: &str, cx: &mut Context<Self>) {
        if !self.debar.is_host {
            return;
        }
        let picked = if let Some(room) = self.debar.room.as_mut() {
            if let Some(pos) = room.queue.iter().position(|q| q.uid == uid) {
                Some(room.queue.remove(pos))
            } else {
                None
            }
        } else {
            None
        };
        if let Some(item) = picked {
            let row = TrackRow {
                video_id: item.video_id,
                title: item.title,
                artist: item.artist,
                duration_ms: item.duration_ms,
            };
            self.start_playback(row, cx);
            self.debar.last_host_push = None;
            cx.notify();
        }
    }

    /// Host menghapus satu lagu dari antrean bersama.
    pub(crate) fn debar_host_remove_queued(&mut self, uid: &str, cx: &mut Context<Self>) {
        if !self.debar.is_host {
            return;
        }
        if let Some(room) = self.debar.room.as_mut() {
            room.queue.retain(|q| q.uid != uid);
            self.debar.last_host_push = None;
            cx.notify();
        }
    }

    /// Kirim pesan teks dari kolom obrolan Debar.
    pub(crate) fn debar_send_chat(&mut self, cx: &mut Context<Self>) {
        let teks = self.debar.chat_input.clone();
        if teks.trim().is_empty() {
            return;
        }
        self.debar_send_message_inner("msg", None, &teks, cx);
        self.debar.chat_input.clear();
        self.debar.chat_caret = text_input::Caret::default();
        cx.notify();
    }

    /// Kirim quick-stamp taktis (`[FIRE]`, `[REPLAY]`, `[VIBE]`, `[SYNC OK]`).
    pub(crate) fn debar_send_stamp(
        &mut self,
        code: &'static str,
        text: &'static str,
        cx: &mut Context<Self>,
    ) {
        self.debar_send_message_inner("stamp", Some(code), text, cx);
    }

    fn debar_send_message_inner(
        &mut self,
        kind: &'static str,
        stamp_code: Option<&'static str>,
        body: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(room) = self.debar.room.clone() else {
            return;
        };
        if !self.debar.rate.allow_chat(Instant::now()) {
            self.show_toast(
                self.bi(
                    "Pelan-pelan — tunggu sebentar sebelum kirim lagi.",
                    "Slow down — wait a moment before sending again.",
                ),
                ToastKind::Info,
            );
            return;
        }
        let Some(mut sesi) = self.auth.session.clone() else {
            return;
        };
        let auth_gen = auth_sync::auth_gen_sekarang();
        let bahasa = self.bahasa_aktif();
        let author = self.debar_callsign();
        let body_owned = body.to_string();
        let code = room.code;
        let tx = self.debar.tx.clone();
        self.rt.spawn(async move {
            let res = async {
                let tok = token_segar(&mut sesi, auth_gen, &tx).await?;
                debar::send_message(
                    &tok,
                    &code,
                    &sesi.user_id,
                    &author,
                    kind,
                    stamp_code,
                    &body_owned,
                )
                .await
            }
            .await
            .map_err(|e| format_debar_err(e, bahasa));
            let _ = tx.send(DebarEvent::MessageSent {
                auth_gen,
                room_code: code,
                result: res,
            });
        });
        cx.notify();
    }

    /// Paksa resync posisi lokal pendengar ke posisi target Host sekarang juga.
    pub(crate) fn debar_manual_resync(&mut self, cx: &mut Context<Self>) {
        if self.debar.is_host {
            return;
        }
        let Some(room) = self.debar.room.clone() else {
            return;
        };
        let now_ms = kaset_core::clock::trusted_now_ms(&self.state.db);
        let target = debar::target_position_ms(&room, now_ms);
        self.seek_to_ms(target as i64, cx);
        self.debar.conn = if room.is_playing {
            DebarConn::Sync
        } else {
            DebarConn::HostPaused
        };
        self.debar.last_drift_ms = 0;
        self.debar.last_auto_seek = Some(Instant::now());
        self.show_toast(
            self.bi("Posisi disamakan ulang dengan Host.", "Resynced with Host."),
            ToastKind::Ok,
        );
        cx.notify();
    }

    /// Terapkan state ruang ke player lokal pendengar (ganti lagu, jeda/putar, drift seek).
    fn reconcile_listener_playback(
        &mut self,
        room: &DebarRoom,
        server_now_ms: i64,
        cx: &mut Context<Self>,
    ) {
        let Some(host_vid) = room.video_id.as_deref().filter(|v| !v.is_empty()) else {
            return;
        };
        let cur_vid = self.selected_track.as_ref().map(|t| t.video_id.as_str());
        let target_ms = debar::target_position_ms(room, server_now_ms);

        // 1. Lagu berubah -> langsung putar lagu Host.
        if cur_vid != Some(host_vid) {
            let row = TrackRow {
                video_id: host_vid.to_string(),
                title: room
                    .track_title
                    .clone()
                    .unwrap_or_else(|| "Track Debar".into()),
                artist: room.track_artist.clone().unwrap_or_default(),
                duration_ms: room.track_duration_ms,
            };
            self.start_playback(row, cx);
            if target_ms > 1_500 {
                let gen = self.play_gen.load(std::sync::atomic::Ordering::SeqCst);
                self.audio.set_mulai(gen, target_ms);
            }
            self.debar.last_auto_seek = Some(Instant::now());
            self.debar.conn = if room.is_playing {
                DebarConn::Sync
            } else {
                DebarConn::HostPaused
            };
            return;
        }

        // Jangan mengganggu saat stream sedang resolving/loading/buffering.
        if self.resolving_track_id.is_some()
            || self.audio_snap.buffering
            || matches!(self.audio_snap.status, PlaybackStatus::Loading)
        {
            return;
        }

        // 2. Cocokkan status putar / jeda dengan Host.
        let local_playing = matches!(self.audio_snap.status, PlaybackStatus::Playing);
        let local_paused = matches!(self.audio_snap.status, PlaybackStatus::Paused);
        if !room.is_playing {
            if local_playing {
                self.toggle_pause(cx);
            }
            self.debar.conn = DebarConn::HostPaused;
            self.debar.last_drift_ms = 0;
            return;
        } else if local_paused {
            self.toggle_pause(cx);
        }

        // 3. Evaluasi drift 3-zona (<=350ms abaikan, 350..1800ms soft seek, >1800ms hard seek).
        let (signed_drift, action) = debar::evaluate_drift(self.audio_snap.position_ms, target_ms);
        self.debar.last_drift_ms = signed_drift;
        let can_auto_seek = self
            .debar
            .last_auto_seek
            .is_none_or(|t| t.elapsed() >= AUTO_SEEK_COOLDOWN);

        match action {
            DriftAction::Ignore => {
                self.debar.conn = DebarConn::Sync;
            }
            DriftAction::SoftSeek(tgt) => {
                self.debar.conn = DebarConn::Sync;
                if can_auto_seek {
                    self.seek_to_ms(tgt as i64, cx);
                    self.debar.last_auto_seek = Some(Instant::now());
                }
            }
            DriftAction::HardSeek(tgt) => {
                self.debar.conn = DebarConn::Drift(signed_drift);
                if can_auto_seek {
                    self.seek_to_ms(tgt as i64, cx);
                    self.debar.last_auto_seek = Some(Instant::now());
                }
            }
        }
    }

    /// Dipanggil dari timer poll 250 ms di `init.rs`: konsumsi event latar & jadwalkan sync.
    pub(crate) fn poll_debar(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        let cur_auth_gen = auth_sync::auth_gen_sekarang();

        let mut drained = Vec::new();
        while let Ok(ev) = self.debar.rx.try_recv() {
            drained.push(ev);
        }

        for ev in drained {
            match ev {
                DebarEvent::SessionRefreshed { auth_gen, session } => {
                    if auth_gen == cur_auth_gen {
                        self.auth.session = Some(*session);
                    }
                }
                DebarEvent::RoomCreated { auth_gen, result } => {
                    if auth_gen != cur_auth_gen {
                        continue;
                    }
                    self.debar.busy = false;
                    match result {
                        Ok(room) => {
                            let code = room.code.clone();
                            self.debar.room = Some(room);
                            self.debar.is_host = true;
                            self.debar.conn = DebarConn::Sync;
                            self.debar.host_seq = 1;
                            self.debar.last_poll = None;
                            self.debar.last_heartbeat = Some(Instant::now());
                            self.debar.last_host_push = Some(Instant::now());
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(code.clone()));
                            self.show_toast(
                                format!(
                                    "{} {code} {}",
                                    self.bi("Ruang Debar", "Debar room"),
                                    self.bi("dibuka · kode disalin!", "opened · code copied!")
                                ),
                                ToastKind::Ok,
                            );
                        }
                        Err(e) => {
                            self.debar.error = Some(e.clone());
                            self.show_toast(e, ToastKind::Danger);
                        }
                    }
                    changed = true;
                }
                DebarEvent::RoomJoined { auth_gen, result } => {
                    if auth_gen != cur_auth_gen {
                        continue;
                    }
                    self.debar.busy = false;
                    match result {
                        Ok(snap) => {
                            let my_uid = self
                                .auth
                                .session
                                .as_ref()
                                .map(|s| s.user_id.as_str())
                                .unwrap_or("");
                            let is_host = snap.room.host_user_id == my_uid;
                            let code = snap.room.code.clone();
                            let room_copy = snap.room.clone();
                            self.debar.is_host = is_host;
                            self.debar.room = Some(snap.room);
                            self.debar.members = snap.members;
                            if let Some(last) = snap.new_messages.last() {
                                self.debar.last_msg_id = last.id;
                            }
                            debar::append_messages_capped(
                                &mut self.debar.messages,
                                snap.new_messages,
                            );
                            self.debar.join_input.clear();
                            self.debar.join_caret = text_input::Caret::default();
                            self.debar.last_poll = Some(Instant::now());
                            self.debar.last_heartbeat = Some(Instant::now());
                            self.show_toast(
                                format!(
                                    "{} {code}",
                                    self.bi("Tergabung ke ruang Debar", "Joined Debar room")
                                ),
                                ToastKind::Ok,
                            );
                            if !is_host {
                                self.reconcile_listener_playback(
                                    &room_copy,
                                    snap.server_now_ms,
                                    cx,
                                );
                            }
                        }
                        Err(e) => {
                            self.debar.error = Some(e.clone());
                            self.show_toast(e, ToastKind::Danger);
                        }
                    }
                    changed = true;
                }
                DebarEvent::SnapshotPolled {
                    auth_gen,
                    room_code,
                    result,
                } => {
                    if auth_gen != cur_auth_gen {
                        continue;
                    }
                    self.debar.poll_in_flight = false;
                    if self.debar.active_code() != Some(room_code.as_str()) {
                        continue;
                    }
                    match result {
                        Ok(snap) => {
                            self.debar.error = None;
                            if !snap.room.is_active && !self.debar.is_host {
                                self.debar.reset_room();
                                self.show_toast(
                                    self.bi(
                                        "Host telah menutup ruang Debar.",
                                        "Host closed the Debar room.",
                                    ),
                                    ToastKind::Info,
                                );
                                changed = true;
                                continue;
                            }
                            self.debar.members = snap.members;
                            let my_uid = self
                                .auth
                                .session
                                .as_ref()
                                .map(|s| s.user_id.as_str())
                                .unwrap_or("");
                            let sedang_lihat_chat = self.panel_open
                                && !self.right_now_playing
                                && self.panel_tab == crate::queue_panel::PanelTab::Debar
                                && self.debar.sub_tab == DebarSubTab::Chat;
                            let mut baru_dari_teman = 0usize;
                            for m in &snap.new_messages {
                                if m.id > self.debar.last_msg_id && m.user_id != my_uid {
                                    baru_dari_teman += 1;
                                }
                            }
                            if let Some(last) = snap.new_messages.last() {
                                self.debar.last_msg_id = self.debar.last_msg_id.max(last.id);
                            }
                            debar::append_messages_capped(
                                &mut self.debar.messages,
                                snap.new_messages,
                            );
                            if !sedang_lihat_chat && baru_dari_teman > 0 {
                                self.debar.unread_count =
                                    self.debar.unread_count.saturating_add(baru_dari_teman);
                            }
                            if self.debar.is_host {
                                // Hormati lagu yang ditambahkan pendengar ke antrean bersama.
                                let mut ada_request_baru: Option<String> = None;
                                if let Some(cur) = self.debar.room.as_mut() {
                                    if snap.room.seq > cur.seq {
                                        if snap.room.queue.len() > cur.queue.len() {
                                            if let Some(last_item) = snap.room.queue.last() {
                                                ada_request_baru = Some(format!(
                                                    "{} (+{})",
                                                    last_item.title, last_item.added_by
                                                ));
                                            }
                                        }
                                        cur.queue = snap.room.queue;
                                        cur.seq = snap.room.seq;
                                    }
                                }
                                if let Some(info) = ada_request_baru {
                                    self.show_toast(
                                        format!(
                                            "{}: {info}",
                                            self.bi("Antrean Debar baru", "New Debar request")
                                        ),
                                        ToastKind::Info,
                                    );
                                }
                                self.debar.conn = DebarConn::Sync;
                            } else {
                                let room_copy = snap.room.clone();
                                self.debar.room = Some(snap.room);
                                self.reconcile_listener_playback(
                                    &room_copy,
                                    snap.server_now_ms,
                                    cx,
                                );
                            }
                        }
                        Err(e) => {
                            self.debar.conn = DebarConn::Reconnecting;
                            self.debar.error = Some(e);
                        }
                    }
                    changed = true;
                }
                DebarEvent::HostPushed {
                    auth_gen,
                    room_code,
                    result,
                } => {
                    if auth_gen != cur_auth_gen {
                        continue;
                    }
                    self.debar.push_in_flight = false;
                    if self.debar.active_code() != Some(room_code.as_str()) {
                        continue;
                    }
                    if let Err(e) = result {
                        self.debar.conn = DebarConn::Reconnecting;
                        self.debar.error = Some(e);
                        changed = true;
                    }
                }
                DebarEvent::QueueUpdated {
                    auth_gen,
                    room_code,
                    result,
                } => {
                    if auth_gen != cur_auth_gen
                        || self.debar.active_code() != Some(room_code.as_str())
                    {
                        continue;
                    }
                    match result {
                        Ok(queue) => {
                            if let Some(r) = self.debar.room.as_mut() {
                                r.queue = queue;
                            }
                            self.show_toast(
                                self.bi(
                                    "Lagu ditambahkan ke antrean Debar.",
                                    "Track added to Debar queue.",
                                ),
                                ToastKind::Ok,
                            );
                        }
                        Err(e) => self.show_toast(e, ToastKind::Danger),
                    }
                    changed = true;
                }
                DebarEvent::MessageSent {
                    auth_gen,
                    room_code,
                    result,
                } => {
                    if auth_gen != cur_auth_gen
                        || self.debar.active_code() != Some(room_code.as_str())
                    {
                        continue;
                    }
                    match result {
                        Ok(msg) => {
                            self.debar.last_msg_id = self.debar.last_msg_id.max(msg.id);
                            debar::append_messages_capped(&mut self.debar.messages, vec![msg]);
                        }
                        Err(e) => self.show_toast(e, ToastKind::Danger),
                    }
                    changed = true;
                }
                DebarEvent::QueueSearchResult { gen, result } => {
                    if gen != self.debar.queue_search_gen {
                        continue;
                    }
                    self.debar.queue_search_loading = false;
                    match result {
                        Ok(rows) => self.debar.queue_search_results = rows,
                        Err(e) => self.show_toast(e, ToastKind::Danger),
                    }
                    changed = true;
                }
            }
        }

        // Jadwalkan poll ruang, heartbeat presence, dan push Host jika sedang di ruang aktif.
        let Some(room) = self.debar.room.clone() else {
            if changed {
                cx.notify();
            }
            return;
        };
        let Some(sesi) = self.auth.session.clone() else {
            self.debar.reset_room();
            cx.notify();
            return;
        };

        let now = Instant::now();
        let need_poll = !self.debar.poll_in_flight
            && self
                .debar
                .last_poll
                .is_none_or(|t| now.saturating_duration_since(t) >= POLL_INTERVAL);
        if need_poll {
            self.debar.poll_in_flight = true;
            self.debar.last_poll = Some(now);
            let need_hb = self
                .debar
                .last_heartbeat
                .is_none_or(|t| now.saturating_duration_since(t) >= HEARTBEAT_INTERVAL);
            if need_hb {
                self.debar.last_heartbeat = Some(now);
            }
            let mut s = sesi.clone();
            let code = room.code.clone();
            let after_id = self.debar.last_msg_id;
            let callsign = self.debar_callsign();
            let (border_id, is_dev) = self.debar_border_and_dev();
            let bahasa = self.bahasa_aktif();
            let tx = self.debar.tx.clone();
            self.rt.spawn(async move {
                let res = async {
                    let tok = token_segar(&mut s, cur_auth_gen, &tx).await?;
                    if need_hb {
                        let _ = debar::heartbeat_member(
                            &tok, &code, &s.user_id, &callsign, &border_id, is_dev,
                        )
                        .await;
                    }
                    debar::fetch_snapshot(&tok, &code, after_id).await
                }
                .await
                .map_err(|e| format_debar_err(e, bahasa));
                let _ = tx.send(DebarEvent::SnapshotPolled {
                    auth_gen: cur_auth_gen,
                    room_code: code,
                    result: res,
                });
            });
        }

        // Jika Host: dorong state saat lagu/play/seek berubah atau tiap 4 detik.
        if self.debar.is_host && !self.debar.push_in_flight {
            let cur_vid = self.selected_track.as_ref().map(|t| t.video_id.clone());
            let cur_play = matches!(self.audio_snap.status, PlaybackStatus::Playing);
            let cur_pos = self.audio_snap.position_ms;
            let state_changed = match &self.debar.last_host_sig {
                None => true,
                Some((v, p, pos)) => {
                    *v != cur_vid || *p != cur_play || cur_pos.abs_diff(*pos) > 2_500
                }
            };
            let periodic = self
                .debar
                .last_host_push
                .is_none_or(|t| now.saturating_duration_since(t) >= HOST_HEARTBEAT_INTERVAL);
            if state_changed || periodic {
                self.debar.push_in_flight = true;
                self.debar.last_host_push = Some(now);
                self.debar.last_host_sig = Some((cur_vid, cur_play, cur_pos));
                self.debar.host_seq += 1;
                let seq = self.debar.host_seq;
                let payload = self.build_host_payload(room.queue_open, room.queue.clone(), seq);
                let mut s = sesi;
                let code = room.code;
                let bahasa = self.bahasa_aktif();
                let tx = self.debar.tx.clone();
                self.rt.spawn(async move {
                    let res = async {
                        let tok = token_segar(&mut s, cur_auth_gen, &tx).await?;
                        debar::push_host_state(&tok, &code, &payload).await?;
                        Ok::<_, DebarError>(())
                    }
                    .await
                    .map_err(|e| format_debar_err(e, bahasa));
                    let _ = tx.send(DebarEvent::HostPushed {
                        auth_gen: cur_auth_gen,
                        room_code: code,
                        result: res,
                    });
                });
            }
        }

        if changed {
            cx.notify();
        }
    }
}
