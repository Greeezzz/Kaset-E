use async_trait::async_trait;
use parking_lot::RwLock;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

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
    /// Cooldown bot-check PER CLIENT (label), bukan satu gerbang global:
    /// client yang kena bot dilewati, client lain tetap dicoba.
    cooldown: RwLock<HashMap<&'static str, Instant>>,
    /// Alasan kegagalan terakhir; dipakai agar pesan cooldown tetap menyebut
    /// akar masalahnya (mis. verifikasi bot), bukan pesan generik.
    last_failure_reason: RwLock<Option<String>>,
}

const ENDPOINT: &str = "https://youtubei.googleapis.com/youtubei/v1/player?prettyPrint=false";
const VISITOR_ENDPOINT: &str =
    "https://youtubei.googleapis.com/youtubei/v1/visitor_id?prettyPrint=false";
const GUIDE_ENDPOINT: &str = "https://youtubei.googleapis.com/youtubei/v1/guide?prettyPrint=false";

/// Ukuran probe di ujung file (64 KB terakhir) untuk mendeteksi pagar PO Token
/// YouTube (~60 detik pertama) di semua bitrate audio (termasuk Opus 160 kbps).
const TAIL_PROBE_BYTES: u64 = 65_536;

/// Lama cooldown per client setelah kena `LOGIN_REQUIRED` / bot-check.
const COOLDOWN_CLIENT: Duration = Duration::from_secs(20);
/// Batas waktu per percobaan client InnerTube agar cepat pindah ke fallback
/// tanpa menghabiskan seluruh budget timeout resolver (25 dtk di FFI).
const PER_ATTEMPT_TIMEOUT: Duration = Duration::from_secs(8);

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

