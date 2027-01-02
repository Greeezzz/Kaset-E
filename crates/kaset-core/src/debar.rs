//! Kaset Debar (Dengar Bareng Real-Time): domain murni & klien Supabase.
//!
//! Fitur:
//! - Kode ruang ringkas `KST-XXX` (karakter tanpa ambigu `0/O/1/I`).
//! - Sinkronisasi posisi pemutaran 3-zona memakai [`crate::clock::TrustedClock`]
//!   (`<= 350ms` abaikan, `350..1800ms` soft seek, `> 1800ms` hard seek + RESYNC).
//! - Antrean bersama (maks 50 lagu, izin `queue_open` dikontrol Host).
//! - Obrolan ephemeral + quick stamps (`[FIRE]`, `[REPLAY]`, `[VIBE]`, `[SYNC OK]`),
//!   dibatasi 200 karakter & ring buffer 100 pesan di RAM.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::auth::{SUPABASE_ANON_KEY, SUPABASE_URL};
use crate::clock;
use crate::http_client;

/// Batas drift yang diabaikan agar pemutaran tidak tersendat / re-buffer
/// (memperhitungkan resolusi header HTTP `Date` 1 detik + jitter jaringan).
pub const DRIFT_IGNORE_MS: u64 = 1_200;
/// Ambang drift besar yang memicu hard seek & banner RESYNC.
pub const DRIFT_HARD_MS: u64 = 3_200;
/// Maksimal kompensasi transit jaringan agar paket basi tidak melompat jauh.
const MAX_TRANSIT_COMP_MS: i64 = 15_000;
/// Batas ring buffer obrolan di RAM.
pub const MAX_CHAT_HISTORY: usize = 100;
/// Panjang maksimum isi pesan obrolan.
pub const MAX_CHAT_LEN: usize = 200;
/// Kapasitas maksimum antrean bersama.
pub const MAX_SHARED_QUEUE: usize = 50;
/// Jeda minimum antar pengiriman pesan obrolan (anti-spam).
pub const CHAT_COOLDOWN: Duration = Duration::from_millis(1_200);
/// Jeda minimum antar penambahan lagu ke antrean bersama.
pub const QUEUE_COOLDOWN: Duration = Duration::from_secs(3);

const HTTP_TIMEOUT: Duration = Duration::from_secs(12);
const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Quick stamps siap pakai di ruang Debar.
pub const QUICK_STAMPS: &[(&str, &str)] = &[
    ("[FIRE]", "Bagian ini padat, lanjut!"),
    ("[REPLAY]", "Boleh ulang lagu ini nanti."),
    ("[VIBE]", "Atmosfernya cocok banget."),
    ("[SYNC OK]", "Sinyal bersih tanpa putus!"),
];

#[derive(Debug, Error)]
pub enum DebarError {
    #[error("kode ruang tidak valid (contoh: KST-7X9)")]
    InvalidCode,
    #[error("sesi login diperlukan untuk Debar")]
    Unauthorized,
    #[error("ruang Debar tidak ditemukan atau sudah ditutup")]
    RoomNotFound,
    #[error("antrean dikunci oleh Host")]
    QueueLocked,
    #[error("antrean bersama sudah penuh (maks 50 lagu)")]
    QueueFull,
    #[error("{0}")]
    Validation(String),
    #[error("jaringan bermasalah: {0}")]
    Network(String),
    #[error("Supabase menolak permintaan ({status}): {message}")]
    Api { status: u16, message: String },
    #[error("respons server tidak valid: {0}")]
    Payload(String),
}

/// Satu item lagu pada antrean bersama Debar.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DebarTrack {
    pub uid: String,
    pub video_id: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub added_by: String,
}

