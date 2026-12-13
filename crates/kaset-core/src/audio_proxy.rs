//! Proxy HTTP audio lokal untuk Android.
//!
//! ## Arsitektur
//!
//! Server TCP di `127.0.0.1:<port acak>` yang menarik stream dari
//! `googlevideo.com` per potongan **bounded** (512 KB pertama untuk start cepat
//! dan mengetahui `Content-Range`, lalu 1 MB per potongan) ke dalam `StreamBuffer`
//! di RAM. Mendukung baik audio-only (`itag=140`) maupun progresif (`itag=18`
//! tanpa parameter `clen` dan dengan redirect 302).
//!
//! Elemen `<audio>` di WebView membaca seluruh range request (termasuk koneksi
//! kedua setelah buffer awal Chromium penuh, maupun seek maju-mundur) langsung
//! dari `StreamBuffer` lokal di RAM.

use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use parking_lot::RwLock;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

/// Jumlah maksimum stream yang diingat di registry.
const KAPASITAS: usize = 32;

/// Jumlah maksimum buffer in-memory penuh yang aktif (hemat RAM di Android,
/// termasuk jika fallback memakai `itag=18` berukuran ~10-15 MB).
const MAKS_BUFFER_AKTIF: usize = 2;

/// Batas ukuran header request yang dibaca.
const MAKS_HEADER: usize = 8 * 1024;

/// Potongan pertama (512 KB) agar pemutaran mulai cepat & langsung mendapat `Content-Range`.
const CHUNK_AWAL: u64 = 512 * 1024;

/// Potongan berikutnya (1 MB) agar hemat roundtrip sekaligus bebas throttling.
/// Dipakai jalur fallback saat total byte belum diketahui / server menolak Range.
const CHUNK_LANJUT: u64 = 1024 * 1024;

/// Batas waktu diam (idle read) per potongan byte dari socket upstream.
const IDLE_READ_TIMEOUT: Duration = Duration::from_secs(15);

/// Batas maksimum ukuran stream yang ditampung di RAM (128 MB) untuk mencegah OOM.
const MAKS_BUFFER_BYTES: u64 = 128 * 1024 * 1024;

/// In-memory stream buffer untuk melayani elemen `<audio>` WebView secara lokal.
pub struct StreamBuffer {
    pub data: RwLock<Vec<u8>>,
    pub total_len: AtomicU64,
    pub content_type: RwLock<String>,
    pub selesai: AtomicBool,
    pub gagal: RwLock<Option<String>>,
    pub kode_gagal: AtomicU16,
    pub notify: Arc<Notify>,
    pub downloader_aktif: AtomicBool,
    pub generasi: AtomicU64,
}

impl StreamBuffer {
    pub fn baru(mime: String) -> Self {
        Self {
            data: RwLock::new(Vec::with_capacity(512 * 1024)),
            total_len: AtomicU64::new(0),
            content_type: RwLock::new(mime),
            selesai: AtomicBool::new(false),
            gagal: RwLock::new(None),
            kode_gagal: AtomicU16::new(0),
            notify: Arc::new(Notify::new()),
            downloader_aktif: AtomicBool::new(false),
            generasi: AtomicU64::new(0),
        }
    }

    pub fn bersihkan(&self) {
        self.generasi.fetch_add(1, Ordering::AcqRel);
        let mut d = self.data.write();
        d.clear();
        d.shrink_to_fit();
        self.total_len.store(0, Ordering::Relaxed);
        self.selesai.store(false, Ordering::Relaxed);
        *self.gagal.write() = None;
        self.kode_gagal.store(0, Ordering::Relaxed);
        self.downloader_aktif.store(false, Ordering::Relaxed);
        self.notify.notify_waiters();
    }
}

/// Satu stream terdaftar.
#[derive(Clone)]
struct Entri {
    url: String,
    user_agent: String,
    #[allow(dead_code)]
    mime: String,
    client: String,
    /// Jika true, pakai query param `&range=start-end`;
    /// default false = pakai header HTTP `Range: bytes=start-end` (mengembalikan
    /// `206` + `Content-Range` sehingga bekerja walau URL tanpa `clen` seperti `itag=18`).
    prefer_query_range: Arc<AtomicBool>,
    buffer: Arc<StreamBuffer>,
}

/// Registry id → entri, plus urutan penyisipan untuk evict yang tertua.
struct Registry {
    peta: HashMap<String, Arc<Entri>>,
    urutan: VecDeque<String>,
    urutan_buffer: VecDeque<String>,
}

impl Registry {
    fn baru() -> Self {
        Self {
            peta: HashMap::new(),
            urutan: VecDeque::new(),
            urutan_buffer: VecDeque::new(),
        }
    }

    fn masukkan(&mut self, id: String, entri: Arc<Entri>) {
        if self.peta.insert(id.clone(), entri).is_none() {
            self.urutan.push_back(id.clone());
        }
        self.urutan_buffer.push_back(id);

        while self.urutan_buffer.len() > MAKS_BUFFER_AKTIF {
            if let Some(tua) = self.urutan_buffer.pop_front() {
                if let Some(e) = self.peta.get(&tua) {
                    e.buffer.bersihkan();
                }
            } else {
                break;
            }
        }

        while self.peta.len() > KAPASITAS {
            if let Some(tua) = self.urutan.pop_front() {
                self.peta.remove(&tua);
            } else {
                break;
            }
        }
    }

    fn ambil(&self, id: &str) -> Option<Arc<Entri>> {
        self.peta.get(id).cloned()
    }
}

/// Riwayat diagnostik singkat yang bisa dibaca panel DBG.
#[derive(Default)]
pub struct StatusProxy {
    pub request_terakhir: String,
    pub upstream_terakhir: String,
    pub jumlah_request: u64,
}

struct Proxy {
    port: u16,
    pub status: Arc<RwLock<StatusProxy>>,
    registry: RwLock<Registry>,
    client: reqwest::Client,
    error_sink: Arc<RwLock<Option<String>>>,
}

static PROXY: OnceLock<Arc<Proxy>> = OnceLock::new();

/// Jalankan proxy. Aman dipanggil lebih dari sekali; hanya pemanggilan pertama yang efektif.
pub async fn mulai(
    error_sink: Arc<RwLock<Option<String>>>,
    status: Arc<RwLock<StatusProxy>>,
) -> Option<u16> {
    if PROXY.get().is_some() {
        return None;
    }

    let addr: SocketAddr = "127.0.0.1:0".parse().expect("alamat loopback valid");
    let listener = match TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!(error = %e, "proxy audio gagal bind; pemutaran pakai URL langsung");
            return None;
        }
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    if port == 0 {
        tracing::warn!("proxy audio tidak mendapat port");
        return None;
    }

    // Tanpa total request timeout supaya download di sinyal seluler lambat
    // tidak diputus paksa; deteksi macet ditangani lewat IDLE_READ_TIMEOUT per chunk.
    let client =
        match crate::http_client::build_streaming_client(None, Some(Duration::from_secs(15))) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(error = %e, "proxy audio gagal membuat HTTP client");
                return None;
            }
        };

    let proxy = Arc::new(Proxy {
        port,
        status,
        registry: RwLock::new(Registry::baru()),
        client,
        error_sink,
    });

    if PROXY.set(proxy.clone()).is_err() {
        return None;
    }

    tracing::info!(port, "proxy audio lokal aktif");

    tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((stream, _peer)) => {
                    let p = proxy.clone();
                    tokio::spawn(async move {
                        if let Err(e) = layani(p, stream).await {
                            tracing::debug!(error = %e, "koneksi proxy audio berakhir");
                        }
                    });
                }
                Err(e) => {
                    tracing::warn!(error = %e, "proxy audio gagal accept");
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
            }
        }
    });

    Some(port)
}

