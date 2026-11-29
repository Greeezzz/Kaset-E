use async_trait::async_trait;
use serde::Deserialize;
use std::time::Duration;

use crate::catalog::StreamResolver;
use crate::error::{AppError, AppResult};
use crate::models::{Quality, ResolvedStream};

/// Resolver audio stream murni Rust menggunakan YouTube InnerTube API (Android Client).
///
/// Bekerja tanpa ketergantungan pada runtime Python atau binary eksternal yt-dlp,
/// sehingga kompatibel langsung di Android maupun fallback di desktop.
pub struct InnerTubeResolver {
    client: reqwest::Client,
}

#[derive(Debug, Deserialize)]
struct PlayerResponse {
    #[serde(rename = "streamingData")]
    streaming_data: Option<StreamingData>,
    #[serde(rename = "playabilityStatus")]
    playability_status: Option<PlayabilityStatus>,
}

#[derive(Debug, Deserialize)]
struct PlayabilityStatus {
    status: Option<String>,
    reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct StreamingData {
    #[serde(default, rename = "adaptiveFormats")]
    adaptive_formats: Vec<FormatItem>,
    #[serde(default)]
    formats: Vec<FormatItem>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct FormatItem {
    itag: Option<u32>,
    url: Option<String>,
    #[serde(rename = "mimeType")]
    mime_type: Option<String>,
    bitrate: Option<u64>,
    #[serde(rename = "approxDurationMs")]
    approx_duration_ms: Option<String>,
    #[serde(rename = "audioQuality")]
    audio_quality: Option<String>,
}

impl InnerTubeResolver {
    pub fn new() -> AppResult<Self> {
        let client = crate::http_client::new_client_builder()
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| {
                AppError::stream(format!("gagal membuat HTTP client InnerTube: {e}"), false)
            })?;
        Ok(Self { client })
    }
}

/// Ambil timestamp expire dari parameter `expire=<epoch>` pada URL googlevideo
fn parse_expire_ms(url: &str) -> Option<i64> {
    url.split('&').find_map(|p| {
        let mut it = p.splitn(2, '=');
        if it.next()? == "expire" {
            let secs: i64 = it.next()?.parse().ok()?;
            Some(secs.saturating_mul(1000))
        } else {
            None
        }
    })
}

#[async_trait]
impl StreamResolver for InnerTubeResolver {
    async fn resolve(&self, video_id: &str, quality: Quality) -> AppResult<ResolvedStream> {
        let endpoint = "https://www.youtube.com/youtubei/v1/player?prettyPrint=false";

        // Menggunakan context client ANDROID: payload format langsung membawa `url`
        // siap putar tanpa memerlukan decipher signature js web browser.
        let body = serde_json::json!({
            "videoId": video_id,
            "context": {
                "client": {
                    "clientName": "ANDROID",
                    "clientVersion": "19.29.37",
                    "androidSdkVersion": 34,
                    "hl": "en",
                    "gl": "US"
                }
            }
        });

        let resp = self
            .client
            .post(endpoint)
            .header("Content-Type", "application/json")
            .header(
                "User-Agent",
                "com.google.android.youtube/19.29.37 (Linux; U; Android 14) gzip",
            )
            .json(&body)
            .send()
            .await
            .map_err(|e| AppError::stream(format!("gagal memanggil InnerTube API: {e}"), false))?;

        if !resp.status().is_success() {
            return Err(AppError::stream(
                format!("InnerTube HTTP error: {}", resp.status()),
                false,
            ));
        }

        let player_res: PlayerResponse = resp.json().await.map_err(|e| {
            AppError::stream(format!("gagal parsing response InnerTube: {e}"), false)
        })?;

        if let Some(status) = player_res.playability_status {
            if let Some(s) = status.status {
                if s != "OK" {
                    let reason = status
                        .reason
                        .unwrap_or_else(|| "Video tidak dapat diputar".to_string());
                    return Err(AppError::stream(
                        format!("InnerTube status {s}: {reason}"),
                        true,
                    ));
                }
            }
        }

        let streaming_data = player_res.streaming_data.ok_or_else(|| {
            AppError::stream("Streaming data tidak ditemukan pada response", true)
        })?;

        // Gabungkan seluruh format audio
        let mut all_formats = streaming_data.adaptive_formats;
        all_formats.extend(streaming_data.formats);

        // Filter hanya yang mimeType audio dan memiliki direct url
        let mut audio_formats: Vec<FormatItem> = all_formats
            .into_iter()
            .filter(|f| {
                f.url.is_some()
                    && f.mime_type
                        .as_deref()
                        .map(|m| m.starts_with("audio/"))
                        .unwrap_or(false)
            })
            .collect();

        if audio_formats.is_empty() {
            return Err(AppError::stream(
                "Tidak ada format audio langsung (URL) yang tersedia",
                false,
            ));
        }

        // Urutkan menurun menurut bitrate; `Reverse` menjaga urutan yang sama
        // dengan `sort_by` lama tapi lolos clippy::sort_by_key.
        audio_formats.sort_by_key(|f| std::cmp::Reverse(f.bitrate.unwrap_or(0)));

        let chosen = match quality {
            Quality::Low => audio_formats.last().unwrap(),
            Quality::Medium => {
                let mid = audio_formats.len() / 2;
                &audio_formats[mid]
            }
            Quality::High => audio_formats.first().unwrap(),
        };

        let stream_url = chosen.url.clone().unwrap();
        let mime = chosen
            .mime_type
            .clone()
            .unwrap_or_else(|| "audio/webm; codecs=\"opus\"".to_string());
        let bitrate_kbps = chosen.bitrate.map(|b| (b / 1000) as u32);

        let expires_at_ms = parse_expire_ms(&stream_url).unwrap_or_else(|| {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            now + 6 * 3600 * 1000
        });

        Ok(ResolvedStream {
            url: stream_url,
            mime,
            bitrate_kbps,
            expires_at_ms,
        })
    }

    fn is_live(&self) -> bool {
        true
    }
}