/// Snapshot keadaan ruang Debar dari Supabase (`public.debar_rooms`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DebarRoom {
    pub code: String,
    #[serde(default)]
    pub name: String,
    pub host_user_id: String,
    #[serde(default)]
    pub host_name: String,
    #[serde(default)]
    pub video_id: Option<String>,
    #[serde(default)]
    pub track_title: Option<String>,
    #[serde(default)]
    pub track_artist: Option<String>,
    #[serde(default)]
    pub track_duration_ms: Option<u64>,
    #[serde(default)]
    pub is_playing: bool,
    #[serde(default)]
    pub host_pos_ms: u64,
    #[serde(default)]
    pub host_sent_at_ms: i64,
    #[serde(default = "default_true")]
    pub queue_open: bool,
    #[serde(default)]
    pub queue: Vec<DebarTrack>,
    #[serde(default)]
    pub seq: i64,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_true() -> bool {
    true
}

/// Peserta aktif di ruang Debar (`public.debar_members`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DebarMember {
    pub room_code: String,
    pub user_id: String,
    pub callsign: String,
    #[serde(default)]
    pub border_id: String,
    #[serde(default)]
    pub is_dev: bool,
    #[serde(default)]
    pub last_seen_at: Option<String>,
}

/// Pesan atau quick-stamp ephemeral (`public.debar_messages`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DebarMessage {
    pub id: i64,
    pub room_code: String,
    pub user_id: String,
    pub author: String,
    #[serde(default = "default_msg_kind")]
    pub kind: String,
    #[serde(default)]
    pub stamp_code: Option<String>,
    pub body: String,
    #[serde(default)]
    pub created_at: Option<String>,
}

fn default_msg_kind() -> String {
    "msg".to_string()
}

/// Paket hasil poll ruang Debar.
#[derive(Debug, Clone)]
pub struct DebarSnapshot {
    pub room: DebarRoom,
    pub members: Vec<DebarMember>,
    pub new_messages: Vec<DebarMessage>,
    pub server_now_ms: i64,
}

/// Hasil evaluasi drift 3-zona antara posisi lokal dan posisi target Host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriftAction {
    /// Selisih `<= 350 ms`: biarkan berjalan mulus tanpa seek.
    Ignore,
    /// Selisih `351..=1800 ms`: koreksi ringan di latar.
    SoftSeek(u64),
    /// Selisih `> 1800 ms`: lompat langsung & tandai status DRIFT.
    HardSeek(u64),
}

/// Buat ID unik untuk satu item antrean Debar.
pub fn new_item_uid() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Buat kode kanal baru berformat `KST-XXX` (karakter jelas tanpa 0/O/1/I).
pub fn generate_room_code() -> String {
    let u = uuid::Uuid::new_v4();
    let b = u.as_bytes();
    let mut out = String::from("KST-");
    for &byte in &b[..3] {
        let ch = ALPHABET[(byte as usize) % ALPHABET.len()] as char;
        out.push(ch);
    }
    out
}

/// Validasi & normalisasi kode ruang dari input bebas (`KST-7X9`, `kst7x9`,
/// `kaset://debar/KST-7X9`, atau `https://.../debar/KST-7X9`).
pub fn normalize_room_code(raw: &str) -> Result<String, DebarError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DebarError::InvalidCode);
    }
    let extracted = if let Some(rest) = trimmed.strip_prefix("kaset://debar/") {
        rest.split(['?', '#', '/']).next().unwrap_or("")
    } else if let Some(idx) = trimmed.to_ascii_lowercase().find("/debar/") {
        trimmed[idx + 7..]
            .split(['?', '#', '/'])
            .next()
            .unwrap_or("")
    } else {
        trimmed
    };

    let upper: String = extracted
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();

    // Terima `KST7X9` dan ubah jadi `KST-7X9`.
    let formatted = if upper.len() == 6 && upper.starts_with("KST") && !upper.contains('-') {
        format!("KST-{}", &upper[3..])
    } else {
        upper
    };

    if !(4..=12).contains(&formatted.len())
        || !formatted
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(DebarError::InvalidCode);
    }
    Ok(formatted)
}

/// Hitung posisi target (ms) yang seharusnya sedang diputar sekarang oleh pendengar.
pub fn target_position_ms(room: &DebarRoom, trusted_now_ms: i64) -> u64 {
    let base = room.host_pos_ms;
    let target = if room.is_playing && room.host_sent_at_ms > 0 {
        let elapsed = (trusted_now_ms - room.host_sent_at_ms).clamp(0, MAX_TRANSIT_COMP_MS) as u64;
        base.saturating_add(elapsed)
    } else {
        base
    };
    match room.track_duration_ms.filter(|&d| d > 0) {
        Some(dur) => target.min(dur),
        None => target,
    }
}

