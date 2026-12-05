//! Autentikasi Google (Supabase PKCE) dan sinkronisasi dua arah.
//!
//! Aturan data mengikuti `docs/SYNC-CONTRACT.md` milik PR #31:
//! identitas playlist = `client_uuid`, tombstone ≤ 30 hari, last-write-wins
//! berbasis `updated_at`, riwayat memakai `played_at` asli.
//!
//! Jaringan berjalan di thread terpisah dan hasilnya dikirim lewat channel;
//! UI hanya memanggil `poll` dari timer 250 ms yang sudah ada.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use kaset_core::db::listen::ListenEventSync;
use kaset_core::db::{self, Db};
use kaset_core::models::{HistoryEntry, Track};
use serde::{Deserialize, Serialize};

use crate::{appdata, Root};

const SUPABASE_URL: &str = "https://itqcjpunnnqsnudgbpli.supabase.co";
const SUPABASE_ANON_KEY: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6Iml0cWNqcHVubm5xc251ZGdicGxpIiwicm9sZSI6ImFub24iLCJpYXQiOjE3OTU3OTA1ODYsImV4cCI6MjExMTM2NjU4Nn0.eMipMryNEhrBZP8XD0b3WXXPKrjxjqbGMhy3istV2Ow";
const CALLBACK_URL: &str = "http://127.0.0.1:3000/callback";
const UMUR_TOMBSTONE_MS: i64 = 30 * 24 * 60 * 60 * 1000;

fn sekarang_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn iso_ke_ms(iso: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(iso)
        .map(|t| t.timestamp_millis())
        .unwrap_or(0)
}

fn ms_ke_iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .unwrap_or_default()
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn session_path() -> Option<PathBuf> {
    appdata::data_dir().map(|d| d.join("auth.json"))
}

fn avatar_path() -> Option<PathBuf> {
    appdata::data_dir().map(|d| d.join("avatar.img"))
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: i64,
    pub user_id: String,
    pub email: Option<String>,
    pub name: String,
    pub avatar_url: Option<String>,
}

impl Session {
    fn kedaluwarsa(&self) -> bool {
        self.expires_at <= sekarang_ms() / 1000 + 60
    }
}

#[derive(Debug, Clone, Default)]
pub struct AuthState {
    pub session: Option<Session>,
    pub syncing: bool,
    pub last_sync: Option<String>,
    pub error: Option<String>,
    pub notice: Option<String>,
}

impl AuthState {
    pub fn load() -> Self {
        let session = session_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<Session>(&s).ok());
        Self {
            session,
            ..Default::default()
        }
    }

    pub fn email(&self) -> Option<&str> {
        self.session.as_ref().and_then(|s| s.email.as_deref())
    }

    pub fn nama(&self) -> &str {
        self.session
            .as_ref()
            .map(|s| s.name.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Pemilik Lokal")
    }

    pub fn avatar(&self) -> Option<PathBuf> {
        let p = avatar_path()?;
        p.is_file().then_some(p)
    }

    pub fn masuk(&self) -> bool {
        self.session.is_some()
    }
}

#[derive(Debug)]
pub enum AuthEvent {
    Login(Box<Session>),
    Synced {
        session: Box<Session>,
        laporan: Laporan,
    },
    Gagal(String),
}

#[derive(Debug, Default, Clone)]
pub struct Laporan {
    pub playlist: usize,
    pub favorit: usize,
    pub riwayat: usize,
    pub peringatan: Vec<String>,
}

impl Laporan {
    pub fn ringkas(&self) -> String {
        format!(
            "{} playlist · {} favorit · {} riwayat",
            self.playlist, self.favorit, self.riwayat
        )
    }
}

fn simpan_session(s: &Session) -> Result<(), String> {
    let p = session_path().ok_or("folder data tidak tersedia")?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(p, json).map_err(|e| e.to_string())
}

pub fn keluar() {
    if let Some(p) = session_path() {
        let _ = std::fs::remove_file(p);
    }
    if let Some(p) = avatar_path() {
        let _ = std::fs::remove_file(p);
    }
}

