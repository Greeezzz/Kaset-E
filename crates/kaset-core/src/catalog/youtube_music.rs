use std::collections::HashSet;
use std::time::Duration;

use async_trait::async_trait;
use ytmapi_rs::common::{VideoID, YoutubeID};
use ytmapi_rs::parse::SearchResultVideo;
use ytmapi_rs::query::{GetSearchSuggestionsQuery, GetWatchPlaylistQuery};
use ytmapi_rs::YtMusic;

use super::artist::{self, ProfilOnline};
use super::youtube_search::{self, MAX_VIDEO_DURATION_MS};
use super::MusicCatalog;
use crate::error::{AppError, AppResult};
use crate::models::{SearchResults, Track};

pub struct YouTubeMusicCatalog {
    yt: YtMusic<ytmapi_rs::auth::noauth::NoAuthToken>,
    http: reqwest::Client,
}

impl YouTubeMusicCatalog {
    /// Membuat client. Butuh jaringan; panggil sekali saat setup aplikasi.
    pub async fn new() -> AppResult<Self> {
        let reqwest_client = crate::http_client::new_ytmapi_client()
            .map_err(|e| AppError::catalog(format!("gagal membuat HTTP client WebPKI: {e}")))?;
        let yt_client = ytmapi_rs::Client::new_from_reqwest_client(reqwest_client);
        let yt = ytmapi_rs::builder::YtMusicBuilder::new_with_client(yt_client)
            .build()
            .await
            .map_err(|e| AppError::catalog(format!("gagal membuat client YouTube Music: {e}")))?;
        let http = crate::http_client::new_client_with_timeout(Duration::from_secs(5))
            .map_err(|e| AppError::catalog(format!("gagal membuat HTTP client fallback: {e}")))?;
        Ok(Self { yt, http })
    }
}

/// Durasi YouTube Music datang sebagai string "m:ss" atau "h:mm:ss" — atau kosong
/// kalau tidak diketahui. Konversi ke ms, dan kembalikan None kalau tidak valid.
pub(crate) fn parse_duration_ms(raw: &str) -> Option<u64> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let mut total: u64 = 0;
    let mut parts = 0;
    for part in raw.split(':') {
        let n: u64 = part.trim().parse().ok()?;
        total = total.checked_mul(60)?.checked_add(n)?;
        parts += 1;
    }
    // Lebih dari 3 bagian berarti formatnya tidak seperti yang kita duga.
    if parts == 0 || parts > 3 {
        return None;
    }
    total.checked_mul(1000)
}

/// `ytmapi-rs` mengembalikan error-nya sendiri. Kita petakan ke AppError sambil
/// menandai mana yang permanen vs layak dicoba lagi — lihat docs/RESILIENCE.md.
fn map_ytm_error(e: ytmapi_rs::Error) -> AppError {
    let msg = e.to_string();
    let lowered = msg.to_lowercase();
    // Sinyal "video hilang / tidak bisa diakses" = permanen, jangan retry.
    let permanent = lowered.contains("not found")
        || lowered.contains("unavailable")
        || lowered.contains("private")
        || lowered.contains("removed");
    AppError::catalog(msg).with_permanent(permanent)
}

fn normalize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;
    for ch in input.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

pub(crate) fn is_strong_match(query: &str, track: &Track) -> bool {
    let norm_q = normalize_text(query);
    if norm_q.is_empty() {
        return false;
    }
    let haystack = normalize_text(&format!("{} {}", track.title, track.artist));
    if haystack.contains(&norm_q) {
        return true;
    }
    let all_tokens: Vec<&str> = norm_q.split_whitespace().collect();
    let long_tokens: Vec<&str> = all_tokens
        .iter()
        .copied()
        .filter(|t| t.chars().count() >= 2)
        .collect();
    let tokens = if long_tokens.is_empty() {
        &all_tokens
    } else {
        &long_tokens
    };
    !tokens.is_empty() && tokens.iter().all(|t| haystack.contains(t))
}

fn should_trigger_youtube_fallback(query: &str, songs: &[Track], ytm_videos: &[Track]) -> bool {
    let mut seen = HashSet::new();
    let mut total_unique = 0usize;
    let mut strong_count = 0usize;
    for trk in songs.iter().chain(ytm_videos.iter()) {
        if seen.insert(trk.video_id.as_str()) {
            total_unique += 1;
            if is_strong_match(query, trk) {
                strong_count += 1;
            }
        }
    }
    total_unique < 5 || strong_count < 2
}