/// Evaluasi drift 3-zona: kembalikan `(signed_drift_ms, DriftAction)`.
/// Nilai `signed_drift_ms` positif berarti lokal tertinggal di belakang Host.
pub fn evaluate_drift(local_pos_ms: u64, target_pos_ms: u64) -> (i64, DriftAction) {
    let signed = target_pos_ms as i64 - local_pos_ms as i64;
    let abs = signed.unsigned_abs();
    let action = if abs <= DRIFT_IGNORE_MS {
        DriftAction::Ignore
    } else if abs <= DRIFT_HARD_MS {
        DriftAction::SoftSeek(target_pos_ms)
    } else {
        DriftAction::HardSeek(target_pos_ms)
    };
    (signed, action)
}

/// Bersihkan dan potong teks pesan obrolan ke batas 200 karakter.
pub fn sanitize_chat_body(raw: &str) -> Result<String, DebarError> {
    let clean = raw.trim();
    if clean.is_empty() {
        return Err(DebarError::Validation("Pesan tidak boleh kosong.".into()));
    }
    let clipped: String = clean.chars().take(MAX_CHAT_LEN).collect();
    Ok(clipped)
}

/// Gabungkan pesan baru ke ring buffer RAM (dedupe by `id`, maks 100 pesan).
pub fn append_messages_capped(target: &mut Vec<DebarMessage>, incoming: Vec<DebarMessage>) {
    for msg in incoming {
        if target.iter().any(|existing| existing.id == msg.id) {
            continue;
        }
        target.push(msg);
    }
    if target.len() > MAX_CHAT_HISTORY {
        let excess = target.len() - MAX_CHAT_HISTORY;
        target.drain(..excess);
    }
}

/// Penjaga rate-limit sederhana di memori klien.
#[derive(Debug, Default)]
pub struct RateGuard {
    last_chat: Option<Instant>,
    last_queue: Option<Instant>,
}

impl RateGuard {
    pub fn allow_chat(&mut self, now: Instant) -> bool {
        if let Some(prev) = self.last_chat {
            if now.saturating_duration_since(prev) < CHAT_COOLDOWN {
                return false;
            }
        }
        self.last_chat = Some(now);
        true
    }

    pub fn allow_queue(&mut self, now: Instant) -> bool {
        if let Some(prev) = self.last_queue {
            if now.saturating_duration_since(prev) < QUEUE_COOLDOWN {
                return false;
            }
        }
        self.last_queue = Some(now);
        true
    }
}

// ============================================================================
// Klien HTTP Supabase PostgREST untuk Debar
// ============================================================================

fn client() -> Result<reqwest::Client, DebarError> {
    http_client::new_client_with_timeout(HTTP_TIMEOUT)
        .map_err(|e| DebarError::Network(e.to_string()))
}

fn system_now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn sync_clock_from_response(resp: &reqwest::Response) -> i64 {
    if let Some(date) = resp
        .headers()
        .get(reqwest::header::DATE)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(ms) = clock::sync_from_http_date(date) {
            return ms;
        }
    }
    system_now_ms()
}

fn auth_headers(
    req: reqwest::RequestBuilder,
    access_token: &str,
) -> Result<reqwest::RequestBuilder, DebarError> {
    if access_token.trim().is_empty() {
        return Err(DebarError::Unauthorized);
    }
    Ok(req
        .header("apikey", SUPABASE_ANON_KEY)
        .header("Authorization", format!("Bearer {access_token}")))
}

async fn check_status(resp: reqwest::Response) -> Result<(String, i64), DebarError> {
    let status = resp.status().as_u16();
    let server_ms = sync_clock_from_response(&resp);
    let body = resp
        .text()
        .await
        .map_err(|e| DebarError::Network(e.to_string()))?;
    if status == 401 || status == 403 {
        return Err(DebarError::Unauthorized);
    }
    if !(200..300).contains(&status) {
        if body.contains("room_not_found") {
            return Err(DebarError::RoomNotFound);
        }
        if body.contains("queue_locked") {
            return Err(DebarError::QueueLocked);
        }
        if body.contains("queue_full") {
            return Err(DebarError::QueueFull);
        }
        return Err(DebarError::Api {
            status,
            message: body.chars().take(200).collect(),
        });
    }
    Ok((body, server_ms))
}

