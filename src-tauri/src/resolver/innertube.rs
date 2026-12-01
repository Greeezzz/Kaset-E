use async_trait::async_trait;
use parking_lot::RwLock;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use crate::catalog::StreamResolver;
use crate::error::{AppError, AppResult};
use crate::models::{Quality, ResolvedStream};

/// Resolver audio stream murni Rust memakai YouTube InnerTube API.
///
/// Bekerja tanpa runtime Python atau binary eksternal yt-dlp, sehingga jalan
/// langsung di Android maupun sebagai fallback di desktop.
pub struct InnerTubeResolver {
    client: reqwest::Client,
    error_sink: Option<Arc<RwLock<Option<String>>>>,
    /// Cache `visitorData` per client ID (`X-YouTube-Client-Name`).
    visitor_data: RwLock<HashMap<&'static str, String>>,
}

const ENDPOINT: &str = "https://youtubei.googleapis.com/youtubei/v1/player?prettyPrint=false";
const VISITOR_ENDPOINT: &str =
    "https://youtubei.googleapis.com/youtubei/v1/visitor_id?prettyPrint=false";

/// Ukuran probe di ujung file (64 KB terakhir) untuk mendeteksi pagar PO Token
/// YouTube (~60 detik pertama) di semua bitrate audio (termasuk Opus 160 kbps).
const TAIL_PROBE_BYTES: u64 = 65_536;

/// Satu konfigurasi client InnerTube: body context + header yang cocok.
struct ClientProfil {
    label: &'static str,
    header_nama: &'static str,
    client_version: &'static str,
    user_agent: &'static str,
    pakai_visitor_data: bool,
    #[cfg_attr(not(test), allow(dead_code))]
    context_client_name: &'static str,
    context: serde_json::Value,
}

/// Urutan percobaan client InnerTube:
///
/// 1) ANDROID_VR (1.60.19) - audio-only langsung (`itag=140`) tanpa batas 1 MB
/// 2) ANDROID_VR_ALT (1.56.21) - cadangan VR
/// 3) ANDROID (20.10.38) - menyediakan fallback progresif `itag=18` yang bebas batas 1 MB
/// 4) IOS (20.10.4) - fallback terakhir
fn profil_client() -> Vec<ClientProfil> {
    vec![
        ClientProfil {
            label: "ANDROID_VR",
            header_nama: "28",
            client_version: "1.60.19",
            user_agent: "com.google.android.apps.youtube.vr.oculus/1.60.19 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
            pakai_visitor_data: true,
            context_client_name: "ANDROID_VR",
            context: serde_json::json!({
                "clientName": "ANDROID_VR",
                "clientVersion": "1.60.19",
                "deviceMake": "Oculus",
                "deviceModel": "Quest 3",
                "osName": "Android",
                "osVersion": "12L",
                "androidSdkVersion": 32,
                "hl": "en"
            }),
        },
        ClientProfil {
            label: "ANDROID_VR_ALT",
            header_nama: "28",
            client_version: "1.56.21",
            user_agent: "com.google.android.apps.youtube.vr.oculus/1.56.21 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
            pakai_visitor_data: true,
            context_client_name: "ANDROID_VR",
            context: serde_json::json!({
                "clientName": "ANDROID_VR",
                "clientVersion": "1.56.21",
                "deviceMake": "Oculus",
                "deviceModel": "Quest 3",
                "osName": "Android",
                "osVersion": "12L",
                "androidSdkVersion": 32,
                "hl": "en"
            }),
        },
        ClientProfil {
            label: "ANDROID",
            header_nama: "3",
            client_version: "20.10.38",
            user_agent: "com.google.android.youtube/20.10.38 (Linux; U; Android 15) gzip",
            pakai_visitor_data: true,
            context_client_name: "ANDROID",
            context: serde_json::json!({
                "clientName": "ANDROID",
                "clientVersion": "20.10.38",
                "osName": "Android",
                "osVersion": "15",
                "androidSdkVersion": 35,
                "hl": "en"
            }),
        },
        ClientProfil {
            label: "IOS",
            header_nama: "5",
            client_version: "20.10.4",
            user_agent: "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
            pakai_visitor_data: false,
            context_client_name: "IOS",
            context: serde_json::json!({
                "clientName": "IOS",
                "clientVersion": "20.10.4",
                "deviceMake": "Apple",
                "deviceModel": "iPhone16,2",
                "osName": "iPhone",
                "osVersion": "18.3.2.22D82",
                "hl": "en"
            }),
        },
    ]
}

