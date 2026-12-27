//! Kaset Social Foundation: profil publik, follow/unfollow, pencarian pengguna,
//! dan feed postingan lewat Supabase PostgREST.
//!
//! Seluruh fungsi HTTP di sini murni `async` (tanpa dependensi UI) dan memakai
//! `http_client::new_client_with_timeout` berbasis WebPKI rustls agar berjalan
//! identik di Desktop dan Android. Tidak pernah mengekspos `email` atau token.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::auth::{SUPABASE_ANON_KEY, SUPABASE_URL};
use crate::http_client;

pub const MIN_HANDLE_LEN: usize = 3;
pub const MAX_HANDLE_LEN: usize = 24;
pub const MAX_DISPLAY_NAME_LEN: usize = 40;
pub const MAX_BIO_LEN: usize = 140;
pub const MAX_POST_LEN: usize = 280;
pub const MAX_QUOTE_LEN: usize = 240;
pub const MAX_PINNED_PLAYLISTS: usize = 4;
pub const MAX_PREVIEW_TRACKS: usize = 10;

const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum HandleError {
    #[error("handle tidak boleh kosong")]
    Empty,
    #[error("handle minimal 3 karakter")]
    TooShort,
    #[error("handle maksimal 24 karakter")]
    TooLong,
    #[error("handle hanya boleh huruf kecil, angka, garis bawah, atau titik")]
    InvalidChars,
    #[error("handle tidak boleh diawali atau diakhiri titik")]
    LeadingOrTrailingDot,
    #[error("handle tidak boleh mengandung titik berurutan")]
    ConsecutiveDots,
}

#[derive(Debug, Error)]
pub enum SocialError {
    #[error(transparent)]
    InvalidHandle(#[from] HandleError),
    #[error("{0}")]
    Validation(String),
    #[error("handle sudah dipakai pengguna lain")]
    HandleTaken,
    #[error("sesi login diperlukan")]
    Unauthorized,
    #[error("profil atau data tidak ditemukan")]
    NotFound,
    #[error("jaringan bermasalah: {0}")]
    Network(String),
    #[error("Supabase menolak permintaan ({status}): {message}")]
    Api { status: u16, message: String },
    #[error("respons server tidak valid: {0}")]
    Payload(String),
}

/// Validasi dan normalisasi `@handle` (lowercase + trim, 3–24 char `[a-z0-9_.]`,
/// tidak diawali/diakhiri `.`, tanpa `..`).
pub fn validate_handle(raw: &str) -> Result<String, HandleError> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return Err(HandleError::Empty);
    }
    let len = trimmed.chars().count();
    if len < MIN_HANDLE_LEN {
        return Err(HandleError::TooShort);
    }
    if len > MAX_HANDLE_LEN {
        return Err(HandleError::TooLong);
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.')
    {
        return Err(HandleError::InvalidChars);
    }
    if trimmed.starts_with('.') || trimmed.ends_with('.') {
        return Err(HandleError::LeadingOrTrailingDot);
    }
    if trimmed.contains("..") {
        return Err(HandleError::ConsecutiveDots);
    }
    Ok(trimmed)
}

/// Terima input `https://.../u/<handle>`, `kaset://u/<handle>`, `@handle`,
/// maupun `handle` polos dan kembalikan handle valid dalam lowercase.
pub fn parse_profile_target(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    let stripped = if let Some(rest) = lower.strip_prefix("kaset://u/") {
        rest.split(['?', '#', '/']).next().unwrap_or("")
    } else if let Some(idx) = lower.find("/u/") {
        lower[idx + 3..].split(['?', '#', '/']).next().unwrap_or("")
    } else {
        lower.strip_prefix('@').unwrap_or(lower.as_str())
    };
    validate_handle(stripped).ok()
}