fn b64url(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn pkce() -> Result<(String, String), String> {
    let mut raw = [0u8; 32];
    getrandom::getrandom(&mut raw).map_err(|e| e.to_string())?;
    let verifier = b64url(&raw);
    use sha2::Digest;
    let challenge = b64url(&sha2::Sha256::digest(verifier.as_bytes()));
    Ok((verifier, challenge))
}

fn buka_browser(url: &str) -> Result<(), String> {
    open::that(url).map_err(|e| e.to_string())
}

/// Mulai login Google lewat Supabase PKCE. Loopback server berjalan maksimal 5 menit.
pub fn mulai_login(tx: Sender<AuthEvent>) -> Result<(), String> {
    let (verifier, challenge) = pkce()?;
    let listener = TcpListener::bind("127.0.0.1:3000")
        .map_err(|e| format!("port 3000 tidak bisa dipakai: {e}"))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;

    let auth_url = format!(
        "{SUPABASE_URL}/auth/v1/authorize?provider=google&redirect_to={}&code_challenge={challenge}&code_challenge_method=s256",
        url::form_urlencoded::byte_serialize(CALLBACK_URL.as_bytes()).collect::<String>()
    );

    std::thread::spawn(move || {
        if let Err(e) = buka_browser(&auth_url) {
            let _ = tx.send(AuthEvent::Gagal(format!("gagal membuka browser: {e}")));
            return;
        }

        let code = match tunggu_code(listener) {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(AuthEvent::Gagal(e));
                return;
            }
        };

        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                let _ = tx.send(AuthEvent::Gagal(e.to_string()));
                return;
            }
        };
        let hasil = rt.block_on(tukar_code(&code, &verifier));
        match hasil {
            Ok(session) => {
                let _ = simpan_session(&session);
                if let Some(url) = session.avatar_url.clone() {
                    let _ = rt.block_on(unduh_avatar(&url));
                }
                let _ = tx.send(AuthEvent::Login(Box::new(session)));
            }
            Err(e) => {
                let _ = tx.send(AuthEvent::Gagal(e));
            }
        }
    });
    Ok(())
}

fn tunggu_code(listener: TcpListener) -> Result<String, String> {
    let mulai = Instant::now();
    while mulai.elapsed() < Duration::from_secs(300) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                let full = format!("http://127.0.0.1:3000{path}");
                let parsed = url::Url::parse(&full).map_err(|e| e.to_string())?;
                let mut code = None;
                let mut err = None;
                for (k, v) in parsed.query_pairs() {
                    match k.as_ref() {
                        "code" => code = Some(v.to_string()),
                        "error_description" | "error" => err = Some(v.to_string()),
                        _ => {}
                    }
                }
                let (status, pesan) = if code.is_some() {
                    ("200 OK", "Login berhasil. Kembali ke Kaset.")
                } else {
                    (
                        "400 Bad Request",
                        err.as_deref().unwrap_or("Kode OAuth tidak ditemukan."),
                    )
                };
                let body = format!(
                    "<!doctype html><meta charset=utf-8><title>Kaset</title><body style=\"font-family:system-ui;background:#0B0F14;color:#E9E5DC;display:grid;place-items:center;height:100vh;margin:0\"><div style=\"text-align:center\"><h2 style=\"color:#FFE600\">KASET</h2><p>{pesan}</p></div>"
                );
                let resp = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                if let Some(c) = code {
                    return Ok(c);
                }
                if let Some(e) = err {
                    return Err(e);
                }
                return Err("callback tanpa kode".into());
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(150));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("waktu login habis (5 menit)".into())
}

async fn tukar_code(code: &str, verifier: &str) -> Result<Session, String> {
    let client = reqwest::Client::new();
    let body = serde_json::json!({ "auth_code": code, "code_verifier": verifier });
    let resp = client
        .post(format!("{SUPABASE_URL}/auth/v1/token?grant_type=pkce"))
        .header("apikey", SUPABASE_ANON_KEY)
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("token {status}: {text}"));
    }
    parse_session(&text)
}

fn parse_session(text: &str) -> Result<Session, String> {
    #[derive(Deserialize)]
    struct User {
        id: String,
        email: Option<String>,
        user_metadata: Option<Meta>,
    }
    #[derive(Deserialize)]
    struct Meta {
        avatar_url: Option<String>,
        full_name: Option<String>,
        name: Option<String>,
    }
    #[derive(Deserialize)]
    struct Resp {
        access_token: String,
        refresh_token: String,
        expires_in: i64,
        user: User,
    }
    let r: Resp =
        serde_json::from_str(text).map_err(|e| format!("respons auth tidak valid: {e}"))?;
    let meta = r.user.user_metadata.unwrap_or(Meta {
        avatar_url: None,
        full_name: None,
        name: None,
    });
    let name = meta
        .full_name
        .or(meta.name)
        .or_else(|| r.user.email.clone())
        .unwrap_or_else(|| "Pengguna Kaset".into());
    Ok(Session {
        access_token: r.access_token,
        refresh_token: r.refresh_token,
        expires_at: sekarang_ms() / 1000 + r.expires_in,
        user_id: r.user.id,
        email: r.user.email,
        name,
        avatar_url: meta.avatar_url,
    })
}