#[derive(Debug, Deserialize)]
struct VisitorResponse {
    #[serde(rename = "responseContext")]
    response_context: Option<VisitorContext>,
}

#[derive(Debug, Deserialize)]
struct VisitorContext {
    #[serde(rename = "visitorData")]
    visitor_data: Option<String>,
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
    #[serde(rename = "contentLength")]
    content_length: Option<String>,
    #[serde(rename = "approxDurationMs")]
    approx_duration_ms: Option<String>,
    #[serde(rename = "audioQuality")]
    audio_quality: Option<String>,
}

impl InnerTubeResolver {
    pub fn new() -> AppResult<Self> {
        Self::with_sink(None)
    }

    pub fn with_sink(error_sink: Option<Arc<RwLock<Option<String>>>>) -> AppResult<Self> {
        let client = crate::http_client::build_streaming_client(
            Some(Duration::from_secs(15)),
            Some(Duration::from_secs(15)),
        )
        .map_err(|e| {
            AppError::stream(format!("gagal membuat HTTP client InnerTube: {e}"), false)
        })?;
        Ok(Self {
            client,
            error_sink,
            visitor_data: RwLock::new(HashMap::new()),
        })
    }

    /// Ambil dan cache `visitorData` per client ID dari InnerTube.
    async fn ambil_visitor_data(&self, profil: &ClientProfil) -> Option<String> {
        if let Some(cached) = self.visitor_data.read().get(profil.header_nama).cloned() {
            return Some(cached);
        }

        let body = serde_json::json!({
            "context": { "client": profil.context }
        });

        let resp = self
            .client
            .post(VISITOR_ENDPOINT)
            .header("Content-Type", "application/json")
            .header("X-YouTube-Client-Name", profil.header_nama)
            .header("X-YouTube-Client-Version", profil.client_version)
            .header("User-Agent", profil.user_agent)
            .json(&body)
            .send()
            .await
            .ok()?;

        if !resp.status().is_success() {
            return None;
        }

        let parsed: VisitorResponse = resp.json().await.ok()?;
        let vd = parsed
            .response_context
            .and_then(|c| c.visitor_data)
            .filter(|v| !v.is_empty())?;

        self.visitor_data
            .write()
            .insert(profil.header_nama, vd.clone());
        Some(vd)
    }

    /// Kirim satu probe HTTP Range 64 KB ke URL googlevideo.
    async fn kirim_probe(&self, url: &str, user_agent: &str, range: &str) -> Result<u16, String> {
        let resp = self
            .client
            .get(url)
            .header(reqwest::header::RANGE, range)
            .header(reqwest::header::USER_AGENT, user_agent)
            .header(reqwest::header::ACCEPT, "*/*")
            .send()
            .await
            .map_err(|e| format!("probe request gagal: {e}"))?;

        let code = resp.status().as_u16();
        if code == 200 || code == 206 {
            Ok(code)
        } else {
            let body = resp.text().await.unwrap_or_default();
            let ringkas = ringkas_body(&body);
            Err(format!("HTTP {code} ({range}) — {ringkas}"))
        }
    }

