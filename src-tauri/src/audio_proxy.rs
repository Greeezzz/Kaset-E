//! Proxy HTTP audio lokal untuk Android.
//!
//! ## Arsitektur
//!
//! Server TCP di `127.0.0.1:<port acak>` yang menarik audio dari `googlevideo.com`
//! menggunakan potongan **bounded 512 KB** (menghindari throttling/403 pada
//! request open-ended) ke dalam `StreamBuffer` di RAM.
//!
//! Elemen `<audio>` di WebView membaca seluruh range request (termasuk koneksi
//! kedua setelah buffer awal Chromium penuh, maupun seek maju-mundur) langsung
//! dari `StreamBuffer` lokal — cepat, mulus, dan tidak pernah membuka koneksi
//! duplikat ke YouTube.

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

/// Jumlah maksimum buffer in-memory penuh yang aktif (~12-16 MB RAM).
const MAKS_BUFFER_AKTIF: usize = 4;

/// Batas ukuran header request yang dibaca.
const MAKS_HEADER: usize = 8 * 1024;

/// Ukuran potongan bounded request ke `googlevideo.com` (512 KB).
/// Request open-ended (`Range: bytes=0-` atau tanpa Range) sering di-throttle
/// atau ditolak 403 oleh YouTube, sedangkan potongan 512 KB selalu tembus penuh.
const CHUNK_UPSTREAM: u64 = 512 * 1024;

