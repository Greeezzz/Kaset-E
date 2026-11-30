use async_trait::async_trait;
use serde::Deserialize;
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
    context: serde_json::Value,
}

/// Urutan percobaan. `ANDROID_VR` lebih dulu: client ini mengembalikan `url`
/// audio langsung tanpa decipher dan paling jarang kena 400.
fn profil_client() -> Vec<ClientProfil> {
    vec![
        ClientProfil {
            label: "ANDROID_VR",
            header_nama: "28",
            client_version: "1.61.48",
            user_agent: "com.google.android.apps.youtube.vr.oculus/1.61.48 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
            context: serde_json::json!({
                "clientName": "ANDROID_VR",
                "clientVersion": "1.61.48",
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
            label: "IOS",
            header_nama: "5",
            client_version: "20.10.4",
            user_agent: "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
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
        ClientProfil {
            label: "ANDROID",
            header_nama: "3",
            client_version: "20.10.38",
            user_agent: "com.google.android.youtube/20.10.38 (Linux; U; Android 15) gzip",
            context: serde_json::json!({
                "clientName": "ANDROID",
                "clientVersion": "20.10.38",
                "androidSdkVersion": 35,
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
        let client = crate::http_client::new_client_builder()
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| {
                AppError::stream(format!("gagal membuat HTTP client InnerTube: {e}"), false)
            })?;
        Ok(Self { client })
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

        let (stream_url, mime, bitrate_kbps) =
            pilih_audio(streaming_data, quality).map_err(|e| format!("{}: {e}", profil.label))?;

        let expires_at_ms = parse_expire_ms(&stream_url).unwrap_or_else(|| {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            now + 6 * 3600 * 1000
        });

        tracing::debug!(client = profil.label, "InnerTube resolve berhasil");

        Ok(ResolvedStream {
            url: stream_url,
            mime,
            bitrate_kbps,
            expires_at_ms,
            // User-Agent yang dipakai saat resolve berhasil. Proxy audio Android
            // harus memakainya lagi saat streaming, karena googlevideo mengikat
            // URL ke kombinasi (IP + User-Agent).
            user_agent: Some(profil.user_agent.to_string()),
        })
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

/// Pilih format audio sesuai kualitas yang diminta.
///
/// Dipisah dari `coba_client` supaya bisa dites tanpa jaringan, dan supaya satu
/// implementasi dipakai ketiga client.
fn pilih_audio(
    streaming: StreamingData,
    quality: Quality,
) -> Result<(String, String, Option<u32>), String> {
    let mut all_formats = streaming.adaptive_formats;
    all_formats.extend(streaming.formats);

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
        return Err("tidak ada format audio langsung (URL) pada response".to_string());
    }

    // Android: prioritaskan `audio/mp4` (AAC/M4A, mis. itag 140).
    //
    // Alasannya konkret dan terbukti di perangkat: WebView Android 15 menolak
    // `audio/webm; codecs="opus"` dengan MediaError 4 walau byte-nya terkirim
    // utuh lewat proxy — container/codec itu tidak didukung dekoder WebView di
    // semua perangkat. `audio/mp4` + AAC didukung di mana-mana.
    //
    // Filter dilakukan SEBELUM pemilihan kualitas, bukan sesudah, supaya
    // `Quality::Low` pun tetap mendapat mp4 kalau tersedia — bukan malah jatuh
    // ke opus hanya karena bitrate-nya paling rendah.
    #[cfg(target_os = "android")]
    {
        let ada_mp4 = audio_formats.iter().any(|f| {
            f.mime_type
                .as_deref()
                .unwrap_or("")
                .starts_with("audio/mp4")
        });
        if ada_mp4 {
            audio_formats.retain(|f| {
                f.mime_type
                    .as_deref()
                    .unwrap_or("")
                    .starts_with("audio/mp4")
            });
        } else {
            tracing::warn!(
                "tidak ada audio/mp4 pada response InnerTube; jatuh ke container lain \
                 (kemungkinan tidak bisa didekode WebView Android)"
            );
        }
    }

    // Urut menurun menurut bitrate; `Reverse` menjaga urutan sama dengan
    // `sort_by` lama tapi lolos clippy::sort_by_key.
    audio_formats.sort_by_key(|f| std::cmp::Reverse(f.bitrate.unwrap_or(0)));

    let chosen = match quality {
        Quality::Low => audio_formats.last().unwrap(),
        Quality::Medium => {
            let mid = audio_formats.len() / 2;
            &audio_formats[mid]
        }
        Quality::High => audio_formats.first().unwrap(),
    };

    let url = chosen
        .url
        .clone()
        .ok_or_else(|| "format terpilih tanpa URL".to_string())?;
    let mime = chosen
        .mime_type
        .clone()
        .unwrap_or_else(|| "audio/webm; codecs=\"opus\"".to_string());
    let bitrate = chosen.bitrate.map(|b| (b / 1000) as u32);
    Ok((url, mime, bitrate))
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
                Ok(stream) => return Ok(stream),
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
        Err(AppError::stream(
            format!("semua client InnerTube gagal: {}", alasan.join(" | ")),
            false,
        ))
    }

    fn is_live(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profil_client_berurutan_vr_ios_android() {
        let p = profil_client();
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].label, "ANDROID_VR");
        assert_eq!(p[1].label, "IOS");
        assert_eq!(p[2].label, "ANDROID");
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
            assert!(
                p.user_agent.contains(p.client_version),
                "UA {} harus memuat versi {}",
                p.user_agent,
                p.client_version
            );
            // Versi dan nama di body HARUS sama dengan yang di header.
            assert_eq!(
                p.context.get("clientVersion").and_then(|v| v.as_str()),
                Some(p.client_version),
                "versi body dan header harus sama untuk {}",
                p.label
            );
            assert_eq!(
                p.context.get("clientName").and_then(|v| v.as_str()),
                Some(p.label)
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
    fn pilih_audio_menghormati_kualitas() {
        let streaming = StreamingData {
            adaptive_formats: vec![
                FormatItem {
                    itag: Some(251),
                    url: Some("https://x/tinggi".into()),
                    mime_type: Some("audio/webm".into()),
                    bitrate: Some(160_000),
                    approx_duration_ms: None,
                    audio_quality: None,
                },
                FormatItem {
                    itag: Some(250),
                    url: Some("https://x/rendah".into()),
                    mime_type: Some("audio/webm".into()),
                    bitrate: Some(48_000),
                    approx_duration_ms: None,
                    audio_quality: None,
                },
            ],
            formats: vec![],
        };

        let (url, _, kbps) = pilih_audio(streaming, Quality::High).unwrap();
        assert_eq!(url, "https://x/tinggi");
        assert_eq!(kbps, Some(160));
    }

    /// Di Android, `audio/mp4` harus menang walau bitrate-nya lebih rendah.
    ///
    /// WebView Android 15 menolak `audio/webm; codecs="opus"` dengan MediaError 4
    /// meski byte-nya terkirim utuh lewat proxy. Memilih opus karena bitrate
    /// lebih tinggi justru menghasilkan lagu yang tidak bisa diputar sama sekali.
    #[cfg(target_os = "android")]
    #[test]
    fn android_memprioritaskan_mp4_di_atas_opus() {
        let streaming = StreamingData {
            adaptive_formats: vec![
                FormatItem {
                    itag: Some(251),
                    url: Some("https://x/opus-tinggi".into()),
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

        let (url, mime, _) = pilih_audio(streaming, Quality::High).unwrap();
        assert_eq!(url, "https://x/aac", "mp4 harus menang");
        assert!(mime.starts_with("audio/mp4"), "mime: {mime}");
    }

    /// Kalau tidak ada mp4 sama sekali, jangan gagal — pakai yang ada.
    #[cfg(target_os = "android")]
    #[test]
    fn android_tetap_jalan_tanpa_mp4() {
        let streaming = StreamingData {
            adaptive_formats: vec![FormatItem {
                itag: Some(251),
                url: Some("https://x/opus".into()),
                mime_type: Some("audio/webm".into()),
                bitrate: Some(160_000),
                approx_duration_ms: None,
                audio_quality: None,
            }],
            formats: vec![],
        };
        let (url, _, _) = pilih_audio(streaming, Quality::High).unwrap();
        assert_eq!(url, "https://x/opus");
    }

    #[test]
    fn pilih_audio_menolak_format_tanpa_url() {
        let streaming = StreamingData {
            adaptive_formats: vec![FormatItem {
                itag: Some(1),
                url: None,
                mime_type: Some("audio/webm".into()),
                bitrate: Some(1),
                approx_duration_ms: None,
                audio_quality: None,
            }],
            formats: vec![],
        };
        assert!(pilih_audio(streaming, Quality::High).is_err());
    }

    #[test]
    fn pilih_audio_menolak_format_video() {
        let streaming = StreamingData {
            adaptive_formats: vec![FormatItem {
                itag: Some(137),
                url: Some("https://x/video".into()),
                mime_type: Some("video/mp4".into()),
                bitrate: Some(2_000_000),
                approx_duration_ms: None,
                audio_quality: None,
            }],
            formats: vec![],
        };
        assert!(pilih_audio(streaming, Quality::High).is_err());
    }
}
