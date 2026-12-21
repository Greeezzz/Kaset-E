use async_trait::async_trait;
use parking_lot::{Mutex, RwLock};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::ketahanan::{
    klasifikasi, layak_retry_penuh, perlu_visitor_baru, tolakan_video, CacheVisitor, KelasGalat,
    Tenggat, TolakVideo, Waktu, PULIHKAN_MIN_JEDA, VISITOR_TTL,
};
use crate::catalog::StreamResolver;
use crate::error::{AppError, AppResult};
use crate::models::{Quality, ResolvedStream};

/// Penyedia token OAuth opsional untuk request `/player` InnerTube.
///
/// Jika dipasang dan request ber-`Authorization` ditolak (`LOGIN_REQUIRED`,
/// `UNPLAYABLE`, `401`, `403`), resolver mencoba `refresh_token` sekali lalu
/// otomatis jatuh ke mode anonim (tanpa header auth) agar pemutaran dan
/// unduhan tidak pernah terblokir oleh token OAuth yang kedaluwarsa/bermasalah.
#[async_trait]
pub trait InnerTubeAuthProvider: Send + Sync {
    async fn current_token(&self) -> Option<String>;
    async fn refresh_token(&self) -> Option<String>;
}

/// Resolver audio stream murni Rust memakai YouTube InnerTube API.
///
/// Bekerja tanpa runtime Python atau binary eksternal yt-dlp, sehingga jalan
/// langsung di Android maupun sebagai fallback di desktop.
pub struct InnerTubeResolver {
    /// Diganti utuh (bukan dimutasi) oleh [`Self::segarkan_client`]: `Client`
    /// hanya `Arc` ke pool koneksi, jadi clone murah dan request yang sedang
    /// jalan tetap memakai pool lamanya sampai selesai.
    client: RwLock<reqwest::Client>,
    /// Berapa kali client dibangun ulang (log + tes).
    generasi_client: AtomicU64,
    /// Endpoint InnerTube; tes mengarahkannya ke server lokal.
    endpoints: Endpoints,
    error_sink: Option<Arc<RwLock<Option<String>>>>,
    /// Penyedia token OAuth opsional (default `None` = anonim).
    auth_provider: Option<Arc<dyn InnerTubeAuthProvider>>,
    /// Cache `visitorData` per client ID (`X-YouTube-Client-Name`), dengan TTL.
    visitor_data: RwLock<CacheVisitor>,
    /// Cooldown bot-check PER CLIENT (label), bukan satu gerbang global:
    /// client yang kena bot dilewati, client lain tetap dicoba. Tenggatnya
    /// memakai jam monotonik DAN jam dinding supaya tidur CPU tidak
    /// memperpanjangnya.
    cooldown: RwLock<HashMap<&'static str, Tenggat>>,
    /// Alasan kegagalan terakhir; dipakai agar pesan cooldown tetap menyebut
    /// akar masalahnya (mis. verifikasi bot), bukan pesan generik.
    last_failure_reason: RwLock<Option<String>>,
    /// Kapan resolve terakhir berakhir. Client yang menganggur lama (HP tidur)
    /// dianggap menyimpan koneksi zombie dan dibangun ulang.
    aktivitas_terakhir: Mutex<Option<Waktu>>,
    /// Kapan resolve terakhir GAGAL; `None` bila resolve terakhir berhasil.
    /// Dipakai [`StreamResolver::pulihkan`] agar tidak mereset tanpa alasan.
    gagal_sejak: Mutex<Option<Waktu>>,
}

const ENDPOINT: &str = "https://youtubei.googleapis.com/youtubei/v1/player?prettyPrint=false";
const VISITOR_ENDPOINT: &str =
    "https://youtubei.googleapis.com/youtubei/v1/visitor_id?prettyPrint=false";
const GUIDE_ENDPOINT: &str = "https://youtubei.googleapis.com/youtubei/v1/guide?prettyPrint=false";

/// URL endpoint InnerTube yang dipakai resolver.
#[derive(Debug, Clone)]
struct Endpoints {
    player: String,
    visitor: String,
    guide: String,
}

impl Endpoints {
    fn resmi() -> Self {
        Self {
            player: ENDPOINT.to_string(),
            visitor: VISITOR_ENDPOINT.to_string(),
            guide: GUIDE_ENDPOINT.to_string(),
        }
    }
}

/// Ukuran probe di ujung file (64 KB terakhir) untuk mendeteksi pagar PO Token
/// YouTube (~60 detik pertama) di semua bitrate audio (termasuk Opus 160 kbps).
const TAIL_PROBE_BYTES: u64 = 65_536;

/// Lama cooldown per client setelah kena `LOGIN_REQUIRED` / bot-check.
const COOLDOWN_CLIENT: Duration = Duration::from_secs(20);
/// Batas waktu per percobaan client InnerTube agar cepat pindah ke fallback
/// tanpa menghabiskan seluruh budget timeout resolver (25 dtk di FFI).
const PER_ATTEMPT_TIMEOUT: Duration = Duration::from_secs(8);
/// Anggaran total satu `resolve()` (semua client + retry). Sengaja di bawah
/// batas keras 25 dtk di jembatan FFI supaya galat aslinya yang sampai ke UI,
/// bukan sekadar "resolve stream timeout".
const ANGGARAN_RESOLVE: Duration = Duration::from_secs(22);
/// Sisa anggaran minimal agar satu percobaan client masih masuk akal.
const SISA_MINIMAL_PERCOBAAN: Duration = Duration::from_millis(1500);
/// Retry penuh hanya dimulai bila kegagalan putaran pertama terjadi sebelum
/// batas ini; sisanya terlalu sempit untuk putaran kedua.
const BATAS_MULAI_RETRY_PENUH: Duration = Duration::from_secs(12);
/// Client yang tidak dipakai selama ini dibangun ulang sebelum resolve
/// berikutnya (pool koneksi mungkin berisi soket zombie sesudah HP tidur).
const IDLE_BANGUN_ULANG_CLIENT: Duration = Duration::from_secs(120);

/// Satu konfigurasi client InnerTube: body context + header yang cocok.
struct ClientProfil {
    label: &'static str,
    header_nama: &'static str,
    client_version: &'static str,
    user_agent: &'static str,
    origin: Option<&'static str>,
    pakai_visitor_data: bool,
    #[cfg_attr(not(test), allow(dead_code))]
    context_client_name: &'static str,
    context: serde_json::Value,
}