/// Deteksi label client YouTube untuk diagnostik panel DBG.
fn deteksi_client(client_opt: Option<&str>, user_agent: &str, url: &str) -> String {
    if let Some(c) = client_opt {
        if !c.trim().is_empty() {
            return c.trim().to_string();
        }
    }
    if user_agent.contains("com.google.android.apps.youtube.vr.oculus/1.60")
        || user_agent.contains("com.google.android.apps.youtube.vr.oculus/1.71")
        || user_agent.contains("com.google.android.apps.youtube.vr.oculus/1.65")
    {
        "ANDROID_VR".to_string()
    } else if user_agent.contains("com.google.android.apps.youtube.vr.oculus") {
        "ANDROID_VR_ALT".to_string()
    } else if user_agent.contains("com.google.android.apps.youtube.music") {
        "ANDROID_MUSIC".to_string()
    } else if user_agent.contains("com.google.ios.youtube") {
        "IOS".to_string()
    } else if user_agent.contains("com.google.android.youtube") {
        "ANDROID".to_string()
    } else if let Some(c) = ekstrak_query_param(url, "c") {
        c
    } else {
        "UNKNOWN".to_string()
    }
}

/// Daftarkan stream dan kembalikan URL lokalnya, atau `None` kalau proxy tidak berjalan.
pub fn daftar(url: &str, user_agent: &str, mime: &str, client: Option<&str>) -> Option<String> {
    let proxy = PROXY.get()?;
    let id = uuid::Uuid::new_v4().simple().to_string();
    let client_label = deteksi_client(client, user_agent, url);
    let entri = Arc::new(Entri {
        url: url.to_string(),
        user_agent: user_agent.to_string(),
        mime: mime.to_string(),
        client: client_label,
        prefer_query_range: Arc::new(AtomicBool::new(false)),
        buffer: Arc::new(StreamBuffer::baru(mime.to_string())),
    });
    proxy.registry.write().masukkan(id.clone(), entri);
    Some(format!("http://127.0.0.1:{}/stream/{}", proxy.port, id))
}

/// Port proxy, untuk log/diagnostik.
pub fn port() -> Option<u16> {
    PROXY.get().map(|p| p.port)
}

fn catat_error(sink: &Arc<RwLock<Option<String>>>, pesan: String) {
    tracing::warn!(error = %pesan, "proxy audio gagal");
    *sink.write() = Some(pesan);
}

fn catat_request(status: &Arc<RwLock<StatusProxy>>, metode: &str, path: &str) {
    let mut s = status.write();
    s.jumlah_request += 1;
    let p = if path.len() > 32 { &path[..32] } else { path };
    s.request_terakhir = format!("#{} {metode} {p}", s.jumlah_request);
}

fn catat_upstream(status: &Arc<RwLock<StatusProxy>>, isi: String) {
    status.write().upstream_terakhir = isi;
}

/// Catat kegagalan downloader (baik di awal maupun di tengah lagu) ke
/// `StreamBuffer` sekaligus ke panel DBG agar tidak pernah gagal diam-diam.
fn lapor_gagal_downloader(
    proxy: &Proxy,
    entri: &Entri,
    kode: u16,
    offset: u64,
    known_total: u64,
    pesan: String,
) {
    let itag_val = ekstrak_itag(&entri.url)
        .map(|i| i.to_string())
        .unwrap_or_else(|| "?".into());
    let diag = format!(
        "upstream {kode} client={} itag={itag_val} offset={offset}/{known_total}: {pesan}",
        entri.client
    );
    catat_upstream(&proxy.status, diag.clone());
    catat_error(&proxy.error_sink, format!("proxy audio: {diag}"));
    *entri.buffer.gagal.write() = Some(pesan);
    entri.buffer.kode_gagal.store(kode, Ordering::Relaxed);
    entri.buffer.notify.notify_waiters();
}

/// Snapshot status untuk command Tauri.
pub fn status_snapshot() -> Option<(String, String, u64)> {
    let p = PROXY.get()?;
    let s = p.status.read();
    Some((
        s.request_terakhir.clone(),
        s.upstream_terakhir.clone(),
        s.jumlah_request,
    ))
}