pub(crate) fn merge_and_rank(
    query: &str,
    songs: Vec<Track>,
    ytm_videos: Vec<Track>,
    yt_fallback: Vec<Track>,
) -> Vec<Track> {
    let mut seen = HashSet::new();
    let mut t1_songs_strong = Vec::new();
    let mut t4_songs_other = Vec::new();
    let mut t2_ytm_videos_strong = Vec::new();
    let mut t5_ytm_videos_other = Vec::new();
    let mut t3_yt_strong = Vec::new();
    let mut t5_yt_other = Vec::new();

    for trk in songs {
        if !seen.insert(trk.video_id.clone()) {
            continue;
        }
        if is_strong_match(query, &trk) {
            t1_songs_strong.push(trk);
        } else {
            t4_songs_other.push(trk);
        }
    }

    for trk in ytm_videos {
        if !seen.insert(trk.video_id.clone()) {
            continue;
        }
        if is_strong_match(query, &trk) {
            t2_ytm_videos_strong.push(trk);
        } else {
            t5_ytm_videos_other.push(trk);
        }
    }

    for trk in yt_fallback {
        if !seen.insert(trk.video_id.clone()) {
            continue;
        }
        if is_strong_match(query, &trk) {
            t3_yt_strong.push(trk);
        } else {
            t5_yt_other.push(trk);
        }
    }

    let mut out = Vec::with_capacity(
        t1_songs_strong.len()
            + t2_ytm_videos_strong.len()
            + t3_yt_strong.len()
            + t4_songs_other.len()
            + t5_ytm_videos_other.len()
            + t5_yt_other.len(),
    );
    out.extend(t1_songs_strong);
    out.extend(t2_ytm_videos_strong);
    out.extend(t3_yt_strong);
    out.extend(t4_songs_other);
    out.extend(t5_ytm_videos_other);
    out.extend(t5_yt_other);
    out
}