/// Urutan client InnerTube. Probe live 8 Des 2026 + data klien yt-dlp
/// 2026.12.12:
///
/// 1) VISIONOS (1.02)     — direct `url` + HLS, **Range tail 206** (seluruh
///    file). Satu-satunya client utama yang utuh, tapi menolak sebagian video
///    (mis. "made for kids", sebagian rilisan distributor).
/// 2) IOS_PRODUCER        — tidak kena kebijakan PO Token, hanya H.264 + AAC;
///    cadangan utuh ketika VISIONOS menolak.
/// 3) VISIONOS_26         — nama & versi sama, identitas perangkat/UA terbaru.
/// 4) IOS (20.10.4)       — direct `url`, tapi Range tail 403 (pagar PO Token).
/// 5) ANDROID (20.10.38)  — sama seperti IOS.
/// 6) ANDROID_VR (1.65.10)— dilaporkan 403 untuk semua format sejak Agu 2026;
///    dipertahankan paling akhir kalau pagar itu dicabut.
///
/// Client 1 & 4–6 **wajib lolos probe tail**: stream yang hanya berisi ~1 MB
/// awal tidak pernah dianggap berhasil.
///
/// Versi lebih baru SENGAJA tidak dipakai untuk IOS/ANDROID/ANDROID_VR: 21.x /
/// 1.71+ cenderung hanya mengembalikan `signatureCipher` tanpa `url`, yang
/// butuh JS player yang tidak ada di resolver Rust ini. Client yang sudah mati
/// juga dibuang: TVHTML5_SIMPLY_EMBEDDED_PLAYER 2.0, WEB_EMBEDDED_PLAYER.
fn profil_client() -> Vec<ClientProfil> {
    vec![
        ClientProfil {
            label: "VISIONOS",
            header_nama: "101",
            client_version: "1.02",
            user_agent: "com.google.visionos.youtube/1.02 (iPad; U; CPU visionOS 1_0 like Mac OS X)",
            origin: None,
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
            label: "IOS_PRODUCER",
            header_nama: "92",
            client_version: "0.147.945",
            user_agent: "com.google.ios.youtubeproducer/0.147.945 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
            origin: None,
            pakai_visitor_data: true,
            context_client_name: "IOS_PRODUCER",
            context: serde_json::json!({
                "clientName": "IOS_PRODUCER",
                "clientVersion": "0.147.945",
                "deviceMake": "Apple",
                "deviceModel": "iPhone16,2",
                "osName": "iPhone",
                "osVersion": "18.3.2.22D82",
                "hl": "en"
            }),
        },
        ClientProfil {
            label: "VISIONOS_26",
            header_nama: "101",
            client_version: "1.02",
            user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
            origin: None,
            pakai_visitor_data: true,
            context_client_name: "VISIONOS",
            context: serde_json::json!({
                "clientName": "VISIONOS",
                "clientVersion": "1.02",
                "deviceMake": "Apple",
                "deviceModel": "RealityDevice17,1",
                "osName": "visionOS",
                "osVersion": "26.5.23O471",
                "hl": "en"
            }),
        },
        ClientProfil {
            label: "IOS",
            header_nama: "5",
            client_version: "20.10.4",
            user_agent: "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
            origin: None,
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
            origin: None,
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
            origin: None,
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
        ClientProfil {
            label: "WEB_REMIX",
            header_nama: "67",
            client_version: "1.20250301.01.00",
            user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/133.0.0.0 Safari/537.36",
            origin: Some("https://music.youtube.com"),
            pakai_visitor_data: true,
            context_client_name: "WEB_REMIX",
            context: serde_json::json!({
                "clientName": "WEB_REMIX",
                "clientVersion": "1.20250301.01.00",
                "hl": "en",
                "gl": "US"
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
    #[serde(rename = "playerConfig")]
    player_config: Option<serde_json::Value>,
    /// JSON longgar: hanya `videoId` yang dibaca.
    #[serde(rename = "videoDetails")]
    video_details: Option<serde_json::Value>,
}

/// Durasi dari `adaptiveFormats[].approxDurationMs` (presisi ms), cadangan
/// `videoDetails.lengthSeconds`. `0` dianggap tidak diketahui.
fn baca_durasi_ms(
    approx_ms: Option<&str>,
    video_details: Option<&serde_json::Value>,
) -> Option<u64> {
    approx_ms
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&ms| ms > 0)
        .or_else(|| {
            video_details
                .and_then(|d| d.get("lengthSeconds"))
                .and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse::<u64>().ok())
                        .or(v.as_u64())
                })
                .filter(|&s| s > 0)
                .map(|s| s.saturating_mul(1_000))
        })
}

/// `playerConfig.audioConfig.loudnessDb`, dengan `loudnessDb` milik format
/// sebagai cadangan. Dibaca sebagai JSON longgar: bentuk yang tak terduga hanya
/// menghilangkan normalisasi, tidak boleh menggagalkan pemutaran.
fn baca_loudness(
    player_config: Option<&serde_json::Value>,
    format: Option<&serde_json::Value>,
) -> Option<f32> {
    let angka = |v: &serde_json::Value| v.as_f64().map(|n| n as f32).filter(|n| n.is_finite());
    player_config
        .and_then(|c| c.pointer("/audioConfig/loudnessDb"))
        .and_then(angka)
        .or_else(|| format.and_then(angka))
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
    #[serde(rename = "loudnessDb")]
    loudness_db: Option<serde_json::Value>,
}

impl InnerTubeResolver {
    pub fn new() -> AppResult<Self> {
        Self::with_sink(None)
    }

    pub fn with_sink(error_sink: Option<Arc<RwLock<Option<String>>>>) -> AppResult<Self> {
        Ok(Self {
            client: RwLock::new(buat_client()?),
            generasi_client: AtomicU64::new(0),
            endpoints: Endpoints::resmi(),
            error_sink,
            auth_provider: None,
            visitor_data: RwLock::new(CacheVisitor::new(VISITOR_TTL)),
            cooldown: RwLock::new(HashMap::new()),
            last_failure_reason: RwLock::new(None),
            aktivitas_terakhir: Mutex::new(None),
            gagal_sejak: Mutex::new(None),
        })
    }

    /// Pasang penyedia token OAuth opsional. Jika request ber-auth gagal
    /// (`LOGIN_REQUIRED`/`UNPLAYABLE`/`401`/`403`), resolver refresh sekali
    /// lalu otomatis fallback ke mode anonim.
    pub fn with_auth_provider(mut self, provider: Arc<dyn InnerTubeAuthProvider>) -> Self {
        self.auth_provider = Some(provider);
        self
    }

    /// Client HTTP saat ini (clone murah).
    fn klien(&self) -> reqwest::Client {
        self.client.read().clone()
    }

    /// Bangun ulang client HTTP supaya pool koneksinya baru. Dipakai ketika
    /// koneksi lama dicurigai mati diam-diam (timeout/putus beruntun, HP
    /// tidur, Wi-Fi ↔ 4G). `true` kalau client baru berhasil dibuat.
    fn segarkan_client(&self) -> bool {
        match buat_client() {
            Ok(baru) => {
                *self.client.write() = baru;
                let generasi = self.generasi_client.fetch_add(1, Ordering::Relaxed) + 1;
                tracing::info!(generasi, "HTTP client InnerTube dibangun ulang");
                true
            }
            Err(e) => {
                tracing::warn!(error = %e, "gagal membangun ulang HTTP client InnerTube");
                false
            }
        }
    }

    /// Buang semua keadaan sesi yang bisa basi: `visitorData` dan koneksi.
    /// Cooldown sengaja TIDAK disentuh (itu perlindungan dari bot-check).
    fn buang_sesi(&self) {
        self.visitor_data.write().kosongkan();
        self.segarkan_client();
    }

    /// Bangun ulang client bila resolver menganggur lama (lihat
    /// [`IDLE_BANGUN_ULANG_CLIENT`]).
    fn segarkan_bila_menganggur(&self, sekarang: &Waktu) {
        let menganggur = (*self.aktivitas_terakhir.lock()).map(|t| sekarang.umur_sejak(&t));
        if menganggur.is_some_and(|d| d >= IDLE_BANGUN_ULANG_CLIENT) {
            tracing::info!(
                idle_dtk = menganggur.map(|d| d.as_secs()),
                "resolver menganggur lama, bangun ulang client HTTP"
            );
            self.segarkan_client();
        }
    }

    fn catat_sukses(&self) {
        *self.gagal_sejak.lock() = None;
        *self.aktivitas_terakhir.lock() = Some(Waktu::sekarang());
    }

    fn catat_gagal(&self) {
        let sekarang = Waktu::sekarang();
        *self.gagal_sejak.lock() = Some(sekarang);
        *self.aktivitas_terakhir.lock() = Some(sekarang);
    }

    /// Isi [`StreamResolver::pulihkan`] dengan waktu yang bisa disuntik (tes).
    fn pulihkan_pada(&self, sekarang: &Waktu) {
        let Some(gagal) = *self.gagal_sejak.lock() else {
            return;
        };
        if sekarang.umur_sejak(&gagal) < PULIHKAN_MIN_JEDA {
            return;
        }
        self.cooldown.write().clear();
        *self.last_failure_reason.write() = None;
        self.buang_sesi();
        *self.gagal_sejak.lock() = None;
        tracing::info!("resolver dipulihkan atas permintaan manual");
    }

    /// Ambil dan cache `visitorData` per client ID dari InnerTube.
    ///
    /// `visitor_id` adalah jalur utama; kalau endpoint itu menolak (tanpa API
    /// key), bootstrap lewat `guide` — responsnya membawa `responseContext.
    /// visitorData` yang sama dan diterima sebagai header `X-Goog-Visitor-Id`.
    async fn ambil_visitor_data(&self, profil: &ClientProfil) -> Option<String> {
        if let Some(cached) = self
            .visitor_data
            .read()
            .ambil(profil.header_nama, &Waktu::sekarang())
        {
            return Some(cached);
        }
        let mut vd = self
            .fetch_visitor(profil, &self.endpoints.visitor, serde_json::json!({}))
            .await;
        if vd.is_none() {
            vd = self
                .fetch_visitor(
                    profil,
                    &self.endpoints.guide,
                    serde_json::json!({ "context": { "client": profil.context } }),
                )
                .await;
        }
        let vd = vd?;
        self.visitor_data
            .write()
            .simpan(profil.header_nama, vd.clone(), Waktu::sekarang());
        Some(vd)
    }

    /// Paksa ambil ulang `visitorData` (dipakai saat kena `LOGIN_REQUIRED`
    /// atau token ditolak server).
    async fn segarkan_visitor_data(&self, profil: &ClientProfil) -> Option<String> {
        self.visitor_data.write().buang(profil.header_nama);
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
            .klien()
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
            .klien()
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

    /// Satu client, dengan:
    /// 1) Jika `auth_provider` terpasang dan request ber-`Authorization` ditolak
    ///    (`LOGIN_REQUIRED`, `UNPLAYABLE`, `401`, `403`), coba refresh token
    ///    sekali; jika tetap gagal, otomatis fallback anonim (tanpa header auth).
    /// 2) Jika token sesi ditolak (`LOGIN_REQUIRED` atau HTTP 400/401/403/412
    ///    dari `/player`), `visitorData` lama dibuang, visitor baru diambil,
    ///    lalu request diulang sekali.
    async fn coba_client(
        &self,
        profil: &ClientProfil,
        video_id: &str,
        quality: Quality,
    ) -> Result<ResolvedStream, String> {
        let token_awal = match &self.auth_provider {
            Some(p) => p.current_token().await.filter(|t| !t.trim().is_empty()),
            None => None,
        };

        if let Some(tok) = token_awal {
            let hasil_auth = self
                .coba_client_sekali(profil, video_id, quality, Some(&tok))
                .await;
            match hasil_auth {
                Ok(stream) => return Ok(stream),
                Err(err) if galat_auth_harus_fallback(&err) => {
                    tracing::warn!(
                        video_id,
                        client = profil.label,
                        error = %err,
                        "request /player ber-OAuth ditolak; mencoba refresh token sekali"
                    );
                    if let Some(p) = &self.auth_provider {
                        if let Some(baru) = p
                            .refresh_token()
                            .await
                            .filter(|t| !t.trim().is_empty() && t != &tok)
                        {
                            match self
                                .coba_client_sekali(profil, video_id, quality, Some(&baru))
                                .await
                            {
                                Ok(stream) => return Ok(stream),
                                Err(err_refresh) => {
                                    tracing::warn!(
                                        video_id,
                                        client = profil.label,
                                        error = %err_refresh,
                                        "request /player setelah refresh OAuth tetap gagal; fallback anonim"
                                    );
                                }
                            }
                        }
                    }
                    tracing::info!(
                        video_id,
                        client = profil.label,
                        "fallback resolve InnerTube tanpa header Authorization (anonim)"
                    );
                    // Jatuh ke jalur anonim di bawah.
                }
                Err(err) => return Err(err),
            }
        }

        let hasil = self
            .coba_client_sekali(profil, video_id, quality, None)
            .await;
        if let Err(e) = &hasil {
            // Side effect segarkan hanya boleh jalan kalau dua kondisi awal
            // benar; jangan gabungkan panggilan async ke dalam kondisi.
            if profil.pakai_visitor_data
                && perlu_visitor_baru(e)
                && self.segarkan_visitor_data(profil).await.is_some()
            {
                tracing::info!(
                    video_id,
                    client = profil.label,
                    "token sesi ditolak: visitorData disegarkan, retry sekali"
                );
                return self
                    .coba_client_sekali(profil, video_id, quality, None)
                    .await;
            }
        }
        hasil
    }

    async fn coba_client_sekali(
        &self,
        profil: &ClientProfil,
        video_id: &str,
        quality: Quality,
        bearer_token: Option<&str>,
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
            .klien()
            .post(&self.endpoints.player)
            .header("Content-Type", "application/json")
            .header("X-YouTube-Client-Name", profil.header_nama)
            .header("X-YouTube-Client-Version", profil.client_version)
            .header("User-Agent", profil.user_agent)
            .header("Accept-Language", "en-US,en;q=0.9");
        if let Some(origin) = profil.origin {
            req = req
                .header("Origin", origin)
                .header("Referer", format!("{origin}/"));
        }
        if let Some(v) = vd.as_deref() {
            req = req.header("X-Goog-Visitor-Id", v);
        }
        if let Some(tok) = bearer_token {
            req = req.header(reqwest::header::AUTHORIZATION, format!("Bearer {tok}"));
        }

        let resp = req
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("{}: gagal menghubungi InnerTube: {e}", profil.label))?;

        let status = resp.status();
        if !status.is_success() {
            let body_teks = resp.text().await.unwrap_or_default();
            let ringkas = ringkas_body(&body_teks);
            tracing::warn!(
                video_id,
                client = profil.label,
                client_version = profil.client_version,
                http_status = status.as_u16(),
                auth = bearer_token.is_some(),
                body = %ringkas,
                "InnerTube /player menolak HTTP"
            );
            return Err(format!("{}: HTTP {status} — {ringkas}", profil.label));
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
                    tracing::warn!(
                        video_id,
                        client = profil.label,
                        client_version = profil.client_version,
                        playability_status = %s,
                        reason = %reason,
                        auth = bearer_token.is_some(),
                        "InnerTube /player playabilityStatus bukan OK"
                    );
                    return Err(format!("{}: status {s} — {reason}", profil.label));
                }
            }
        }

        // YouTube kadang menjawab dengan video lain (mis. video pengganti
        // "tidak tersedia di aplikasi ini"). Jangan pernah memutar lagu yang salah.
        if let Some(id_lain) = player_res
            .video_details
            .as_ref()
            .and_then(|d| d.get("videoId"))
            .and_then(|v| v.as_str())
            .filter(|id| *id != video_id)
        {
            return Err(format!(
                "{}: response berisi video lain ({id_lain})",
                profil.label
            ));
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
                        video_id,
                        client = profil.label,
                        client_version = profil.client_version,
                        itag,
                        googlevideo_http = probe_code,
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
                    let loudness_db =
                        baca_loudness(player_res.player_config.as_ref(), item.loudness_db.as_ref());
                    return Ok(ResolvedStream {
                        url: url.to_string(),
                        mime,
                        bitrate_kbps,
                        expires_at_ms,
                        user_agent: Some(profil.user_agent.to_string()),
                        client: Some(profil.label.to_string()),
                        loudness_db,
                        duration_ms: baca_durasi_ms(
                            item.approx_duration_ms.as_deref(),
                            player_res.video_details.as_ref(),
                        ),
                    });
                }
                Err(err) => {
                    tracing::warn!(
                        video_id,
                        client = profil.label,
                        itag,
                        error = %err,
                        "probe googlevideo gagal, mencoba format berikutnya"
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

/// Apakah kegagalan request `/player` yang membawa OAuth `Authorization` harus
/// memicu refresh token sekali lalu fallback anonim.
fn galat_auth_harus_fallback(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    err.contains("LOGIN_REQUIRED")
        || err.contains("UNPLAYABLE")
        || lower.contains(": http 401")
        || lower.contains(": http 403")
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
fn sisa_cooldown(until: Option<Tenggat>, now: &Waktu) -> Option<Duration> {
    until.and_then(|t| t.sisa(now))
}

/// Client HTTP InnerTube: timeout total 6 dtk, connect 8 dtk, IPv4.
fn buat_client() -> AppResult<reqwest::Client> {
    crate::http_client::build_streaming_client(
        Some(Duration::from_secs(6)),
        Some(Duration::from_secs(8)),
    )
    .map_err(|e| AppError::stream(format!("gagal membuat HTTP client InnerTube: {e}"), false))
}

/// Sisa anggaran waktu satu `resolve()` setelah `terpakai`; `None` kalau tidak
/// cukup untuk satu percobaan lagi.
fn sisa_anggaran(terpakai: Duration) -> Option<Duration> {
    ANGGARAN_RESOLVE
        .checked_sub(terpakai)
        .filter(|sisa| *sisa >= SISA_MINIMAL_PERCOBAAN)
}

/// Apakah rantai kegagalan mengandung bot-check. Video privat / berbatas
/// umur juga datang sebagai `LOGIN_REQUIRED`, jadi klasifikasinya yang dipakai,
/// bukan pencarian kata "bot" (yang bisa muncul di body halaman galat).
fn ada_bot_check(alasan: &[String]) -> bool {
    alasan
        .iter()
        .any(|a| klasifikasi(a) == KelasGalat::BotCheck || a.contains("not a bot"))
}

/// Kode penyebab + penjelasan satu kalimat untuk seluruh rantai. Kodenya dibaca
/// UI (`PesanGalat.kt`, desktop) untuk memilih pesan yang jujur.
fn diagnosa(alasan: &[String]) -> (&'static str, &'static str) {
    if ada_bot_check(alasan) {
        return ("[bot]", "YouTube meminta verifikasi bot");
    }
    let tolakan: Vec<TolakVideo> = alasan.iter().filter_map(|a| tolakan_video(a)).collect();
    let ada = |t: TolakVideo| tolakan.contains(&t);
    // "Videonya memang ditolak" hanya bila SEMUA client yang dicoba bilang begitu.
    if !tolakan.is_empty() && tolakan.len() == alasan.len() {
        return if ada(TolakVideo::Usia) {
            ("[usia]", "video dibatasi umur, butuh login YouTube")
        } else if ada(TolakVideo::Privat) {
            ("[privat]", "video ini privat")
        } else if ada(TolakVideo::Wilayah) {
            ("[wilayah]", "video tidak tersedia di wilayah ini")
        } else if ada(TolakVideo::Dihapus) {
            ("[dihapus]", "video sudah dihapus dari YouTube")
        } else {
            ("[ditolak]", "semua client ditolak YouTube untuk video ini")
        };
    }
    let soal_jaringan =
        |a: &String| klasifikasi(a) == KelasGalat::Jaringan || a.contains("waktu resolve habis");
    if !alasan.is_empty() && alasan.iter().all(soal_jaringan) {
        return ("[jaringan]", "jaringan ke YouTube gagal");
    }
    if tolakan.is_empty() {
        (
            "[sumber]",
            "tidak ada client yang memberi tautan audio utuh",
        )
    } else {
        (
            "[sumber]",
            "sebagian client menolak video ini dan cadangannya tidak memberi audio utuh",
        )
    }
}

/// Pesan akhir: penyebab dulu, rincian per client sesudahnya.
fn pesan_gagal(alasan: &[String]) -> String {
    let (kode, sebab) = diagnosa(alasan);
    let inti = format!(
        "semua client InnerTube gagal: {kode} {sebab}. Rincian: {}",
        alasan.join(" | ")
    );
    if kode == "[bot]" {
        format!(
            "{inti} — Ganti jaringan/IP (mis. WiFi lain atau hotspot) lalu coba lagi; hindari resolve berulang cepat."
        )
    } else {
        inti
    }
}

/// Apakah semua client menolak videonya sendiri (mencoba ulang sia-sia).
fn ditolak_permanen(alasan: &[String]) -> bool {
    !alasan.is_empty() && alasan.iter().all(|a| tolakan_video(a).is_some())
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
        self.semua_client_cooldown(&Waktu::sekarang())
    }

    fn pulihkan(&self) {
        self.pulihkan_pada(&Waktu::sekarang());
    }

    async fn resolve(&self, video_id: &str, quality: Quality) -> AppResult<ResolvedStream> {
        self.resolve_filtered(video_id, quality, None).await
    }

    async fn resolve_with_client(
        &self,
        video_id: &str,
        quality: Quality,
        client: &str,
    ) -> AppResult<ResolvedStream> {
        self.resolve_filtered(video_id, quality, Some(client)).await
    }

    fn is_live(&self) -> bool {
        true
    }
}

/// Filter urutan profil berdasarkan argumen `resolve_with_client`:
/// - `None` → seluruh rantai standar.
/// - `"exclude:VISIONOS,IOS_PRODUCER"` → lewati client yang disebut (dipakai
///   saat URL dari client tersebut mengembalikan 403/410 saat streaming/unduh).
/// - `"ios_producer,ios"` → coba client yang cocok dulu, lalu sisanya sebagai
///   cadangan bila tetap gagal.
fn pilih_profil(filter: Option<&str>) -> Vec<ClientProfil> {
    let semua = profil_client();
    let Some(raw) = filter.map(str::trim).filter(|s| !s.is_empty()) else {
        return semua;
    };
    if let Some(rest) = raw.strip_prefix("exclude:") {
        let excluded: Vec<String> = rest
            .split(',')
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty())
            .collect();
        let sisa: Vec<ClientProfil> = semua
            .into_iter()
            .filter(|p| !excluded.iter().any(|ex| ex == p.label))
            .collect();
        if sisa.is_empty() {
            return profil_client();
        }
        return sisa;
    }
    let diminta: Vec<String> = raw
        .split(',')
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .collect();
    let mut prioritas = Vec::new();
    let mut cadangan = Vec::new();
    for p in semua {
        if diminta.iter().any(|d| d == p.label) {
            prioritas.push(p);
        } else {
            cadangan.push(p);
        }
    }
    prioritas.extend(cadangan);
    prioritas
}

impl InnerTubeResolver {
    async fn resolve_filtered(
        &self,
        video_id: &str,
        quality: Quality,
        client_filter: Option<&str>,
    ) -> AppResult<ResolvedStream> {
        let mulai = Instant::now();
        let sekarang = Waktu::sekarang();
        self.segarkan_bila_menganggur(&sekarang);
        if self.semua_client_cooldown(&sekarang) {
            let sisa = self
                .sisa_cooldown_terlama(&sekarang)
                .unwrap_or(COOLDOWN_CLIENT);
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

        let mut alasan = match self
            .jalankan_rantai(video_id, quality, mulai, client_filter)
            .await
        {
            Ok(stream) => {
                self.catat_sukses();
                return Ok(stream);
            }
            Err(alasan) => alasan,
        };

        // Semua client gagal. Kalau penyebabnya jenis yang bisa pulih sendiri
        // (koneksi mati diam-diam, token sesi ditolak), buang `visitorData` +
        // koneksi lama lalu ulangi SELURUH rantai satu kali. Tanpa ini keadaan
        // basi bertahan sampai aplikasi di-restart.
        if layak_retry_penuh(&alasan) && mulai.elapsed() < BATAS_MULAI_RETRY_PENUH {
            tracing::warn!(
                video_id,
                alasan = %alasan.join(" | "),
                "semua client gagal; sesi dibuang dan rantai diulang sekali"
            );
            self.buang_sesi();
            match self
                .jalankan_rantai(video_id, quality, mulai, client_filter)
                .await
            {
                Ok(stream) => {
                    self.catat_sukses();
                    return Ok(stream);
                }
                Err(baru) if !baru.is_empty() => alasan = baru,
                Err(_) => {}
            }
        }

        // Vonis atas videonya sendiri tidak boleh diulang resolver luar, dan
        // tidak boleh ikut membuka circuit breaker.
        let permanen = ditolak_permanen(&alasan);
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
        self.catat_gagal();
        Err(AppError::stream(semua_gagal, permanen))
    }

    /// Coba tiap client berurutan sampai ada yang berhasil. `Err` membawa
    /// alasan gagal tiap client yang benar-benar dicoba.
    ///
    /// Galat kelas jaringan (timeout/putus) membangun ulang client HTTP lalu
    /// mengulang client yang SAMA sekali di tempat: soket zombie hampir pasti
    /// penyebabnya, dan client berikutnya dalam rantai tidak akan lebih baik
    /// kalau masih berbagi pool yang sama.
    async fn jalankan_rantai(
        &self,
        video_id: &str,
        quality: Quality,
        mulai: Instant,
        client_filter: Option<&str>,
    ) -> Result<ResolvedStream, Vec<String>> {
        let mut alasan: Vec<String> = Vec::new();
        let mut sudah_segarkan = false;

        for profil in pilih_profil(client_filter) {
            if self
                .client_cooldown(profil.label, &Waktu::sekarang())
                .is_some()
            {
                tracing::info!(
                    video_id,
                    client = profil.label,
                    "client masih cooldown, dilewati"
                );
                continue;
            }
            let Some(batas) = sisa_anggaran(mulai.elapsed()) else {
                alasan.push(format!("{}: waktu resolve habis", profil.label));
                break;
            };
            let mut hasil_coba = self
                .coba_dengan_batas(&profil, video_id, quality, batas)
                .await;

            if let Err(e) = &hasil_coba {
                if !sudah_segarkan && klasifikasi(e) == KelasGalat::Jaringan {
                    sudah_segarkan = true;
                    tracing::warn!(
                        video_id,
                        client = profil.label,
                        error = %e,
                        "galat jaringan: bangun ulang client HTTP lalu ulangi client ini"
                    );
                    if self.segarkan_client() {
                        if let Some(batas) = sisa_anggaran(mulai.elapsed()) {
                            hasil_coba = self
                                .coba_dengan_batas(&profil, video_id, quality, batas)
                                .await;
                        }
                    }
                }
            }

            match hasil_coba {
                Ok(stream) => {
                    self.cooldown.write().remove(profil.label);
                    if alasan.is_empty() {
                        self.last_failure_reason.write().take();
                    }
                    if !alasan.is_empty() {
                        let catatan = format!("fallback {}: {}", profil.label, alasan.join(" | "));
                        tracing::info!(
                            video_id,
                            catatan = %catatan,
                            "InnerTube resolve berhasil via fallback"
                        );
                        if let Some(sink) = &self.error_sink {
                            *sink.write() = Some(catatan);
                        }
                    } else if let Some(sink) = &self.error_sink {
                        *sink.write() = None;
                    }
                    return Ok(stream);
                }
                Err(e) => {
                    tracing::warn!(
                        video_id,
                        client = profil.label,
                        error = %e,
                        "InnerTube client gagal"
                    );
                    // Cooldown hanya untuk client yang benar-benar kena bot-check;
                    // client lain tetap boleh dipakai request berikutnya.
                    if ada_bot_check(std::slice::from_ref(&e)) {
                        self.cooldown
                            .write()
                            .insert(profil.label, Waktu::sekarang().tenggat(COOLDOWN_CLIENT));
                    }
                    alasan.push(e);
                }
            }
        }
        Err(alasan)
    }

    /// Satu percobaan client dengan batas waktu `batas` (maks. [`PER_ATTEMPT_TIMEOUT`]).
    async fn coba_dengan_batas(
        &self,
        profil: &ClientProfil,
        video_id: &str,
        quality: Quality,
        batas: Duration,
    ) -> Result<ResolvedStream, String> {
        let batas = batas.min(PER_ATTEMPT_TIMEOUT);
        match tokio::time::timeout(batas, self.coba_client(profil, video_id, quality)).await {
            Ok(res) => res,
            Err(_) => Err(format!(
                "{}: timeout ({} dtk)",
                profil.label,
                batas.as_secs().max(1)
            )),
        }
    }

    /// Sisa cooldown untuk satu label client, kalau masih aktif.
    fn client_cooldown(&self, label: &'static str, sekarang: &Waktu) -> Option<Duration> {
        sisa_cooldown(self.cooldown.read().get(label).copied(), sekarang)
    }

    /// True hanya bila SEMUA client sedang cooldown — satu client yang kena
    /// bot-check tidak boleh memblokir rantai.
    fn semua_client_cooldown(&self, sekarang: &Waktu) -> bool {
        profil_client()
            .iter()
            .all(|p| self.client_cooldown(p.label, sekarang).is_some())
    }

    /// Sisa cooldown terlama (dipakai untuk pesan "coba lagi dalam N detik").
    fn sisa_cooldown_terlama(&self, sekarang: &Waktu) -> Option<Duration> {
        profil_client()
            .iter()
            .filter_map(|p| self.client_cooldown(p.label, sekarang))
            .max()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loudness_diambil_dari_player_config_lalu_format() {
        let res: PlayerResponse = serde_json::from_value(serde_json::json!({
            "playerConfig": { "audioConfig": { "loudnessDb": 3.25 } },
            "streamingData": { "adaptiveFormats": [ { "itag": 140, "loudnessDb": -1.0 } ] }
        }))
        .unwrap();
        let fmt = res.streaming_data.unwrap().adaptive_formats.remove(0);
        assert_eq!(
            baca_loudness(res.player_config.as_ref(), fmt.loudness_db.as_ref()),
            Some(3.25)
        );
        assert_eq!(baca_loudness(None, fmt.loudness_db.as_ref()), Some(-1.0));
        assert_eq!(baca_loudness(None, None), None);
        // Bentuk tak terduga tidak boleh menggagalkan parsing respons.
        let aneh: PlayerResponse = serde_json::from_value(serde_json::json!({
            "playerConfig": { "audioConfig": { "loudnessDb": "keras" } }
        }))
        .unwrap();
        assert_eq!(baca_loudness(aneh.player_config.as_ref(), None), None);
    }

    #[test]
    fn profil_client_berurutan_sesuai_prioritas() {
        let p = profil_client();
        let label: Vec<&str> = p.iter().map(|c| c.label).collect();
        assert_eq!(
            label,
            vec![
                "VISIONOS",
                "IOS_PRODUCER",
                "VISIONOS_26",
                "IOS",
                "ANDROID",
                "ANDROID_VR",
                "WEB_REMIX",
            ]
        );
        assert!(
            p.iter().all(|c| !c.label.contains("EMBEDDED")),
            "client embedded lama sudah mati, jangan dikembalikan"
        );
    }

    /// Versi client di-pin persis. Versi lebih baru (IOS 21.x / ANDROID 21.x /
    /// ANDROID_VR 1.71+) cenderung hanya memberi `signatureCipher`.
    #[test]
    fn versi_client_dipin_persis() {
        let p = profil_client();
        let pasangan: Vec<(&str, &str)> = p.iter().map(|c| (c.label, c.client_version)).collect();
        assert_eq!(
            pasangan,
            vec![
                ("VISIONOS", "1.02"),
                ("IOS_PRODUCER", "0.147.945"),
                ("VISIONOS_26", "1.02"),
                ("IOS", "20.10.4"),
                ("ANDROID", "20.10.38"),
                ("ANDROID_VR", "1.65.10"),
                ("WEB_REMIX", "1.20250301.01.00"),
            ]
        );
    }

    /// Cooldown berlaku per client: satu client yang kena bot-check tidak boleh
    /// memblokir client lain, dan status global hanya true saat semuanya habis.
    #[test]
    fn cooldown_per_client_bukan_global() {
        let r = InnerTubeResolver::new().unwrap();
        assert_eq!(profil_client().len(), 7, "7 client berurutan");
        let now = Waktu::sekarang();
        r.cooldown
            .write()
            .insert("IOS", now.tenggat(COOLDOWN_CLIENT));
        assert!(
            !r.sedang_cooldown(),
            "satu client cooldown ≠ semua cooldown"
        );
        assert!(r.client_cooldown("IOS", &now).is_some());
        assert!(r.client_cooldown("ANDROID", &now).is_none());

        for p in profil_client() {
            r.cooldown
                .write()
                .insert(p.label, now.tenggat(COOLDOWN_CLIENT));
        }
        assert!(r.sedang_cooldown());
        assert!(r.sisa_cooldown_terlama(&now).unwrap().as_secs() >= 19);

        // Cooldown kedaluwarsa → kembali false tanpa perlu dibersihkan manual.
        let basi = mundur(&now, COOLDOWN_CLIENT + Duration::from_secs(1)).tenggat(COOLDOWN_CLIENT);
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
                .klien()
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
        let now = Waktu::sekarang();
        let sisa = sisa_cooldown(Some(now.tenggat(Duration::from_secs(60))), &now).unwrap();
        assert!(sisa.as_secs() >= 59 && sisa.as_secs() <= 60);
        let lewat = mundur(&now, Duration::from_secs(61)).tenggat(Duration::from_secs(60));
        assert!(sisa_cooldown(Some(lewat), &now).is_none());
        assert!(sisa_cooldown(None, &now).is_none());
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
            // UA browser (VISIONOS_26) tidak memuat versi client InnerTube.
            if !p.user_agent.starts_with("Mozilla/") {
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
                    loudness_db: None,
                },
                FormatItem {
                    itag: Some(140),
                    url: Some("https://x/aac".into()),
                    mime_type: Some("audio/mp4; codecs=\"mp4a.40.2\"".into()),
                    bitrate: Some(128_000),
                    content_length: None,
                    approx_duration_ms: None,
                    audio_quality: None,
                    loudness_db: None,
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
                loudness_db: None,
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
                    loudness_db: None,
                },
                FormatItem {
                    itag: Some(137),
                    url: Some("https://x/video".into()),
                    mime_type: Some("video/mp4".into()),
                    bitrate: Some(2_000_000),
                    content_length: None,
                    approx_duration_ms: None,
                    audio_quality: None,
                    loudness_db: None,
                },
            ],
            hls_manifest_url: None,
            formats: vec![],
        };
        assert!(kumpulkan_kandidat_audio(streaming, Quality::High).is_empty());
    }

    // ---------------------------------------------------------------------
    // Ketahanan (Ronde 2): tidur CPU, koneksi zombie, pemulihan manual
    // ---------------------------------------------------------------------

    /// Geser sebuah `Waktu` ke masa lalu pada KEDUA jam.
    fn mundur(w: &Waktu, d: Duration) -> Waktu {
        Waktu {
            mono: w.mono.checked_sub(d).unwrap_or(w.mono),
            dinding_ms: w.dinding_ms - d.as_millis() as i64,
        }
    }

    /// Geser ke depan pada KEDUA jam.
    fn maju(w: &Waktu, d: Duration) -> Waktu {
        Waktu {
            mono: w.mono + d,
            dinding_ms: w.dinding_ms + d.as_millis() as i64,
        }
    }

    #[test]
    fn cooldown_tidak_bertahan_setelah_hp_tidur_semalaman() {
        // Bug asli: tenggat berbasis `Instant` ikut berhenti saat CPU tidur,
        // jadi cooldown 20 dtk masih "aktif" berjam-jam kemudian.
        let r = InnerTubeResolver::new().unwrap();
        let t0 = Waktu::sekarang();
        for p in profil_client() {
            r.cooldown
                .write()
                .insert(p.label, t0.tenggat(COOLDOWN_CLIENT));
        }
        assert!(r.semua_client_cooldown(&t0));

        // Pagi hari: jam monotonik hanya maju 3 dtk, jam dinding maju 8 jam.
        let pagi = Waktu {
            mono: t0.mono + Duration::from_secs(3),
            dinding_ms: t0.dinding_ms + 8 * 3_600_000,
        };
        assert!(!r.semua_client_cooldown(&pagi));
        assert!(r.sisa_cooldown_terlama(&pagi).is_none());
    }

    #[test]
    fn segarkan_client_menaikkan_generasi() {
        let r = InnerTubeResolver::new().unwrap();
        assert_eq!(r.generasi_client.load(Ordering::Relaxed), 0);
        assert!(r.segarkan_client());
        assert!(r.segarkan_client());
        assert_eq!(r.generasi_client.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn client_menganggur_lama_dibangun_ulang_tapi_yang_aktif_tidak() {
        let r = InnerTubeResolver::new().unwrap();
        let t0 = Waktu::sekarang();

        // Belum pernah dipakai: tidak ada yang perlu dibuang.
        r.segarkan_bila_menganggur(&t0);
        assert_eq!(r.generasi_client.load(Ordering::Relaxed), 0);

        *r.aktivitas_terakhir.lock() = Some(t0);
        r.segarkan_bila_menganggur(&maju(&t0, Duration::from_secs(30)));
        assert_eq!(
            r.generasi_client.load(Ordering::Relaxed),
            0,
            "baru 30 dtk: koneksi masih wajar"
        );

        // Tidur panjang: jam monotonik diam, jam dinding maju 6 jam.
        let bangun = Waktu {
            mono: t0.mono + Duration::from_secs(2),
            dinding_ms: t0.dinding_ms + 6 * 3_600_000,
        };
        r.segarkan_bila_menganggur(&bangun);
        assert_eq!(r.generasi_client.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn pulihkan_tanpa_kegagalan_tidak_menyentuh_apa_pun() {
        let r = InnerTubeResolver::new().unwrap();
        let t0 = Waktu::sekarang();
        r.visitor_data.write().simpan("101", "token".into(), t0);
        r.pulihkan_pada(&maju(&t0, Duration::from_secs(60)));
        assert_eq!(r.generasi_client.load(Ordering::Relaxed), 0);
        assert_eq!(
            r.visitor_data.read().ambil("101", &t0).as_deref(),
            Some("token"),
            "visitorData yang sehat tidak boleh dibuang tiap pilih lagu"
        );
    }

    #[test]
    fn pulihkan_mereset_keadaan_gagal_setelah_jeda_minimum() {
        let r = InnerTubeResolver::new().unwrap();
        let t0 = Waktu::sekarang();
        for p in profil_client() {
            r.cooldown
                .write()
                .insert(p.label, t0.tenggat(COOLDOWN_CLIENT));
        }
        *r.last_failure_reason.write() = Some("semua client InnerTube gagal: x".into());
        r.visitor_data.write().simpan("101", "basi".into(), t0);
        *r.gagal_sejak.lock() = Some(t0);

        // Ditekan beruntun tepat setelah gagal: diabaikan (anti-spam).
        r.pulihkan_pada(&maju(&t0, Duration::from_secs(1)));
        assert!(r.semua_client_cooldown(&t0));
        assert_eq!(r.generasi_client.load(Ordering::Relaxed), 0);

        // Setelah jeda minimum: bersih total.
        let nanti = maju(&t0, PULIHKAN_MIN_JEDA + Duration::from_secs(1));
        r.pulihkan_pada(&nanti);
        assert!(!r.semua_client_cooldown(&t0));
        assert!(r.last_failure_reason.read().is_none());
        assert!(r.visitor_data.read().ambil("101", &t0).is_none());
        assert_eq!(r.generasi_client.load(Ordering::Relaxed), 1);
        assert!(r.gagal_sejak.lock().is_none());

        // Panggilan kedua tanpa kegagalan baru: tidak melakukan apa-apa lagi.
        r.pulihkan_pada(&maju(&nanti, Duration::from_secs(60)));
        assert_eq!(r.generasi_client.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn anggaran_resolve_habis_sebelum_batas_keras_ffi() {
        assert!(
            ANGGARAN_RESOLVE < Duration::from_secs(25),
            "harus < batas FFI"
        );
        assert_eq!(sisa_anggaran(Duration::ZERO), Some(ANGGARAN_RESOLVE));
        assert!(sisa_anggaran(Duration::from_secs(21)).is_none());
        assert!(sisa_anggaran(Duration::from_secs(30)).is_none());
        assert!(sisa_anggaran(Duration::from_secs(10)).is_some());
    }

    // ---- Server InnerTube palsu (loopback) -------------------------------

    use std::sync::atomic::{AtomicBool, AtomicU32};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Perilaku server palsu yang bisa diubah di tengah tes.
    #[derive(Default)]
    struct Palsu {
        /// Berapa request `/player` pertama yang diputus tanpa jawaban
        /// (meniru soket zombie).
        putus_player: AtomicU32,
        /// Jawab `/player` dengan bot-check selama true.
        bot_check: AtomicBool,
        hit_player: AtomicU32,
        hit_visitor: AtomicU32,
        /// Jawaban `/player` khusus per `X-YouTube-Client-Name`.
        jawaban: Mutex<HashMap<&'static str, String>>,
        /// Tolak probe media dengan 403 (meniru pagar PO Token).
        probe_403: AtomicBool,
        /// Tolak semua request `/player` yang membawa header `Authorization` dengan 401.
        tolak_auth_401: AtomicBool,
    }

    /// Body `/player` yang menolak video dengan status + alasan tertentu.
    fn tolak(status: &str, alasan: &str) -> String {
        serde_json::json!({ "playabilityStatus": { "status": status, "reason": alasan } })
            .to_string()
    }

    async fn jalankan_palsu(palsu: Arc<Palsu>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let base_media = base.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    return;
                };
                let palsu = palsu.clone();
                let base = base_media.clone();
                tokio::spawn(async move {
                    // Baca kepala + body request.
                    let mut buf = Vec::new();
                    let mut tmp = [0u8; 4096];
                    let kepala_selesai = loop {
                        let n = sock.read(&mut tmp).await.unwrap_or(0);
                        if n == 0 {
                            return;
                        }
                        buf.extend_from_slice(&tmp[..n]);
                        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            break i + 4;
                        }
                    };
                    let kepala = String::from_utf8_lossy(&buf[..kepala_selesai]).to_string();
                    let panjang: usize = kepala
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse().unwrap_or(0))
                        })
                        .unwrap_or(0);
                    while buf.len() < kepala_selesai + panjang {
                        let n = sock.read(&mut tmp).await.unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&tmp[..n]);
                    }
                    let jalur = kepala.split_whitespace().nth(1).unwrap_or("/").to_string();

                    let (status, body) = if jalur.starts_with("/visitor")
                        || jalur.starts_with("/guide")
                    {
                        let n = palsu.hit_visitor.fetch_add(1, Ordering::SeqCst) + 1;
                        (
                            "200 OK",
                            format!(r#"{{"responseContext":{{"visitorData":"VD-{n}"}}}}"#),
                        )
                    } else if jalur.starts_with("/player") {
                        let n = palsu.hit_player.fetch_add(1, Ordering::SeqCst);
                        if n < palsu.putus_player.load(Ordering::SeqCst) {
                            return; // soket zombie: tutup tanpa jawaban
                        }
                        let nama_client = kepala
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("x-youtube-client-name:")
                                    .map(|v| v.trim().to_string())
                            })
                            .unwrap_or_default();
                        let khusus = palsu.jawaban.lock().get(nama_client.as_str()).cloned();
                        let ada_auth = kepala
                            .lines()
                            .any(|l| l.to_ascii_lowercase().starts_with("authorization:"));
                        if ada_auth && palsu.tolak_auth_401.load(Ordering::SeqCst) {
                            ("401 Unauthorized", r#"{"error":{"code":401}}"#.to_string())
                        } else if let Some(body) = khusus {
                            ("200 OK", body)
                        } else if palsu.bot_check.load(Ordering::SeqCst) {
                            (
                                "200 OK",
                                r#"{"playabilityStatus":{"status":"LOGIN_REQUIRED","reason":"Sign in to confirm you're not a bot"}}"#.to_string(),
                            )
                        } else {
                            (
                                "200 OK",
                                format!(
                                    r#"{{"playabilityStatus":{{"status":"OK"}},"streamingData":{{"adaptiveFormats":[{{"itag":140,"url":"{base}/media?clen=200000&expire=4102444800","mimeType":"audio/mp4; codecs=\"mp4a.40.2\"","bitrate":128000,"contentLength":"200000"}}]}}}}"#
                                ),
                            )
                        }
                    } else if palsu.probe_403.load(Ordering::SeqCst) {
                        ("403 Forbidden", "pagar".to_string())
                    } else {
                        // /media (probe Range)
                        ("206 Partial Content", "abcd".to_string())
                    };
                    let resp = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                    let _ = sock.shutdown().await;
                });
            }
        });
        base
    }

    impl InnerTubeResolver {
        fn untuk_uji(base: &str) -> Self {
            let mut r = InnerTubeResolver::new().unwrap();
            r.endpoints = Endpoints {
                player: format!("{base}/player"),
                visitor: format!("{base}/visitor"),
                guide: format!("{base}/guide"),
            };
            r
        }
    }

    #[tokio::test]
    async fn resolve_pulih_dari_soket_zombie_dengan_client_baru_di_tempat() {
        let palsu = Arc::new(Palsu::default());
        palsu.putus_player.store(1, Ordering::SeqCst);
        let base = jalankan_palsu(palsu.clone()).await;
        let r = InnerTubeResolver::untuk_uji(&base);

        let stream = r
            .resolve("vid-zombie", Quality::High)
            .await
            .expect("harus pulih setelah client dibangun ulang");
        assert_eq!(stream.client.as_deref(), Some("VISIONOS"));
        assert_eq!(
            r.generasi_client.load(Ordering::Relaxed),
            1,
            "galat jaringan harus membangun ulang client tepat sekali"
        );
        assert_eq!(palsu.hit_player.load(Ordering::SeqCst), 2);
        assert!(r.gagal_sejak.lock().is_none());
    }

    #[tokio::test]
    async fn resolve_semua_gagal_jaringan_mengulang_rantai_lalu_pulih_manual() {
        let palsu = Arc::new(Palsu::default());
        palsu.putus_player.store(10_000, Ordering::SeqCst);
        let base = jalankan_palsu(palsu.clone()).await;
        let r = InnerTubeResolver::untuk_uji(&base);

        let mulai = Instant::now();
        let err = r
            .resolve("vid-mati", Quality::High)
            .await
            .expect_err("jaringan mati total");
        assert!(mulai.elapsed() < Duration::from_secs(20));
        let teks = err.to_string();
        assert!(teks.contains("semua client InnerTube gagal"), "{teks}");
        assert!(r.gagal_sejak.lock().is_some());
        // Putaran 1 (client dibangun ulang di tempat) + buang_sesi + putaran 2.
        assert!(
            r.generasi_client.load(Ordering::Relaxed) >= 3,
            "generasi={}",
            r.generasi_client.load(Ordering::Relaxed)
        );
        // Galat jaringan bukan bot-check: tidak boleh menyalakan cooldown.
        assert!(!r.sedang_cooldown());

        // Jaringan pulih; COBA LAGI manual (dengan jeda minimum terlewati).
        palsu.putus_player.store(0, Ordering::SeqCst);
        r.pulihkan_pada(&maju(
            &Waktu::sekarang(),
            PULIHKAN_MIN_JEDA + Duration::from_secs(1),
        ));
        assert!(r.gagal_sejak.lock().is_none());
        let stream = r.resolve("vid-mati", Quality::High).await.expect("pulih");
        assert_eq!(stream.client.as_deref(), Some("VISIONOS"));
    }

    #[tokio::test]
    async fn bot_check_memicu_cooldown_dan_pulihkan_membukanya() {
        let palsu = Arc::new(Palsu::default());
        palsu.bot_check.store(true, Ordering::SeqCst);
        let base = jalankan_palsu(palsu.clone()).await;
        let r = InnerTubeResolver::untuk_uji(&base);

        let err = r.resolve("vid-bot", Quality::High).await.unwrap_err();
        assert!(err.to_string().contains("verifikasi bot"), "{err}");
        assert!(r.sedang_cooldown(), "semua client kena bot-check");

        // Selama cooldown, resolve gagal cepat tanpa menyentuh server.
        let hit = palsu.hit_player.load(Ordering::SeqCst);
        let err2 = r.resolve("vid-bot", Quality::High).await.unwrap_err();
        assert!(err2.to_string().contains("cooldown"), "{err2}");
        assert_eq!(palsu.hit_player.load(Ordering::SeqCst), hit);

        // Bot-check hilang (mis. ganti jaringan); user menekan COBA LAGI.
        palsu.bot_check.store(false, Ordering::SeqCst);
        r.pulihkan_pada(&maju(
            &Waktu::sekarang(),
            PULIHKAN_MIN_JEDA + Duration::from_secs(1),
        ));
        assert!(!r.sedang_cooldown());
        let ok = r.resolve("vid-bot", Quality::High).await.expect("pulih");
        assert_eq!(ok.client.as_deref(), Some("VISIONOS"));
    }

    /// Atur jawaban yang sama untuk semua client.
    fn semua_client(palsu: &Palsu, body: &str) {
        let mut j = palsu.jawaban.lock();
        for p in profil_client() {
            j.insert(p.header_nama, body.to_string());
        }
    }

    #[tokio::test]
    async fn unplayable_di_client_utama_jatuh_ke_ios_producer() {
        for status in ["UNPLAYABLE", "LOGIN_REQUIRED"] {
            let palsu = Arc::new(Palsu::default());
            palsu
                .jawaban
                .lock()
                .insert("101", tolak(status, "This video is not available"));
            let base = jalankan_palsu(palsu.clone()).await;
            let r = InnerTubeResolver::untuk_uji(&base);
            let stream = r.resolve("vid-topic", Quality::High).await.unwrap();
            assert_eq!(stream.client.as_deref(), Some("IOS_PRODUCER"), "{status}");
        }
    }

    #[tokio::test]
    async fn stream_kosong_jatuh_ke_client_berikutnya() {
        let palsu = Arc::new(Palsu::default());
        palsu.jawaban.lock().insert(
            "101",
            r#"{"playabilityStatus":{"status":"OK"},"streamingData":{"adaptiveFormats":[]}}"#
                .into(),
        );
        let base = jalankan_palsu(palsu.clone()).await;
        let r = InnerTubeResolver::untuk_uji(&base);
        let stream = r.resolve("vid-kosong", Quality::High).await.unwrap();
        assert_eq!(stream.client.as_deref(), Some("IOS_PRODUCER"));
    }

    #[tokio::test]
    async fn response_video_lain_ditolak() {
        let palsu = Arc::new(Palsu::default());
        palsu.jawaban.lock().insert(
            "101",
            r#"{"playabilityStatus":{"status":"OK"},"videoDetails":{"videoId":"videoLain"}}"#
                .into(),
        );
        let base = jalankan_palsu(palsu.clone()).await;
        let r = InnerTubeResolver::untuk_uji(&base);
        let stream = r.resolve("vid-asli", Quality::High).await.unwrap();
        assert_eq!(stream.client.as_deref(), Some("IOS_PRODUCER"));
    }

    #[tokio::test]
    async fn semua_client_menolak_video_jadi_permanen_tanpa_cooldown() {
        for (status, alasan, kode) in [
            ("UNPLAYABLE", "This video is not available", "[ditolak]"),
            ("LOGIN_REQUIRED", "Sign in to confirm your age", "[usia]"),
            ("LOGIN_REQUIRED", "This video is private", "[privat]"),
            (
                "UNPLAYABLE",
                "The uploader has not made this video available in your country",
                "[wilayah]",
            ),
            (
                "ERROR",
                "This video has been removed by the uploader",
                "[dihapus]",
            ),
        ] {
            let palsu = Arc::new(Palsu::default());
            semua_client(&palsu, &tolak(status, alasan));
            let base = jalankan_palsu(palsu.clone()).await;
            let r = InnerTubeResolver::untuk_uji(&base);
            let err = r.resolve("vid-tolak", Quality::High).await.unwrap_err();
            assert!(err.to_string().contains(kode), "{kode}: {err}");
            assert!(
                matches!(
                    err,
                    AppError::Stream {
                        permanent: true,
                        ..
                    }
                ),
                "{kode}: harus permanen"
            );
            assert!(!r.sedang_cooldown(), "{kode}: bukan bot-check");
            assert_eq!(
                palsu.hit_player.load(Ordering::SeqCst),
                profil_client().len() as u32,
                "{kode}: tiap client dicoba tepat sekali"
            );
        }
    }

    /// Kasus yang dulu tampil sebagai "video diblokir": client utama menolak,
    /// cadangan cuma memberi stream yang kena pagar PO Token.
    #[tokio::test]
    async fn campuran_penolakan_dan_probe_403_bukan_vonis_diblokir() {
        let palsu = Arc::new(Palsu::default());
        palsu
            .jawaban
            .lock()
            .insert("101", tolak("UNPLAYABLE", "This video is not available"));
        palsu.probe_403.store(true, Ordering::SeqCst);
        let base = jalankan_palsu(palsu.clone()).await;
        let r = InnerTubeResolver::untuk_uji(&base);
        let err = r.resolve("vid-campur", Quality::High).await.unwrap_err();
        let teks = err.to_string();
        assert!(teks.contains("[sumber]"), "{teks}");
        assert!(!teks.contains("[ditolak]"), "{teks}");
        assert!(matches!(
            err,
            AppError::Stream {
                permanent: false,
                ..
            }
        ));
    }

    /// Penolakan karena client usang bukan penolakan videonya.
    #[tokio::test]
    async fn client_usang_bukan_video_ditolak() {
        let palsu = Arc::new(Palsu::default());
        semua_client(
            &palsu,
            &tolak(
                "UNPLAYABLE",
                "The following content is not available on this app.",
            ),
        );
        let base = jalankan_palsu(palsu.clone()).await;
        let r = InnerTubeResolver::untuk_uji(&base);
        let err = r.resolve("vid-usang", Quality::High).await.unwrap_err();
        assert!(err.to_string().contains("[sumber]"), "{err}");
    }

    #[tokio::test]
    async fn visitor_data_kedaluwarsa_diambil_ulang_tapi_yang_segar_dipakai_ulang() {
        let palsu = Arc::new(Palsu::default());
        let base = jalankan_palsu(palsu.clone()).await;
        let r = InnerTubeResolver::untuk_uji(&base);

        r.resolve("vid-a", Quality::High).await.unwrap();
        assert_eq!(palsu.hit_visitor.load(Ordering::SeqCst), 1);
        r.resolve("vid-b", Quality::High).await.unwrap();
        assert_eq!(
            palsu.hit_visitor.load(Ordering::SeqCst),
            1,
            "dalam TTL: cache dipakai ulang"
        );

        // Entri dibuat 2 jam lalu → melewati TTL 1 jam.
        let basi = mundur(&Waktu::sekarang(), Duration::from_secs(2 * 3_600));
        r.visitor_data.write().simpan("101", "VD-lama".into(), basi);
        r.resolve("vid-c", Quality::High).await.unwrap();
        assert_eq!(
            palsu.hit_visitor.load(Ordering::SeqCst),
            2,
            "melewati TTL: visitorData diambil ulang"
        );
    }

    #[test]
    fn durasi_dari_format_lalu_video_details() {
        let detail = serde_json::json!({ "lengthSeconds": "213" });
        assert_eq!(baca_durasi_ms(Some("212987"), Some(&detail)), Some(212_987));
        assert_eq!(baca_durasi_ms(None, Some(&detail)), Some(213_000));
        assert_eq!(baca_durasi_ms(Some("0"), Some(&detail)), Some(213_000));
        let nol = serde_json::json!({ "lengthSeconds": "0" });
        assert_eq!(baca_durasi_ms(None, Some(&nol)), None);
        assert_eq!(baca_durasi_ms(None, None), None);
    }

    #[test]
    fn pilih_profil_rotasi_exclude_dan_prioritas() {
        let ex: Vec<&str> = pilih_profil(Some("exclude:VISIONOS,IOS_PRODUCER"))
            .into_iter()
            .map(|p| p.label)
            .collect();
        assert!(!ex.contains(&"VISIONOS"));
        assert!(!ex.contains(&"IOS_PRODUCER"));
        assert_eq!(ex.first().copied(), Some("VISIONOS_26"));

        let prio: Vec<&str> = pilih_profil(Some("android,ios"))
            .into_iter()
            .map(|p| p.label)
            .collect();
        assert_eq!(prio[0], "IOS");
        assert_eq!(prio[1], "ANDROID");
    }

    #[tokio::test]
    async fn fallback_client_saat_utama_unplayable_dan_exclude_client() {
        let palsu = Arc::new(Palsu::default());
        palsu
            .jawaban
            .lock()
            .insert("101", tolak("UNPLAYABLE", "Video unavailable"));
        let base = jalankan_palsu(palsu.clone()).await;
        let r = InnerTubeResolver::untuk_uji(&base);

        // VISIONOS (101) UNPLAYABLE -> otomatis jatuh ke IOS_PRODUCER (92).
        let stream = r.resolve("vid-fb", Quality::High).await.unwrap();
        assert_eq!(stream.client.as_deref(), Some("IOS_PRODUCER"));

        // Simulasikan googlevideo 403 untuk IOS_PRODUCER -> exclude keduanya.
        let stream2 = r
            .resolve_with_client(
                "vid-fb",
                Quality::High,
                "exclude:VISIONOS,IOS_PRODUCER,VISIONOS_26",
            )
            .await
            .unwrap();
        assert_eq!(stream2.client.as_deref(), Some("IOS"));
    }

    struct MockAuthProvider {
        refresh_calls: AtomicU32,
    }

    #[async_trait]
    impl InnerTubeAuthProvider for MockAuthProvider {
        async fn current_token(&self) -> Option<String> {
            Some("expired-token".to_string())
        }
        async fn refresh_token(&self) -> Option<String> {
            self.refresh_calls.fetch_add(1, Ordering::SeqCst);
            Some("still-bad-token".to_string())
        }
    }

    #[tokio::test]
    async fn oauth_ditolak_refresh_sekali_lalu_fallback_anonim() {
        let palsu = Arc::new(Palsu::default());
        palsu.tolak_auth_401.store(true, Ordering::SeqCst);
        let base = jalankan_palsu(palsu.clone()).await;
        let auth = Arc::new(MockAuthProvider {
            refresh_calls: AtomicU32::new(0),
        });
        let r = InnerTubeResolver::untuk_uji(&base).with_auth_provider(auth.clone());

        let stream = r.resolve("vid-oauth", Quality::High).await.unwrap();
        assert_eq!(stream.client.as_deref(), Some("VISIONOS"));
        assert_eq!(
            auth.refresh_calls.load(Ordering::SeqCst),
            1,
            "refresh token dicoba tepat sekali sebelum fallback anonim"
        );
        // 1 (token awal 401) + 1 (token refresh 401) + 1 (anonim 200) = 3 hit.
        assert_eq!(palsu.hit_player.load(Ordering::SeqCst), 3);
    }
}