/// Tangani satu koneksi HTTP menggunakan `StreamBuffer` in-memory.
async fn layani(proxy: Arc<Proxy>, mut stream: TcpStream) -> std::io::Result<()> {
    let mentah = match baca_header(&mut stream).await {
        Some(h) => h,
        None => return Ok(()),
    };

    // Mitigasi DNS rebinding: siapa pun bisa membuat nama host yang menunjuk ke
    // 127.0.0.1, tapi browser tetap mengirim `Host` nama itu. Hanya terima
    // loopback dengan port proxy ini.
    if !host_diizinkan(cari_header(&mentah, "host").as_deref(), proxy.port) {
        return balas_kosong(&mut stream, 403, "Forbidden").await;
    }

    let (metode, path) = match parse_request_line(&mentah) {
        Some(v) => v,
        None => return balas_kosong(&mut stream, 400, "Bad Request").await,
    };

    catat_request(&proxy.status, &metode, &path);

    if metode == "OPTIONS" {
        let resp = "HTTP/1.1 204 No Content\r\n\
             Access-Control-Allow-Origin: *\r\n\
             Access-Control-Allow-Methods: GET, HEAD, OPTIONS\r\n\
             Access-Control-Allow-Headers: Range\r\n\
             Access-Control-Max-Age: 86400\r\n\
             Cross-Origin-Resource-Policy: cross-origin\r\n\
             Content-Length: 0\r\n\
             Connection: close\r\n\r\n";
        stream.write_all(resp.as_bytes()).await?;
        return stream.flush().await;
    }

    if metode != "GET" && metode != "HEAD" {
        return balas_kosong(&mut stream, 405, "Method Not Allowed").await;
    }

    let id = match ekstrak_id(&path) {
        Some(i) => i,
        None => return balas_kosong(&mut stream, 404, "Not Found").await,
    };

    let entri = {
        let reg = proxy.registry.read();
        reg.ambil(id)
    };
    let entri = match entri {
        Some(e) => e,
        None => return balas_kosong(&mut stream, 404, "Not Found").await,
    };

    pastikan_mengunduh(proxy.clone(), entri.clone());

    let buf = &entri.buffer;

    // Tunggu sampai chunk pertama berhasil dibuka sehingga total_len valid.
    let total_len = {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        loop {
            let error_kode: Option<u16> = {
                let gagal = buf.gagal.read();
                gagal.as_ref().map(|_| {
                    let kode = buf.kode_gagal.load(Ordering::Relaxed);
                    if kode > 0 {
                        kode
                    } else {
                        502
                    }
                })
            };
            if let Some(kode_resp) = error_kode {
                return balas_kosong(&mut stream, kode_resp, alasan_frasa(kode_resp)).await;
            }
            let tl = buf.total_len.load(Ordering::Acquire);
            if tl > 0 {
                break tl;
            }
            if buf.selesai.load(Ordering::Acquire) {
                catat_upstream(&proxy.status, "upstream selesai dengan 0 byte".into());
                return balas_kosong(&mut stream, 502, "Bad Gateway").await;
            }
            if tokio::time::Instant::now() >= deadline {
                catat_upstream(&proxy.status, "timeout menunggu total_len".into());
                return balas_kosong(&mut stream, 504, "Gateway Timeout").await;
            }
            tokio::select! {
                _ = buf.notify.notified() => {}
                _ = tokio::time::sleep(Duration::from_millis(50)) => {}
            }
        }
    };

    let range = cari_header(&mentah, "range");
    let (target_start, target_end, resp_status) = if let Some((s, e_opt)) =
        range.as_deref().and_then(parse_range_header)
    {
        let end = e_opt.map(|e| e.min(total_len - 1)).unwrap_or(total_len - 1);
        if s >= total_len || end < s {
            let r = format!(
                "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total_len}\r\nContent-Length: 0\r\nAccess-Control-Allow-Origin: *\r\nCross-Origin-Resource-Policy: cross-origin\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(r.as_bytes()).await?;
            return stream.flush().await;
        }
        (s, end, 206u16)
    } else {
        (0u64, total_len - 1, 200u16)
    };

    let content_len = target_end - target_start + 1;
    let content_type = buf.content_type.read().clone();
    let resp_frasa = alasan_frasa(resp_status);

    let itag_val = ekstrak_itag(&entri.url)
        .map(|i| i.to_string())
        .unwrap_or_else(|| "?".into());
    let diag = format!(
        "upstream {resp_status} client={} itag={itag_val} req_range={} ({content_type}, len={content_len})",
        entri.client,
        range.as_deref().unwrap_or("none"),
    );
    catat_upstream(&proxy.status, diag);

    let mut kepala = String::with_capacity(512);
    kepala.push_str(&format!("HTTP/1.1 {resp_status} {resp_frasa}\r\n"));
    kepala.push_str(&format!("Content-Type: {content_type}\r\n"));
    kepala.push_str(&format!("Content-Length: {content_len}\r\n"));
    if resp_status == 206 {
        kepala.push_str(&format!(
            "Content-Range: bytes {target_start}-{target_end}/{total_len}\r\n"
        ));
    }
    kepala.push_str("Accept-Ranges: bytes\r\n");
    kepala.push_str("Access-Control-Allow-Origin: *\r\n");
    // CORP `same-site` akan memblokir pemutaran: origin WebView Tauri
    // (`http://tauri.localhost`) bukan same-site dengan `127.0.0.1`. Karena itu
    // yang dipakai `cross-origin`, dan perlindungan terhadap situs lain
    // bertumpu pada validasi Host di atas + id stream UUID yang tak bisa ditebak.
    kepala.push_str("Cross-Origin-Resource-Policy: cross-origin\r\n");
    kepala.push_str("Connection: close\r\n\r\n");

    stream.write_all(kepala.as_bytes()).await?;
    stream.flush().await?;

    if metode == "HEAD" {
        return Ok(());
    }

    let mut cursor = target_start;
    while cursor <= target_end {
        let maybe_slice = {
            let data = buf.data.read();
            let tersedia = data.len() as u64;
            if cursor < tersedia {
                let chunk_end = (cursor + 65536).min(target_end + 1).min(tersedia);
                Some((
                    data[cursor as usize..chunk_end as usize].to_vec(),
                    chunk_end,
                ))
            } else {
                None
            }
        };

        if let Some((slice, chunk_end)) = maybe_slice {
            if stream.write_all(&slice).await.is_err() {
                tracing::debug!(cursor, "klien menutup koneksi saat streaming buffer");
                return Ok(());
            }
            cursor = chunk_end;
        } else if buf.gagal.read().is_some() {
            tracing::warn!(
                cursor,
                target_end,
                "downloader gagal saat streaming ke klien"
            );
            break;
        } else if buf.selesai.load(Ordering::Acquire) {
            break;
        } else {
            tokio::select! {
                _ = buf.notify.notified() => {}
                _ = tokio::time::sleep(Duration::from_millis(50)) => {}
            }
        }
    }

    let _ = stream.flush().await;
    Ok(())
}

/// Pastikan tepat 1 background downloader berjalan untuk entri ini.
fn pastikan_mengunduh(proxy: Arc<Proxy>, entri: Arc<Entri>) {
    if entri
        .buffer
        .downloader_aktif
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    tokio::spawn(async move {
        jalankan_downloader(proxy, entri).await;
    });
}

/// Background downloader: mengunduh stream ke `StreamBuffer` per potongan
/// bounded (512 KB pertama agar start instan & langsung tahu `Content-Range`,
/// lalu 1 MB per potongan sampai 100% selesai).
async fn jalankan_downloader(proxy: Arc<Proxy>, entri: Arc<Entri>) {
    let buf = &entri.buffer;
    let gen = buf.generasi.load(Ordering::Acquire);
    let mut known_total = ekstrak_clen(&entri.url).unwrap_or(0);
    if known_total > MAKS_BUFFER_BYTES {
        lapor_gagal_downloader(
            &proxy,
            &entri,
            502,
            0,
            known_total,
            "ukuran stream melebihi batas memori".to_string(),
        );
        return;
    }
    let mut offset: u64 = 0;
    let mut percobaan_gagal: u32 = 0;
    // Pipeline Range hanya dicoba sekali; kalau server menolak, sisanya
    // diunduh sekuensial tanpa mencoba lagi tiap iterasi.
    let mut pipeline_dicoba = false;

    loop {
        if buf.generasi.load(Ordering::Acquire) != gen {
            return;
        }
        if known_total > 0 && offset >= known_total {
            buf.selesai.store(true, Ordering::Release);
            buf.notify.notify_waiters();
            tracing::debug!(
                offset,
                total = known_total,
                client = %entri.client,
                "downloader selesai 100%"
            );
            return;
        }

        // Setelah total diketahui (chunk pertama selesai), lanjutkan sisanya
        // dengan pipeline 2 rentang paralel 2 MB. Jatuh ke jalur sekuensial
        // kalau server mengabaikan `Range`.
        if !pipeline_dicoba && known_total > 0 && offset > 0 {
            pipeline_dicoba = true;
            match unduh_sisa_pipeline(&proxy, &entri, buf, offset, known_total, gen).await {
                HasilPipeline::Selesai(total) => {
                    if buf.generasi.load(Ordering::Acquire) != gen {
                        return;
                    }
                    buf.selesai.store(true, Ordering::Release);
                    buf.notify.notify_waiters();
                    tracing::debug!(
                        total,
                        client = %entri.client,
                        "downloader selesai 100% (pipeline Range)"
                    );
                    return;
                }
                HasilPipeline::TidakDidukung(posisi) => {
                    tracing::debug!(
                        posisi,
                        "server tidak mendukung Range chunk; kembali ke unduh sekuensial"
                    );
                    offset = posisi;
                }
                HasilPipeline::Gagal(kode, pesan) => {
                    lapor_gagal_downloader(&proxy, &entri, kode, offset, known_total, pesan);
                    return;
                }
            }
        }

        let ukuran_chunk = if offset == 0 {
            CHUNK_AWAL
        } else {
            CHUNK_LANJUT
        };
        let req_end = if known_total > 0 {
            offset.saturating_add(ukuran_chunk - 1).min(known_total - 1)
        } else {
            offset.saturating_add(ukuran_chunk - 1)
        };
        let expected_len = req_end - offset + 1;

        match ambil_range_upstream(&proxy.client, &entri, offset, req_end, known_total > 0).await {
            Err((kode, pesan)) => {
                percobaan_gagal += 1;
                if (kode == 403 && offset == 0) || percobaan_gagal >= 3 {
                    lapor_gagal_downloader(&proxy, &entri, kode, offset, known_total, pesan);
                    return;
                }
                tracing::warn!(
                    kode,
                    offset,
                    percobaan_gagal,
                    %pesan,
                    "request upstream gagal; mencoba ulang"
                );
                tokio::time::sleep(Duration::from_millis(300 * percobaan_gagal as u64)).await;
            }
            Ok((mut resp, used_query_range)) => {
                if offset == 0 {
                    if let Some(ct) = resp
                        .headers()
                        .get(reqwest::header::CONTENT_TYPE)
                        .and_then(|v| v.to_str().ok())
                    {
                        *buf.content_type.write() = ct.to_string();
                    }
                }

                let full_unranged = resp.status() == reqwest::StatusCode::OK && !used_query_range;
                if let Some(cr_total) = resp
                    .headers()
                    .get(reqwest::header::CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .and_then(parse_content_range_total)
                {
                    known_total = cr_total;
                } else if known_total == 0 && full_unranged && offset == 0 {
                    if let Some(cl) = resp.content_length() {
                        known_total = cl;
                    }
                }

                if known_total > MAKS_BUFFER_BYTES {
                    lapor_gagal_downloader(
                        &proxy,
                        &entri,
                        502,
                        offset,
                        known_total,
                        "ukuran stream melebihi batas memori".to_string(),
                    );
                    return;
                }
                if known_total > 0 && buf.total_len.load(Ordering::Relaxed) == 0 {
                    buf.total_len.store(known_total, Ordering::Release);
                    buf.notify.notify_waiters();
                }

                let mut written_this_req: u64 = 0;
                let mut stream_err = false;
                // Server membalas 200 penuh untuk permintaan offset > 0:
                // buang `offset` byte pertama agar tidak menulis byte 0 ke posisi offset.
                let mut sisa_buang = if full_unranged { offset } else { 0 };
                loop {
                    match tokio::time::timeout(IDLE_READ_TIMEOUT, resp.chunk()).await {
                        Ok(Ok(Some(bytes))) => {
                            if bytes.is_empty() {
                                continue;
                            }
                            let slice = if sisa_buang > 0 {
                                let (sisa, tersisa) = potong_awalan(&bytes, sisa_buang);
                                sisa_buang = tersisa;
                                if sisa.is_empty() {
                                    continue;
                                }
                                sisa
                            } else if full_unranged {
                                &bytes[..]
                            } else {
                                let sisa = (expected_len - written_this_req) as usize;
                                if sisa == 0 {
                                    break;
                                }
                                &bytes[..bytes.len().min(sisa)]
                            };
                            if offset.saturating_add(slice.len() as u64) > MAKS_BUFFER_BYTES {
                                lapor_gagal_downloader(
                                    &proxy,
                                    &entri,
                                    502,
                                    offset,
                                    known_total,
                                    "ukuran stream melebihi batas memori".to_string(),
                                );
                                return;
                            }
                            {
                                let mut data = buf.data.write();
                                if buf.generasi.load(Ordering::Acquire) != gen {
                                    return;
                                }
                                data.extend_from_slice(slice);
                            }
                            let n = slice.len() as u64;
                            written_this_req += n;
                            offset += n;
                            buf.notify.notify_waiters();

                            if !full_unranged && written_this_req >= expected_len {
                                break;
                            }
                        }
                        Ok(Ok(None)) => break,
                        Ok(Err(e)) => {
                            tracing::warn!(
                                offset,
                                total = known_total,
                                error = %e,
                                "stream upstream terputus; akan lanjut dari offset terakhir"
                            );
                            stream_err = true;
                            break;
                        }
                        Err(_) => {
                            tracing::warn!(
                                offset,
                                total = known_total,
                                "idle timeout saat membaca upstream; akan lanjut dari offset terakhir"
                            );
                            stream_err = true;
                            break;
                        }
                    }
                }

                if full_unranged && !stream_err {
                    if known_total == 0 {
                        known_total = offset;
                        buf.total_len.store(known_total, Ordering::Release);
                    }
                    buf.selesai.store(true, Ordering::Release);
                    buf.notify.notify_waiters();
                    return;
                }

                if written_this_req > 0 {
                    percobaan_gagal = 0;
                    if !stream_err && known_total == 0 && written_this_req < expected_len {
                        known_total = offset;
                        buf.total_len.store(known_total, Ordering::Release);
                        buf.selesai.store(true, Ordering::Release);
                        buf.notify.notify_waiters();
                        return;
                    }
                } else {
                    percobaan_gagal += 1;
                    if percobaan_gagal >= 3 {
                        lapor_gagal_downloader(
                            &proxy,
                            &entri,
                            502,
                            offset,
                            known_total,
                            format!("upstream mengirim 0 byte / timeout di offset={offset}"),
                        );
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(300 * percobaan_gagal as u64)).await;
                }
            }
        }
    }
}

/// Hasil pipeline unduhan chunk paralel.
enum HasilPipeline {
    /// Semua sisa byte sudah ditulis ke buffer.
    Selesai(u64),
    /// Server tidak membalas `206 Partial Content`; lanjutkan dari posisi ini
    /// memakai jalur sekuensial lama.
    TidakDidukung(u64),
    Gagal(u16, String),
}

/// Unduh sisa stream (dari `mulai` sampai `total - 1`) memakai `Range` chunk
/// 2 MB dengan **2 request paralel** (`tokio::join!`), lalu tulis ke buffer
/// sesuai urutan. Tujuan: menembus throttle per-koneksi googlevideo tanpa
/// membanjiri server.
async fn unduh_sisa_pipeline(
    proxy: &Proxy,
    entri: &Entri,
    buf: &StreamBuffer,
    mulai: u64,
    total: u64,
    gen: u64,
) -> HasilPipeline {
    let rentang = crate::unduh::rentang_byte(total, mulai, crate::unduh::CHUNK_UNDUH);
    let mut posisi = mulai;
    let mut idx = 0;
    let mut percobaan_gagal: u32 = 0;

    while idx < rentang.len() {
        if buf.generasi.load(Ordering::Acquire) != gen {
            return HasilPipeline::Selesai(posisi);
        }
        let batch: Vec<(u64, u64)> =
            rentang[idx..(idx + crate::unduh::MAKS_PARALEL).min(rentang.len())].to_vec();
        let mut hasil: Vec<Result<Vec<u8>, (u16, String)>> = Vec::with_capacity(batch.len());
        if batch.len() == 2 {
            let (a, b) = tokio::join!(
                ambil_rentang_bytes(&proxy.client, entri, batch[0].0, batch[0].1, true),
                ambil_rentang_bytes(&proxy.client, entri, batch[1].0, batch[1].1, true)
            );
            hasil.push(a);
            hasil.push(b);
        } else {
            hasil.push(
                ambil_rentang_bytes(&proxy.client, entri, batch[0].0, batch[0].1, true).await,
            );
        }

        // Gagal karena server mengabaikan Range → jangan tulis apa pun, minta
        // pemanggil memakai jalur sekuensial dari `posisi` terakhir yang aman.
        if let Some((kode, _)) = hasil.iter().find_map(|r| r.as_ref().err()) {
            if *kode == 200 || *kode == 416 {
                return HasilPipeline::TidakDidukung(posisi);
            }
            percobaan_gagal += 1;
            if percobaan_gagal >= 3 {
                let (kode, pesan) = hasil
                    .into_iter()
                    .find_map(|r| r.err())
                    .unwrap_or((502, "chunk gagal tanpa detail".to_string()));
                return HasilPipeline::Gagal(kode, pesan);
            }
            tokio::time::sleep(Duration::from_millis(300 * percobaan_gagal as u64)).await;
            continue;
        }

        for bytes in hasil.into_iter().flatten() {
            if posisi.saturating_add(bytes.len() as u64) > MAKS_BUFFER_BYTES {
                return HasilPipeline::Gagal(
                    502,
                    "ukuran stream melebihi batas memori".to_string(),
                );
            }
            {
                let mut data = buf.data.write();
                if buf.generasi.load(Ordering::Acquire) != gen {
                    return HasilPipeline::Selesai(posisi);
                }
                data.extend_from_slice(&bytes);
            }
            posisi += bytes.len() as u64;
            buf.notify.notify_waiters();
        }
        percobaan_gagal = 0;
        idx += batch.len();
    }

    HasilPipeline::Selesai(posisi)
}

/// Ambil satu rentang `start..=end` dan baca seluruh body-nya ke memori.
///
/// Hanya menerima `206 Partial Content`; `200` dianggap server mengabaikan
/// header `Range` (pemanggil harus fallback), dan body dipangkas tepat ke
/// panjang yang diminta.
async fn ambil_rentang_bytes(
    client: &reqwest::Client,
    entri: &Entri,
    start: u64,
    end: u64,
    total_diketahui: bool,
) -> Result<Vec<u8>, (u16, String)> {
    let (mut resp, _pakai_query) =
        ambil_range_upstream(client, entri, start, end, total_diketahui).await?;
    let status = resp.status();
    if status != reqwest::StatusCode::PARTIAL_CONTENT {
        let kode = status.as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err((kode, crate::resolver::innertube::ringkas_body(&body)));
    }
    let mau = (end - start + 1) as usize;
    let mut out: Vec<u8> = Vec::with_capacity(mau);
    loop {
        match tokio::time::timeout(IDLE_READ_TIMEOUT, resp.chunk()).await {
            Ok(Ok(Some(bytes))) => {
                let sisa = mau - out.len();
                out.extend_from_slice(&bytes[..bytes.len().min(sisa)]);
                if out.len() >= mau {
                    break;
                }
            }
            Ok(Ok(None)) => break,
            Ok(Err(e)) => return Err((502, format!("stream chunk terputus: {e}"))),
            Err(_) => return Err((502, "idle timeout saat membaca chunk".to_string())),
        }
    }
    if out.len() < mau {
        return Err((
            502,
            format!("chunk pendek: {} dari {} byte", out.len(), mau),
        ));
    }
    Ok(out)
}

/// Ambil rentang bounded `start..=end` dari upstream.
///
/// Mengutamakan header HTTP `Range: bytes=start-end` agar server selalu
/// membalas `206` lengkap dengan `Content-Range: .../TOTAL` (penting untuk
/// `itag=18` yang tidak punya `clen` di URL). Jika ditolak `400`/`403` dan
/// panjang total sudah diketahui, fallback otomatis ke query `&range=start-end`.
async fn ambil_range_upstream(
    client: &reqwest::Client,
    entri: &Entri,
    start: u64,
    end: u64,
    total_diketahui: bool,
) -> Result<(reqwest::Response, bool), (u16, String)> {
    let pakai_query = total_diketahui && entri.prefer_query_range.load(Ordering::Relaxed);

    if !pakai_query {
        let range_header = format!("bytes={start}-{end}");
        let resp = client
            .get(&entri.url)
            .header(reqwest::header::USER_AGENT, entri.user_agent.as_str())
            .header(reqwest::header::ACCEPT, "*/*")
            .header(reqwest::header::RANGE, &range_header)
            .send()
            .await
            .map_err(|e| (502u16, format!("koneksi upstream header-range gagal: {e}")))?;

        let status = resp.status();
        if status.is_success() {
            return Ok((resp, false));
        }

        if !total_diketahui
            || (status != reqwest::StatusCode::FORBIDDEN
                && status != reqwest::StatusCode::BAD_REQUEST)
        {
            let kode = status.as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err((kode, crate::resolver::innertube::ringkas_body(&body)));
        }

        entri.prefer_query_range.store(true, Ordering::Relaxed);
    }

    let url_range = pasang_param_range(&entri.url, start, end);
    let resp2 = client
        .get(&url_range)
        .header(reqwest::header::USER_AGENT, entri.user_agent.as_str())
        .header(reqwest::header::ACCEPT, "*/*")
        .send()
        .await
        .map_err(|e| (502u16, format!("koneksi upstream query-range gagal: {e}")))?;

    let st2 = resp2.status();
    if st2.is_success() {
        Ok((resp2, true))
    } else {
        let kode = st2.as_u16();
        let body = resp2.text().await.unwrap_or_default();
        Err((kode, crate::resolver::innertube::ringkas_body(&body)))
    }
}

/// Baca request sampai akhir header (`\r\n\r\n`).
async fn baca_header(stream: &mut TcpStream) -> Option<String> {
    let mut buf: Vec<u8> = Vec::with_capacity(1024);
    let mut tmp = [0u8; 1024];
    loop {
        let n = stream.read(&mut tmp).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
            return String::from_utf8_lossy(&buf).into_owned().into();
        }
        if buf.len() > MAKS_HEADER {
            return None;
        }
    }
}

/// Ambil metode dan path dari baris pertama request.
fn parse_request_line(mentah: &str) -> Option<(String, String)> {
    let baris = mentah.lines().next()?;
    let mut bagian = baris.split_whitespace();
    let metode = bagian.next()?.to_uppercase();
    let path = bagian.next()?.to_string();
    Some((metode, path))
}

/// Ekstrak id stream dari path `/stream/<id>`, atau `None` kalau path tidak sah.
fn ekstrak_id(path: &str) -> Option<&str> {
    let id = path.strip_prefix("/stream/")?;
    if id.is_empty() || id.len() > 64 {
        return None;
    }
    if id.contains(['/', '\\', '?', '#', '.']) {
        return None;
    }
    if !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return None;
    }
    Some(id)
}