async fn segarkan(session: &mut Session) -> Result<(), String> {
    if !session.kedaluwarsa() {
        return Ok(());
    }
    let client = reqwest::Client::new();
    let resp = client
        .post(format!(
            "{SUPABASE_URL}/auth/v1/token?grant_type=refresh_token"
        ))
        .header("apikey", SUPABASE_ANON_KEY)
        .json(&serde_json::json!({ "refresh_token": session.refresh_token }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("refresh {status}: {text}"));
    }
    let baru = parse_session(&text)?;
    *session = baru;
    simpan_session(session)?;
    Ok(())
}

async fn unduh_avatar(url: &str) -> Result<(), String> {
    let client = reqwest::Client::new();
    let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("avatar {}", resp.status()));
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    let p = avatar_path().ok_or("folder data tidak tersedia")?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(p, bytes).map_err(|e| e.to_string())
}

async fn panggil(
    client: &reqwest::Client,
    method: reqwest::Method,
    path: &str,
    token: &str,
    body: Option<serde_json::Value>,
    prefer: Option<&str>,
) -> Result<serde_json::Value, String> {
    let mut req = client
        .request(method, format!("{SUPABASE_URL}/rest/v1/{path}"))
        .header("apikey", SUPABASE_ANON_KEY)
        .header("Authorization", format!("Bearer {token}"));
    if let Some(p) = prefer {
        req = req.header("Prefer", p);
    }
    if let Some(b) = body {
        req = req.json(&b);
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    let status = resp.status();
    let text = resp.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("{status}: {text}"));
    }
    if text.trim().is_empty() {
        return Ok(serde_json::Value::Null);
    }
    serde_json::from_str(&text).map_err(|e| format!("respons cloud tidak valid: {e}"))
}

pub fn mulai_sync(db: Arc<Db>, session: Session, tx: Sender<AuthEvent>) {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                let _ = tx.send(AuthEvent::Gagal(e.to_string()));
                return;
            }
        };
        match rt.block_on(sync_penuh(&db, session)) {
            Ok((session, laporan)) => {
                let _ = tx.send(AuthEvent::Synced {
                    session: Box::new(session),
                    laporan,
                });
            }
            Err(e) => {
                let _ = tx.send(AuthEvent::Gagal(e));
            }
        }
    });
}