    /// Probe 64 KB terakhir di ujung file untuk mendeteksi pagar PO Token (~60 detik).
    ///
    /// - Jika `content_length` diketahui (semua format adaptif seperti 140/251/599),
    ///   probe `clen - 65536 .. clen - 1` agar format yang diputus di tengah lagu
    ///   langsung gagal `403` saat probe.
    /// - Jika `content_length` tidak diketahui (mis. `itag=18` progresif), probe di
    ///   offset 2 MB (`bytes=2097152-2162687`), fallback `bytes=0-524287` jika `416`.
    async fn probe_stream_url(
        &self,
        url: &str,
        user_agent: &str,
        content_length: Option<u64>,
    ) -> Result<u16, String> {
        let range = match content_length {
            Some(cl) if cl > TAIL_PROBE_BYTES => {
                let start = cl - TAIL_PROBE_BYTES;
                let end = cl - 1;
                format!("bytes={start}-{end}")
            }
            Some(cl) if cl > 0 => format!("bytes=0-{}", cl - 1),
            _ => "bytes=2097152-2162687".to_string(),
        };

        match self.kirim_probe(url, user_agent, &range).await {
            Ok(code) => Ok(code),
            Err(err) if err.starts_with("HTTP 416 ") => {
                self.kirim_probe(url, user_agent, "bytes=0-524287").await
            }
            Err(err) => Err(err),
        }
    }

    /// Satu percobaan dengan satu profil client.
    async fn coba_client(
        &self,
        profil: &ClientProfil,
        video_id: &str,
        quality: Quality,
    ) -> Result<ResolvedStream, String> {
        let mut client_ctx = profil.context.clone();
        let vd = if profil.pakai_visitor_data {
            self.ambil_visitor_data(profil).await
        } else {
            None
        };
        if let (Some(v), Some(obj)) = (vd.as_deref(), client_ctx.as_object_mut()) {
            obj.insert(
                "visitorData".to_string(),
                serde_json::Value::String(v.to_string()),
            );
        }

        let body = serde_json::json!({
            "videoId": video_id,
            "context": { "client": client_ctx },
            "contentCheckOk": true,
            "racyCheckOk": true,
        });

        let mut req = self
            .client
            .post(ENDPOINT)
            .header("Content-Type", "application/json")
            .header("X-YouTube-Client-Name", profil.header_nama)
            .header("X-YouTube-Client-Version", profil.client_version)
            .header("User-Agent", profil.user_agent)
            .header("Accept-Language", "en-US,en;q=0.9");
        if let Some(v) = vd.as_deref() {
            req = req.header("X-Goog-Visitor-Id", v);
        }

        let resp = req
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("{}: gagal menghubungi InnerTube: {e}", profil.label))?;

        let status = resp.status();
        if !status.is_success() {
            let body_teks = resp.text().await.unwrap_or_default();
            return Err(format!(
                "{}: HTTP {status} — {}",
                profil.label,
                ringkas_body(&body_teks)
            ));
        }

        let player_res: PlayerResponse = resp
            .json()
            .await
            .map_err(|e| format!("{}: gagal parsing response: {e}", profil.label))?;

        if let Some(status) = player_res.playability_status {
            if let Some(s) = status.status {
                if s != "OK" {
                    let reason = status
                        .reason
                        .unwrap_or_else(|| "Video tidak dapat diputar".to_string());
                    return Err(format!("{}: status {s} — {reason}", profil.label));
                }
            }
        }

        let streaming_data = player_res
            .streaming_data
            .ok_or_else(|| format!("{}: streamingData tidak ada pada response", profil.label))?;

        let kandidat = kumpulkan_kandidat_audio(streaming_data, quality);
        if kandidat.is_empty() {
            return Err(format!(
                "{}: tidak ada format audio langsung (URL)",
                profil.label
            ));
        }

