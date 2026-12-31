//! Client YouTube Data API v3 untuk menarik daftar video yang di-Like (`playlistId=LL`).
//!
//! Memakai `provider_token` Google OAuth dengan scope `youtube.readonly` yang
//! diperoleh lewat Supabase PKCE. Token tidak pernah dicatat di log atau error.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use serde::Deserialize;
use thiserror::Error;

use crate::import::filter_musik::{self, AlasanTolak, MetaVideo, ModeFilter};
use crate::models::Track;

/// Scope OAuth Google untuk akses baca playlist & liked videos YouTube.
pub const YOUTUBE_READONLY_SCOPE: &str = "https://www.googleapis.com/auth/youtube.readonly";
/// Identitas sumber stabil di tabel `playlists` SQLite untuk playlist Liked YouTube.
pub const YOUTUBE_LIKED_SOURCE_ID: &str = "youtube:LL";

const PLAYLIST_ITEMS_ENDPOINT: &str = "https://www.googleapis.com/youtube/v3/playlistItems";
const VIDEOS_ENDPOINT: &str = "https://www.googleapis.com/youtube/v3/videos";
const MAX_PAGES: usize = 40;
const BATCH_SIZE: usize = 50;
const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Error)]
pub enum YouTubeLikedError {
    #[error("otorisasi YouTube diperlukan atau kedaluwarsa: {0}")]
    NeedsReauth(String),
    #[error("koneksi ke YouTube gagal: {0}")]
    Network(String),
    #[error("YouTube Data API menolak permintaan: {0}")]
    Api(String),
    #[error("gagal menyimpan playlist lokal: {0}")]
    Storage(String),
}

#[derive(Debug, Clone)]
pub struct YouTubeLikedFetch {
    pub tracks: Vec<Track>,
    pub total_scanned: usize,
    pub skipped_filtered: usize,
}

/// Hasil parsing satu halaman `playlistItems`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistItemsPage {
    pub video_ids: Vec<String>,
    pub next_page_token: Option<String>,
    pub scanned: usize,
}

/// Hapus akhiran `" - Topic"` pada channel topik artis YouTube Music.
pub fn strip_topic_suffix(channel: &str) -> String {
    let trimmed = channel.trim();
    if let Some(stripped) = trimmed.strip_suffix(" - Topic") {
        let s = stripped.trim();
        if !s.is_empty() {
            return s.to_string();
        }
    }
    trimmed.to_string()
}

/// Parse durasi ISO 8601 (`PT3M45S`, `PT1H2M3S`, `PT45S`, `P0D`) menjadi milidetik.
pub fn parse_iso8601_duration_ms(raw: &str) -> Option<u64> {
    let s = raw.trim();
    let rest = s.strip_prefix('P')?;
    if rest.is_empty() {
        return None;
    }

    let (date_part, time_part) = match rest.split_once('T') {
        Some((d, t)) => (d, Some(t)),
        None => (rest, None),
    };

    let mut total_secs: u64 = 0;
    let mut saw_unit = false;

    let mut parse_part = |part: &str, is_time: bool| -> Option<()> {
        let mut num_buf = String::new();
        for ch in part.chars() {
            if ch.is_ascii_digit() || ch == '.' {
                num_buf.push(ch);
                continue;
            }
            if num_buf.is_empty() {
                return None;
            }
            let int_str = num_buf.split('.').next().unwrap_or("");
            let val: u64 = int_str.parse().ok()?;
            num_buf.clear();

            let mult: u64 = match (is_time, ch) {
                (false, 'W') => 604_800,
                (false, 'D') => 86_400,
                (true, 'H') => 3_600,
                (true, 'M') => 60,
                (true, 'S') => 1,
                _ => return None,
            };
            total_secs = total_secs.checked_add(val.checked_mul(mult)?)?;
            saw_unit = true;
        }
        if !num_buf.is_empty() {
            return None;
        }
        Some(())
    };

    if !date_part.is_empty() {
        parse_part(date_part, false)?;
    }
    if let Some(t) = time_part {
        if t.is_empty() {
            return None;
        }
        parse_part(t, true)?;
    }

    saw_unit.then(|| total_secs.saturating_mul(1_000))
}