#[derive(Debug, Clone, Deserialize)]
struct CloudPlaylist {
    client_uuid: String,
    name: String,
    description: Option<String>,
    cover_mode: Option<String>,
    updated_at: String,
    deleted_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct CloudTrack {
    playlist_client_uuid: String,
    video_id: String,
    title: String,
    artist: String,
    album: Option<String>,
    duration_ms: Option<i64>,
    position: Option<i64>,
    updated_at: String,
    deleted_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct CloudFavorite {
    video_id: String,
    title: String,
    artist: String,
    album: Option<String>,
    duration_ms: Option<i64>,
    updated_at: String,
    deleted_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct CloudHistory {
    video_id: String,
    title: String,
    artist: String,
    album: Option<String>,
    duration_ms: Option<i64>,
    played_at: i64,
}

fn raw<T>(
    db: &Db,
    f: impl FnOnce(&rusqlite::Connection) -> rusqlite::Result<T>,
) -> Result<T, String> {
    db.with(|c| Ok(f(c)?)).map_err(|e| e.to_string())
}

struct BarisPlaylist {
    uuid: String,
    name: String,
    description: Option<String>,
    cover_mode: String,
    updated_at: i64,
}

fn baris_playlist(db: &Db) -> Result<Vec<BarisPlaylist>, String> {
    raw(db, |c| {
        let mut stmt = c.prepare(
            "SELECT uuid, name, COALESCE(description,''), COALESCE(cover_mode,'auto'), updated_at
             FROM playlists WHERE deleted_at IS NULL AND uuid IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(BarisPlaylist {
                uuid: r.get(0)?,
                name: r.get(1)?,
                description: Some(r.get(2)?),
                cover_mode: r.get(3)?,
                updated_at: r.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

fn track_playlist(
    db: &Db,
) -> Result<
    Vec<(
        String,
        String,
        String,
        String,
        Option<String>,
        i64,
        i64,
        i64,
    )>,
    String,
> {
    raw(db, |c| {
        let mut stmt = c.prepare(
            "SELECT p.uuid, pt.video_id, t.title, t.artist, t.album,
                    COALESCE(t.duration_ms,0), pt.position, pt.updated_at
             FROM playlist_tracks pt
             JOIN playlists p ON p.id = pt.playlist_id
             JOIN tracks t ON t.video_id = pt.video_id
             WHERE pt.deleted_at IS NULL AND p.deleted_at IS NULL AND p.uuid IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

fn favorit_lokal(
    db: &Db,
) -> Result<Vec<(String, String, String, Option<String>, i64, i64)>, String> {
    raw(db, |c| {
        let mut stmt = c.prepare(
            "SELECT f.video_id, t.title, t.artist, t.album,
                    COALESCE(t.duration_ms,0), f.updated_at
             FROM favorites f JOIN tracks t ON t.video_id = f.video_id
             WHERE f.deleted_at IS NULL",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

fn track_model(
    video_id: &str,
    title: &str,
    artist: &str,
    album: Option<&str>,
    duration: Option<i64>,
) -> Track {
    Track {
        video_id: video_id.to_string(),
        title: title.to_string(),
        artist: artist.to_string(),
        album: album.map(|s| s.to_string()),
        duration_ms: duration.filter(|d| *d >= 0).map(|d| d as u64),
        cover_key: Track::cover_key_for(video_id),
    }
}

async fn sync_penuh(db: &Db, mut session: Session) -> Result<(Session, Laporan), String> {
    segarkan(&mut session).await?;
    let client = reqwest::Client::new();
    let token = session.access_token.clone();
    let uid = session.user_id.clone();
    let mut lap = Laporan::default();
    let batas = sekarang_ms() - UMUR_TOMBSTONE_MS;

    // 1. Tarik tombstone cloud lebih dulu agar push tidak menghidupkan kembali.
    if let Ok(v) = panggil(
        &client,
        reqwest::Method::GET,
        &format!(
            "cloud_playlists?user_id=eq.{uid}&deleted_at=not.is.null&select=client_uuid,name,description,cover_mode,updated_at,deleted_at"
        ),
        &token,
        None,
        None,
    )
    .await
    {
        if let Ok(rows) = serde_json::from_value::<Vec<CloudPlaylist>>(v) {
            for r in rows {
                if let Some(del) = &r.deleted_at {
                    let del_ms = iso_ke_ms(del);
                    if let Ok(Some(id)) = db::playlist::id_by_uuid(db, &r.client_uuid) {
                        let lokal = db::playlist::get(db, id).ok();
                        if lokal.map(|l| l.updated_at <= del_ms).unwrap_or(true) {
                            let _ = db::playlist::hard_delete_by_uuid(db, &r.client_uuid);
                        }
                    }
                }
            }
        }
    }

    // 2. Playlist hidup: pull last-write-wins, lalu push yang lokal lebih baru.
    let cloud_playlists = panggil(
        &client,
        reqwest::Method::GET,
        &format!(
            "cloud_playlists?user_id=eq.{uid}&deleted_at=is.null&select=client_uuid,name,description,cover_mode,updated_at,deleted_at"
        ),
        &token,
        None,
        None,
    )
    .await
    .ok()
    .and_then(|v| serde_json::from_value::<Vec<CloudPlaylist>>(v).ok())
    .unwrap_or_default();

    let lokal = baris_playlist(db)?;
    for cloud in &cloud_playlists {
        let cloud_ms = iso_ke_ms(&cloud.updated_at);
        let ada = lokal.iter().find(|l| l.uuid == cloud.client_uuid);
        if ada.map(|l| l.updated_at < cloud_ms).unwrap_or(true) {
            let desk = cloud.description.clone().unwrap_or_default();
            let cover = cloud.cover_mode.clone().unwrap_or_else(|| "auto".into());
            if let Ok(Some(id)) = db::playlist::id_by_uuid(db, &cloud.client_uuid) {
                let _ = raw(db, |c| {
                    c.execute(
                        "UPDATE playlists SET name=?1, description=?2, cover_mode=?3, updated_at=?4, deleted_at=NULL WHERE id=?5",
                        (cloud.name.clone(), desk.clone(), cover.clone(), cloud_ms, id),
                    )
                    .map(|_| ())
                });
            } else {
                let _ = db::playlist::create_with_uuid(
                    db,
                    &cloud.name,
                    &cloud.client_uuid,
                    (!desk.is_empty()).then_some(desk.as_str()),
                );
                if let Ok(Some(id)) = db::playlist::id_by_uuid(db, &cloud.client_uuid) {
                    let _ = raw(db, |c| {
                        c.execute(
                            "UPDATE playlists SET cover_mode=?1, updated_at=?2 WHERE id=?3",
                            (cover, cloud_ms, id),
                        )
                        .map(|_| ())
                    });
                }
            }
            lap.playlist += 1;
        }
    }

    // Push playlist lokal (termasuk tombstone ≤ 30 hari).
    let mut push_pl = Vec::new();
    for l in &lokal {
        push_pl.push(serde_json::json!({
            "user_id": uid,
            "client_uuid": l.uuid,
            "name": l.name,
            "description": l.description.clone().filter(|s| !s.is_empty()),
            "cover_mode": l.cover_mode,
            "updated_at": ms_ke_iso(l.updated_at),
            "deleted_at": null,
        }));
    }
    if let Ok(tomb) = db::playlist::list_tombstones(db) {
        for t in tomb.into_iter().filter(|t| t.deleted_at >= batas) {
            push_pl.push(serde_json::json!({
                "user_id": uid,
                "client_uuid": t.uuid,
                "name": t.name,
                "description": t.description,
                "cover_mode": t.cover_mode,
                "updated_at": ms_ke_iso(t.deleted_at),
                "deleted_at": ms_ke_iso(t.deleted_at),
            }));
        }
    }
    if !push_pl.is_empty() {
        if let Err(e) = panggil(
            &client,
            reqwest::Method::POST,
            "cloud_playlists?on_conflict=user_id,client_uuid",
            &token,
            Some(serde_json::Value::Array(push_pl)),
            Some("resolution=merge-duplicates,return=minimal"),
        )
        .await
        {
            lap.peringatan.push(format!("playlist: {e}"));
        }
    }

    // 3. Track playlist.
    let cloud_tracks = panggil(
        &client,
        reqwest::Method::GET,
        &format!(
            "cloud_playlist_tracks?user_id=eq.{uid}&select=playlist_client_uuid,video_id,title,artist,album,duration_ms,position,updated_at,deleted_at"
        ),
        &token,
        None,
        None,
    )
    .await
    .ok()
    .and_then(|v| serde_json::from_value::<Vec<CloudTrack>>(v).ok())
    .unwrap_or_default();

    for ct in &cloud_tracks {
        let Some(pl_id) = db::playlist::id_by_uuid(db, &ct.playlist_client_uuid)
            .ok()
            .flatten()
        else {
            continue;
        };
        let cloud_ms = iso_ke_ms(&ct.updated_at);
        let lokal_row: Option<(Option<i64>, i64)> = raw(db, |c| {
            let mut stmt = c.prepare(
                "SELECT deleted_at, updated_at FROM playlist_tracks WHERE playlist_id=?1 AND video_id=?2",
            )?;
            let mut rows = stmt.query((pl_id, ct.video_id.as_str()))?;
            Ok(rows
                .next()?
                .map(|r| (r.get(0).unwrap_or(None), r.get(1).unwrap_or(0))))
        })?;
        if ct.deleted_at.is_some() {
            let _ = db::playlist::hard_delete_track(db, pl_id, &ct.video_id);
            continue;
        }
        if lokal_row.map(|(_, up)| up < cloud_ms).unwrap_or(true) {
            let t = track_model(
                &ct.video_id,
                &ct.title,
                &ct.artist,
                ct.album.as_deref(),
                ct.duration_ms,
            );
            let _ = db::tracks::ensure_track(db, &t);
            if lokal_row.is_some() {
                let _ = raw(db, |c| {
                    c.execute(
                        "UPDATE playlist_tracks SET deleted_at=NULL, updated_at=?1 WHERE playlist_id=?2 AND video_id=?3",
                        (cloud_ms, pl_id, ct.video_id.clone()),
                    )
                    .map(|_| ())
                });
            } else {
                let pos: i64 = raw(db, |c| {
                    let max: i64 = c.query_row(
                        "SELECT COALESCE(MAX(position)+1,0) FROM playlist_tracks WHERE playlist_id=?1",
                        [pl_id],
                        |r| r.get(0),
                    )?;
                    let target = ct.position.unwrap_or(max).max(0);
                    let taken: i64 = c.query_row(
                        "SELECT COUNT(*) FROM playlist_tracks WHERE playlist_id=?1 AND position=?2",
                        (pl_id, target),
                        |r| r.get(0),
                    )?;
                    Ok(if taken > 0 { max } else { target })
                })
                .unwrap_or(0);
                let _ = raw(db, |c| {
                    c.execute(
                        "INSERT OR IGNORE INTO playlist_tracks (playlist_id, video_id, position, added_at, updated_at)
                         VALUES (?1,?2,?3,?4,?4)",
                        (pl_id, ct.video_id.clone(), pos, cloud_ms),
                    )
                    .map(|_| ())
                });
            }
            lap.playlist += 0;
        }
    }

    let mut push_tr = Vec::new();
    for (pl_uuid, vid, title, artist, album, dur, pos, up) in track_playlist(db)? {
        push_tr.push(serde_json::json!({
            "user_id": uid,
            "playlist_client_uuid": pl_uuid,
            "video_id": vid,
            "title": title,
            "artist": artist,
            "album": album,
            "duration_ms": dur,
            "position": pos,
            "updated_at": ms_ke_iso(up),
            "deleted_at": null,
        }));
    }
    if let Ok(tomb) = db::playlist::list_track_tombstones(db) {
        for t in tomb.into_iter().filter(|t| t.deleted_at >= batas) {
            push_tr.push(serde_json::json!({
                "user_id": uid,
                "playlist_client_uuid": t.playlist_uuid,
                "video_id": t.video_id,
                "title": t.title,
                "artist": t.artist,
                "album": t.album,
                "duration_ms": t.duration_ms,
                "position": t.position,
                "updated_at": ms_ke_iso(t.deleted_at),
                "deleted_at": ms_ke_iso(t.deleted_at),
            }));
        }
    }
    if !push_tr.is_empty() {
        if let Err(e) = panggil(
            &client,
            reqwest::Method::POST,
            "cloud_playlist_tracks?on_conflict=user_id,playlist_client_uuid,video_id",
            &token,
            Some(serde_json::Value::Array(push_tr)),
            Some("resolution=merge-duplicates,return=minimal"),
        )
        .await
        {
            lap.peringatan.push(format!("track playlist: {e}"));
        }
    }

    // 4. Favorit.
    let cloud_fav = panggil(
        &client,
        reqwest::Method::GET,
        &format!(
            "cloud_favorites?user_id=eq.{uid}&select=video_id,title,artist,album,duration_ms,updated_at,deleted_at"
        ),
        &token,
        None,
        None,
    )
    .await
    .ok()
    .and_then(|v| serde_json::from_value::<Vec<CloudFavorite>>(v).ok())
    .unwrap_or_default();

    for cf in &cloud_fav {
        let cloud_ms = iso_ke_ms(&cf.updated_at);
        if cf.deleted_at.is_some() {
            let _ = db::library::hard_delete_favorite(db, &cf.video_id);
            continue;
        }
        let lokal_up: Option<i64> = raw(db, |c| {
            let mut stmt = c.prepare(
                "SELECT updated_at FROM favorites WHERE video_id=?1 AND deleted_at IS NULL",
            )?;
            let mut rows = stmt.query([cf.video_id.as_str()])?;
            Ok(rows.next()?.map(|r| r.get(0).unwrap_or(0)))
        })?;
        if lokal_up.map(|up| up < cloud_ms).unwrap_or(true) {
            let t = track_model(
                &cf.video_id,
                &cf.title,
                &cf.artist,
                cf.album.as_deref(),
                cf.duration_ms,
            );
            let _ = db::library::add_favorite(db, &t);
            let _ = raw(db, |c| {
                c.execute(
                    "UPDATE favorites SET updated_at=?1 WHERE video_id=?2",
                    (cloud_ms, cf.video_id.clone()),
                )
                .map(|_| ())
            });
            lap.favorit += 1;
        }
    }

    let mut push_fav = Vec::new();
    for (vid, title, artist, album, dur, up) in favorit_lokal(db)? {
        push_fav.push(serde_json::json!({
            "user_id": uid,
            "video_id": vid,
            "title": title,
            "artist": artist,
            "album": album,
            "duration_ms": dur,
            "updated_at": ms_ke_iso(up),
            "deleted_at": null,
        }));
    }
    if let Ok(tomb) = db::library::list_tombstones(db) {
        for t in tomb.into_iter().filter(|t| t.deleted_at >= batas) {
            push_fav.push(serde_json::json!({
                "user_id": uid,
                "video_id": t.video_id,
                "title": t.title,
                "artist": t.artist,
                "album": t.album,
                "duration_ms": t.duration_ms,
                "updated_at": ms_ke_iso(t.deleted_at),
                "deleted_at": ms_ke_iso(t.deleted_at),
            }));
        }
    }
    if !push_fav.is_empty() {
        if let Err(e) = panggil(
            &client,
            reqwest::Method::POST,
            "cloud_favorites?on_conflict=user_id,video_id",
            &token,
            Some(serde_json::Value::Array(push_fav)),
            Some("resolution=merge-duplicates,return=minimal"),
        )
        .await
        {
            lap.peringatan.push(format!("favorit: {e}"));
        }
    }

    // 5. Riwayat: played_at asli, tanpa menimpa dengan now().
    if let Ok(entries) = db::library::history_entries(db, 1000) {
        let rows: Vec<_> = entries
            .iter()
            .map(|h| {
                serde_json::json!({
                    "user_id": uid,
                    "video_id": h.video_id,
                    "title": h.title,
                    "artist": h.artist,
                    "album": h.album,
                    "duration_ms": h.duration_ms.unwrap_or(0) as i64,
                    "played_at": h.played_at,
                })
            })
            .collect();
        let _ = panggil(
            &client,
            reqwest::Method::POST,
            "cloud_play_history?on_conflict=user_id,video_id,played_at",
            &token,
            Some(serde_json::Value::Array(rows)),
            Some("resolution=ignore-duplicates,return=minimal"),
        )
        .await;
    }
    if let Ok(v) = panggil(
        &client,
        reqwest::Method::GET,
        &format!(
            "cloud_play_history?user_id=eq.{uid}&select=video_id,title,artist,album,duration_ms,played_at&order=played_at.desc&limit=1000"
        ),
        &token,
        None,
        None,
    )
    .await
    {
        if let Ok(rows) = serde_json::from_value::<Vec<CloudHistory>>(v) {
            for h in rows {
                let entry = HistoryEntry {
                    video_id: h.video_id,
                    title: h.title,
                    artist: h.artist,
                    album: h.album,
                    duration_ms: h.duration_ms.filter(|d| *d >= 0).map(|d| d as u64),
                    played_at: h.played_at,
                };
                if db::library::import_history(db, &entry).unwrap_or(false) {
                    lap.riwayat += 1;
                }
            }
        }
    }

    // 6. Preferensi profil + statistik mendengar (cloud dua arah).
    let _ = panggil(
        &client,
        reqwest::Method::POST,
        "cloud_user_preferences?on_conflict=user_id",
        &token,
        Some(serde_json::json!({
            "user_id": uid,
            "display_name": session.name,
            "avatar_url": session.avatar_url,
            "updated_at": ms_ke_iso(sekarang_ms()),
        })),
        Some("resolution=merge-duplicates,return=minimal"),
    )
    .await;

    if let Ok(events) = db::listen::ekspor_event(db, 2000) {
        let rows: Vec<_> = events
            .iter()
            .map(|e| {
                serde_json::json!({
                    "user_id": uid,
                    "video_id": e.video_id,
                    "started_at": e.started_at,
                    "delta_ms": e.delta_ms,
                    "title": e.title,
                    "artist": e.artist,
                    "album": e.album,
                    "duration_ms": e.duration_ms,
                })
            })
            .collect();
        if !rows.is_empty() {
            let _ = panggil(
                &client,
                reqwest::Method::POST,
                "cloud_listen_events?on_conflict=user_id,video_id,started_at",
                &token,
                Some(serde_json::Value::Array(rows)),
                Some("resolution=ignore-duplicates,return=minimal"),
            )
            .await;
        }
    }

    #[derive(Deserialize)]
    struct CloudListen {
        video_id: String,
        started_at: i64,
        delta_ms: i64,
        title: String,
        artist: String,
        album: Option<String>,
        duration_ms: Option<i64>,
    }
    if let Ok(v) = panggil(
        &client,
        reqwest::Method::GET,
        &format!(
            "cloud_listen_events?user_id=eq.{uid}&select=video_id,started_at,delta_ms,title,artist,album,duration_ms&order=started_at.desc&limit=2000"
        ),
        &token,
        None,
        None,
    )
    .await
    {
        if let Ok(rows) = serde_json::from_value::<Vec<CloudListen>>(v) {
            let events: Vec<ListenEventSync> = rows
                .into_iter()
                .map(|e| ListenEventSync {
                    video_id: e.video_id,
                    started_at: e.started_at,
                    delta_ms: e.delta_ms,
                    title: e.title,
                    artist: e.artist,
                    album: e.album,
                    duration_ms: e.duration_ms.unwrap_or(0),
                })
                .collect();
            let _ = db::listen::impor_event(db, &events);
        }
    }

    Ok((session, lap))
}

impl Root {
    pub fn mulai_login_google(&mut self, cx: &mut gpui::Context<Self>) {
        if self.auth.session.is_some() {
            self.sinkron_sekarang(cx);
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.auth_rx = Some(rx);
        self.auth.error = None;
        self.auth.notice = Some("Menunggu login di browser…".into());
        self.profile_menu = false;
        if let Err(e) = mulai_login(tx) {
            self.auth.error = Some(e);
            self.auth.notice = None;
        }
        cx.notify();
    }

    pub fn sinkron_sekarang(&mut self, cx: &mut gpui::Context<Self>) {
        let Some(session) = self.auth.session.clone() else {
            self.auth.error = Some("Masuk dengan Google dulu untuk sinkronisasi.".into());
            cx.notify();
            return;
        };
        // Guard tunggal: sync manual dan auto tidak boleh berjalan bersamaan.
        // Kalau ada yang aktif, mutasi ditandai pending dan dijalankan setelahnya.
        if !self.sync_sched.mulai(std::time::Instant::now()) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.auth_rx = Some(rx);
        self.auth.syncing = true;
        self.auth.error = None;
        mulai_sync(self.state.db.clone(), session, tx);
        cx.notify();
    }

    pub fn keluar_akun(&mut self, cx: &mut gpui::Context<Self>) {
        keluar();
        self.sync_sched.batal();
        self.auth = AuthState::default();
        self.auth_rx = None;
        self.profile_menu = false;
        cx.notify();
    }

    /// Dipanggil timer 250 ms; tidak menambah timer baru.
    pub fn poll_auth(&mut self, cx: &mut gpui::Context<Self>) -> bool {
        if !self.auth_boot {
            self.auth_boot = true;
            if self.auth.session.is_some() {
                self.sinkron_sekarang(cx);
                return true;
            }
        }
        let Some(rx) = self.auth_rx.take() else {
            return false;
        };
        let mut berubah = false;
        let mut lagi = true;
        while let Ok(ev) = rx.try_recv() {
            berubah = true;
            match ev {
                AuthEvent::Login(s) => {
                    self.auth.session = Some(*s);
                    self.auth.notice = Some("Login berhasil. Menyinkronkan…".into());
                    self.auth.error = None;
                    self.sinkron_sekarang(cx);
                    lagi = false;
                }
                AuthEvent::Synced { session, laporan } => {
                    self.auth.session = Some(*session);
                    self.auth.syncing = false;
                    self.sync_sched.selesai(std::time::Instant::now());
                    self.auth.last_sync = Some(chrono::Local::now().format("%H:%M").to_string());
                    self.auth.notice = Some(format!("Tersinkron: {}", laporan.ringkas()));
                    self.auth.error = laporan.peringatan.first().cloned();
                    let load = crate::muat_playlist(&self.state);
                    self.load.playlists = load.playlists;
                    self.saved_dirty = true;
                    self.refresh_saved_ids();
                    // Perubahan yang ditarik dari cloud harus terlihat tanpa
                    // perlu pindah layar.
                    if self.view.is_playlist() || self.view.is_favorites() || self.view.is_history()
                    {
                        self.load_collection(cx);
                    }
                    lagi = false;
                }
                AuthEvent::Gagal(e) => {
                    self.auth.syncing = false;
                    self.sync_sched.selesai(std::time::Instant::now());
                    self.auth.error = Some(e);
                    lagi = false;
                }
            }
        }
        if lagi {
            self.auth_rx = Some(rx);
        }
        berubah
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_menghasilkan_verifier_dan_challenge_base64url() {
        let (verifier, challenge) = pkce().unwrap();
        assert_eq!(verifier.len(), 43);
        assert_eq!(challenge.len(), 43);
        assert_ne!(verifier, challenge);
        assert!(!verifier.contains('='));
    }

    #[test]
    fn timestamp_iso_bolak_balik_stabil() {
        let ms = 1_764_000_000_123i64;
        assert_eq!(iso_ke_ms(&ms_ke_iso(ms)), ms);
        assert_eq!(iso_ke_ms("bukan-tanggal"), 0);
    }

    #[test]
    fn parse_session_mengambil_profil_google() {
        let json = r#"{
            "access_token":"a","refresh_token":"r","expires_in":3600,
            "user":{"id":"u","email":"x@y.z","user_metadata":{
                "full_name":"Chelo","avatar_url":"https://contoh/a.jpg"
            }}
        }"#;
        let s = parse_session(json).unwrap();
        assert_eq!(s.user_id, "u");
        assert_eq!(s.email.as_deref(), Some("x@y.z"));
        assert_eq!(s.name, "Chelo");
        assert!(s.expires_at > 0);
    }
}