        let mut probe_errors = Vec::new();
        for item in kandidat {
            let url = match item.url.as_deref() {
                Some(u) => u,
                None => continue,
            };
            let itag = item.itag.unwrap_or(0);
            let mime = item
                .mime_type
                .clone()
                .unwrap_or_else(|| "audio/mp4".to_string());
            let clen = item
                .content_length
                .as_deref()
                .and_then(|s| s.parse::<u64>().ok())
                .or_else(|| parse_clen_url(url));

            match self.probe_stream_url(url, profil.user_agent, clen).await {
                Ok(probe_code) => {
                    tracing::info!(
                        client = profil.label,
                        itag,
                        probe = probe_code,
                        "InnerTube resolve & probe >1MB berhasil"
                    );

                    let expires_at_ms = parse_expire_ms(url).unwrap_or_else(|| {
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as i64)
                            .unwrap_or(0);
                        now + 6 * 3600 * 1000
                    });

                    let bitrate_kbps = item.bitrate.map(|b| (b / 1000) as u32);
                    return Ok(ResolvedStream {
                        url: url.to_string(),
                        mime,
                        bitrate_kbps,
                        expires_at_ms,
                        user_agent: Some(profil.user_agent.to_string()),
                        client: Some(profil.label.to_string()),
                    });
                }
                Err(err) => {
                    tracing::warn!(
                        client = profil.label,
                        itag,
                        error = %err,
                        "probe format audio gagal, mencoba format berikutnya"
                    );
                    let info_params = ekstrak_parameter_kunci(url);
                    probe_errors.push(format!("itag={itag}({err}{info_params})"));
                }
            }
        }

        Err(format!(
            "{}: player=200 tapi semua format gagal probe [{}]",
            profil.label,
            probe_errors.join(", ")
        ))
    }
}

/// Ambil bagian query string setelah `?` dan sebelum `#`.
fn query_string(url: &str) -> Option<&str> {
    let (_, q) = url.split_once('?')?;
    Some(q.split_once('#').map_or(q, |(before, _)| before))
}

/// Ambil parameter `clen=<bytes>` dari URL googlevideo jika ada.
fn parse_clen_url(url: &str) -> Option<u64> {
    query_string(url)?.split('&').find_map(|p| {
        let (k, v) = p.split_once('=')?;
        if k == "clen" {
            v.parse().ok()
        } else {
            None
        }
    })
}

/// Ambil timestamp expire dari parameter `expire=<epoch>` pada URL googlevideo.
fn parse_expire_ms(url: &str) -> Option<i64> {
    query_string(url)?.split('&').find_map(|p| {
        let (k, v) = p.split_once('=')?;
        if k == "expire" {
            let secs: i64 = v.parse().ok()?;
            Some(secs.saturating_mul(1000))
        } else {
            None
        }
    })
}

/// Ekstrak parameter penting seperti `c=` dan `ip=` dari URL googlevideo.
fn ekstrak_parameter_kunci(url: &str) -> String {
    let Some(query) = query_string(url) else {
        return String::new();
    };
    let mut c_val = None;
    let mut ip_val = None;
    for part in query.split('&') {
        if let Some((k, v)) = part.split_once('=') {
            if k == "c" {
                c_val = Some(v);
            } else if k == "ip" {
                ip_val = Some(v);
            }
        }
    }
    match (c_val, ip_val) {
        (Some(c), Some(ip)) => format!(" c={c} ip={ip}"),
        (Some(c), None) => format!(" c={c}"),
        (None, Some(ip)) => format!(" ip={ip}"),
        (None, None) => String::new(),
    }
}

