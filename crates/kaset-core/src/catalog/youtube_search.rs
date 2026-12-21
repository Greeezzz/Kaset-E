use serde_json::{json, Value};

use super::youtube_music::parse_duration_ms;
use crate::error::{AppError, AppResult};
use crate::models::Track;

const YT_SEARCH_ENDPOINT: &str =
    "https://youtubei.googleapis.com/youtubei/v1/search?prettyPrint=false";

/// Batas maksimal durasi video (30 menit) untuk menyaring podcast/kompilasi panjang.
pub(crate) const MAX_VIDEO_DURATION_MS: u64 = 1_800_000;

fn extract_text(val: &Value) -> Option<String> {
    if let Some(s) = val.get("simpleText").and_then(|v| v.as_str()) {
        let trimmed = s.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    if let Some(runs) = val.get("runs").and_then(|v| v.as_array()) {
        let mut out = String::new();
        for r in runs {
            if let Some(t) = r.get("text").and_then(|v| v.as_str()) {
                out.push_str(t);
            }
        }
        let trimmed = out.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    None
}

fn parse_video_renderer(vr: &Value) -> Option<Track> {
    let video_id = vr
        .get("videoId")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();

    let title = vr.get("title").and_then(extract_text)?;

    let length_raw = vr.get("lengthText").and_then(extract_text)?;
    let duration_ms = parse_duration_ms(&length_raw)?;
    if duration_ms == 0 || duration_ms > MAX_VIDEO_DURATION_MS {
        return None;
    }

    let artist = vr
        .get("ownerText")
        .and_then(extract_text)
        .or_else(|| vr.get("longBylineText").and_then(extract_text))
        .unwrap_or_else(|| "YouTube".to_string());

    Some(Track {
        cover_key: Track::cover_key_for(&video_id),
        video_id,
        title,
        artist,
        album: None,
        duration_ms: Some(duration_ms),
    })
}

const MAX_JSON_DEPTH: usize = 64;

fn collect_video_renderers(val: &Value, depth: usize, out: &mut Vec<Track>) {
    if depth >= MAX_JSON_DEPTH {
        return;
    }
    match val {
        Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer") {
                if let Some(track) = parse_video_renderer(vr) {
                    out.push(track);
                }
            }
            for (k, v) in map {
                if k != "videoRenderer" {
                    collect_video_renderers(v, depth + 1, out);
                }
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_video_renderers(item, depth + 1, out);
            }
        }
        _ => {}
    }
}

/// Ekstrak daftar `Track` dari payload JSON `/youtubei/v1/search`.
pub fn parse_youtube_search_json(val: &Value) -> Vec<Track> {
    let mut out = Vec::new();
    collect_video_renderers(val, 0, &mut out);
    out
}

/// Pencarian fallback ke YouTube biasa (`/youtubei/v1/search`, client `WEB`)
/// untuk menangkap artis/rilisan indie yang belum masuk indeks YouTube Music.
pub async fn search_youtube_videos(client: &reqwest::Client, query: &str) -> AppResult<Vec<Track>> {
    let body = json!({
        "context": {
            "client": {
                "clientName": "WEB",
                "clientVersion": "2.20250301.00.00",
                "hl": "en",
                "gl": "US"
            }
        },
        "query": query
    });

    let resp = client
        .post(YT_SEARCH_ENDPOINT)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::catalog(format!("youtube search request gagal: {e}")))?;

    if !resp.status().is_success() {
        return Err(AppError::catalog(format!(
            "youtube search HTTP {}",
            resp.status()
        )));
    }

    let val: Value = resp
        .json()
        .await
        .map_err(|e| AppError::catalog(format!("youtube search JSON invalid: {e}")))?;

    Ok(parse_youtube_search_json(&val))
}

#[cfg(test)]
mod tests {
    use super::parse_youtube_search_json;
    use serde_json::json;

    #[test]
    fn parse_video_renderer_menyaring_livestream_dan_durasi_panjang() {
        let payload = json!({
            "contents": {
                "twoColumnSearchResultsRenderer": {
                    "primaryContents": {
                        "sectionListRenderer": {
                            "contents": [{
                                "itemSectionRenderer": {
                                    "contents": [
                                        {
                                            "videoRenderer": {
                                                "videoId": "valid1",
                                                "title": { "runs": [{ "text": "Fall of Tears - Demo" }] },
                                                "ownerText": { "runs": [{ "text": "Fall of Tears" }] },
                                                "lengthText": { "simpleText": "4:12" }
                                            }
                                        },
                                        {
                                            "videoRenderer": {
                                                "videoId": "live1",
                                                "title": { "runs": [{ "text": "24/7 Indie Radio" }] },
                                                "ownerText": { "runs": [{ "text": "Radio Channel" }] }
                                            }
                                        },
                                        {
                                            "videoRenderer": {
                                                "videoId": "long35",
                                                "title": { "simpleText": "Full Album Mix 35m" },
                                                "longBylineText": { "runs": [{ "text": "Mixes" }] },
                                                "lengthText": { "simpleText": "35:00" }
                                            }
                                        },
                                        {
                                            "videoRenderer": {
                                                "videoId": "long1h",
                                                "title": { "simpleText": "1 Hour Compilation" },
                                                "ownerText": { "runs": [{ "text": "Comp" }] },
                                                "lengthText": { "simpleText": "1:02:00" }
                                            }
                                        },
                                        {
                                            "videoRenderer": {
                                                "videoId": "epic15",
                                                "title": { "runs": [{ "text": "Long Post-Rock Track" }] },
                                                "longBylineText": { "runs": [{ "text": "Indie Band" }] },
                                                "lengthText": { "simpleText": "15:30" }
                                            }
                                        }
                                    ]
                                }
                            }]
                        }
                    }
                }
            }
        });

        let tracks = parse_youtube_search_json(&payload);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].video_id, "valid1");
        assert_eq!(tracks[0].title, "Fall of Tears - Demo");
        assert_eq!(tracks[0].artist, "Fall of Tears");
        assert_eq!(tracks[0].duration_ms, Some(252_000));

        assert_eq!(tracks[1].video_id, "epic15");
        assert_eq!(tracks[1].artist, "Indie Band");
        assert_eq!(tracks[1].duration_ms, Some(930_000));
    }

    #[test]
    fn parse_youtube_search_field_kosong_dan_aneh_tidak_panic() {
        let payload = json!({
            "items": [
                { "videoRenderer": {} },
                { "videoRenderer": { "videoId": "   ", "title": { "simpleText": "Kosong" } } },
                { "videoRenderer": { "videoId": "ok1", "title": { "runs": [] }, "lengthText": { "simpleText": "3:00" } } },
                { "videoRenderer": { "videoId": "ok2", "title": { "simpleText": "🎵 日本語 مرحبا 🔥" }, "lengthText": { "simpleText": "999999999999999999:99" } } },
                { "videoRenderer": { "videoId": "ok3", "title": { "simpleText": "🎵 日本語 مرحبا 🔥" }, "lengthText": { "simpleText": "3:15" } } },
            ]
        });
        let tracks = parse_youtube_search_json(&payload);
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].video_id, "ok3");
        assert_eq!(tracks[0].title, "🎵 日本語 مرحبا 🔥");
        assert_eq!(tracks[0].artist, "YouTube");
        assert_eq!(tracks[0].duration_ms, Some(195_000));
    }
}