#[async_trait]
impl MusicCatalog for YouTubeMusicCatalog {
    async fn search(&self, query: &str) -> AppResult<SearchResults> {
        let (songs_res, videos_res) =
            tokio::join!(self.yt.search_songs(query), self.yt.search_videos(query));

        let mut ytm_err: Option<AppError> = None;

        let songs: Vec<Track> = match songs_res {
            Ok(list) => list
                .into_iter()
                .map(|s| Track {
                    video_id: s.video_id.get_raw().to_string(),
                    title: s.title,
                    artist: s.artist,
                    album: s.album.map(|a| a.name),
                    duration_ms: parse_duration_ms(&s.duration),
                    cover_key: Track::cover_key_for(s.video_id.get_raw()),
                })
                .collect(),
            Err(e) => {
                let err = map_ytm_error(e);
                tracing::warn!(query = %query, error = %err, "ytm search_songs gagal");
                ytm_err = Some(err);
                Vec::new()
            }
        };

        let mut ytm_videos_ok = false;
        let ytm_videos: Vec<Track> = match videos_res {
            Ok(list) => {
                ytm_videos_ok = true;
                list.into_iter()
                    .filter_map(|v| match v {
                        SearchResultVideo::Video {
                            title,
                            channel_name,
                            video_id,
                            length,
                            ..
                        } => {
                            let duration_ms = parse_duration_ms(&length)?;
                            if duration_ms == 0 || duration_ms > MAX_VIDEO_DURATION_MS {
                                return None;
                            }
                            let raw_id = video_id.get_raw().to_string();
                            Some(Track {
                                cover_key: Track::cover_key_for(&raw_id),
                                video_id: raw_id,
                                title,
                                artist: channel_name,
                                album: None,
                                duration_ms: Some(duration_ms),
                            })
                        }
                        SearchResultVideo::VideoEpisode { .. } => None,
                    })
                    .collect()
            }
            Err(e) => {
                let err = map_ytm_error(e);
                tracing::warn!(query = %query, error = %err, "ytm search_videos gagal");
                if ytm_err.is_none() {
                    ytm_err = Some(err);
                }
                Vec::new()
            }
        };

        let ytm_both_failed = ytm_err.is_some() && !ytm_videos_ok && songs.is_empty();
        let need_fallback =
            ytm_both_failed || should_trigger_youtube_fallback(query, &songs, &ytm_videos);

        let yt_fallback = if need_fallback {
            match youtube_search::search_youtube_videos(&self.http, query).await {
                Ok(list) => list,
                Err(e) => {
                    tracing::warn!(query = %query, error = %e, "youtube fallback search gagal");
                    if ytm_both_failed {
                        return Err(ytm_err.unwrap_or(e));
                    }
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };

        let tracks = merge_and_rank(query, songs, ytm_videos, yt_fallback);

        Ok(SearchResults {
            tracks,
            ..Default::default()
        })
    }

    async fn suggestions(&self, query: &str) -> AppResult<Vec<String>> {
        let q = GetSearchSuggestionsQuery::new(query);
        let raw = self
            .yt
            .get_search_suggestions(q)
            .await
            .map_err(map_ytm_error)?;

        // Setiap saran adalah daftar "runs" (teks terpotong karena bolding);
        // `get_text()` menggabungkannya kembali jadi satu string utuh.
        let out = raw
            .into_iter()
            .map(|s| s.get_text())
            .filter(|s| !s.trim().is_empty())
            .collect();

        Ok(out)
    }

    async fn track(&self, video_id: &str) -> AppResult<Track> {
        // Tidak ada endpoint "get song by id" yang murah di API publik; cara yang
        // benar adalah lewat watch playlist / album. Untuk Fase 1, pencarian
        // adalah satu-satunya jalur masuk lagu, jadi ini sengaja belum diisi.
        Err(AppError::invalid(format!(
            "track({video_id}) belum diimplementasikan; lagu masuk lewat pencarian"
        )))
    }

    /// Halaman artis: cari artisnya (harus cocok nama, tidak menebak), lalu
    /// ambil JSON `browse` mentah lewat transport ytmapi-rs dan urai sendiri
    /// dengan `artist::parse_halaman_artis` (toleran, mendukung single, dan bisa
    /// diuji dengan fixture).
    async fn profil_artis_online(&self, nama: &str) -> AppResult<ProfilOnline> {
        let hasil = self.yt.search_artists(nama).await.map_err(map_ytm_error)?;
        let nama_hasil: Vec<&str> = hasil.iter().map(|a| a.artist.as_str()).collect();
        let Some(idx) = artist::pilih_artis_terbaik(&nama_hasil, nama) else {
            return Err(AppError::catalog(format!(
                "artis \"{nama}\" tidak ditemukan di YouTube Music"
            ))
            .with_permanent(true));
        };
        let Some(pilihan) = hasil.get(idx) else {
            return Err(AppError::catalog(format!(
                "artis \"{nama}\" tidak ditemukan di YouTube Music"
            ))
            .with_permanent(true));
        };

        let query = ytmapi_rs::query::GetArtistQuery::new(pilihan.browse_id.clone());
        let json = self
            .yt
            .raw_json_query::<ytmapi_rs::query::GetArtistQuery<'static>>(query)
            .await
            .map_err(map_ytm_error)?;

        let mut profil = artist::parse_halaman_artis(&json, &pilihan.artist)?;
        if profil.gambar_url.is_none() {
            let gambar: Vec<(u64, u64, String)> = pilihan
                .thumbnails
                .iter()
                .map(|t| (t.width, t.height, t.url.clone()))
                .collect();
            profil.gambar_url = artist::pilih_gambar(&gambar);
        }
        if profil.channel_id.is_none() {
            profil.channel_id = Some(pilihan.browse_id.get_raw().to_string());
        }
        if profil.pelanggan.is_none() {
            profil.pelanggan = pilihan.subscribers.clone();
        }
        Ok(profil)
    }

    /// Radio / "Up Next" resmi YouTube Music (`next` dengan `RDAMVM<video_id>`).
    /// Mengembalikan lagu lintas artis yang se-vibe/se-genre menurut grafik
    /// pendengar YouTube Music, diparsing secara toleran agar tidak gagal saat
    /// ada item automix/iklan/non-lagu di tengah daftar.
    async fn radio(&self, video_id: &str, batas: usize) -> AppResult<Vec<Track>> {
        let vid = video_id.trim();
        if vid.is_empty() || batas == 0 {
            return Ok(Vec::new());
        }
        let query = GetWatchPlaylistQuery::new_from_video_id(VideoID::from_raw(vid.to_string()));
        let json = self
            .yt
            .raw_json_query::<GetWatchPlaylistQuery<VideoID<'static>>>(query)
            .await
            .map_err(map_ytm_error)?;
        Ok(parse_watch_playlist_json(&json, vid, batas.clamp(1, 50)))
    }
}

/// Ekstrak teks gabungan dari array `runs` pada respons InnerTube.
fn gabung_runs(v: &serde_json::Value) -> String {
    let Some(arr) = v.get("runs").and_then(|r| r.as_array()) else {
        return v
            .get("simpleText")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
    };
    let mut out = String::new();
    for item in arr {
        if let Some(t) = item.get("text").and_then(|s| s.as_str()) {
            out.push_str(t);
        }
    }
    out.trim().to_string()
}

/// Pisahkan `(artist, album)` dari `longBylineText` / `shortBylineText` pada
/// `playlistPanelVideoRenderer` (format umum: `"Artis A & Artis B • Nama Album • 2023"`).
fn ekstrak_artis_album_panel(renderer: &serde_json::Value) -> (String, Option<String>) {
    let byline = renderer
        .get("longBylineText")
        .or_else(|| renderer.get("shortBylineText"));
    let Some(runs) = byline
        .and_then(|b| b.get("runs"))
        .and_then(|r| r.as_array())
    else {
        return (String::new(), None);
    };

    let mut segmen: Vec<String> = vec![String::new()];
    for run in runs {
        let Some(teks) = run.get("text").and_then(|t| t.as_str()) else {
            continue;
        };
        if teks.trim() == "•" || teks.trim() == "·" {
            segmen.push(String::new());
        } else if let Some(last) = segmen.last_mut() {
            last.push_str(teks);
        }
    }

    let artist = segmen
        .first()
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let album = segmen.get(1).map(|s| s.trim()).and_then(|s| {
        if s.is_empty()
            || (s.len() == 4 && s.chars().all(|c| c.is_ascii_digit()))
            || s.to_ascii_lowercase().contains("views")
            || s.to_ascii_lowercase().contains("ditonton")
        {
            None
        } else {
            Some(s.to_string())
        }
    });
    (artist, album)
}

fn parse_panel_renderer(renderer: &serde_json::Value) -> Option<Track> {
    let video_id = renderer
        .get("videoId")
        .and_then(|v| v.as_str())
        .or_else(|| {
            renderer
                .pointer("/navigationEndpoint/watchEndpoint/videoId")
                .and_then(|v| v.as_str())
        })?
        .trim();
    if video_id.is_empty() {
        return None;
    }

    let title = renderer.get("title").map(gabung_runs).unwrap_or_default();
    if title.is_empty() {
        return None;
    }

    let (mut artist, album) = ekstrak_artis_album_panel(renderer);
    if artist.is_empty() {
        if let Some(sb) = renderer.get("shortBylineText") {
            artist = gabung_runs(sb);
        }
    }

    let duration_ms = renderer
        .get("lengthText")
        .map(gabung_runs)
        .and_then(|s| parse_duration_ms(&s));

    Some(Track {
        cover_key: Track::cover_key_for(video_id),
        video_id: video_id.to_string(),
        title,
        artist,
        album,
        duration_ms,
    })
}

fn kumpulkan_panel_tracks(
    node: &serde_json::Value,
    seed_video_id: &str,
    batas: usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<Track>,
) {
    if out.len() >= batas {
        return;
    }
    match node {
        serde_json::Value::Object(map) => {
            if let Some(r) = map.get("playlistPanelVideoRenderer") {
                if let Some(trk) = parse_panel_renderer(r) {
                    if trk.video_id != seed_video_id && seen.insert(trk.video_id.clone()) {
                        out.push(trk);
                    }
                }
                return;
            }
            if let Some(r) = map
                .get("playlistPanelVideoWrapperRenderer")
                .and_then(|w| w.pointer("/primaryRenderer/playlistPanelVideoRenderer"))
            {
                if let Some(trk) = parse_panel_renderer(r) {
                    if trk.video_id != seed_video_id && seen.insert(trk.video_id.clone()) {
                        out.push(trk);
                    }
                }
                return;
            }
            for v in map.values() {
                if out.len() >= batas {
                    break;
                }
                kumpulkan_panel_tracks(v, seed_video_id, batas, seen, out);
            }
        }
        serde_json::Value::Array(arr) => {
            for v in arr {
                if out.len() >= batas {
                    break;
                }
                kumpulkan_panel_tracks(v, seed_video_id, batas, seen, out);
            }
        }
        _ => {}
    }
}

/// Parser toleran untuk JSON mentah `next` (`GetWatchPlaylistQuery`).
pub(crate) fn parse_watch_playlist_json(
    json: &str,
    seed_video_id: &str,
    batas: usize,
) -> Vec<Track> {
    let Ok(root) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    kumpulkan_panel_tracks(&root, seed_video_id, batas, &mut seen, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::{
        merge_and_rank, parse_duration_ms, parse_watch_playlist_json,
        should_trigger_youtube_fallback,
    };
    use crate::models::Track;

    fn mk(id: &str, title: &str, artist: &str) -> Track {
        Track {
            video_id: id.to_string(),
            title: title.to_string(),
            artist: artist.to_string(),
            album: None,
            duration_ms: Some(180_000),
            cover_key: Track::cover_key_for(id),
        }
    }

    #[test]
    fn durasi_format_umum() {
        assert_eq!(parse_duration_ms("3:33"), Some(213_000));
        assert_eq!(parse_duration_ms("0:07"), Some(7_000));
        assert_eq!(parse_duration_ms("1:00:00"), Some(3_600_000));
        assert_eq!(parse_duration_ms("1:35:38"), Some(5_738_000));
    }

    #[test]
    fn durasi_tidak_valid_jadi_none() {
        assert_eq!(parse_duration_ms(""), None);
        assert_eq!(parse_duration_ms("abc"), None);
        assert_eq!(parse_duration_ms("1:2:3:4"), None);
        assert_eq!(parse_duration_ms("12:ab"), None);
    }

    #[test]
    fn durasi_spasi_diabaikan() {
        assert_eq!(parse_duration_ms(" 4:11 "), Some(251_000));
    }

    #[test]
    fn dedup_memprioritaskan_song_di_atas_video_dan_fallback() {
        let songs = vec![mk("dup1", "Song Title", "Artist Official")];
        let ytm_videos = vec![
            mk("dup1", "Video Upload", "Channel"),
            mk("vid2", "Other Video", "Indie"),
        ];
        let yt_fallback = vec![
            mk("dup1", "YT Upload", "Uploader"),
            mk("vid2", "YT Video", "Uploader 2"),
            mk("fb3", "Fallback Track", "Fall of Tears"),
        ];

        let res = merge_and_rank("fall of tears", songs, ytm_videos, yt_fallback);
        assert_eq!(res.len(), 3);
        let dup = res.iter().find(|t| t.video_id == "dup1").unwrap();
        assert_eq!(dup.title, "Song Title");
        assert_eq!(dup.artist, "Artist Official");
        let v2 = res.iter().find(|t| t.video_id == "vid2").unwrap();
        assert_eq!(v2.title, "Other Video");
    }

    #[test]
    fn tiering_mengangkat_video_dan_fallback_cocok_kuat_di_atas_song_tidak_relevan() {
        let songs = vec![
            mk("s_irr1", "Tears Don't Fall", "Bullet For My Valentine"),
            mk("s_rel", "Fall of Tears (Studio)", "Fall of Tears"),
            mk("s_irr2", "River of Tears", "Mainstream Pop"),
        ];
        let ytm_videos = vec![
            mk("v_rel", "Fall of Tears - Acoustic", "Fall of Tears"),
            mk("v_irr", "Random Cover", "Someone"),
        ];
        let yt_fallback = vec![
            mk("fb_rel", "Echoes", "fall of tears"),
            mk("fb_irr", "Unrelated Vlog", "Random"),
        ];

        let res = merge_and_rank("fall of tears", songs, ytm_videos, yt_fallback);
        let ids: Vec<&str> = res.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "s_rel",  // Tier 1: Song strong match
                "v_rel",  // Tier 2: YTM Video strong match
                "fb_rel", // Tier 3: YT Fallback strong match
                "s_irr1", // Tier 4: remaining Songs (order preserved)
                "s_irr2", // Tier 4: remaining Songs
                "v_irr",  // Tier 5: remaining YTM Videos
                "fb_irr", // Tier 5: remaining YT Fallback
            ]
        );
    }

    #[test]
    fn fallback_terpicu_saat_hasil_kurang_atau_relevan_kuat_minim() {
        // Banyak hasil Songs tetapi tidak ada yang cocok kuat -> trigger fallback
        let irrelevant_songs: Vec<Track> = (0..10)
            .map(|i| mk(&format!("s{i}"), &format!("Pop Song {i}"), "Mainstream"))
            .collect();
        assert!(should_trigger_youtube_fallback(
            "fall of tears",
            &irrelevant_songs,
            &[]
        ));

        // Cukup >= 5 dan >= 2 cocok kuat -> tidak perlu fallback
        let good_songs = vec![
            mk("1", "Fall of Tears", "Fall of Tears"),
            mk("2", "Fall of Tears Live", "Fall of Tears"),
            mk("3", "Track 3", "Other"),
            mk("4", "Track 4", "Other"),
            mk("5", "Track 5", "Other"),
        ];
        assert!(!should_trigger_youtube_fallback(
            "fall of tears",
            &good_songs,
            &[]
        ));
    }

    #[test]
    fn parse_watch_playlist_ekstrak_direct_wrapper_dan_lewati_benih() {
        let fixture = r#"{
            "contents": {
                "singleColumnMusicWatchNextResultsRenderer": {
                    "tabbedRenderer": {
                        "watchNextTabbedResultsRenderer": {
                            "tabs": [{
                                "tabRenderer": {
                                    "content": {
                                        "musicQueueRenderer": {
                                            "content": {
                                                "playlistPanelRenderer": {
                                                    "contents": [
                                                        {
                                                            "playlistPanelVideoRenderer": {
                                                                "videoId": "seed1234567",
                                                                "title": { "runs": [{ "text": "Lagu Benih" }] },
                                                                "longBylineText": { "runs": [{ "text": "Artis Benih" }] },
                                                                "lengthText": { "runs": [{ "text": "3:20" }] }
                                                            }
                                                        },
                                                        {
                                                            "playlistPanelVideoRenderer": {
                                                                "videoId": "rec00000001",
                                                                "title": { "runs": [{ "text": "Secukupnya" }] },
                                                                "longBylineText": {
                                                                    "runs": [
                                                                        { "text": "Hindia" },
                                                                        { "text": " • " },
                                                                        { "text": "Menari dengan Bayangan" },
                                                                        { "text": " • " },
                                                                        { "text": "2019" }
                                                                    ]
                                                                },
                                                                "lengthText": { "runs": [{ "text": "3:25" }] }
                                                            }
                                                        },
                                                        {
                                                            "playlistPanelVideoWrapperRenderer": {
                                                                "primaryRenderer": {
                                                                    "playlistPanelVideoRenderer": {
                                                                        "videoId": "rec00000002",
                                                                        "title": { "runs": [{ "text": "Peradaban" }] },
                                                                        "shortBylineText": { "runs": [{ "text": ".Feast" }] },
                                                                        "lengthText": { "runs": [{ "text": "4:01" }] }
                                                                    }
                                                                }
                                                            }
                                                        },
                                                        {
                                                            "automixPreviewVideoRenderer": {
                                                                "content": {}
                                                            }
                                                        }
                                                    ]
                                                }
                                            }
                                        }
                                    }
                                }
                            }]
                        }
                    }
                }
            }
        }"#;

        let tracks = parse_watch_playlist_json(fixture, "seed1234567", 10);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].video_id, "rec00000001");
        assert_eq!(tracks[0].title, "Secukupnya");
        assert_eq!(tracks[0].artist, "Hindia");
        assert_eq!(tracks[0].album.as_deref(), Some("Menari dengan Bayangan"));
        assert_eq!(tracks[0].duration_ms, Some(205_000));
        assert_eq!(tracks[1].video_id, "rec00000002");
        assert_eq!(tracks[1].artist, ".Feast");
        assert_eq!(tracks[1].duration_ms, Some(241_000));
    }
}