/// In-memory stream buffer untuk melayani elemen `<audio>` WebView secara lokal.
pub struct StreamBuffer {
    /// Buffer byte audio yang sudah terunduh.
    pub data: RwLock<Vec<u8>>,
    /// Panjang total stream (0 jika belum diketahui).
    pub total_len: AtomicU64,
    /// Content-Type MIME (mis. audio/mp4 atau audio/webm).
    pub content_type: RwLock<String>,
    /// Menandakan apakah seluruh file selesai diunduh.
    pub selesai: AtomicBool,
    /// Error jika upstream gagal sebelum atau saat mengunduh.
    pub gagal: RwLock<Option<String>>,
    /// Status HTTP error upstream (mis. 403, 502).
    pub kode_gagal: AtomicU16,
    /// Notifikasi untuk reader yang menunggu byte baru.
    pub notify: Arc<Notify>,
    /// Menjamin hanya 1 task background downloader yang berjalan.
    pub downloader_aktif: AtomicBool,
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
        }
    }

    /// Bersihkan buffer memori untuk entri lama yang di-evict, dan reset state
    /// supaya tetap aman jika sewaktu-waktu diminta ulang.
    pub fn bersihkan(&self) {
        let mut d = self.data.write();
        d.clear();
        d.shrink_to_fit();
        self.total_len.store(0, Ordering::Relaxed);
        self.selesai.store(false, Ordering::Relaxed);
        *self.gagal.write() = None;
        self.kode_gagal.store(0, Ordering::Relaxed);
        self.downloader_aktif.store(false, Ordering::Relaxed);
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
    /// Jika true, langsung pakai query param `&range=` tanpa header HTTP `Range:`.
    prefer_query_range: Arc<AtomicBool>,
    /// Buffer audio in-memory.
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

    // Timeout per-chunk 20 detik aman karena tiap chunk hanya 512 KB, dan mencegah
    // koneksi macet selamanya di jaringan seluler yang tersendat.
    let client = match crate::http_client::build_streaming_client(
        Some(Duration::from_secs(20)),
        Some(Duration::from_secs(15)),
    ) {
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
            let error_snapshot: Option<(u16, String)> = {
                let gagal = buf.gagal.read();
                gagal.as_ref().map(|msg| {
                    let kode = buf.kode_gagal.load(Ordering::Relaxed);
                    let kode_resp = if kode > 0 { kode } else { 502 };
                    (kode_resp, msg.clone())
                })
            };
            if let Some((kode_resp, msg)) = error_snapshot {
                let itag_val = ekstrak_itag(&entri.url)
                    .map(|i| i.to_string())
                    .unwrap_or_else(|| "?".into());
                let diag = format!(
                    "upstream {kode_resp} client={} itag={itag_val}: {msg}",
                    entri.client
                );
                catat_upstream(&proxy.status, diag.clone());
                catat_error(&proxy.error_sink, format!("proxy audio: {diag}"));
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
        if s >= total_len {
            let r = format!(
                "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total_len}\r\nContent-Length: 0\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(r.as_bytes()).await?;
            return stream.flush().await;
        }
        let end = e_opt.map(|e| e.min(total_len - 1)).unwrap_or(total_len - 1);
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
    kepala.push_str("Connection: close\r\n\r\n");

    stream.write_all(kepala.as_bytes()).await?;
    stream.flush().await?;

    if metode == "HEAD" {
        return Ok(());
    }

    let mut cursor = target_start;
    while cursor <= target_end {
        let tersedia = buf.data.read().len() as u64;

        if cursor < tersedia {
            let chunk_end = (cursor + 65536).min(target_end + 1).min(tersedia);
            let slice = {
                let data = buf.data.read();
                data[cursor as usize..chunk_end as usize].to_vec()
            };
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
/// **bounded 512 KB** (`Range: bytes=start-end` dengan fallback `&range=start-end`).
async fn jalankan_downloader(proxy: Arc<Proxy>, entri: Arc<Entri>) {
    let buf = &entri.buffer;
    let mut known_total = ekstrak_clen(&entri.url).unwrap_or(0);
    let mut offset: u64 = 0;
    let mut percobaan_gagal: u32 = 0;

    loop {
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

        let chunk_end = if known_total > 0 {
            offset
                .saturating_add(CHUNK_UPSTREAM - 1)
                .min(known_total - 1)
        } else {
            offset.saturating_add(CHUNK_UPSTREAM - 1)
        };
        let expected_len = chunk_end - offset + 1;

        match ambil_chunk_upstream(&proxy.client, &entri, offset, chunk_end).await {
            Err((kode, pesan)) => {
                percobaan_gagal += 1;
                // Jika 403 tetap terjadi padahal header Range + query &range= sudah dicoba,
                // langsung laporkan gagal agar tidak menunda respons terlalu lama.
                if (kode == 403 && offset == 0) || percobaan_gagal >= 3 {
                    tracing::warn!(kode, offset, %pesan, "downloader gagal membuka chunk upstream");
                    *buf.gagal.write() = Some(pesan);
                    buf.kode_gagal.store(kode, Ordering::Relaxed);
                    buf.notify.notify_waiters();
                    return;
                }
                tracing::warn!(
                    kode,
                    offset,
                    percobaan_gagal,
                    %pesan,
                    "chunk upstream gagal; mencoba ulang"
                );
                tokio::time::sleep(Duration::from_millis(250 * percobaan_gagal as u64)).await;
            }
            Ok((mut resp, used_query_range)) => {
                percobaan_gagal = 0;

                if offset == 0 {
                    if let Some(ct) = resp
                        .headers()
                        .get(reqwest::header::CONTENT_TYPE)
                        .and_then(|v| v.to_str().ok())
                    {
                        *buf.content_type.write() = ct.to_string();
                    }
                }

                // Tentukan panjang total file:
                // 1) Content-Range (paling akurat pada HTTP 206)
                // 2) clen dari URL (selalu ada di URL googlevideo adaptive)
                // 3) Content-Length HANYA jika server membalas 200 tanpa query &range=
                //    (artinya server mengirim seluruh file sekaligus).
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

                if known_total > 0 && buf.total_len.load(Ordering::Relaxed) == 0 {
                    buf.total_len.store(known_total, Ordering::Release);
                    buf.notify.notify_waiters();
                }

                let mut chunk_written: u64 = 0;
                let mut stream_err = false;
                loop {
                    match resp.chunk().await {
                        Ok(Some(bytes)) => {
                            if bytes.is_empty() {
                                continue;
                            }
                            let slice = if full_unranged {
                                &bytes[..]
                            } else {
                                let sisa = (expected_len - chunk_written) as usize;
                                if sisa == 0 {
                                    break;
                                }
                                &bytes[..bytes.len().min(sisa)]
                            };
                            {
                                let mut data = buf.data.write();
                                data.extend_from_slice(slice);
                            }
                            let n = slice.len() as u64;
                            chunk_written += n;
                            offset += n;
                            buf.notify.notify_waiters();

                            if !full_unranged && chunk_written >= expected_len {
                                break;
                            }
                        }
                        Ok(None) => break,
                        Err(e) => {
                            tracing::warn!(
                                offset,
                                total = known_total,
                                error = %e,
                                "stream chunk terputus; akan lanjut dari offset terakhir"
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

                if chunk_written == 0 {
                    percobaan_gagal += 1;
                    if percobaan_gagal >= 3 {
                        let msg = format!("upstream mengirim 0 byte di offset={offset}");
                        *buf.gagal.write() = Some(msg);
                        buf.kode_gagal.store(502, Ordering::Relaxed);
                        buf.notify.notify_waiters();
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(250 * percobaan_gagal as u64)).await;
                } else if !stream_err && known_total == 0 && chunk_written < expected_len {
                    // Mencapai EOF alami untuk URL tanpa `clen` maupun `Content-Range`.
                    known_total = offset;
                    buf.total_len.store(known_total, Ordering::Release);
                    buf.selesai.store(true, Ordering::Release);
                    buf.notify.notify_waiters();
                    return;
                }
            }
        }
    }
}

/// Ambil satu potongan bounded `start..=end` dari upstream.
///
/// Mencoba header HTTP `Range: bytes=start-end` terlebih dahulu; jika ditolak
/// `403`/`400`, beralih permanen untuk entri ini ke query param `&range=start-end`
/// tanpa header `Range`.
async fn ambil_chunk_upstream(
    client: &reqwest::Client,
    entri: &Entri,
    start: u64,
    end: u64,
) -> Result<(reqwest::Response, bool), (u16, String)> {
    let pakai_query = entri.prefer_query_range.load(Ordering::Relaxed);

    if !pakai_query {
        let range_header = format!("bytes={start}-{end}");
        let resp = client
            .get(&entri.url)
            .header(reqwest::header::USER_AGENT, entri.user_agent.as_str())
            .header(reqwest::header::ACCEPT, "*/*")
            .header(reqwest::header::RANGE, &range_header)
            .send()
            .await
            .map_err(|e| (502u16, format!("koneksi upstream gagal: {e}")))?;

        let status = resp.status();
        if status.is_success() {
            return Ok((resp, false));
        }

        if status != reqwest::StatusCode::FORBIDDEN && status != reqwest::StatusCode::BAD_REQUEST {
            let kode = status.as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err((kode, crate::resolver::innertube::ringkas_body(&body)));
        }

        // Beralih ke mode query `&range=start-end` untuk chunk ini dan selanjutnya.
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
fn parse_range_header(header: &str) -> Option<(u64, Option<u64>)> {
    let s = header.trim();
    let s = s.strip_prefix("bytes=")?;
    let (start_str, end_str) = s.split_once('-')?;
    let start_str = start_str.trim();
    let end_str = end_str.trim();
    let start: u64 = if start_str.is_empty() {
        0
    } else {
        start_str.parse().ok()?
    };
    let end: Option<u64> = if end_str.is_empty() {
        None
    } else {
        Some(end_str.parse().ok()?)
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
        "HTTP/1.1 {kode} {frasa}\r\nContent-Length: 0\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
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

#[cfg(test)]
mod tests {
    use super::*;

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
        stream
            .write_all(b"GET /bukan-stream HTTP/1.1\r\nHost: x\r\n\r\n")
            .await
            .unwrap();
        let mut buf = [0u8; 64];
        let n = stream.read(&mut buf).await.unwrap();
        let resp = String::from_utf8_lossy(&buf[..n]);
        assert!(resp.starts_with("HTTP/1.1 404"), "dapat: {resp}");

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

    /// Tes E2E nyata ke YouTube (simulasi persis Chromium Android: koneksi 1 baca
    /// 288 KB lalu tutup, koneksi 2 lanjut dari 294912 sampai 100% akhir lagu,
    /// koneksi 3 seek 64 KB di tengah lagu). Diberi `#[ignore]` agar CI tetap offline.
    #[tokio::test]
    #[ignore]
    async fn live_e2e_innertube_dan_proxy_penuh() {
        use crate::catalog::StreamResolver;
        use crate::models::Quality;
        use crate::resolver::innertube::InnerTubeResolver;

        let resolver = InnerTubeResolver::new().expect("buat resolver");
        let resolved = resolver
            .resolve("dQw4w9WgXcQ", Quality::High)
            .await
            .expect("resolve InnerTube harus berhasil");

        println!(
            "RESOLVED: client={:?} mime={} bitrate={:?}",
            resolved.client, resolved.mime, resolved.bitrate_kbps
        );

        let sink = Arc::new(RwLock::new(None));
        let status = Arc::new(RwLock::new(StatusProxy::default()));
        let p = match mulai(sink, status).await {
            Some(port) => port,
            None => port().expect("proxy sudah jalan"),
        };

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

        // Koneksi #1: 288 KB pertama lalu tutup (persis perilaku Chromium)
        let (h1, b1) = baca_range(p, &path, "bytes=0-294911").await;
        println!(
            "CONN #1: status={} body={b1}",
            h1.lines().next().unwrap_or("")
        );
        assert!(h1.starts_with("HTTP/1.1 206"), "header #1: {h1}");
        assert_eq!(b1, 294_912);

        // Koneksi #2: lanjut dari 294912 sampai 100% akhir lagu
        let (h2, b2) = baca_range(p, &path, "bytes=294912-").await;
        println!(
            "CONN #2: status={} body={b2}",
            h2.lines().next().unwrap_or("")
        );
        assert!(h2.starts_with("HTTP/1.1 206"), "header #2: {h2}");
        assert!(b2 > 1_000_000, "sisa lagu terlalu kecil: {b2}");

        // Koneksi #3: seek 64 KB di tengah lagu (harus instan dari RAM)
        let (h3, b3) = baca_range(p, &path, "bytes=500000-565535").await;
        println!(
            "CONN #3 (seek): status={} body={b3}",
            h3.lines().next().unwrap_or("")
        );
        assert!(h3.starts_with("HTTP/1.1 206"), "header #3: {h3}");
        assert_eq!(b3, 65_536);

        println!("SUKSES 100%! Total byte lagu = {}", b1 + b2);
    }
}