/// Kumpulkan dan urutkan kandidat format audio dari response streamingData.
///
/// Urutan prioritas:
/// 1. `audio/mp4` (audio-only adaptif, hemat kuota, kompatibel penuh di Android WebView)
/// 2. `audio/webm` atau format `audio/*` lainnya
/// 3. Format muxed progresif dari `streaming.formats` (utamanya `itag=18` MP4+AAC)
///    sebagai fallback anti-gagal saat semua audio-only adaptif dibatasi pagar 1 MB PO Token.
///    Format video-only dari `adaptive_formats` (mis. `itag=137`) tetap ditolak.
fn kumpulkan_kandidat_audio(streaming: StreamingData, quality: Quality) -> Vec<FormatItem> {
    let mut mp4_formats = Vec::new();
    let mut other_audio_formats = Vec::new();
    let mut low_bitrate_audio = Vec::new();
    let mut muxed_fallback = Vec::new();

    let is_ultra_low = |f: &FormatItem| {
        matches!(f.itag, Some(599 | 600)) || f.bitrate.is_some_and(|b| b > 0 && b < 48_000)
    };

    for f in streaming.adaptive_formats {
        if f.url.is_none() {
            continue;
        }
        let mime = f.mime_type.as_deref().unwrap_or("");
        if mime.starts_with("audio/") && is_ultra_low(&f) {
            low_bitrate_audio.push(f);
        } else if mime.starts_with("audio/mp4") {
            mp4_formats.push(f);
        } else if mime.starts_with("audio/") {
            other_audio_formats.push(f);
        }
    }

    for f in streaming.formats {
        if f.url.is_none() {
            continue;
        }
        let mime = f.mime_type.as_deref().unwrap_or("");
        if mime.starts_with("audio/mp4") {
            mp4_formats.push(f);
        } else if mime.starts_with("audio/") {
            other_audio_formats.push(f);
        } else if f.itag == Some(18) || mime.starts_with("video/mp4") {
            muxed_fallback.push(f);
        }
    }

    let mut hasil = Vec::new();

    if !mp4_formats.is_empty() {
        mp4_formats.sort_by_key(|f| std::cmp::Reverse(f.bitrate.unwrap_or(0)));
        let chosen_idx = match quality {
            Quality::Low => mp4_formats.len() - 1,
            Quality::Medium => mp4_formats.len() / 2,
            Quality::High => 0,
        };
        hasil.push(mp4_formats.remove(chosen_idx));
        hasil.extend(mp4_formats);
    }

    if !other_audio_formats.is_empty() {
        other_audio_formats.sort_by_key(|f| std::cmp::Reverse(f.bitrate.unwrap_or(0)));
        let chosen_idx = match quality {
            Quality::Low => other_audio_formats.len() - 1,
            Quality::Medium => other_audio_formats.len() / 2,
            Quality::High => 0,
        };
        hasil.push(other_audio_formats.remove(chosen_idx));
        hasil.extend(other_audio_formats);
    }

    // Prioritaskan itag=18 (360p MP4+AAC) sebelum format ultra-rendah (<48 kbps)
    muxed_fallback.sort_by_key(|f| (f.itag != Some(18), f.bitrate.unwrap_or(u64::MAX)));
    hasil.extend(muxed_fallback);
    hasil.extend(low_bitrate_audio);

    hasil
}

/// Ringkas body error jadi satu baris pendek untuk pesan log.
pub(crate) fn ringkas_body(teks: &str) -> String {
    let satu_baris = teks.split_whitespace().collect::<Vec<_>>().join(" ");
    if satu_baris.chars().count() > 300 {
        let potong: String = satu_baris.chars().take(300).collect();
        format!("{potong}…")
    } else {
        satu_baris
    }
}

#[async_trait]
impl StreamResolver for InnerTubeResolver {
    async fn resolve(&self, video_id: &str, quality: Quality) -> AppResult<ResolvedStream> {
        let mut alasan: Vec<String> = Vec::new();

        for profil in profil_client() {
            match self.coba_client(&profil, video_id, quality).await {
                Ok(stream) => {
                    if !alasan.is_empty() {
                        let catatan = format!("fallback {}: {}", profil.label, alasan.join(" | "));
                        tracing::info!(catatan = %catatan, "InnerTube resolve berhasil via fallback");
                        if let Some(sink) = &self.error_sink {
                            *sink.write() = Some(catatan);
                        }
                    } else if let Some(sink) = &self.error_sink {
                        *sink.write() = None;
                    }
                    return Ok(stream);
                }
                Err(e) => {
                    tracing::warn!(client = profil.label, error = %e, "InnerTube client gagal");
                    alasan.push(e);
                }
            }
        }

        let semua_gagal = format!("semua client InnerTube gagal: {}", alasan.join(" | "));
        if let Some(sink) = &self.error_sink {
            *sink.write() = Some(semua_gagal.clone());
        }
        Err(AppError::stream(semua_gagal, false))
    }