/// Urutan client InnerTube yang TERVERIFIKASI (probe live 8 Des 2026):
///
/// 1) VISIONOS (1.02)      — direct `url` + HLS, **Range tail 206** (seluruh file)
/// 2) IOS (20.10.4)        — direct `url`, Range 206 hanya jendela awal (~1 MB)
/// 3) ANDROID (20.10.38)   — sama seperti IOS: tail 403 karena pagar PO Token
/// 4) ANDROID_VR (1.65.10) — sama, dan di sebagian IP kena `LOGIN_REQUIRED`
///
/// **VISIONOS wajib `visitorData`**: tanpa visitor ia menjawab
/// `LOGIN_REQUIRED`; dengan `visitorData` (tanpa cookie/HTML) ia
/// `playabilityStatus=OK`, memberi direct `url` yang lolos probe tail 64 KB di
/// ujung file, plus `hlsManifestUrl`. Client lain tetap dicoba sebagai cadangan
/// karena jendela awal ~1 MB masih bisa diputar walau tail gagal.
///
/// Versi lebih baru SENGAJA tidak dipakai: IOS 21.x, ANDROID 21.x, dan
/// ANDROID_VR 1.71+ hanya mengembalikan `signatureCipher` tanpa `url`, jadi
/// butuh JS player / PO token yang tidak ada di resolver Rust ini.
/// Client lama yang sudah mati juga dibuang: ANDROID_VR 1.60.19 / 1.56.21
/// (LOGIN_REQUIRED bot-check), TVHTML5_SIMPLY_EMBEDDED_PLAYER 2.0
/// ("no longer supported"), WEB_EMBEDDED_PLAYER (video unavailable).
fn profil_client() -> Vec<ClientProfil> {
    vec![
        ClientProfil {
            label: "VISIONOS",
            header_nama: "101",
            client_version: "1.02",
            user_agent: "com.google.visionos.youtube/1.02 (iPad; U; CPU visionOS 1_0 like Mac OS X)",
            pakai_visitor_data: true,
            context_client_name: "VISIONOS",
            context: serde_json::json!({
                "clientName": "VISIONOS",
                "clientVersion": "1.02",
                "deviceMake": "Apple",
                "deviceModel": "RealityDevice14,1",
                "osName": "visionOS",
                "osVersion": "1.0.21O209",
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
            label: "ANDROID_VR",
            header_nama: "28",
            client_version: "1.65.10",
            user_agent: "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
            pakai_visitor_data: true,
            context_client_name: "ANDROID_VR",
            context: serde_json::json!({
                "clientName": "ANDROID_VR",
                "clientVersion": "1.65.10",
                "deviceMake": "Oculus",
                "deviceModel": "Quest 3",
                "osName": "Android",
                "osVersion": "12L",
                "androidSdkVersion": 32,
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
    /// Playlist HLS dari client yang mendukungnya (mis. VISIONOS).
    /// Belum dipakai resolver; disiapkan untuk jalur HLS di masa depan.
    #[serde(default, rename = "hlsManifestUrl")]
    #[allow(dead_code)]
    hls_manifest_url: Option<String>,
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
            Some(Duration::from_secs(6)),
            Some(Duration::from_secs(8)),
        )
        .map_err(|e| {
            AppError::stream(format!("gagal membuat HTTP client InnerTube: {e}"), false)
        })?;
        Ok(Self {
            client,
            error_sink,
            visitor_data: RwLock::new(HashMap::new()),
            cooldown: RwLock::new(HashMap::new()),
            last_failure_reason: RwLock::new(None),
        })
    }

    /// Ambil dan cache `visitorData` per client ID dari InnerTube.
    ///
    /// `visitor_id` adalah jalur utama; kalau endpoint itu menolak (tanpa API
    /// key), bootstrap lewat `guide` — responsnya membawa `responseContext.
    /// visitorData` yang sama dan diterima sebagai header `X-Goog-Visitor-Id`.
    async fn ambil_visitor_data(&self, profil: &ClientProfil) -> Option<String> {
        if let Some(cached) = self.visitor_data.read().get(profil.header_nama).cloned() {
            return Some(cached);
        }
        let mut vd = self
            .fetch_visitor(profil, VISITOR_ENDPOINT, serde_json::json!({}))
            .await;
        if vd.is_none() {
            vd = self
                .fetch_visitor(
                    profil,
                    GUIDE_ENDPOINT,
                    serde_json::json!({ "context": { "client": profil.context } }),
                )
                .await;
        }
        let vd = vd?;
        self.visitor_data
            .write()
            .insert(profil.header_nama, vd.clone());
        Some(vd)
    }

    /// Paksa ambil ulang `visitorData` (dipakai saat kena `LOGIN_REQUIRED`).
    async fn segarkan_visitor_data(&self, profil: &ClientProfil) -> Option<String> {
        self.visitor_data.write().remove(profil.header_nama);
        self.ambil_visitor_data(profil).await
    }

    async fn fetch_visitor(
        &self,
        profil: &ClientProfil,
        endpoint: &str,
        body: serde_json::Value,
    ) -> Option<String> {
        let body = if body.get("context").is_some() {
            body
        } else {
            serde_json::json!({ "context": { "client": profil.context } })
        };
        let resp = self
            .client
            .post(endpoint)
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
        parsed
            .response_context
            .and_then(|c| c.visitor_data)
            .filter(|v| !v.is_empty())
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

    /// Satu client, dengan satu retry bila kena `LOGIN_REQUIRED`: visitorData
    /// lama dibuang, visitor baru diambil, lalu request diulang sekali.
    async fn coba_client(
        &self,
        profil: &ClientProfil,
        video_id: &str,
        quality: Quality,
    ) -> Result<ResolvedStream, String> {
        let hasil = self.coba_client_sekali(profil, video_id, quality).await;
        if let Err(e) = &hasil {
            // Side effect segarkan hanya boleh jalan kalau dua kondisi awal
            // benar; jangan gabungkan panggilan async ke dalam kondisi.
            if e.contains("LOGIN_REQUIRED")
                && profil.pakai_visitor_data
                && self.segarkan_visitor_data(profil).await.is_some()
            {
                tracing::info!(
                    client = profil.label,
                    "LOGIN_REQUIRED: visitorData disegarkan, retry sekali"
                );
                return self.coba_client_sekali(profil, video_id, quality).await;
            }
        }
        hasil
    }

    async fn coba_client_sekali(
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
            "cpn": buat_cpn(video_id),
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

/// Client playback nonce 16 karakter. Tidak wajib valid secara kriptografis;
/// YouTube hanya memakai `cpn` untuk korelasi request playback.
fn buat_cpn(video_id: &str) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in video_id.bytes().chain(now.to_le_bytes()) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_";
    (0..16)
        .map(|i| {
            let idx = ((h.rotate_left((i as u32) * 5) >> 58) & 0x3f) as usize;
            ALPHABET[idx] as char
        })
        .collect()
}

/// Sisa cooldown bila masih aktif.
fn sisa_cooldown(until: Option<Instant>, now: Instant) -> Option<Duration> {
    until.and_then(|t| t.checked_duration_since(now))
}

/// Apakah rantai kegagalan mengandung bot-check.
fn ada_bot_check(alasan: &[String]) -> bool {
    alasan.iter().any(|a| {
        a.contains("LOGIN_REQUIRED") || a.contains("Sign in to confirm") || a.contains("bot")
    })
}

/// Pesan akhir yang ringkas + actionable.
fn pesan_gagal(alasan: &[String]) -> String {
    let inti = format!("semua client InnerTube gagal: {}", alasan.join(" | "));
    if ada_bot_check(alasan) {
        format!(
            "{inti} — YouTube meminta verifikasi bot. Ganti jaringan/IP (mis. WiFi lain atau hotspot) lalu coba lagi; hindari resolve berulang cepat."
        )
    } else {
        inti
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
    fn sedang_cooldown(&self) -> bool {
        self.semua_client_cooldown(Instant::now())
    }

    async fn resolve(&self, video_id: &str, quality: Quality) -> AppResult<ResolvedStream> {
        let now = Instant::now();
        if self.semua_client_cooldown(now) {
            let sisa = self.sisa_cooldown_terlama(now).unwrap_or(COOLDOWN_CLIENT);
            let dasar = self
                .last_failure_reason
                .read()
                .clone()
                .unwrap_or_else(|| "penyebab kegagalan tidak tercatat".into());
            return Err(AppError::stream(
                format!(
                    "{dasar} — semua client sedang cooldown ({} dtk); coba lagi setelah itu.",
                    sisa.as_secs().max(1)
                ),
                false,
            ));
        }

        let mut alasan: Vec<String> = Vec::new();

        for profil in profil_client() {
            if self.client_cooldown(profil.label, now).is_some() {
                tracing::info!(client = profil.label, "client masih cooldown, dilewati");
                continue;
            }
            let hasil_coba = match tokio::time::timeout(
                PER_ATTEMPT_TIMEOUT,
                self.coba_client(&profil, video_id, quality),
            )
            .await
            {
                Ok(res) => res,
                Err(_) => Err(format!(
                    "{}: timeout ({} dtk)",
                    profil.label,
                    PER_ATTEMPT_TIMEOUT.as_secs()
                )),
            };
            match hasil_coba {
                Ok(stream) => {
                    self.cooldown.write().remove(profil.label);
                    if alasan.is_empty() {
                        self.last_failure_reason.write().take();
                    }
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
                    // Cooldown hanya untuk client yang benar-benar kena bot-check;
                    // client lain tetap boleh dipakai request berikutnya.
                    if ada_bot_check(std::slice::from_ref(&e)) {
                        self.cooldown
                            .write()
                            .insert(profil.label, now + COOLDOWN_CLIENT);
                    }
                    alasan.push(e);
                }
            }
        }

        let semua_gagal = if alasan.is_empty() {
            self.last_failure_reason
                .read()
                .clone()
                .unwrap_or_else(|| "semua client sedang cooldown".into())
        } else {
            pesan_gagal(&alasan)
        };
        *self.last_failure_reason.write() = Some(semua_gagal.clone());
        if let Some(sink) = &self.error_sink {
            *sink.write() = Some(semua_gagal.clone());
        }
        Err(AppError::stream(semua_gagal, false))
    }

    fn is_live(&self) -> bool {
        true
    }
}

impl InnerTubeResolver {
    /// Sisa cooldown untuk satu label client, kalau masih aktif.
    fn client_cooldown(&self, label: &'static str, now: Instant) -> Option<Duration> {
        sisa_cooldown(self.cooldown.read().get(label).copied(), now)
    }

    /// True hanya bila SEMUA client sedang cooldown — satu client yang kena
    /// bot-check tidak boleh memblokir rantai.
    fn semua_client_cooldown(&self, now: Instant) -> bool {
        profil_client()
            .iter()
            .all(|p| self.client_cooldown(p.label, now).is_some())
    }

    /// Sisa cooldown terlama (dipakai untuk pesan "coba lagi dalam N detik").
    fn sisa_cooldown_terlama(&self, now: Instant) -> Option<Duration> {
        profil_client()
            .iter()
            .filter_map(|p| self.client_cooldown(p.label, now))
            .max()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profil_client_berurutan_sesuai_prioritas() {
        let p = profil_client();
        let label: Vec<&str> = p.iter().map(|c| c.label).collect();
        assert_eq!(label, vec!["VISIONOS", "IOS", "ANDROID", "ANDROID_VR"]);
        assert!(
            p.iter().all(|c| !c.label.contains("EMBEDDED")),
            "client embedded lama sudah mati, jangan dikembalikan"
        );
    }

    /// Versi client di-pin persis. Versi lebih baru (IOS 21.x / ANDROID 21.x /
    /// ANDROID_VR 1.71+) hanya memberi `signatureCipher` tanpa direct URL.
    #[test]
    fn versi_client_dipin_persis() {
        let p = profil_client();
        let pasangan: Vec<(&str, &str)> = p.iter().map(|c| (c.label, c.client_version)).collect();
        assert_eq!(
            pasangan,
            vec![
                ("VISIONOS", "1.02"),
                ("IOS", "20.10.4"),
                ("ANDROID", "20.10.38"),
                ("ANDROID_VR", "1.65.10"),
            ]
        );
    }

    /// Cooldown berlaku per client: satu client yang kena bot-check tidak boleh
    /// memblokir client lain, dan status global hanya true saat semuanya habis.
    #[test]
    fn cooldown_per_client_bukan_global() {
        let r = InnerTubeResolver::new().unwrap();
        assert_eq!(profil_client().len(), 4, "4 client berurutan");
        let now = Instant::now();
        r.cooldown.write().insert("IOS", now + COOLDOWN_CLIENT);
        assert!(
            !r.sedang_cooldown(),
            "satu client cooldown ≠ semua cooldown"
        );
        assert!(r.client_cooldown("IOS", now).is_some());
        assert!(r.client_cooldown("ANDROID", now).is_none());

        for p in profil_client() {
            r.cooldown.write().insert(p.label, now + COOLDOWN_CLIENT);
        }
        assert!(r.sedang_cooldown());
        assert!(r.sisa_cooldown_terlama(now).unwrap().as_secs() >= 19);

        // Cooldown kedaluwarsa → kembali false tanpa perlu dibersihkan manual.
        let basi = now - COOLDOWN_CLIENT - Duration::from_secs(1);
        for p in profil_client() {
            r.cooldown.write().insert(p.label, basi);
        }
        assert!(!r.sedang_cooldown());
    }

    /// Probe live: resolver Rust sendiri harus dapat direct URL audio dari
    /// `VISIONOS`+visitorData dan lolos **tail probe** (64 KB terakhir), bukan
    /// cuma jendela awal ~1 MB. Tidak pernah jalan di CI: butuh
    /// `KASET_LIVE_PROBE=1` + `-- --ignored`.
    #[tokio::test]
    #[ignore = "butuh jaringan: set KASET_LIVE_PROBE=1 lalu jalankan dengan --ignored"]
    async fn live_probe_innertube_direct_audio_url() {
        if std::env::var("KASET_LIVE_PROBE").ok().as_deref() != Some("1") {
            eprintln!("KASET_LIVE_PROBE!=1 — probe live dilewati");
            return;
        }
        let r = InnerTubeResolver::new().unwrap();
        for video_id in ["Lur-rvf6A1c", "QJsPyBsMsmg"] {
            let stream = r
                .resolve(video_id, Quality::High)
                .await
                .unwrap_or_else(|e| panic!("resolve live {video_id} gagal: {e}"));
            println!(
                "{video_id}: client={:?} mime={} url={}",
                stream.client,
                stream.mime,
                &stream.url[..stream.url.len().min(72)]
            );
            assert!(stream.url.starts_with("https://"));
            assert_eq!(
                stream.client.as_deref(),
                Some("VISIONOS"),
                "{video_id}: harus menang lewat VISIONOS"
            );

            // Tail probe penuh: kalau URL diputus di ~1,14 MB, ini akan 403.
            let clen = parse_clen_url(&stream.url).expect("URL tanpa clen");
            let range = format!("bytes={}-{}", clen - TAIL_PROBE_BYTES, clen - 1);
            let resp = r
                .client
                .get(&stream.url)
                .header(reqwest::header::RANGE, range.clone())
                .header(
                    reqwest::header::USER_AGENT,
                    stream.user_agent.clone().unwrap_or_default(),
                )
                .header(reqwest::header::ACCEPT, "*/*")
                .send()
                .await
                .expect("probe tail gagal");
            let code = resp.status().as_u16();
            println!("{video_id}: tail {range} → HTTP {code}");
            assert!(
                code == 206 || code == 200,
                "{video_id}: tail probe {code} (pagar PO Token masih aktif)"
            );
        }
    }

    #[test]
    fn cpn_16_karakter_dan_unik() {
        let a = buat_cpn("dQw4w9WgXcQ");
        assert_eq!(a.len(), 16);
        assert!(a
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_ne!(a, buat_cpn("lain"));
    }

    #[test]
    fn visitor_data_parsing_dari_response_context() {
        let json = r#"{"responseContext":{"visitorData":"Cgt2aXNpdG9yMTIz"}}"#;
        let v: VisitorResponse = serde_json::from_str(json).unwrap();
        assert_eq!(
            v.response_context.unwrap().visitor_data.as_deref(),
            Some("Cgt2aXNpdG9yMTIz")
        );
        let kosong: VisitorResponse = serde_json::from_str(r#"{"responseContext":{}}"#).unwrap();
        assert!(kosong.response_context.unwrap().visitor_data.is_none());
    }

    #[test]
    fn cooldown_bot_check_aktif_dan_kedaluwarsa() {
        let now = Instant::now();
        let sisa = sisa_cooldown(Some(now + Duration::from_secs(60)), now).unwrap();
        assert!(sisa.as_secs() >= 59 && sisa.as_secs() <= 60);
        assert!(sisa_cooldown(Some(now - Duration::from_secs(1)), now).is_none());
        assert!(sisa_cooldown(None, now).is_none());
    }

    #[tokio::test]
    #[ignore = "butuh jaringan: verifikasi manual resolver nyata"]
    async fn resolve_nyata_tanpa_login() {
        let r = InnerTubeResolver::new().unwrap();
        match r.resolve("dQw4w9WgXcQ", Quality::Medium).await {
            Ok(s) => {
                println!("resolve sukses via client {:?}", s.client);
                assert!(s.url.starts_with("https://"));
                assert!(s.client.is_some());
            }
            Err(e) => panic!("resolve nyata gagal: {e}"),
        }
    }

    #[test]
    fn pesan_gagal_bot_check_actionable() {
        let alasan = vec![
            "ANDROID_VR: status LOGIN_REQUIRED — Sign in to confirm you're not a bot".to_string(),
            "IOS: status UNPLAYABLE — Video unavailable".to_string(),
        ];
        assert!(ada_bot_check(&alasan));
        let pesan = pesan_gagal(&alasan);
        assert!(pesan.contains("verifikasi bot"));
        assert!(pesan.contains("Ganti jaringan"));
        assert!(!ada_bot_check(&["IOS: HTTP 500".to_string()]));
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
            // Client embedded memakai UA browser; versinya tidak muncul di UA.
            if !p.label.contains("EMBEDDED") {
                assert!(
                    p.user_agent.contains(p.client_version),
                    "UA {} harus memuat versi {}",
                    p.user_agent,
                    p.client_version
                );
            }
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
            hls_manifest_url: None,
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
            hls_manifest_url: None,
            formats: vec![],
        };
        assert!(kumpulkan_kandidat_audio(streaming, Quality::High).is_empty());
    }
}