/// Bangun handle default yang selalu valid dari nama tampilan + `user_id`
/// untuk pengguna lama yang belum memilih `@handle`.
pub fn generate_default_handle(display_name: &str, user_id: &str) -> String {
    let mut base = String::new();
    let mut prev_sep = false;
    for ch in display_name.trim().chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() {
            base.push(lower);
            prev_sep = false;
        } else if (ch.is_whitespace() || ch == '-' || ch == '_' || ch == '.')
            && !base.is_empty()
            && !prev_sep
        {
            base.push('_');
            prev_sep = true;
        }
    }
    let base = base.trim_matches(['_', '.']);
    let mut suffix: String = user_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .take(4)
        .collect();
    while suffix.len() < 4 {
        suffix.push('0');
    }

    let max_base = MAX_HANDLE_LEN - 1 - suffix.len(); // 19
    let clipped: String = if base.is_empty() {
        "kaset".to_string()
    } else {
        base.chars()
            .take(max_base)
            .collect::<String>()
            .trim_end_matches(['_', '.'])
            .to_string()
    };
    let final_base = if clipped.is_empty() {
        "kaset"
    } else {
        clipped.as_str()
    };
    let candidate = format!("{final_base}_{suffix}");
    debug_assert!(validate_handle(&candidate).is_ok());
    candidate
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PinnedTrackPreview {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PinnedPlaylistSummary {
    pub id: String,
    pub name: String,
    pub track_count: usize,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub preview_tracks: Vec<PinnedTrackPreview>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicProfile {
    pub user_id: String,
    pub handle: String,
    pub display_name: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub bio: String,
    #[serde(default = "default_border")]
    pub equipped_border: String,
    #[serde(default)]
    pub equipped_title: Option<String>,
    #[serde(default)]
    pub featured_collectibles: Vec<String>,
    #[serde(default)]
    pub pinned_playlists: Vec<PinnedPlaylistSummary>,
    #[serde(default)]
    pub listening_hours: i32,
    #[serde(default)]
    pub active_streak: i32,
    #[serde(default)]
    pub top_artist: Option<String>,
    #[serde(default)]
    pub is_dev: bool,
    #[serde(default)]
    pub updated_at: Option<String>,
}

fn default_border() -> String {
    "default".to_string()
}

/// Payload upsert ke `public_profiles`. Sengaja tidak menyertakan `is_dev`
/// agar nilai server tetap terlindungi oleh trigger database.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicProfileUpsert {
    pub user_id: String,
    pub handle: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub bio: String,
    pub equipped_border: String,
    pub equipped_title: Option<String>,
    pub featured_collectibles: Vec<String>,
    pub pinned_playlists: Vec<PinnedPlaylistSummary>,
    pub listening_hours: i32,
    pub active_streak: i32,
    pub top_artist: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FollowSummary {
    pub followers_count: usize,
    pub following_count: usize,
    pub followers: Vec<PublicProfile>,
    pub following: Vec<PublicProfile>,
    pub is_following: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SocialPostInput {
    pub body: String,
    pub video_id: Option<String>,
    pub track_title: Option<String>,
    pub track_artist: Option<String>,
    pub track_cover_url: Option<String>,
    pub quote_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SocialPost {
    pub id: String,
    pub user_id: String,
    pub body: String,
    #[serde(default)]
    pub video_id: Option<String>,
    #[serde(default)]
    pub track_title: Option<String>,
    #[serde(default)]
    pub track_artist: Option<String>,
    #[serde(default)]
    pub track_cover_url: Option<String>,
    #[serde(default)]
    pub quote_text: Option<String>,
    pub created_at: String,
    #[serde(skip)]
    pub author: Option<PublicProfile>,
    #[serde(skip)]
    pub like_count: usize,
    #[serde(skip)]
    pub liked_by_me: bool,
}

#[derive(Debug, Deserialize)]
struct FollowRow {
    follower_id: String,
    following_id: String,
}

#[derive(Debug, Deserialize)]
struct LikeRow {
    post_id: String,
    user_id: String,
}

#[derive(Debug, Deserialize)]
struct UserIdRow {
    user_id: String,
}

#[derive(Debug, Deserialize)]
struct PostgrestErrorBody {
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    details: Option<String>,
}

fn build_client() -> Result<reqwest::Client, SocialError> {
    http_client::new_client_with_timeout(TIMEOUT).map_err(|e| SocialError::Network(e.to_string()))
}

fn rest_url(path_and_query: &str) -> String {
    format!(
        "{}/rest/v1/{}",
        SUPABASE_URL.trim_end_matches('/'),
        path_and_query.trim_start_matches('/')
    )
}

fn apply_auth_headers(
    req: reqwest::RequestBuilder,
    access_token: Option<&str>,
) -> reqwest::RequestBuilder {
    let bearer = access_token
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(SUPABASE_ANON_KEY);
    req.header("apikey", SUPABASE_ANON_KEY)
        .header("Authorization", format!("Bearer {bearer}"))
        .header("Accept", "application/json")
}

/// GET untuk endpoint baca publik (`SELECT` terbuka untuk `anon` & `authenticated`).
/// Jika `access_token` kedaluwarsa (HTTP 401), otomatis fallback ke `SUPABASE_ANON_KEY`
/// agar fitur baca publik (`Jelajah`, `search_users`, profil publik) tidak pernah gagal 401.
async fn send_public_get(
    client: &reqwest::Client,
    url: &str,
    access_token: Option<&str>,
) -> Result<(u16, String), SocialError> {
    let has_user_token = access_token.map(str::trim).is_some_and(|s| !s.is_empty());
    let resp = apply_auth_headers(client.get(url), access_token)
        .send()
        .await
        .map_err(|e| SocialError::Network(e.to_string()))?;
    let status = resp.status().as_u16();
    let text = resp
        .text()
        .await
        .map_err(|e| SocialError::Network(e.to_string()))?;
    if status == 401 && has_user_token {
        let retry = apply_auth_headers(client.get(url), None)
            .send()
            .await
            .map_err(|e| SocialError::Network(e.to_string()))?;
        let rstatus = retry.status().as_u16();
        let rtext = retry
            .text()
            .await
            .map_err(|e| SocialError::Network(e.to_string()))?;
        return Ok((rstatus, rtext));
    }
    Ok((status, text))
}

fn map_api_error(status: u16, body: &str) -> SocialError {
    if status == 401 {
        return SocialError::Unauthorized;
    }
    if let Ok(parsed) = serde_json::from_str::<PostgrestErrorBody>(body) {
        if parsed.code.as_deref() == Some("23505")
            && parsed
                .message
                .as_deref()
                .unwrap_or_default()
                .contains("handle")
        {
            return SocialError::HandleTaken;
        }
        let msg = parsed
            .message
            .or(parsed.details)
            .unwrap_or_else(|| body.to_string());
        return SocialError::Api {
            status,
            message: msg,
        };
    }
    if status == 409 && body.contains("handle") {
        return SocialError::HandleTaken;
    }
    SocialError::Api {
        status,
        message: body.chars().take(240).collect(),
    }
}

/// Percent-encode nilai query string PostgREST (RFC 3986 unreserved tetap utuh).
pub(crate) fn url_encode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

/// Bersihkan query pencarian dari operator filter PostgREST (`,`, `(`, `)`, `*`, `%`).
fn sanitize_ilike_query(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('@')
        .chars()
        .filter(|c| !matches!(c, ',' | '(' | ')' | '*' | '%' | '\\' | '"'))
        .take(40)
        .collect()
}

fn clamp_chars(s: &str, max_chars: usize) -> String {
    s.trim().chars().take(max_chars).collect()
}

/// Upsert profil publik pengguna aktif ke `public_profiles`.
pub async fn upsert_public_profile(
    access_token: &str,
    payload: &PublicProfileUpsert,
) -> Result<PublicProfile, SocialError> {
    if access_token.trim().is_empty() {
        return Err(SocialError::Unauthorized);
    }
    let handle = validate_handle(&payload.handle)?;
    let display_name = clamp_chars(&payload.display_name, MAX_DISPLAY_NAME_LEN);
    if display_name.is_empty() {
        return Err(SocialError::Validation(
            "nama tampilan tidak boleh kosong".into(),
        ));
    }
    let bio = clamp_chars(&payload.bio, MAX_BIO_LEN);
    let pinned_playlists: Vec<PinnedPlaylistSummary> = payload
        .pinned_playlists
        .iter()
        .take(MAX_PINNED_PLAYLISTS)
        .cloned()
        .map(|mut p| {
            p.preview_tracks.truncate(MAX_PREVIEW_TRACKS);
            p
        })
        .collect();

    let clean = PublicProfileUpsert {
        user_id: payload.user_id.clone(),
        handle,
        display_name,
        avatar_url: payload
            .avatar_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        bio,
        equipped_border: if payload.equipped_border.trim().is_empty() {
            "default".to_string()
        } else {
            payload.equipped_border.trim().to_string()
        },
        equipped_title: payload
            .equipped_title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        featured_collectibles: payload.featured_collectibles.clone(),
        pinned_playlists,
        listening_hours: payload.listening_hours.max(0),
        active_streak: payload.active_streak.max(0),
        top_artist: payload
            .top_artist
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
    };

    let client = build_client()?;
    let url = rest_url("public_profiles?on_conflict=user_id");
    let body = serde_json::to_string(&clean).map_err(|e| SocialError::Payload(e.to_string()))?;
    let resp = apply_auth_headers(client.post(url), Some(access_token))
        .header("Content-Type", "application/json")
        .header(
            "Prefer",
            "resolution=merge-duplicates,return=representation",
        )
        .body(body)
        .send()
        .await
        .map_err(|e| SocialError::Network(e.to_string()))?;
    let status = resp.status().as_u16();
    let text = resp
        .text()
        .await
        .map_err(|e| SocialError::Network(e.to_string()))?;
    if !(200..300).contains(&status) {
        return Err(map_api_error(status, &text));
    }
    let mut rows: Vec<PublicProfile> =
        serde_json::from_str(&text).map_err(|e| SocialError::Payload(e.to_string()))?;
    rows.pop()
        .ok_or_else(|| SocialError::Payload("respons upsert profil kosong".into()))
}

/// Cek apakah `@handle` masih tersedia (mengabaikan `exclude_user_id` milik sendiri).
pub async fn check_handle_available(
    access_token: Option<&str>,
    handle: &str,
    exclude_user_id: Option<&str>,
) -> Result<bool, SocialError> {
    let normalized = validate_handle(handle)?;
    let client = build_client()?;
    let url = rest_url(&format!(
        "public_profiles?select=user_id&handle=eq.{}&limit=1",
        url_encode(&normalized)
    ));
    let (status, text) = send_public_get(&client, &url, access_token).await?;
    if !(200..300).contains(&status) {
        return Err(map_api_error(status, &text));
    }
    let rows: Vec<UserIdRow> =
        serde_json::from_str(&text).map_err(|e| SocialError::Payload(e.to_string()))?;
    match rows.first() {
        None => Ok(true),
        Some(r) => Ok(exclude_user_id == Some(r.user_id.as_str())),
    }
}

pub async fn fetch_public_profile_by_id(
    access_token: Option<&str>,
    user_id: &str,
) -> Result<Option<PublicProfile>, SocialError> {
    if user_id.trim().is_empty() {
        return Ok(None);
    }
    let client = build_client()?;
    let url = rest_url(&format!(
        "public_profiles?select=*&user_id=eq.{}&limit=1",
        url_encode(user_id.trim())
    ));
    let (status, text) = send_public_get(&client, &url, access_token).await?;
    if !(200..300).contains(&status) {
        return Err(map_api_error(status, &text));
    }
    let mut rows: Vec<PublicProfile> =
        serde_json::from_str(&text).map_err(|e| SocialError::Payload(e.to_string()))?;
    Ok(rows.pop())
}

pub async fn fetch_public_profile_by_handle(
    access_token: Option<&str>,
    handle: &str,
) -> Result<Option<PublicProfile>, SocialError> {
    let normalized = validate_handle(handle)?;
    let client = build_client()?;
    let url = rest_url(&format!(
        "public_profiles?select=*&handle=eq.{}&limit=1",
        url_encode(&normalized)
    ));
    let (status, text) = send_public_get(&client, &url, access_token).await?;
    if !(200..300).contains(&status) {
        return Err(map_api_error(status, &text));
    }
    let mut rows: Vec<PublicProfile> =
        serde_json::from_str(&text).map_err(|e| SocialError::Payload(e.to_string()))?;
    Ok(rows.pop())
}

async fn fetch_profiles_batch(
    client: &reqwest::Client,
    access_token: Option<&str>,
    user_ids: &[String],
) -> Result<HashMap<String, PublicProfile>, SocialError> {
    let unique: Vec<&str> = {
        let mut seen = HashSet::new();
        user_ids
            .iter()
            .map(String::as_str)
            .filter(|id| !id.is_empty() && seen.insert(*id))
            .collect()
    };
    if unique.is_empty() {
        return Ok(HashMap::new());
    }
    let in_list = unique
        .iter()
        .map(|id| url_encode(id))
        .collect::<Vec<_>>()
        .join(",");
    let url = rest_url(&format!("public_profiles?select=*&user_id=in.({in_list})"));
    let (status, text) = send_public_get(client, &url, access_token).await?;
    if !(200..300).contains(&status) {
        return Err(map_api_error(status, &text));
    }
    let rows: Vec<PublicProfile> =
        serde_json::from_str(&text).map_err(|e| SocialError::Payload(e.to_string()))?;
    Ok(rows.into_iter().map(|p| (p.user_id.clone(), p)).collect())
}

/// Cari pengguna berdasarkan `@handle` atau `display_name` (case-insensitive).
pub async fn search_users(
    access_token: Option<&str>,
    query: &str,
    limit: usize,
) -> Result<Vec<PublicProfile>, SocialError> {
    let clean = sanitize_ilike_query(query);
    if clean.is_empty() {
        return Ok(Vec::new());
    }
    let lim = limit.clamp(1, 30);
    let encoded = url_encode(&clean);
    let client = build_client()?;
    let url = rest_url(&format!(
        "public_profiles?select=*&or=(handle.ilike.*{encoded}*,display_name.ilike.*{encoded}*)&order=listening_hours.desc&limit={lim}"
    ));
    let (status, text) = send_public_get(&client, &url, access_token).await?;
    if !(200..300).contains(&status) {
        return Err(map_api_error(status, &text));
    }
    serde_json::from_str(&text).map_err(|e| SocialError::Payload(e.to_string()))
}

pub async fn follow_user(
    access_token: &str,
    follower_id: &str,
    following_id: &str,
) -> Result<(), SocialError> {
    if access_token.trim().is_empty() {
        return Err(SocialError::Unauthorized);
    }
    if follower_id == following_id {
        return Err(SocialError::Validation(
            "tidak bisa mengikuti akun sendiri".into(),
        ));
    }
    let client = build_client()?;
    let url = rest_url("user_follows");
    let body = serde_json::json!({
        "follower_id": follower_id,
        "following_id": following_id,
    })
    .to_string();
    let resp = apply_auth_headers(client.post(url), Some(access_token))
        .header("Content-Type", "application/json")
        .header("Prefer", "resolution=ignore-duplicates,return=minimal")
        .body(body)
        .send()
        .await
        .map_err(|e| SocialError::Network(e.to_string()))?;
    let status = resp.status().as_u16();
    let text = resp
        .text()
        .await
        .map_err(|e| SocialError::Network(e.to_string()))?;
    if !(200..300).contains(&status) {
        return Err(map_api_error(status, &text));
    }
    Ok(())
}

pub async fn unfollow_user(
    access_token: &str,
    follower_id: &str,
    following_id: &str,
) -> Result<(), SocialError> {
    if access_token.trim().is_empty() {
        return Err(SocialError::Unauthorized);
    }
    let client = build_client()?;
    let url = rest_url(&format!(
        "user_follows?follower_id=eq.{}&following_id=eq.{}",
        url_encode(follower_id),
        url_encode(following_id)
    ));
    let resp = apply_auth_headers(client.delete(url), Some(access_token))
        .send()
        .await
        .map_err(|e| SocialError::Network(e.to_string()))?;
    let status = resp.status().as_u16();
    let text = resp
        .text()
        .await
        .map_err(|e| SocialError::Network(e.to_string()))?;
    if !(200..300).contains(&status) {
        return Err(map_api_error(status, &text));
    }
    Ok(())
}

/// Ambil jumlah dan daftar pengikut/mengikuti untuk `target_user_id` plus status
/// apakah `viewer_user_id` sudah mengikuti target.
pub async fn fetch_follow_counts_and_lists(
    access_token: Option<&str>,
    target_user_id: &str,
    viewer_user_id: Option<&str>,
) -> Result<FollowSummary, SocialError> {
    if target_user_id.trim().is_empty() {
        return Ok(FollowSummary::default());
    }
    let client = build_client()?;
    let enc = url_encode(target_user_id.trim());

    let followers_url = rest_url(&format!(
        "user_follows?select=follower_id,following_id&following_id=eq.{enc}&order=created_at.desc&limit=200"
    ));
    let following_url = rest_url(&format!(
        "user_follows?select=follower_id,following_id&follower_id=eq.{enc}&order=created_at.desc&limit=200"
    ));

    let ((st1, t1), (st2, t2)) = tokio::try_join!(
        send_public_get(&client, &followers_url, access_token),
        send_public_get(&client, &following_url, access_token)
    )?;

    if !(200..300).contains(&st1) {
        return Err(map_api_error(st1, &t1));
    }
    if !(200..300).contains(&st2) {
        return Err(map_api_error(st2, &t2));
    }

    let follower_rows: Vec<FollowRow> =
        serde_json::from_str(&t1).map_err(|e| SocialError::Payload(e.to_string()))?;
    let following_rows: Vec<FollowRow> =
        serde_json::from_str(&t2).map_err(|e| SocialError::Payload(e.to_string()))?;

    let is_following = viewer_user_id
        .map(|vid| follower_rows.iter().any(|r| r.follower_id == vid))
        .unwrap_or(false);

    let mut all_ids: Vec<String> = Vec::with_capacity(follower_rows.len() + following_rows.len());
    for r in &follower_rows {
        all_ids.push(r.follower_id.clone());
    }
    for r in &following_rows {
        all_ids.push(r.following_id.clone());
    }
    let profiles = fetch_profiles_batch(&client, access_token, &all_ids).await?;

    let followers: Vec<PublicProfile> = follower_rows
        .iter()
        .filter_map(|r| profiles.get(&r.follower_id).cloned())
        .collect();
    let following: Vec<PublicProfile> = following_rows
        .iter()
        .filter_map(|r| profiles.get(&r.following_id).cloned())
        .collect();

    Ok(FollowSummary {
        followers_count: follower_rows.len(),
        following_count: following_rows.len(),
        followers,
        following,
        is_following,
    })
}

/// Buat postingan baru (maks 280 char, opsional lampiran lagu/kutipan).
pub async fn create_post(
    access_token: &str,
    user_id: &str,
    input: &SocialPostInput,
) -> Result<SocialPost, SocialError> {
    if access_token.trim().is_empty() {
        return Err(SocialError::Unauthorized);
    }
    let body_trimmed = input.body.trim();
    let body_len = body_trimmed.chars().count();
    if body_len == 0 {
        return Err(SocialError::Validation(
            "isi postingan tidak boleh kosong".into(),
        ));
    }
    if body_len > MAX_POST_LEN {
        return Err(SocialError::Validation(format!(
            "isi postingan maksimal {MAX_POST_LEN} karakter"
        )));
    }
    let quote_clean = input
        .quote_text
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| clamp_chars(s, MAX_QUOTE_LEN));

    let payload = serde_json::json!({
        "user_id": user_id,
        "body": body_trimmed,
        "video_id": input.video_id.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        "track_title": input.track_title.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        "track_artist": input.track_artist.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        "track_cover_url": input.track_cover_url.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        "quote_text": quote_clean,
    });

    let client = build_client()?;
    let url = rest_url("social_posts");
    let resp = apply_auth_headers(client.post(url), Some(access_token))
        .header("Content-Type", "application/json")
        .header("Prefer", "return=representation")
        .body(payload.to_string())
        .send()
        .await
        .map_err(|e| SocialError::Network(e.to_string()))?;
    let status = resp.status().as_u16();
    let text = resp
        .text()
        .await
        .map_err(|e| SocialError::Network(e.to_string()))?;
    if !(200..300).contains(&status) {
        return Err(map_api_error(status, &text));
    }
    let mut rows: Vec<SocialPost> =
        serde_json::from_str(&text).map_err(|e| SocialError::Payload(e.to_string()))?;
    let mut post = rows
        .pop()
        .ok_or_else(|| SocialError::Payload("respons buat postingan kosong".into()))?;
    if let Ok(Some(author)) = fetch_public_profile_by_id(Some(access_token), user_id).await {
        post.author = Some(author);
    }
    Ok(post)
}

pub async fn delete_post(access_token: &str, post_id: &str) -> Result<(), SocialError> {
    if access_token.trim().is_empty() {
        return Err(SocialError::Unauthorized);
    }
    let client = build_client()?;
    let url = rest_url(&format!("social_posts?id=eq.{}", url_encode(post_id)));
    let resp = apply_auth_headers(client.delete(url), Some(access_token))
        .send()
        .await
        .map_err(|e| SocialError::Network(e.to_string()))?;
    let status = resp.status().as_u16();
    let text = resp
        .text()
        .await
        .map_err(|e| SocialError::Network(e.to_string()))?;
    if !(200..300).contains(&status) {
        return Err(map_api_error(status, &text));
    }
    Ok(())
}

/// Toggle suka postingan; mengembalikan state baru (`true` = disukai).
pub async fn toggle_post_like(
    access_token: &str,
    post_id: &str,
    user_id: &str,
    currently_liked: bool,
) -> Result<bool, SocialError> {
    if access_token.trim().is_empty() {
        return Err(SocialError::Unauthorized);
    }
    let client = build_client()?;
    if currently_liked {
        let url = rest_url(&format!(
            "post_likes?post_id=eq.{}&user_id=eq.{}",
            url_encode(post_id),
            url_encode(user_id)
        ));
        let resp = apply_auth_headers(client.delete(url), Some(access_token))
            .send()
            .await
            .map_err(|e| SocialError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        let text = resp
            .text()
            .await
            .map_err(|e| SocialError::Network(e.to_string()))?;
        if !(200..300).contains(&status) {
            return Err(map_api_error(status, &text));
        }
        Ok(false)
    } else {
        let url = rest_url("post_likes");
        let body = serde_json::json!({
            "post_id": post_id,
            "user_id": user_id,
        })
        .to_string();
        let resp = apply_auth_headers(client.post(url), Some(access_token))
            .header("Content-Type", "application/json")
            .header("Prefer", "resolution=ignore-duplicates,return=minimal")
            .body(body)
            .send()
            .await
            .map_err(|e| SocialError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        let text = resp
            .text()
            .await
            .map_err(|e| SocialError::Network(e.to_string()))?;
        if !(200..300).contains(&status) {
            return Err(map_api_error(status, &text));
        }
        Ok(true)
    }
}

async fn hydrate_posts(
    client: &reqwest::Client,
    access_token: Option<&str>,
    viewer_user_id: Option<&str>,
    mut posts: Vec<SocialPost>,
) -> Result<Vec<SocialPost>, SocialError> {
    if posts.is_empty() {
        return Ok(posts);
    }
    let author_ids: Vec<String> = posts.iter().map(|p| p.user_id.clone()).collect();
    let post_ids: Vec<String> = posts.iter().map(|p| p.id.clone()).collect();

    let in_posts = post_ids
        .iter()
        .map(|id| url_encode(id))
        .collect::<Vec<_>>()
        .join(",");
    let likes_url = rest_url(&format!(
        "post_likes?select=post_id,user_id&post_id=in.({in_posts})"
    ));

    let (profiles, (likes_status, likes_text)) = tokio::try_join!(
        fetch_profiles_batch(client, access_token, &author_ids),
        send_public_get(client, &likes_url, access_token)
    )?;

    let likes: Vec<LikeRow> = if (200..300).contains(&likes_status) {
        serde_json::from_str(&likes_text).unwrap_or_default()
    } else {
        Vec::new()
    };

    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut liked_set: HashSet<String> = HashSet::new();
    for row in likes {
        *counts.entry(row.post_id.clone()).or_insert(0) += 1;
        if viewer_user_id == Some(row.user_id.as_str()) {
            liked_set.insert(row.post_id);
        }
    }

    for post in &mut posts {
        post.author = profiles.get(&post.user_id).cloned();
        post.like_count = *counts.get(&post.id).unwrap_or(&0);
        post.liked_by_me = liked_set.contains(&post.id);
    }
    Ok(posts)
}

/// Feed `Mengikuti`: postingan akun yang diikuti + postingan milik sendiri.
pub async fn fetch_following_feed(
    access_token: Option<&str>,
    viewer_user_id: &str,
    limit: usize,
) -> Result<Vec<SocialPost>, SocialError> {
    if viewer_user_id.trim().is_empty() {
        return Ok(Vec::new());
    }
    let client = build_client()?;
    let follow_url = rest_url(&format!(
        "user_follows?select=follower_id,following_id&follower_id=eq.{}&limit=200",
        url_encode(viewer_user_id.trim())
    ));
    let (status, text) = send_public_get(&client, &follow_url, access_token).await?;
    if !(200..300).contains(&status) {
        return Err(map_api_error(status, &text));
    }
    let rows: Vec<FollowRow> =
        serde_json::from_str(&text).map_err(|e| SocialError::Payload(e.to_string()))?;

    let mut ids: Vec<String> = rows.into_iter().map(|r| r.following_id).collect();
    if !ids.iter().any(|id| id == viewer_user_id) {
        ids.push(viewer_user_id.to_string());
    }
    let in_list = ids
        .iter()
        .map(|id| url_encode(id))
        .collect::<Vec<_>>()
        .join(",");
    let lim = limit.clamp(1, 50);
    let posts_url = rest_url(&format!(
        "social_posts?select=*&user_id=in.({in_list})&order=created_at.desc&limit={lim}"
    ));
    let (pstatus, ptext) = send_public_get(&client, &posts_url, access_token).await?;
    if !(200..300).contains(&pstatus) {
        return Err(map_api_error(pstatus, &ptext));
    }
    let posts: Vec<SocialPost> =
        serde_json::from_str(&ptext).map_err(|e| SocialError::Payload(e.to_string()))?;
    hydrate_posts(&client, access_token, Some(viewer_user_id), posts).await
}

/// Feed `Jelajah`: postingan publik terbaru di seluruh Kaset.
pub async fn fetch_explore_feed(
    access_token: Option<&str>,
    viewer_user_id: Option<&str>,
    limit: usize,
) -> Result<Vec<SocialPost>, SocialError> {
    let client = build_client()?;
    let lim = limit.clamp(1, 50);
    let posts_url = rest_url(&format!(
        "social_posts?select=*&order=created_at.desc&limit={lim}"
    ));
    let (pstatus, ptext) = send_public_get(&client, &posts_url, access_token).await?;
    if !(200..300).contains(&pstatus) {
        return Err(map_api_error(pstatus, &ptext));
    }
    let posts: Vec<SocialPost> =
        serde_json::from_str(&ptext).map_err(|e| SocialError::Payload(e.to_string()))?;
    hydrate_posts(&client, access_token, viewer_user_id, posts).await
}

/// Ambil daftar postingan milik satu pengguna tertentu.
pub async fn fetch_user_posts(
    access_token: Option<&str>,
    target_user_id: &str,
    viewer_user_id: Option<&str>,
    limit: usize,
) -> Result<Vec<SocialPost>, SocialError> {
    if target_user_id.trim().is_empty() {
        return Ok(Vec::new());
    }
    let client = build_client()?;
    let lim = limit.clamp(1, 50);
    let posts_url = rest_url(&format!(
        "social_posts?select=*&user_id=eq.{}&order=created_at.desc&limit={lim}",
        url_encode(target_user_id.trim())
    ));
    let (pstatus, ptext) = send_public_get(&client, &posts_url, access_token).await?;
    if !(200..300).contains(&pstatus) {
        return Err(map_api_error(pstatus, &ptext));
    }
    let posts: Vec<SocialPost> =
        serde_json::from_str(&ptext).map_err(|e| SocialError::Payload(e.to_string()))?;
    hydrate_posts(&client, access_token, viewer_user_id, posts).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_handle_menerima_dan_menormalkan() {
        assert_eq!(
            validate_handle("  Chelo.Kaset_99 "),
            Ok("chelo.kaset_99".into())
        );
        assert_eq!(validate_handle("abc"), Ok("abc".into()));
        assert_eq!(
            validate_handle("a23456789012345678901234"),
            Ok("a23456789012345678901234".into())
        );
    }

    #[test]
    fn validate_handle_menolak_format_tidak_sah() {
        assert_eq!(validate_handle(""), Err(HandleError::Empty));
        assert_eq!(validate_handle("   "), Err(HandleError::Empty));
        assert_eq!(validate_handle("ab"), Err(HandleError::TooShort));
        assert_eq!(
            validate_handle("a234567890123456789012345"),
            Err(HandleError::TooLong)
        );
        assert_eq!(
            validate_handle("chelo-kaset"),
            Err(HandleError::InvalidChars)
        );
        assert_eq!(validate_handle("@chelo"), Err(HandleError::InvalidChars));
        assert_eq!(
            validate_handle("chelo kaset"),
            Err(HandleError::InvalidChars)
        );
        assert_eq!(
            validate_handle(".chelo"),
            Err(HandleError::LeadingOrTrailingDot)
        );
        assert_eq!(
            validate_handle("chelo."),
            Err(HandleError::LeadingOrTrailingDot)
        );
        assert_eq!(
            validate_handle("che..lo"),
            Err(HandleError::ConsecutiveDots)
        );
    }

    #[test]
    fn parse_profile_target_terima_handle_at_dan_deep_link() {
        assert_eq!(
            parse_profile_target("https://kaset.cheloarchive.my.id/u/Chelo.Dev"),
            Some("chelo.dev".into())
        );
        assert_eq!(
            parse_profile_target("HTTPS://KASET.CHELOARCHIVE.MY.ID/U/chelo_99/?ref=qr#top"),
            Some("chelo_99".into())
        );
        assert_eq!(
            parse_profile_target("https://kaset.app/u/ari.kaori?ref=qr"),
            Some("ari.kaori".into())
        );
        assert_eq!(
            parse_profile_target("kaset://u/Chelo.Dev"),
            Some("chelo.dev".into())
        );
        assert_eq!(
            parse_profile_target("KASET://U/chelo.dev/"),
            Some("chelo.dev".into())
        );
        assert_eq!(parse_profile_target("@chelo_99"), Some("chelo_99".into()));
        assert_eq!(parse_profile_target("chelo_99"), Some("chelo_99".into()));
        assert_eq!(parse_profile_target("kaset://u/..bad"), None);
        assert_eq!(
            parse_profile_target("https://kaset.cheloarchive.my.id/u/ab"),
            None
        );
        assert_eq!(parse_profile_target(""), None);
    }

    #[test]
    fn generate_default_handle_selalu_valid_untuk_berbagai_nama() {
        let kasus = [
            ("Chelo Kebab", "550e8400-e29b-41d4-a716-446655440000"),
            ("自由の翼 🎵", "9a8b7c6d-1234-5678-9abc-def012345678"),
            ("", "12"),
            (
                "Nama Sangat Panjang Sekali Sampai Melebihi Batas Dua Puluh Empat Karakter",
                "abcdef12-0000",
            ),
            ("...___...", "f00d-cafe"),
        ];
        for (nama, uid) in kasus {
            let h = generate_default_handle(nama, uid);
            assert!(
                validate_handle(&h).is_ok(),
                "handle default '{h}' dari '{nama}' harus valid"
            );
            assert!(h.len() <= MAX_HANDLE_LEN);
        }
        assert_eq!(
            generate_default_handle("Chelo Kebab", "550e8400-e29b-41d4"),
            "chelo_kebab_550e"
        );
        assert_eq!(
            generate_default_handle("自由の翼", "9a8b7c6d-1234"),
            "kaset_9a8b"
        );
    }
}