    fn is_live(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profil_client_berurutan_sesuai_prioritas() {
        let p = profil_client();
        assert_eq!(p.len(), 4);
        assert_eq!(p[0].label, "ANDROID_VR");
        assert_eq!(p[1].label, "ANDROID_VR_ALT");
        assert_eq!(p[2].label, "ANDROID");
        assert_eq!(p[3].label, "IOS");
    }

    #[test]
    fn setiap_profil_punya_header_dan_context_konsisten() {
        for p in profil_client() {
            assert!(
                p.header_nama.chars().all(|c| c.is_ascii_digit()),
                "header_nama {} harus angka",
                p.header_nama
            );
            assert!(!p.client_version.is_empty());
            assert!(
                p.user_agent.contains(p.client_version),
                "UA {} harus memuat versi {}",
                p.user_agent,
                p.client_version
            );
            assert_eq!(
                p.context.get("clientVersion").and_then(|v| v.as_str()),
                Some(p.client_version),
                "versi body dan header harus sama untuk {}",
                p.label
            );
            assert_eq!(
                p.context.get("clientName").and_then(|v| v.as_str()),
                Some(p.context_client_name)
            );
        }
    }

    #[test]
    fn ringkas_body_memotong_dan_menyatu_baris() {
        let panjang = "x".repeat(500);
        let hasil = ringkas_body(&panjang);
        assert!(hasil.ends_with('…'));
        assert_eq!(hasil.chars().count(), 301);

        assert_eq!(
            ringkas_body("baris satu\nbaris dua"),
            "baris satu baris dua"
        );
        assert_eq!(ringkas_body(""), "");
    }

    #[test]
    fn kumpulkan_kandidat_audio_prioritaskan_mp4_lalu_muxed_itag18() {
        let streaming = StreamingData {
            adaptive_formats: vec![
                FormatItem {
                    itag: Some(251),
                    url: Some("https://x/opus".into()),
                    mime_type: Some("audio/webm; codecs=\"opus\"".into()),
                    bitrate: Some(160_000),
                    content_length: None,
                    approx_duration_ms: None,
                    audio_quality: None,
                },
                FormatItem {
                    itag: Some(140),
                    url: Some("https://x/aac".into()),
                    mime_type: Some("audio/mp4; codecs=\"mp4a.40.2\"".into()),
                    bitrate: Some(128_000),
                    content_length: None,
                    approx_duration_ms: None,
                    audio_quality: None,
                },
            ],
            formats: vec![FormatItem {
                itag: Some(18),
                url: Some("https://x/muxed18".into()),
                mime_type: Some("video/mp4; codecs=\"avc1.42001E, mp4a.40.2\"".into()),
                bitrate: Some(400_000),
                content_length: None,
                approx_duration_ms: None,
                audio_quality: None,
            }],
        };

        let list = kumpulkan_kandidat_audio(streaming, Quality::High);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].itag, Some(140));
        assert_eq!(list[1].itag, Some(251));
        assert_eq!(list[2].itag, Some(18));
    }

    #[test]
    fn kumpulkan_kandidat_audio_menolak_tanpa_url_atau_video() {
        let streaming = StreamingData {
            adaptive_formats: vec![
                FormatItem {
                    itag: Some(1),
                    url: None,
                    mime_type: Some("audio/webm".into()),
                    bitrate: Some(1),
                    content_length: None,
                    approx_duration_ms: None,
                    audio_quality: None,
                },
                FormatItem {
                    itag: Some(137),
                    url: Some("https://x/video".into()),
                    mime_type: Some("video/mp4".into()),
                    bitrate: Some(2_000_000),
                    content_length: None,
                    approx_duration_ms: None,
                    audio_quality: None,
                },
            ],
            formats: vec![],
        };
        assert!(kumpulkan_kandidat_audio(streaming, Quality::High).is_empty());
    }
}