/// Ekstrak total byte dari header `Content-Range: bytes X-Y/TOTAL`.
fn parse_content_range_total(cr: &str) -> Option<u64> {
    let (_, total_part) = cr.rsplit_once('/')?;
    total_part.trim().parse::<u64>().ok()
}

/// Mengurai header Range HTTP, misal "bytes=0-", "bytes=524288-", "bytes=0-1024".
/// Menolak suffix range ("bytes=-N") dan rentang terbalik ("bytes=10-5").
fn parse_range_header(header: &str) -> Option<(u64, Option<u64>)> {
    let s = header.trim();
    let s = s.strip_prefix("bytes=")?;
    let (start_str, end_str) = s.split_once('-')?;
    let start_str = start_str.trim();
    let end_str = end_str.trim();
    if start_str.is_empty() {
        return None;
    }
    let start: u64 = start_str.parse().ok()?;
    let end: Option<u64> = if end_str.is_empty() {
        None
    } else {
        let e: u64 = end_str.parse().ok()?;
        if start > e {
            return None;
        }
        Some(e)
    };
    Some((start, end))
}

/// Ambil query parameter dari URL berdasarkan key.
fn ekstrak_query_param(url: &str, target_key: &str) -> Option<String> {
    let (_, query_full) = url.split_once('?')?;
    let (query, _) = match query_full.split_once('#') {
        Some((q, f)) => (q, f),
        None => (query_full, ""),
    };
    for part in query.split('&') {
        if let Some((k, v)) = part.split_once('=') {
            if k == target_key {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Ambil parameter `clen` (content length total) dari URL jika ada.
fn ekstrak_clen(url: &str) -> Option<u64> {
    ekstrak_query_param(url, "clen").and_then(|v| v.parse::<u64>().ok())
}

/// Ambil parameter `itag` dari URL jika ada untuk keperluan diagnostik.
fn ekstrak_itag(url: &str) -> Option<u32> {
    ekstrak_query_param(url, "itag").and_then(|v| v.parse::<u32>().ok())
}

/// Pasang atau ganti parameter query `&range=<start>-<end>` ke URL googlevideo.
fn pasang_param_range(url: &str, start: u64, end: u64) -> String {
    let (base, query_full) = match url.split_once('?') {
        Some((b, q)) => (b, q),
        None => (url, ""),
    };
    let (query, fragment) = match query_full.split_once('#') {
        Some((q, f)) => (q, Some(f)),
        None => (query_full, None),
    };
    let mut parts: Vec<&str> = query
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with("range="))
        .collect();
    let range_param = format!("range={start}-{end}");
    parts.push(&range_param);
    let new_query = parts.join("&");
    match fragment {
        Some(f) => format!("{base}?{new_query}#{f}"),
        None => format!("{base}?{new_query}"),
    }
}

/// Cari nilai header (case-insensitive) dari request mentah.
/// Apakah header `Host` menunjuk ke proxy ini.
///
/// Dipisah jadi fungsi murni supaya bisa diuji: `Host` adalah satu-satunya
/// pembeda antara request dari halaman aplikasi dan request dari situs lain
/// yang memakai DNS rebinding (`evil.test` → 127.0.0.1).
fn host_diizinkan(host: Option<&str>, port: u16) -> bool {
    let Some(host) = host else { return false };
    let host = host.trim().to_ascii_lowercase();
    host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
}

fn cari_header(mentah: &str, nama: &str) -> Option<String> {
    let target = nama.to_ascii_lowercase();
    mentah.lines().skip(1).find_map(|baris| {
        let (k, v) = baris.split_once(':')?;
        if k.trim().to_ascii_lowercase() == target {
            Some(v.trim().to_string())
        } else {
            None
        }
    })
}

async fn balas_kosong(stream: &mut TcpStream, kode: u16, frasa: &str) -> std::io::Result<()> {
    let resp = format!(
        "HTTP/1.1 {kode} {frasa}\r\nContent-Length: 0\r\nAccess-Control-Allow-Origin: *\r\nCross-Origin-Resource-Policy: cross-origin\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(resp.as_bytes()).await?;
    stream.flush().await
}

fn alasan_frasa(kode: u16) -> &'static str {
    match kode {
        200 => "OK",
        206 => "Partial Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        416 => "Range Not Satisfiable",
        502 => "Bad Gateway",
        504 => "Gateway Timeout",
        _ => "OK",
    }
}

/// Buang `sisa_buang` byte pertama dari chunk (server 200 penuh saat offset > 0).
/// Mengembalikan potongan yang boleh ditulis dan sisa byte yang masih harus dibuang.
fn potong_awalan(bytes: &[u8], sisa_buang: u64) -> (&[u8], u64) {
    let buang = (sisa_buang as usize).min(bytes.len());
    (&bytes[buang..], sisa_buang - buang as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn potong_awalan_membuang_prefix_dan_meneruskan_sisa() {
        let (sisa, buang) = potong_awalan(b"abcdef", 2);
        assert_eq!(sisa, b"cdef");
        assert_eq!(buang, 0);

        let (sisa, buang) = potong_awalan(b"ab", 5);
        assert!(sisa.is_empty());
        assert_eq!(buang, 3);

        let (sisa, buang) = potong_awalan(b"abcdef", 0);
        assert_eq!(sisa, b"abcdef");
        assert_eq!(buang, 0);

        // Offset tepat di akhir file: semua byte dibuang, tidak ada yang ditulis.
        let (sisa, buang) = potong_awalan(b"abcdef", 6);
        assert!(sisa.is_empty());
        assert_eq!(buang, 0);
    }

    #[test]
    fn parse_request_line_ambil_metode_dan_path() {
        let (m, p) = parse_request_line("GET /stream/abc HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!(m, "GET");
        assert_eq!(p, "/stream/abc");
    }

    #[test]
    fn parse_request_line_menormalkan_metode() {
        let (m, _) = parse_request_line("head /stream/x HTTP/1.1\r\n\r\n").unwrap();
        assert_eq!(m, "HEAD");
    }

    #[test]
    fn cari_header_tidak_peka_huruf_besar() {
        let req = "GET /stream/x HTTP/1.1\r\nHost: 127.0.0.1\r\nRange: bytes=0-1023\r\n\r\n";
        assert_eq!(cari_header(req, "range").as_deref(), Some("bytes=0-1023"));
        assert_eq!(cari_header(req, "RANGE").as_deref(), Some("bytes=0-1023"));
        assert_eq!(cari_header(req, "if-range"), None);
    }

    #[test]
    fn host_proxy_hanya_loopback_dengan_port_yang_benar() {
        assert!(host_diizinkan(Some("127.0.0.1:4321"), 4321));
        assert!(host_diizinkan(Some("localhost:4321"), 4321));
        assert!(host_diizinkan(Some("LOCALHOST:4321"), 4321));
        assert!(host_diizinkan(Some(" 127.0.0.1:4321 "), 4321));

        // DNS rebinding: nama apa pun yang menunjuk ke 127.0.0.1.
        assert!(!host_diizinkan(Some("evil.test:4321"), 4321));
        assert!(!host_diizinkan(Some("evil.test"), 4321));
        // Port lain bukan proxy ini.
        assert!(!host_diizinkan(Some("127.0.0.1:3000"), 4321));
        assert!(!host_diizinkan(Some("127.0.0.1"), 4321));
        assert!(!host_diizinkan(None, 4321));
        assert!(!host_diizinkan(Some(""), 4321));
    }

    #[test]
    fn registry_mengevict_yang_tertua_setelah_kapasitas() {
        let mut r = Registry::baru();
        for i in 0..(KAPASITAS + 5) {
            r.masukkan(
                format!("id{i}"),
                Arc::new(Entri {
                    url: format!("https://x/{i}"),
                    user_agent: "ua".into(),
                    mime: "audio/webm".into(),
                    client: "TEST".into(),
                    prefer_query_range: Arc::new(AtomicBool::new(false)),
                    buffer: Arc::new(StreamBuffer::baru("audio/webm".into())),
                }),
            );
        }
        assert_eq!(r.peta.len(), KAPASITAS);
        assert!(r.ambil("id0").is_none());
        assert!(r.ambil("id4").is_none());
        assert!(r.ambil("id5").is_some());
        assert!(r.ambil(&format!("id{}", KAPASITAS + 4)).is_some());
    }

    #[test]
    fn registry_tidak_menggandakan_urutan_untuk_id_sama() {
        let mut r = Registry::baru();
        let e = || {
            Arc::new(Entri {
                url: "https://x".into(),
                user_agent: "ua".into(),
                mime: "audio/webm".into(),
                client: "TEST".into(),
                prefer_query_range: Arc::new(AtomicBool::new(false)),
                buffer: Arc::new(StreamBuffer::baru("audio/webm".into())),
            })
        };
        r.masukkan("a".into(), e());
        r.masukkan("a".into(), e());
        assert_eq!(r.peta.len(), 1);
        assert_eq!(r.urutan.len(), 1);
    }

    #[test]
    fn parse_range_header_berbagai_kasus() {
        assert_eq!(parse_range_header("bytes=0-"), Some((0, None)));
        assert_eq!(parse_range_header("bytes=524288-"), Some((524288, None)));
        assert_eq!(parse_range_header("bytes=0-1023"), Some((0, Some(1023))));
        assert_eq!(parse_range_header("bytes=10-20"), Some((10, Some(20))));
        assert_eq!(parse_range_header("bytes=20-10"), None);
        assert_eq!(parse_range_header("bytes=-500"), None);
        assert_eq!(parse_range_header("bytes=-"), None);
        assert_eq!(parse_range_header("invalid"), None);
    }

    #[test]
    fn ekstrak_clen_dan_itag_parameter_pertama_setelah_tanda_tanya() {
        let url1 = "https://rr.googlevideo.com/videoplayback?clen=3542123&itag=140&expire=123";
        assert_eq!(ekstrak_clen(url1), Some(3542123));
        assert_eq!(ekstrak_itag(url1), Some(140));

        let url2 = "https://rr.googlevideo.com/videoplayback?itag=251&clen=4200000";
        assert_eq!(ekstrak_itag(url2), Some(251));
        assert_eq!(ekstrak_clen(url2), Some(4200000));

        let url3 = "https://rr.googlevideo.com/videoplayback?clen=999999&itag=140#section";
        assert_eq!(ekstrak_clen(url3), Some(999999));
        assert_eq!(ekstrak_itag(url3), Some(140));

        let url_no_query = "https://rr.googlevideo.com/videoplayback";
        assert_eq!(ekstrak_clen(url_no_query), None);
        assert_eq!(ekstrak_itag(url_no_query), None);
    }

    #[test]
    fn parse_content_range_total_berbagai_format() {
        assert_eq!(
            parse_content_range_total("bytes 0-1048575/3542123"),
            Some(3542123)
        );
        assert_eq!(parse_content_range_total("bytes 100-200/5000"), Some(5000));
        assert_eq!(parse_content_range_total("bytes 0-1048575/*"), None);
        assert_eq!(parse_content_range_total("invalid"), None);
    }

    #[test]
    fn pasang_param_range_menambahkan_dan_mengganti() {
        let url = "https://rr.googlevideo.com/videoplayback?expire=123&itag=140";
        let res = pasang_param_range(url, 0, 524287);
        assert_eq!(
            res,
            "https://rr.googlevideo.com/videoplayback?expire=123&itag=140&range=0-524287"
        );

        let url_existing =
            "https://rr.googlevideo.com/videoplayback?expire=123&range=10-20&itag=140";
        let res2 = pasang_param_range(url_existing, 524288, 1048575);
        assert_eq!(
            res2,
            "https://rr.googlevideo.com/videoplayback?expire=123&itag=140&range=524288-1048575"
        );
    }

    #[test]
    fn deteksi_client_dari_berbagai_sumber() {
        assert_eq!(deteksi_client(Some("IOS"), "ua", "url"), "IOS");
        assert_eq!(
            deteksi_client(None, "com.google.android.apps.youtube.music/8.10.52", "url"),
            "ANDROID_MUSIC"
        );
        assert_eq!(
            deteksi_client(None, "ua", "https://rr.googlevideo.com/x?c=ANDROID_VR"),
            "ANDROID_VR"
        );
    }

    #[test]
    fn ekstrak_id_menerima_uuid_dan_menolak_path_berbahaya() {
        assert_eq!(
            ekstrak_id("/stream/9f1c2ab3d4e5f60718293a4b5c6d7e8f"),
            Some("9f1c2ab3d4e5f60718293a4b5c6d7e8f")
        );
        assert_eq!(ekstrak_id("/"), None);
        assert_eq!(ekstrak_id("/proxy"), None);
        assert_eq!(ekstrak_id("/stream/"), None);
        assert_eq!(ekstrak_id("/stream/../../etc"), None);
        assert_eq!(ekstrak_id("/stream/abc?x=1"), None);
        assert_eq!(ekstrak_id("/stream/a.b"), None);
        assert_eq!(ekstrak_id("/stream/a/b"), None);
        assert_eq!(ekstrak_id("/stream/%20"), None);
    }

    #[tokio::test]
    async fn proxy_bind_daftar_dan_jawab_404() {
        let sink = Arc::new(RwLock::new(None));
        let status = Arc::new(RwLock::new(StatusProxy::default()));
        let port = mulai(sink, status.clone())
            .await
            .expect("proxy harus bisa bind");
        assert!(port > 0);

        let url = daftar(
            "https://contoh/stream",
            "ua-test",
            "audio/webm",
            Some("TEST"),
        )
        .expect("terdaftar");
        assert!(url.starts_with(&format!("http://127.0.0.1:{port}/stream/")));

        assert!(mulai(
            Arc::new(RwLock::new(None)),
            Arc::new(RwLock::new(StatusProxy::default()))
        )
        .await
        .is_none());

        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        // Host wajib loopback + port proxy; tanpa itu permintaan ditolak 403
        // sebelum sempat dicatat (lihat `host_diizinkan`).
        let permintaan = format!("GET /bukan-stream HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n");
        stream.write_all(permintaan.as_bytes()).await.unwrap();
        let mut buf = [0u8; 64];
        let n = stream.read(&mut buf).await.unwrap();
        let resp = String::from_utf8_lossy(&buf[..n]);
        assert!(resp.starts_with("HTTP/1.1 404"), "dapat: {resp}");

        // Host asing (DNS rebinding) harus ditolak sebelum dicatat sebagai request.
        let mut asing = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let permintaan_asing =
            format!("GET /bukan-stream HTTP/1.1\r\nHost: evil.test:{port}\r\n\r\n");
        asing.write_all(permintaan_asing.as_bytes()).await.unwrap();
        let mut buf_asing = [0u8; 64];
        let n_asing = asing.read(&mut buf_asing).await.unwrap();
        let resp_asing = String::from_utf8_lossy(&buf_asing[..n_asing]);
        assert!(
            resp_asing.starts_with("HTTP/1.1 403"),
            "dapat: {resp_asing}"
        );

        let s = status.read();
        assert_eq!(s.jumlah_request, 1, "request harus tercatat");
        assert!(
            s.request_terakhir.contains("GET /bukan-stream"),
            "request terakhir: {}",
            s.request_terakhir
        );
    }

    #[test]
    fn status_proxy_default_kosong() {
        let s = StatusProxy::default();
        assert_eq!(s.jumlah_request, 0);
        assert!(s.request_terakhir.is_empty());
        assert!(s.upstream_terakhir.is_empty());
    }

    #[tokio::test]
    async fn stream_buffer_multi_range_read() {
        let buf = Arc::new(StreamBuffer::baru("audio/webm".into()));

        let buf_w = buf.clone();
        tokio::spawn(async move {
            {
                let mut data = buf_w.data.write();
                data.extend(0u8..100u8);
            }
            buf_w.total_len.store(200, Ordering::Relaxed);
            buf_w.notify.notify_waiters();

            tokio::time::sleep(Duration::from_millis(10)).await;

            {
                let mut data = buf_w.data.write();
                data.extend(100u8..200u8);
            }
            buf_w.selesai.store(true, Ordering::Relaxed);
            buf_w.notify.notify_waiters();
        });

        loop {
            if buf.total_len.load(Ordering::Relaxed) > 0 {
                break;
            }
            buf.notify.notified().await;
        }

        let mut hasil1 = Vec::new();
        let mut cursor = 0u64;
        loop {
            let tersedia = buf.data.read().len() as u64;
            if cursor < tersedia {
                let end = tersedia.min(100);
                let slice = buf.data.read()[cursor as usize..end as usize].to_vec();
                hasil1.extend_from_slice(&slice);
                cursor = end;
            }
            if cursor >= 100 {
                break;
            }
            buf.notify.notified().await;
        }

        let mut hasil2 = Vec::new();
        let mut cursor = 100u64;
        loop {
            let tersedia = buf.data.read().len() as u64;
            if cursor < tersedia {
                let end = tersedia.min(200);
                let slice = buf.data.read()[cursor as usize..end as usize].to_vec();
                hasil2.extend_from_slice(&slice);
                cursor = end;
            }
            if cursor >= 200 || buf.selesai.load(Ordering::Relaxed) {
                break;
            }
            buf.notify.notified().await;
        }

        assert_eq!(hasil1, (0u8..100u8).collect::<Vec<_>>(), "range 0-99 salah");
        assert_eq!(
            hasil2,
            (100u8..200u8).collect::<Vec<_>>(),
            "range 100-199 salah"
        );
    }

    /// Tes E2E nyata ke YouTube untuk video biasa (`dQw4w9WgXcQ`) DAN lagu musik
    /// berlisensi (`gzbLODUb1sA`) yang sebelumnya kena pagar 1 MB PO Token.
    #[tokio::test]
    #[ignore]
    async fn live_e2e_innertube_dan_proxy_penuh() {
        use crate::catalog::StreamResolver;
        use crate::models::Quality;
        use crate::resolver::innertube::InnerTubeResolver;

        let resolver = InnerTubeResolver::new().expect("buat resolver");
        let sink = Arc::new(RwLock::new(None));
        let status = Arc::new(RwLock::new(StatusProxy::default()));
        let p = match mulai(sink, status).await {
            Some(port) => port,
            None => port().expect("proxy sudah jalan"),
        };

        async fn baca_range(port: u16, path: &str, range: &str) -> (String, usize) {
            let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            let req =
                format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nRange: {range}\r\n\r\n");
            s.write_all(req.as_bytes()).await.unwrap();
            let mut all = Vec::new();
            s.read_to_end(&mut all).await.unwrap();
            let sep = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
            let head = String::from_utf8_lossy(&all[..sep]).into_owned();
            let body_len = all.len() - (sep + 4);
            (head, body_len)
        }

        for vid in ["dQw4w9WgXcQ", "gzbLODUb1sA"] {
            let resolved = resolver
                .resolve(vid, Quality::High)
                .await
                .unwrap_or_else(|e| panic!("resolve {vid} gagal: {e}"));

            println!(
                "\n[{vid}] RESOLVED: client={:?} mime={} itag={:?}",
                resolved.client,
                resolved.mime,
                ekstrak_itag(&resolved.url)
            );

            let local_url = daftar(
                &resolved.url,
                resolved.user_agent.as_deref().unwrap_or(""),
                &resolved.mime,
                resolved.client.as_deref(),
            )
            .expect("daftar stream");
            let path = local_url
                .split_once(&format!("127.0.0.1:{p}"))
                .map(|(_, rest)| rest.to_string())
                .expect("path lokal");

            // Koneksi #1: 288 KB awal lalu tutup (simulasi Chromium)
            let (h1, b1) = baca_range(p, &path, "bytes=0-294911").await;
            println!("  CONN #1: {} body={b1}", h1.lines().next().unwrap_or(""));
            assert!(h1.starts_with("HTTP/1.1 206"), "header #1: {h1}");
            assert_eq!(b1, 294_912);

            // Koneksi #2: tembus lewat batas 1 MB (bytes 1 MB..2 MB)
            let (h2, b2) = baca_range(p, &path, "bytes=1048576-2097151").await;
            println!(
                "  CONN #2 (>1MB): {} body={b2}",
                h2.lines().next().unwrap_or("")
            );
            assert!(h2.starts_with("HTTP/1.1 206"), "header #2: {h2}");
            assert_eq!(b2, 1_048_576);

            // Koneksi #3: seek kembali ke tengah awal (instan dari RAM)
            let (h3, b3) = baca_range(p, &path, "bytes=500000-565535").await;
            println!(
                "  CONN #3 (seek): {} body={b3}",
                h3.lines().next().unwrap_or("")
            );
            assert!(h3.starts_with("HTTP/1.1 206"), "header #3: {h3}");
            assert_eq!(b3, 65_536);

            println!("[{vid}] SUKSES TEMBUS >1MB!");
        }
    }
}
