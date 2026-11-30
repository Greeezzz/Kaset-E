use async_trait::async_trait;
use serde::Deserialize;
use std::sync::Arc;
use std::time::Duration;

use crate::catalog::StreamResolver;
use crate::error::{AppError, AppResult};
use crate::models::{Quality, ResolvedStream};

/// Resolver audio stream murni Rust memakai YouTube InnerTube API.
///
/// Bekerja tanpa runtime Python atau binary eksternal yt-dlp, sehingga jalan
/// langsung di Android maupun sebagai fallback di desktop.
///
/// ## Kenapa beberapa client, bukan satu
///
/// YouTube menolak request `player` dengan **HTTP 400** kalau kombinasi
/// `clientName` + `clientVersion` sudah terlalu tua atau tidak cocok dengan
/// header `X-YouTube-Client-*` / `User-Agent` yang dikirim. Versi client yang
/// dulu dipakai (`ANDROID` 19.29.37) sekarang kena persis itu.
///
/// Karena itu tiga client dicoba berurutan: `ANDROID_VR` (paling stabil untuk
/// direct audio URL karena tidak butuh signature decipher), lalu `IOS`, lalu
/// `ANDROID` versi baru. Yang berhasil lebih dulu dipakai; yang gagal dilewati
/// dengan alasannya dicatat, sehingga satu client diblokir tidak mematikan
/// seluruh pemutaran.
///
/// Setiap client WAJIB mengirim `clientName`/`clientVersion` di body DAN header
/// `X-YouTube-Client-Name`/`X-YouTube-Client-Version`/`User-Agent` yang cocok.
/// Body saja tidak cukup: server membandingkan keduanya.
pub struct InnerTubeResolver {
    client: reqwest::Client,
    error_sink: Option<Arc<parking_lot::RwLock<Option<String>>>>,
}

const ENDPOINT: &str = "https://youtubei.googleapis.com/youtubei/v1/player?prettyPrint=false";

/// Satu konfigurasi client InnerTube: body context + header yang cocok.
struct ClientProfil {
    /// Nama client, dipakai juga sebagai label log/error.
    label: &'static str,
    /// Nilai `X-YouTube-Client-Name` — ID numerik, bukan nama.
    header_nama: &'static str,
    client_version: &'static str,
    user_agent: &'static str,
    /// Objek `context.client` yang dikirim di body.
    #[cfg_attr(not(test), allow(dead_code))]
    context_client_name: &'static str,
    context: serde_json::Value,
}