/// Info lagu ringkas untuk dikirim saat membuat / update ruang Debar.
#[derive(Debug, Clone)]
pub struct HostPlaybackPayload {
    pub video_id: Option<String>,
    pub track_title: Option<String>,
    pub track_artist: Option<String>,
    pub track_duration_ms: Option<u64>,
    pub is_playing: bool,
    pub host_pos_ms: u64,
    pub host_sent_at_ms: i64,
    pub queue_open: bool,
    pub queue: Vec<DebarTrack>,
    pub seq: i64,
}

/// Buat ruang Debar baru di Supabase sebagai Host.
pub async fn create_room(
    access_token: &str,
    host_user_id: &str,
    host_name: &str,
    room_name: &str,
    initial: &HostPlaybackPayload,
) -> Result<DebarRoom, DebarError> {
    let code = generate_room_code();
    let clean_name: String = room_name.trim().chars().take(48).collect();
    let name = if clean_name.is_empty() {
        format!("Ruang {}", host_name.trim())
            .chars()
            .take(48)
            .collect()
    } else {
        clean_name
    };
    let clean_host: String = host_name.trim().chars().take(40).collect();

    let payload = serde_json::json!({
        "code": code,
        "name": name,
        "host_user_id": host_user_id,
        "host_name": if clean_host.is_empty() { "Host" } else { clean_host.as_str() },
        "video_id": initial.video_id,
        "track_title": initial.track_title,
        "track_artist": initial.track_artist,
        "track_duration_ms": initial.track_duration_ms.map(|v| v as i64),
        "is_playing": initial.is_playing,
        "host_pos_ms": initial.host_pos_ms as i64,
        "host_sent_at_ms": initial.host_sent_at_ms,
        "queue_open": initial.queue_open,
        "queue": initial.queue,
        "seq": initial.seq.max(1),
        "is_active": true,
    });

    let url = format!("{SUPABASE_URL}/rest/v1/debar_rooms");
    let req = auth_headers(client()?.post(&url), access_token)?
        .header("Prefer", "return=representation")
        .header("Content-Type", "application/json")
        .body(payload.to_string());
    let resp = req
        .send()
        .await
        .map_err(|e| DebarError::Network(e.to_string()))?;
    let (body, _) = check_status(resp).await?;
    let mut rows: Vec<DebarRoom> =
        serde_json::from_str(&body).map_err(|e| DebarError::Payload(e.to_string()))?;
    rows.pop()
        .ok_or_else(|| DebarError::Payload("respons pembuatan ruang kosong".into()))
}

/// Dorong keadaan pemutaran terbaru dari Host ke ruang Debar.
pub async fn push_host_state(
    access_token: &str,
    room_code: &str,
    payload: &HostPlaybackPayload,
) -> Result<i64, DebarError> {
    let code = normalize_room_code(room_code)?;
    let url = format!("{SUPABASE_URL}/rest/v1/debar_rooms?code=eq.{code}");
    let body = serde_json::json!({
        "video_id": payload.video_id,
        "track_title": payload.track_title,
        "track_artist": payload.track_artist,
        "track_duration_ms": payload.track_duration_ms.map(|v| v as i64),
        "is_playing": payload.is_playing,
        "host_pos_ms": payload.host_pos_ms as i64,
        "host_sent_at_ms": payload.host_sent_at_ms,
        "queue_open": payload.queue_open,
        "queue": payload.queue,
        "seq": payload.seq,
    });
    let req = auth_headers(client()?.patch(&url), access_token)?
        .header("Content-Type", "application/json")
        .body(body.to_string());
    let resp = req
        .send()
        .await
        .map_err(|e| DebarError::Network(e.to_string()))?;
    let (_, server_ms) = check_status(resp).await?;
    Ok(server_ms)
}