/// Deteksi apakah respons HTTP dari YouTube API menandakan token tidak valid
/// atau scope `youtube.readonly` belum diberikan.
pub fn is_reauth_error(status: u16, body: &str) -> bool {
    if status == 401 {
        return true;
    }
    if status == 403 {
        let lower = body.to_ascii_lowercase();
        return lower.contains("insufficientpermissions")
            || lower.contains("access_token_scope_insufficient")
            || lower.contains("insufficient authentication scopes")
            || lower.contains("autherror");
    }
    false
}

fn ringkas_error_youtube(status: u16, body: &str) -> String {
    #[derive(Deserialize)]
    struct Wrap {
        error: Option<ErrBody>,
    }
    #[derive(Deserialize)]
    struct ErrBody {
        message: Option<String>,
    }
    let pesan = serde_json::from_str::<Wrap>(body)
        .ok()
        .and_then(|w| w.error)
        .and_then(|e| e.message)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| body.trim().chars().take(180).collect());
    if pesan.is_empty() {
        format!("HTTP {status}")
    } else {
        format!("HTTP {status}: {pesan}")
    }
}

fn unavailable_title(title: Option<&str>) -> bool {
    let Some(t) = title.map(str::trim) else {
        return false;
    };
    t.eq_ignore_ascii_case("Deleted video") || t.eq_ignore_ascii_case("Private video")
}