/// Urutan percobaan client InnerTube.
///
/// 1) ANDROID_VR (1.71.26) - direct URL, stabil
/// 2) ANDROID_VR_ALT (1.62.27) - versi alternatif
/// 3) TV_EMBEDDED (2.0) - TV HTML5 embedded player
/// 4) ANDROID_MUSIC (8.10.52) - audio focused
/// 5) IOS (20.10.4) - direct audio
fn profil_client() -> Vec<ClientProfil> {
    vec![
        ClientProfil {
            label: "ANDROID_VR",
            header_nama: "28",
            client_version: "1.71.26",
            user_agent: "com.google.android.apps.youtube.vr.oculus/1.71.26 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
            context_client_name: "ANDROID_VR",
            context: serde_json::json!({
                "clientName": "ANDROID_VR",
                "clientVersion": "1.71.26",
                "deviceMake": "Oculus",
                "deviceModel": "Quest 3",
                "osName": "Android",
                "osVersion": "12L",
                "androidSdkVersion": 32,
                "hl": "en",
                "gl": "US"
            }),
        },
        ClientProfil {
            label: "ANDROID_VR_ALT",
            header_nama: "28",
            client_version: "1.62.27",
            user_agent: "com.google.android.apps.youtube.vr.oculus/1.62.27 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
            context_client_name: "ANDROID_VR",
            context: serde_json::json!({
                "clientName": "ANDROID_VR",
                "clientVersion": "1.62.27",
                "deviceMake": "Oculus",
                "deviceModel": "Quest 3",
                "osName": "Android",
                "osVersion": "12L",
                "androidSdkVersion": 32,
                "hl": "en",
                "gl": "US"
            }),
        },
        ClientProfil {
            label: "TV_EMBEDDED",
            header_nama: "85",
            client_version: "2.0",
            user_agent: "Mozilla/5.0 (SMART-TV; Linux; Tizen 6.5) AppleWebKit/537.36 (KHTML, like Gecko) SamsungBrowser/5.0 Chrome/85.0.4183.93 TV Safari/537.36",
            context_client_name: "TVHTML5_SIMPLY_EMBEDDED_PLAYER",
            context: serde_json::json!({
                "clientName": "TVHTML5_SIMPLY_EMBEDDED_PLAYER",
                "clientVersion": "2.0",
                "hl": "en",
                "gl": "US",
                "thirdParty": {
                    "embedUrl": "https://www.youtube.com/"
                }
            }),
        },
        ClientProfil {
            label: "ANDROID_MUSIC",
            header_nama: "21",
            client_version: "8.10.52",
            user_agent: "com.google.android.apps.youtube.music/8.10.52 (Linux; U; Android 15) gzip",
            context_client_name: "ANDROID_MUSIC",
            context: serde_json::json!({
                "clientName": "ANDROID_MUSIC",
                "clientVersion": "8.10.52",
                "androidSdkVersion": 35,
                "hl": "en",
                "gl": "US"
            }),
        },
        ClientProfil {
            label: "IOS",
            header_nama: "5",
            client_version: "20.10.4",
            user_agent: "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
            context_client_name: "IOS",
            context: serde_json::json!({
                "clientName": "IOS",
                "clientVersion": "20.10.4",
                "deviceMake": "Apple",
                "deviceModel": "iPhone16,2",
                "osName": "iPhone",
                "osVersion": "18.3.2.22D82",
                "hl": "en",
                "gl": "US"
            }),
        },
    ]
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
        Self::with_sink(None)
    }

    pub fn with_sink(
        error_sink: Option<Arc<parking_lot::RwLock<Option<String>>>>,
    ) -> AppResult<Self> {
        let client = crate::http_client::build_streaming_client(
            Some(Duration::from_secs(15)),
            Some(Duration::from_secs(15)),
        )
        .map_err(|e| {
            AppError::stream(format!("gagal membuat HTTP client InnerTube: {e}"), false)
        })?;
        Ok(Self { client, error_sink })
    }

    /// Lakukan probe 64 KB (`Range: bytes=0-65535`) ke URL stream googlevideo.
    ///
    /// Hanya menerima status 200 atau 206 (Partial Content).
    /// Mengembalikan Ok(status_code) jika lolos, atau Err(pesan) jika gagal / status lain (misal 403).
    /// Catatan: Jika 200, response body sengaja tidak dibaca seluruhnya agar tidak mengunduh seluruh file.
    async fn probe_stream_url(&self, url: &str, user_agent: &str) -> Result<u16, String> {
        let resp = self
            .client
            .get(url)
            .header(reqwest::header::RANGE, "bytes=0-65535")
            .header(reqwest::header::USER_AGENT, user_agent)
            .header(reqwest::header::ACCEPT, "*/*")
            .send()
            .await
            .map_err(|e| format!("probe request gagal: {e}"))?;

        let status = resp.status();
        let code = status.as_u16();
        if code == 200 || code == 206 {
            // Drop response langsung tanpa membaca seluruh body
            Ok(code)
        } else {
            let body = resp.text().await.unwrap_or_default();
            let ringkas = ringkas_body(&body);
            Err(format!("HTTP {code} — {ringkas}"))
        }
    }

    /// Satu percobaan dengan satu profil client.
    ///
    /// `Err(String)` berisi alasan yang bisa dibaca manusia; pemanggil
    /// menggabungkan semua alasan kalau seluruh client gagal, supaya penyebab
    /// sebenarnya tidak hilang di balik kata "gagal".
    async fn coba_client(
        &self,
        profil: &ClientProfil,
        video_id: &str,
        quality: Quality,
    ) -> Result<ResolvedStream, String> {
        let body = serde_json::json!({
            "videoId": video_id,
            "context": { "client": profil.context },
            // Wajib untuk client mobile modern: tanpa ini YouTube sering
            // menjawab 400 walau bagian body lain sudah benar.
            "contentCheckOk": true,
            "racyCheckOk": true,
        });

        let resp = self
            .client
            .post(ENDPOINT)
            .header("Content-Type", "application/json")
            .header("X-YouTube-Client-Name", profil.header_nama)
            .header("X-YouTube-Client-Version", profil.client_version)
            .header("User-Agent", profil.user_agent)
            .header("Accept-Language", "en-US,en;q=0.9")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("{}: gagal menghubungi InnerTube: {e}", profil.label))?;

        let status = resp.status();
        if !status.is_success() {
            // Body penolakan memuat alasan sebenarnya. Tanpa ini pesannya cuma
            // "400 Bad Request" yang tidak bisa ditindaklanjuti.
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

            match self.probe_stream_url(url, profil.user_agent).await {
                Ok(probe_code) => {
                    tracing::info!(
                        client = profil.label,
                        itag,
                        probe = probe_code,
                        "InnerTube resolve & probe 64KB berhasil"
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

/// Ekstrak parameter penting seperti `c=` dan `ip=` dari URL googlevideo
/// untuk memudahkan diagnostik saat terkena penolakan 403.
fn ekstrak_parameter_kunci(url: &str) -> String {
    let mut c_val = None;
    let mut ip_val = None;
    for part in url.split('&') {
        let mut it = part.splitn(2, '=');
        if let (Some(k), Some(v)) = (it.next(), it.next()) {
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
/// Format dipisahkan menjadi dua kelompok:
/// 1. `audio/mp4` (prioritas utama di Android / WebView)
/// 2. `audio/webm` atau format audio lainnya (fallback jika audio/mp4 gagal)
///
/// Dalam masing-masing kelompok, format diurutkan menurun menurut bitrate,
/// dengan pilihan sesuai preferensi kualitas (`Low`, `Medium`, `High`).
fn kumpulkan_kandidat_audio(streaming: StreamingData, quality: Quality) -> Vec<FormatItem> {
    let mut all_formats = streaming.adaptive_formats;
    all_formats.extend(streaming.formats);

    let audio_formats: Vec<FormatItem> = all_formats
        .into_iter()
        .filter(|f| {
            f.url.is_some()
                && f.mime_type
                    .as_deref()
                    .map(|m| m.starts_with("audio/"))
                    .unwrap_or(false)
        })
        .collect();

    let mut mp4_formats = Vec::new();
    let mut other_formats = Vec::new();

    for f in audio_formats {
        if f.mime_type
            .as_deref()
            .unwrap_or("")
            .starts_with("audio/mp4")
        {
            mp4_formats.push(f);
        } else {
            other_formats.push(f);
        }
    }

    let mut hasil = Vec::new();

    // Urutkan dan masukkan mp4 lebih dulu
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

    // Masukkan format lain (mis. audio/webm) sebagai fallback
    if !other_formats.is_empty() {
        other_formats.sort_by_key(|f| std::cmp::Reverse(f.bitrate.unwrap_or(0)));
        let chosen_idx = match quality {
            Quality::Low => other_formats.len() - 1,
            Quality::Medium => other_formats.len() / 2,
            Quality::High => 0,
        };
        hasil.push(other_formats.remove(chosen_idx));
        hasil.extend(other_formats);
    }

    hasil
}

/// Ringkas body error jadi satu baris pendek untuk pesan log.
///
/// Body penolakan YouTube bisa panjang dan multi-baris; tanpa dipangkas, pesan
/// error membanjiri log dan DebugPanel. 300 karakter cukup untuk memuat alasan
/// seperti "The following content is not available on this app".
///
/// `pub(crate)`: juga dipakai `audio_proxy` untuk merangkum penolakan upstream.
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
                    // Level warn: satu client gagal itu normal (fallback
                    // berikutnya mungkin berhasil), tapi kalau semuanya gagal
                    // jejaknya tetap ada di log.
                    tracing::warn!(client = profil.label, error = %e, "InnerTube client gagal");
                    alasan.push(e);
                }
            }
        }

        // `permanent: false` — kegagalan di sini bisa sembuh sendiri (client
        // diblokir sementara, jaringan, dsb). Circuit breaker tidak boleh
        // membuka permanen hanya karena satu resolve gagal.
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
        assert_eq!(p.len(), 5);
        assert_eq!(p[0].label, "ANDROID_VR");
        assert_eq!(p[1].label, "ANDROID_VR_ALT");
        assert_eq!(p[2].label, "TV_EMBEDDED");
        assert_eq!(p[3].label, "ANDROID_MUSIC");
        assert_eq!(p[4].label, "IOS");
    }

    #[test]
    fn setiap_profil_punya_header_dan_context_konsisten() {
        for p in profil_client() {
            // Header WAJIB angka: server menolak kalau X-YouTube-Client-Name
            // berisi nama client, bukan ID numerik.
            assert!(
                p.header_nama.chars().all(|c| c.is_ascii_digit()),
                "header_nama {} harus angka",
                p.header_nama
            );
            assert!(!p.client_version.is_empty());
            if p.label != "TV_EMBEDDED" {
                assert!(
                    p.user_agent.contains(p.client_version),
                    "UA {} harus memuat versi {}",
                    p.user_agent,
                    p.client_version
                );
            }
            // Versi dan nama di body HARUS sama dengan yang di header.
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
    fn kumpulkan_kandidat_audio_prioritaskan_mp4() {
        let streaming = StreamingData {
            adaptive_formats: vec![
                FormatItem {
                    itag: Some(251),
                    url: Some("https://x/opus".into()),
                    mime_type: Some("audio/webm; codecs=\"opus\"".into()),
                    bitrate: Some(160_000),
                    approx_duration_ms: None,
                    audio_quality: None,
                },
                FormatItem {
                    itag: Some(140),
                    url: Some("https://x/aac".into()),
                    mime_type: Some("audio/mp4; codecs=\"mp4a.40.2\"".into()),
                    bitrate: Some(128_000),
                    approx_duration_ms: None,
                    audio_quality: None,
                },
            ],
            formats: vec![],
        };

        let list = kumpulkan_kandidat_audio(streaming, Quality::High);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].itag, Some(140));
        assert_eq!(list[1].itag, Some(251));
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
                    approx_duration_ms: None,
                    audio_quality: None,
                },
                FormatItem {
                    itag: Some(137),
                    url: Some("https://x/video".into()),
                    mime_type: Some("video/mp4".into()),
                    bitrate: Some(2_000_000),
                    approx_duration_ms: None,
                    audio_quality: None,
                },
            ],
            formats: vec![],
        };
        assert!(kumpulkan_kandidat_audio(streaming, Quality::High).is_empty());
    }
}