/// Kirim detak presence anggota aktif (upsert `debar_members`).
pub async fn heartbeat_member(
    access_token: &str,
    room_code: &str,
    user_id: &str,
    callsign: &str,
    border_id: &str,
    is_dev: bool,
) -> Result<(), DebarError> {
    let code = normalize_room_code(room_code)?;
    let url = format!("{SUPABASE_URL}/rest/v1/debar_members?on_conflict=room_code,user_id");
    let clean_name: String = callsign.trim().chars().take(40).collect();
    let body = serde_json::json!({
        "room_code": code,
        "user_id": user_id,
        "callsign": if clean_name.is_empty() { "Pendengar" } else { clean_name.as_str() },
        "border_id": if border_id.trim().is_empty() { "default" } else { border_id },
        "is_dev": is_dev,
        "last_seen_at": chrono_iso_now(),
    });
    let req = auth_headers(client()?.post(&url), access_token)?
        .header("Prefer", "resolution=merge-duplicates,return=minimal")
        .header("Content-Type", "application/json")
        .body(body.to_string());
    let resp = req
        .send()
        .await
        .map_err(|e| DebarError::Network(e.to_string()))?;
    let _ = check_status(resp).await?;
    Ok(())
}

fn chrono_iso_now() -> String {
    // ISO-8601 UTC ringan tanpa menarik crate chrono ke kaset-core.
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    format_unix_secs_iso(secs)
}