/// Parse JSON satu halaman `youtube/v3/playlistItems`.
pub fn parse_playlist_items_page(json: &str) -> Result<PlaylistItemsPage, YouTubeLikedError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Resp {
        next_page_token: Option<String>,
        #[serde(default)]
        items: Vec<Item>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Item {
        snippet: Option<Snippet>,
        content_details: Option<ContentDetails>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Snippet {
        title: Option<String>,
        resource_id: Option<ResourceId>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct ResourceId {
        video_id: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct ContentDetails {
        video_id: Option<String>,
    }

    let r: Resp = serde_json::from_str(json)
        .map_err(|e| YouTubeLikedError::Api(format!("respons playlistItems invalid: {e}")))?;

    let scanned = r.items.len();
    let mut video_ids = Vec::with_capacity(scanned);

    for item in r.items {
        let title = item.snippet.as_ref().and_then(|s| s.title.as_deref());
        if unavailable_title(title) {
            continue;
        }
        let vid = item
            .content_details
            .and_then(|c| c.video_id)
            .or_else(|| {
                item.snippet
                    .and_then(|s| s.resource_id.and_then(|r| r.video_id))
            })
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(id) = vid {
            video_ids.push(id);
        }
    }

    Ok(PlaylistItemsPage {
        video_ids,
        next_page_token: r
            .next_page_token
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        scanned,
    })
}

#[derive(Deserialize, Default)]
pub struct ThumbnailsJson {
    pub high: Option<ThumbEntry>,
    pub medium: Option<ThumbEntry>,
    pub default: Option<ThumbEntry>,
}

#[derive(Deserialize)]
pub struct ThumbEntry {
    pub url: Option<String>,
}

pub fn pick_best_thumbnail(thumbs: Option<&ThumbnailsJson>) -> Option<String> {
    let t = thumbs?;
    [&t.high, &t.medium, &t.default]
        .into_iter()
        .flatten()
        .filter_map(|e| e.url.as_deref())
        .map(str::trim)
        .find(|u| !u.is_empty())
        .map(str::to_string)
}

/// Parse JSON respons batch `youtube/v3/videos?part=snippet,contentDetails`.
/// Mengembalikan daftar `Track` lolos filter dan jumlah entri yang tersaring.
///
/// Pembungkus kompatibilitas: `music_only = true` setara mode `Seimbang`.
pub fn parse_videos_batch(
    json: &str,
    music_only: bool,
) -> Result<(Vec<Track>, usize), YouTubeLikedError> {
    parse_videos_batch_mode(json, ModeFilter::dari_pengaturan(music_only, None))
}

/// Seperti [`parse_videos_batch`] dengan mode filter eksplisit
/// (`Mati` / `Seimbang` / `Ketat`, lihat `import::filter_musik`).
pub fn parse_videos_batch_mode(
    json: &str,
    mode: ModeFilter,
) -> Result<(Vec<Track>, usize), YouTubeLikedError> {
    let (tracks, ditolak) = parse_videos_batch_rinci(json, mode)?;
    let skipped = ditolak.len();
    Ok((tracks, skipped))
}

/// Entri yang ditolak filter: `(video_id, alasan)`. `video_id` kosong bila
/// YouTube tidak mengirim id sama sekali.
pub type EntriDitolak = (String, AlasanTolak);

/// Versi rinci: ikut mengembalikan alasan tiap entri yang ditolak.
pub fn parse_videos_batch_rinci(
    json: &str,
    mode: ModeFilter,
) -> Result<(Vec<Track>, Vec<EntriDitolak>), YouTubeLikedError> {
    #[derive(Deserialize)]
    struct Resp {
        #[serde(default)]
        items: Vec<VideoItem>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct VideoItem {
        id: Option<String>,
        snippet: Option<Snippet>,
        content_details: Option<ContentDetails>,
        status: Option<VideoStatus>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct VideoStatus {
        upload_status: Option<String>,
        privacy_status: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Snippet {
        title: Option<String>,
        description: Option<String>,
        #[serde(default)]
        tags: Vec<String>,
        channel_title: Option<String>,
        category_id: Option<String>,
        live_broadcast_content: Option<String>,
        thumbnails: Option<ThumbnailsJson>,
    }
    #[derive(Deserialize)]
    struct ContentDetails {
        duration: Option<String>,
    }

    let r: Resp = serde_json::from_str(json)
        .map_err(|e| YouTubeLikedError::Api(format!("respons videos invalid: {e}")))?;

    let mut tracks = Vec::with_capacity(r.items.len());
    let mut ditolak: Vec<EntriDitolak> = Vec::new();

    for item in r.items {
        let Some(video_id) = item
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        else {
            ditolak.push((String::new(), AlasanTolak::TidakTersedia));
            continue;
        };

        let Some(snippet) = item.snippet else {
            ditolak.push((video_id, AlasanTolak::TidakTersedia));
            continue;
        };

        if let Some(st) = &item.status {
            let upload_buruk = st.upload_status.as_deref().is_some_and(|u| {
                matches!(
                    u.trim().to_ascii_lowercase().as_str(),
                    "deleted" | "rejected" | "failed"
                )
            });
            let privat = st
                .privacy_status
                .as_deref()
                .is_some_and(|p| p.trim().eq_ignore_ascii_case("private"));
            if upload_buruk || privat {
                ditolak.push((video_id, AlasanTolak::TidakTersedia));
                continue;
            }
        }

        let duration_ms = item
            .content_details
            .and_then(|c| c.duration)
            .and_then(|d| parse_iso8601_duration_ms(&d));

        let title = snippet
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| "Tanpa Judul".to_string());

        if unavailable_title(Some(&title)) {
            ditolak.push((video_id, AlasanTolak::TidakTersedia));
            continue;
        }

        let meta = MetaVideo {
            judul: &title,
            channel: snippet.channel_title.as_deref().unwrap_or(""),
            deskripsi: snippet.description.as_deref(),
            tag: &snippet.tags,
            kategori: snippet.category_id.as_deref(),
            durasi_ms: duration_ms,
            siaran_langsung: snippet
                .live_broadcast_content
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case("live")),
        };
        if let Some(alasan) = filter_musik::nilai_video(&meta, mode) {
            ditolak.push((video_id, alasan));
            continue;
        }

        let artist = snippet
            .channel_title
            .as_deref()
            .map(strip_topic_suffix)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "YouTube".to_string());

        let _ = pick_best_thumbnail(snippet.thumbnails.as_ref());

        tracks.push(Track {
            cover_key: Track::cover_key_for(&video_id),
            video_id,
            title,
            artist,
            album: None,
            duration_ms,
        });
    }

    Ok((tracks, ditolak))
}

async fn get_authed_json(
    client: &reqwest::Client,
    url: reqwest::Url,
    provider_token: &str,
) -> Result<String, YouTubeLikedError> {
    let resp = client
        .get(url)
        .bearer_auth(provider_token)
        .send()
        .await
        .map_err(|e| YouTubeLikedError::Network(e.to_string()))?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if is_reauth_error(status.as_u16(), &body) {
        return Err(YouTubeLikedError::NeedsReauth(ringkas_error_youtube(
            status.as_u16(),
            &body,
        )));
    }
    if !status.is_success() {
        return Err(YouTubeLikedError::Api(ringkas_error_youtube(
            status.as_u16(),
            &body,
        )));
    }
    Ok(body)
}

/// Tarik daftar video YouTube Liked (`playlistId=LL`) hingga `40` halaman (`2.000`
/// item terbaru) dan perkaya metadata durasi + kategori dari endpoint `videos`.
///
/// Pembungkus kompatibilitas: `music_only = true` setara mode `Seimbang`.
pub async fn fetch_youtube_liked(
    provider_token: &str,
    music_only: bool,
) -> Result<YouTubeLikedFetch, YouTubeLikedError> {
    fetch_youtube_liked_mode(
        provider_token,
        ModeFilter::dari_pengaturan(music_only, None),
    )
    .await
}

/// Seperti [`fetch_youtube_liked`] dengan mode filter eksplisit.
pub async fn fetch_youtube_liked_mode(
    provider_token: &str,
    mode: ModeFilter,
) -> Result<YouTubeLikedFetch, YouTubeLikedError> {
    let token = provider_token.trim();
    if token.is_empty() {
        return Err(YouTubeLikedError::NeedsReauth(
            "token OAuth Google kosong".into(),
        ));
    }

    let client = crate::http_client::new_client_with_timeout(TIMEOUT)
        .map_err(|e| YouTubeLikedError::Network(e.to_string()))?;

    let mut ordered_ids: Vec<String> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut seen_page_tokens: HashSet<String> = HashSet::new();
    let mut total_scanned = 0usize;
    let mut page_token: Option<String> = None;

    for _ in 0..MAX_PAGES {
        let mut params: Vec<(&str, &str)> = vec![
            ("part", "snippet,contentDetails"),
            ("playlistId", "LL"),
            ("maxResults", "50"),
        ];
        if let Some(ref pt) = page_token {
            params.push(("pageToken", pt.as_str()));
        }
        let url = reqwest::Url::parse_with_params(PLAYLIST_ITEMS_ENDPOINT, &params)
            .map_err(|e| YouTubeLikedError::Api(format!("URL playlistItems invalid: {e}")))?;

        let body = get_authed_json(&client, url, token).await?;
        let page = parse_playlist_items_page(&body)?;
        total_scanned += page.scanned;

        for vid in page.video_ids {
            if seen_ids.insert(vid.clone()) {
                ordered_ids.push(vid);
            }
        }

        let Some(next) = page.next_page_token else {
            break;
        };
        if !seen_page_tokens.insert(next.clone()) {
            break;
        }
        page_token = Some(next);
    }

    if ordered_ids.is_empty() {
        return Ok(YouTubeLikedFetch {
            tracks: Vec::new(),
            total_scanned,
            skipped_filtered: total_scanned,
        });
    }

    let mut track_map: HashMap<String, Track> = HashMap::with_capacity(ordered_ids.len());
    for chunk in ordered_ids.chunks(BATCH_SIZE) {
        let ids_csv = chunk.join(",");
        let url = reqwest::Url::parse_with_params(
            VIDEOS_ENDPOINT,
            &[
                ("part", "snippet,contentDetails,status"),
                ("id", ids_csv.as_str()),
            ],
        )
        .map_err(|e| YouTubeLikedError::Api(format!("URL videos invalid: {e}")))?;

        let body = get_authed_json(&client, url, token).await?;
        let (batch_tracks, _) = parse_videos_batch_mode(&body, mode)?;
        for tr in batch_tracks {
            track_map.insert(tr.video_id.clone(), tr);
        }
    }

    let mut tracks = Vec::with_capacity(track_map.len());
    for id in &ordered_ids {
        if let Some(tr) = track_map.remove(id) {
            tracks.push(tr);
        }
    }

    let skipped_filtered = total_scanned.saturating_sub(tracks.len());
    Ok(YouTubeLikedFetch {
        tracks,
        total_scanned,
        skipped_filtered,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_iso8601_durasi_umum_dan_edge_case() {
        assert_eq!(parse_iso8601_duration_ms("PT3M45S"), Some(225_000));
        assert_eq!(parse_iso8601_duration_ms("PT1H2M3S"), Some(3_723_000));
        assert_eq!(parse_iso8601_duration_ms("PT45S"), Some(45_000));
        assert_eq!(parse_iso8601_duration_ms("P0D"), Some(0));
        assert_eq!(parse_iso8601_duration_ms("P1DT1H"), Some(90_000_000));
        assert_eq!(parse_iso8601_duration_ms(""), None);
        assert_eq!(parse_iso8601_duration_ms("PT"), None);
        assert_eq!(parse_iso8601_duration_ms("3:45"), None);
    }

    #[test]
    fn parse_playlist_items_melewati_deleted_dan_private() {
        let json = r#"{
            "nextPageToken": "PAGE_2",
            "items": [
                {
                    "snippet": { "title": "Song A", "resourceId": { "videoId": "vidA" } },
                    "contentDetails": { "videoId": "vidA" }
                },
                {
                    "snippet": { "title": "Deleted video", "resourceId": { "videoId": "vidDel" } },
                    "contentDetails": { "videoId": "vidDel" }
                },
                {
                    "snippet": { "title": "Private video" },
                    "contentDetails": { "videoId": "vidPriv" }
                },
                {
                    "snippet": { "title": "Song B", "resourceId": { "videoId": "vidB" } }
                }
            ]
        }"#;
        let page = parse_playlist_items_page(json).unwrap();
        assert_eq!(page.video_ids, vec!["vidA", "vidB"]);
        assert_eq!(page.next_page_token.as_deref(), Some("PAGE_2"));
        assert_eq!(page.scanned, 4);
    }

    #[test]
    fn parse_videos_batch_music_only_filter_live_durasi_dan_topic() {
        let json = r#"{
            "items": [
                {
                    "id": "m1",
                    "snippet": {
                        "title": "Lagu Indie",
                        "channelTitle": "Band Senja - Topic",
                        "categoryId": "10",
                        "liveBroadcastContent": "none",
                        "thumbnails": { "high": { "url": "https://i.ytimg.com/vi/m1/hqdefault.jpg" } }
                    },
                    "contentDetails": { "duration": "PT4M10S" }
                },
                {
                    "id": "v1",
                    "snippet": {
                        "title": "Self Upload Non-Music",
                        "channelTitle": "Artis Kecil",
                        "categoryId": "22",
                        "liveBroadcastContent": "none"
                    },
                    "contentDetails": { "duration": "PT3M20S" }
                },
                {
                    "id": "live1",
                    "snippet": {
                        "title": "Radio 24/7",
                        "channelTitle": "Lofi",
                        "categoryId": "10",
                        "liveBroadcastContent": "live"
                    },
                    "contentDetails": { "duration": "P0D" }
                },
                {
                    "id": "long1",
                    "snippet": {
                        "title": "Full Album Compilation",
                        "channelTitle": "Mix",
                        "categoryId": "10",
                        "liveBroadcastContent": "none"
                    },
                    "contentDetails": { "duration": "PT45M0S" }
                }
            ]
        }"#;

        let (music_tracks, skipped_music) = parse_videos_batch(json, true).unwrap();
        assert_eq!(music_tracks.len(), 1);
        assert_eq!(music_tracks[0].video_id, "m1");
        assert_eq!(music_tracks[0].artist, "Band Senja");
        assert_eq!(music_tracks[0].duration_ms, Some(250_000));
        assert_eq!(skipped_music, 3);

        let (all_tracks, skipped_all) = parse_videos_batch(json, false).unwrap();
        assert_eq!(all_tracks.len(), 2);
        assert_eq!(all_tracks[0].video_id, "m1");
        assert_eq!(all_tracks[1].video_id, "v1");
        assert_eq!(all_tracks[1].artist, "Artis Kecil");
        assert_eq!(skipped_all, 2);
    }

    #[test]
    fn deteksi_error_reauth_401_dan_403_scope() {
        assert!(is_reauth_error(401, "{}"));
        assert!(is_reauth_error(
            403,
            r#"{"error":{"errors":[{"reason":"insufficientPermissions"}],"message":"ACCESS_TOKEN_SCOPE_INSUFFICIENT"}}"#
        ));
        assert!(!is_reauth_error(
            403,
            r#"{"error":{"errors":[{"reason":"quotaExceeded"}]}}"#
        ));
        assert!(!is_reauth_error(500, "internal error"));
    }

    #[test]
    fn balanced_strict_lolos_dan_tolak() {
        let json = r#"{
            "items": [
                {
                    "id": "ok_indie_mv",
                    "snippet": {
                        "title": "Lagu Indie (Official Video)",
                        "channelTitle": "Band Indie Lokal",
                        "categoryId": "10",
                        "liveBroadcastContent": "none"
                    },
                    "contentDetails": { "duration": "PT3M30S" }
                },
                {
                    "id": "ok_topic",
                    "snippet": {
                        "title": "Behind The Scenes (Album Track)",
                        "channelTitle": "Artis Resmi - Topic",
                        "categoryId": "22",
                        "liveBroadcastContent": "none"
                    },
                    "contentDetails": { "duration": "PT2M45S" }
                },
                {
                    "id": "ok_cover",
                    "snippet": {
                        "title": "Acoustic Cover (Lyric Remix)",
                        "channelTitle": "Penyanyi Cover",
                        "categoryId": "10",
                        "liveBroadcastContent": "none"
                    },
                    "contentDetails": { "duration": "PT3M10S" }
                },
                {
                    "id": "ok_50s",
                    "snippet": {
                        "title": "Interlude Pendek",
                        "channelTitle": "Musisi Indie",
                        "categoryId": "10",
                        "liveBroadcastContent": "none"
                    },
                    "contentDetails": { "duration": "PT50S" }
                },
                {
                    "id": "no_short_30s",
                    "snippet": {
                        "title": "Cuplikan Cepat",
                        "channelTitle": "Artis Resmi - Topic",
                        "categoryId": "10",
                        "liveBroadcastContent": "none"
                    },
                    "contentDetails": { "duration": "PT30S" }
                },
                {
                    "id": "no_hashtag_shorts",
                    "snippet": {
                        "title": "Lagu Viral #Shorts",
                        "channelTitle": "Musisi Indie",
                        "categoryId": "10",
                        "liveBroadcastContent": "none"
                    },
                    "contentDetails": { "duration": "PT55S" }
                },
                {
                    "id": "no_reaction",
                    "snippet": {
                        "title": "Vocal Coach Reaction to Hit Song",
                        "channelTitle": "Reactor Channel",
                        "categoryId": "10",
                        "liveBroadcastContent": "none"
                    },
                    "contentDetails": { "duration": "PT8M0S" }
                },
                {
                    "id": "no_tutorial",
                    "snippet": {
                        "title": "Tutorial Gitar Fingerstyle Lengkap",
                        "channelTitle": "Belajar Gitar",
                        "categoryId": "10",
                        "liveBroadcastContent": "none"
                    },
                    "contentDetails": { "duration": "PT10M0S" }
                },
                {
                    "id": "no_podcast_25m",
                    "snippet": {
                        "title": "Obrolan Musik Episode 1",
                        "channelTitle": "Podcast Musik",
                        "categoryId": "10",
                        "liveBroadcastContent": "none"
                    },
                    "contentDetails": { "duration": "PT25M0S" }
                }
            ]
        }"#;

        let (tracks, skipped) = parse_videos_batch(json, true).unwrap();
        let ids: Vec<&str> = tracks.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, vec!["ok_indie_mv", "ok_topic", "ok_cover", "ok_50s"]);
        assert_eq!(skipped, 5);
    }
    #[test]
    fn mode_ketat_dan_alasan_rinci_per_entri() {
        let json = r#"{
            "items": [
                {
                    "id": "ok_topic",
                    "snippet": { "title": "Lagu Album", "channelTitle": "Artis - Topic",
                                 "categoryId": "10", "liveBroadcastContent": "none" },
                    "contentDetails": { "duration": "PT3M0S" }
                },
                {
                    "id": "lesson",
                    "snippet": { "title": "Lesson Learned", "channelTitle": "Band Indie",
                                 "categoryId": "10", "liveBroadcastContent": "none" },
                    "contentDetails": { "duration": "PT3M30S" }
                },
                {
                    "id": "teaser",
                    "snippet": { "title": "Lagu Baru (Teaser)", "channelTitle": "Band Indie",
                                 "categoryId": "10", "liveBroadcastContent": "none" },
                    "contentDetails": { "duration": "PT3M0S" }
                },
                {
                    "id": "shorts",
                    "snippet": { "title": "Lagu Viral", "channelTitle": "Band Indie",
                                 "description": "cuplikan #Shorts", "categoryId": "10",
                                 "liveBroadcastContent": "none" },
                    "contentDetails": { "duration": "PT58S" }
                },
                {
                    "id": "pendek",
                    "snippet": { "title": "Intro", "channelTitle": "Band Indie",
                                 "categoryId": "10", "liveBroadcastContent": "none" },
                    "contentDetails": { "duration": "PT20S" }
                },
                {
                    "id": "live",
                    "snippet": { "title": "Radio", "channelTitle": "Lofi",
                                 "categoryId": "10", "liveBroadcastContent": "live" },
                    "contentDetails": { "duration": "P0D" }
                },
                {
                    "snippet": { "title": "Tanpa Id" },
                    "contentDetails": { "duration": "PT3M0S" }
                }
            ]
        }"#;

        let (seimbang, tolak_seimbang) =
            parse_videos_batch_rinci(json, ModeFilter::Seimbang).unwrap();
        let id: Vec<&str> = seimbang.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(id, vec!["ok_topic", "lesson"]);
        let alasan: Vec<(&str, &str)> = tolak_seimbang
            .iter()
            .map(|(v, a)| (v.as_str(), a.kode()))
            .collect();
        assert_eq!(
            alasan,
            vec![
                ("teaser", "kata_kunci"),
                ("shorts", "shorts"),
                ("pendek", "terlalu_pendek"),
                ("live", "siaran_langsung"),
                ("", "tidak_tersedia"),
            ]
        );

        // Ketat juga menolak "Lesson Learned"; Topic tetap lolos.
        let (ketat, _) = parse_videos_batch_rinci(json, ModeFilter::Ketat).unwrap();
        let id: Vec<&str> = ketat.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(id, vec!["ok_topic"]);

        // Mati: hanya live/tanpa id/durasi 0 yang jatuh; sisanya (≤ 30 mnt) lolos.
        let (mati, skip_mati) = parse_videos_batch_mode(json, ModeFilter::Mati).unwrap();
        let id: Vec<&str> = mati.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(id, vec!["ok_topic", "lesson", "teaser", "shorts", "pendek"]);
        assert_eq!(skip_mati, 2);

        // Pembungkus lama tetap sama dengan mode Seimbang / Mati.
        let (lama_on, n_on) = parse_videos_batch(json, true).unwrap();
        assert_eq!(lama_on, seimbang);
        assert_eq!(n_on, tolak_seimbang.len());
        let (lama_off, _) = parse_videos_batch(json, false).unwrap();
        assert_eq!(lama_off, mati);
    }

    #[test]
    fn parse_videos_batch_menolak_status_deleted_dan_private() {
        let json = r#"{
            "items": [
                {
                    "id": "aktif01",
                    "snippet": { "title": "Valid Song", "channelTitle": "Band - Topic", "categoryId": "10" },
                    "contentDetails": { "duration": "PT3M10S" },
                    "status": { "uploadStatus": "processed", "privacyStatus": "public" }
                },
                {
                    "id": "hapus01",
                    "snippet": { "title": "Removed Song", "channelTitle": "Band - Topic", "categoryId": "10" },
                    "contentDetails": { "duration": "PT3M10S" },
                    "status": { "uploadStatus": "deleted", "privacyStatus": "public" }
                },
                {
                    "id": "privat01",
                    "snippet": { "title": "Private Song", "channelTitle": "Band - Topic", "categoryId": "10" },
                    "contentDetails": { "duration": "PT3M10S" },
                    "status": { "uploadStatus": "processed", "privacyStatus": "private" }
                }
            ]
        }"#;
        let (tracks, tolak) = parse_videos_batch_rinci(json, ModeFilter::Mati).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].video_id, "aktif01");
        assert_eq!(tolak.len(), 2);
        assert!(tolak.iter().all(|(_, a)| *a == AlasanTolak::TidakTersedia));
    }
}