fn format_unix_secs_iso(secs: i64) -> String {
    // Howard Hinnant civil-from-days algorithm (UTC).
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let h = rem / 3_600;
    let m = (rem % 3_600) / 60;
    let s = rem % 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = if mo <= 2 { y + 1 } else { y };
    format!("{yr:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

/// Ambil snapshot ruang Debar, peserta aktif (35 detik terakhir), dan pesan baru.
pub async fn fetch_snapshot(
    access_token: &str,
    room_code: &str,
    after_msg_id: i64,
) -> Result<DebarSnapshot, DebarError> {
    let code = normalize_room_code(room_code)?;
    let cli = client()?;

    let room_url = format!("{SUPABASE_URL}/rest/v1/debar_rooms?code=eq.{code}&select=*");
    let room_resp = auth_headers(cli.get(&room_url), access_token)?
        .send()
        .await
        .map_err(|e| DebarError::Network(e.to_string()))?;
    let (room_body, server_now_ms) = check_status(room_resp).await?;
    let mut rooms: Vec<DebarRoom> =
        serde_json::from_str(&room_body).map_err(|e| DebarError::Payload(e.to_string()))?;
    let room = rooms.pop().ok_or(DebarError::RoomNotFound)?;

    let cutoff_secs = (server_now_ms / 1_000).saturating_sub(35);
    let cutoff_iso = format_unix_secs_iso(cutoff_secs);
    let members_url = format!(
        "{SUPABASE_URL}/rest/v1/debar_members?room_code=eq.{code}&last_seen_at=gte.{cutoff_iso}&order=last_seen_at.desc&select=*"
    );
    let members = match auth_headers(cli.get(&members_url), access_token)?
        .send()
        .await
    {
        Ok(resp) => match check_status(resp).await {
            Ok((b, _)) => serde_json::from_str::<Vec<DebarMember>>(&b).unwrap_or_default(),
            Err(_) => Vec::new(),
        },
        Err(_) => Vec::new(),
    };

    let msgs_url = if after_msg_id > 0 {
        format!(
            "{SUPABASE_URL}/rest/v1/debar_messages?room_code=eq.{code}&id=gt.{after_msg_id}&order=id.asc&limit=50&select=*"
        )
    } else {
        format!(
            "{SUPABASE_URL}/rest/v1/debar_messages?room_code=eq.{code}&order=id.desc&limit=40&select=*"
        )
    };
    let mut new_messages = match auth_headers(cli.get(&msgs_url), access_token)?.send().await {
        Ok(resp) => match check_status(resp).await {
            Ok((b, _)) => serde_json::from_str::<Vec<DebarMessage>>(&b).unwrap_or_default(),
            Err(_) => Vec::new(),
        },
        Err(_) => Vec::new(),
    };
    if after_msg_id == 0 {
        new_messages.reverse();
    }

    Ok(DebarSnapshot {
        room,
        members,
        new_messages,
        server_now_ms,
    })
}

/// Keluar dari ruang Debar (hapus presence; jika Host, nonaktifkan ruang).
pub async fn leave_room(
    access_token: &str,
    room_code: &str,
    user_id: &str,
    close_room: bool,
) -> Result<(), DebarError> {
    let code = normalize_room_code(room_code)?;
    let cli = client()?;
    let del_url =
        format!("{SUPABASE_URL}/rest/v1/debar_members?room_code=eq.{code}&user_id=eq.{user_id}");
    if let Ok(req) = auth_headers(cli.delete(&del_url), access_token) {
        let _ = req.send().await;
    }
    if close_room {
        let close_url = format!("{SUPABASE_URL}/rest/v1/debar_rooms?code=eq.{code}");
        if let Ok(req) = auth_headers(cli.patch(&close_url), access_token) {
            let _ = req
                .header("Content-Type", "application/json")
                .body(serde_json::json!({ "is_active": false, "is_playing": false }).to_string())
                .send()
                .await;
        }
    }
    Ok(())
}

/// Tambahkan lagu ke antrean bersama lewat RPC `debar_enqueue_track`.
pub async fn enqueue_track(
    access_token: &str,
    room_code: &str,
    item: &DebarTrack,
) -> Result<Vec<DebarTrack>, DebarError> {
    let code = normalize_room_code(room_code)?;
    let url = format!("{SUPABASE_URL}/rest/v1/rpc/debar_enqueue_track");
    let body = serde_json::json!({
        "p_room_code": code,
        "p_item": item,
    });
    let req = auth_headers(client()?.post(&url), access_token)?
        .header("Content-Type", "application/json")
        .body(body.to_string());
    let resp = req
        .send()
        .await
        .map_err(|e| DebarError::Network(e.to_string()))?;
    let (resp_body, _) = check_status(resp).await?;
    serde_json::from_str::<Vec<DebarTrack>>(&resp_body)
        .map_err(|e| DebarError::Payload(e.to_string()))
}

/// Kirim pesan obrolan atau quick-stamp ke ruang Debar.
pub async fn send_message(
    access_token: &str,
    room_code: &str,
    user_id: &str,
    author: &str,
    kind: &str,
    stamp_code: Option<&str>,
    body: &str,
) -> Result<DebarMessage, DebarError> {
    let code = normalize_room_code(room_code)?;
    let clean_body = sanitize_chat_body(body)?;
    let clean_author: String = author.trim().chars().take(40).collect();
    let url = format!("{SUPABASE_URL}/rest/v1/debar_messages");
    let payload = serde_json::json!({
        "room_code": code,
        "user_id": user_id,
        "author": if clean_author.is_empty() { "Pendengar" } else { clean_author.as_str() },
        "kind": kind,
        "stamp_code": stamp_code,
        "body": clean_body,
    });
    let req = auth_headers(client()?.post(&url), access_token)?
        .header("Prefer", "return=representation")
        .header("Content-Type", "application/json")
        .body(payload.to_string());
    let resp = req
        .send()
        .await
        .map_err(|e| DebarError::Network(e.to_string()))?;
    let (resp_body, _) = check_status(resp).await?;
    let mut rows: Vec<DebarMessage> =
        serde_json::from_str(&resp_body).map_err(|e| DebarError::Payload(e.to_string()))?;
    rows.pop()
        .ok_or_else(|| DebarError::Payload("respons kirim pesan kosong".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_room(playing: bool, host_pos: u64, sent_at: i64, dur: Option<u64>) -> DebarRoom {
        DebarRoom {
            code: "KST-7X9".into(),
            name: "Shift Malam".into(),
            host_user_id: "u-host".into(),
            host_name: "Chelo".into(),
            video_id: Some("Lur-rvf6A1c".into()),
            track_title: Some("Clarity".into()),
            track_artist: Some("Zedd".into()),
            track_duration_ms: dur,
            is_playing: playing,
            host_pos_ms: host_pos,
            host_sent_at_ms: sent_at,
            queue_open: true,
            queue: Vec::new(),
            seq: 1,
            is_active: true,
        }
    }

    #[test]
    fn generator_dan_normalisasi_kode_ruang() {
        let code = generate_room_code();
        assert!(code.starts_with("KST-"));
        assert_eq!(code.len(), 7);
        assert_eq!(normalize_room_code(&code).unwrap(), code);

        assert_eq!(normalize_room_code("kst-7x9").unwrap(), "KST-7X9");
        assert_eq!(normalize_room_code("kst7x9").unwrap(), "KST-7X9");
        assert_eq!(
            normalize_room_code("https://kaset.cheloarchive.my.id/debar/kst-9ab?ref=dc").unwrap(),
            "KST-9AB"
        );
        assert_eq!(
            normalize_room_code("kaset://debar/KST-4P2").unwrap(),
            "KST-4P2"
        );
        assert!(normalize_room_code("").is_err());
        assert!(normalize_room_code("ab").is_err());
    }

    #[test]
    fn hitung_target_dan_evaluasi_drift_tiga_zona() {
        let r = sample_room(true, 60_000, 1_700_000_000_000, Some(240_000));
        // 500 ms setelah Host kirim -> target = 60_500 ms
        let target = target_position_ms(&r, 1_700_000_000_500);
        assert_eq!(target, 60_500);

        // Zona 1: <= 1200ms -> abaikan
        assert_eq!(evaluate_drift(60_300, target), (200, DriftAction::Ignore));
        assert_eq!(
            evaluate_drift(61_700, target),
            (-1_200, DriftAction::Ignore)
        );

        // Zona 2: 1201..=3200ms -> soft seek
        assert_eq!(
            evaluate_drift(58_500, target),
            (2_000, DriftAction::SoftSeek(60_500))
        );

        // Zona 3: > 3200ms -> hard seek
        assert_eq!(
            evaluate_drift(56_500, target),
            (4_000, DriftAction::HardSeek(60_500))
        );

        // Saat Host jeda, target tetap di host_pos_ms tanpa kompensasi waktu.
        let paused = sample_room(false, 42_000, 1_700_000_000_000, Some(240_000));
        assert_eq!(target_position_ms(&paused, 1_700_000_005_000), 42_000);

        // Tidak boleh melewati durasi lagu.
        let near_end = sample_room(true, 238_000, 1_700_000_000_000, Some(240_000));
        assert_eq!(target_position_ms(&near_end, 1_700_000_010_000), 240_000);
    }

    #[test]
    fn ring_buffer_pesan_dan_rate_limit() {
        let mut log = Vec::new();
        let batch: Vec<DebarMessage> = (1..=125)
            .map(|i| DebarMessage {
                id: i,
                room_code: "KST-7X9".into(),
                user_id: "u1".into(),
                author: "Chelo".into(),
                kind: "msg".into(),
                stamp_code: None,
                body: format!("pesan #{i}"),
                created_at: None,
            })
            .collect();
        append_messages_capped(&mut log, batch);
        assert_eq!(log.len(), MAX_CHAT_HISTORY);
        assert_eq!(log.first().unwrap().id, 26);
        assert_eq!(log.last().unwrap().id, 125);

        let panjang = "a".repeat(300);
        assert_eq!(sanitize_chat_body(&panjang).unwrap().len(), MAX_CHAT_LEN);
        assert!(sanitize_chat_body("   ").is_err());

        let mut guard = RateGuard::default();
        let t0 = Instant::now();
        assert!(guard.allow_chat(t0));
        assert!(!guard.allow_chat(t0 + Duration::from_millis(500)));
        assert!(guard.allow_chat(t0 + CHAT_COOLDOWN));

        assert!(guard.allow_queue(t0));
        assert!(!guard.allow_queue(t0 + Duration::from_secs(1)));
        assert!(guard.allow_queue(t0 + QUEUE_COOLDOWN));
    }

    #[test]
    fn format_iso_utc_valid() {
        assert_eq!(format_unix_secs_iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_unix_secs_iso(1_700_000_000), "2023-11-14T22:13:20Z");
    }
}
