//! Proxy HTTP audio lokal untuk Android.
//!
//! ## Masalah yang dipecahkan
//!
//! Di Android, `<audio>` WebView meminta URL googlevideo **sendiri**, tanpa
//! `User-Agent` yang dipakai saat resolve. Server googlevideo mengikat URL ke
//! kombinasi (IP + User-Agent), jadi request dari WebView ditolak — gejalanya
//! `MediaError` kode 4 (`MEDIA_ERR_SRC_NOT_SUPPORTED`) yang di UI tampil sebagai
//! "URL audio tidak bisa diputar (mungkin kedaluwarsa)". Padahal URL-nya masih
//! segar; yang salah adalah siapa yang memintanya.
//!
//! Desktop tidak kena masalah ini karena yt-dlp menghasilkan URL yang bisa
//! diambil WebView apa adanya.
//!
//! ## Solusi
//!
//! Server TCP di `127.0.0.1:<port acak>` yang meneruskan byte dari googlevideo
//! ke WebView. Rust yang melakukan request upstream — dengan `User-Agent` yang
//! sama persis seperti saat resolve — sehingga URL diterima, lalu byte-nya
//! dialirkan ke elemen `<audio>` yang hanya melihat origin lokal.
//!
//! ## Batas keamanan
//!
//! Ini BUKAN proxy umum. Tiga penjaga:
//!  1. Bind hanya ke `127.0.0.1`, tidak pernah `0.0.0.0` — tidak terjangkau
//!     dari jaringan.
//!  2. Hanya melayani `/stream/<id>` untuk id yang terdaftar di registry.
//!     Request apa pun yang lain dijawab 404. Tidak ada jalur yang meneruskan
//!     URL dari pemanggil, jadi tidak bisa dipakai sebagai open proxy.
//!  3. Registry dibatasi [`KAPASITAS`] entri terbaru; sisanya di-evict.
//!
//! ## Kenapa modul ini dikompilasi di semua platform
//!
//! Pemakaiannya di-gate `#[cfg(target_os = "android")]`, tapi kodenya tidak.
//! Kalau seluruh modul ikut di-gate, `cargo check` di desktop tidak akan pernah
//! mengompilasinya dan error baru ketahuan di CI Android. Mengompilasi di semua
//! platform memberi cakupan tipe secara lokal tanpa mengubah perilaku desktop:
//! URL yang dipakai desktop tetap URL langsung, registry tidak pernah diisi.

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

/// Batas ukuran header request yang dibaca. Request audio normal jauh di bawah
/// ini; batasnya ada agar koneksi jahat tidak membuat kita mengalokasikan tanpa
/// akhir.
const MAKS_HEADER: usize = 8 * 1024;

/// In-memory stream buffer untuk melayani elemen `<audio>` WebView secara lokal.
/// Menyimpan data audio dari satu koneksi upstream kontinu sehingga seek atau
/// request range kedua dari Chromium tidak memicu koneksi upstream baru ke YouTube.
pub struct StreamBuffer {
    /// Buffer byte audio yang sudah terunduh
    pub data: RwLock<Vec<u8>>,
    /// Panjang total stream (0 jika belum diketahui)
    pub total_len: AtomicU64,
    /// Content-Type MIME (mis. audio/mp4 atau audio/webm)
    pub content_type: RwLock<String>,
    /// Menandakan apakah seluruh file selesai diunduh
    pub selesai: AtomicBool,
    /// Error jika upstream gagal sebelum atau saat mengunduh
    pub gagal: RwLock<Option<String>>,
    /// Status HTTP error upstream (mis. 403, 502)
    pub kode_gagal: AtomicU16,
    /// Notifikasi untuk reader yang menunggu byte baru
    pub notify: Arc<Notify>,
    /// Menjamin hanya 1 task background downloader yang berjalan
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

    /// Bersihkan buffer memori untuk entri lama yang di-evict
    pub fn bersihkan(&self) {
        let mut d = self.data.write();
        d.clear();
        d.shrink_to_fit();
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
    /// Mode upstream: jika true, stream ini sudah terbukti butuh query param &range=
    #[allow(dead_code)]
    prefer_query_range: Arc<AtomicBool>,
    /// Buffer audio in-memory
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

        // Batasi entri buffer aktif maksimal MAKS_BUFFER_AKTIF (hemat RAM)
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
///
/// Kenapa perlu: `code: 4` dari `<audio>` tidak bisa membedakan dua penyebab
/// yang penanganannya bertolak belakang — request tidak pernah sampai proxy
/// (berarti WebView/CSP yang memblokir) versus proxy meneruskan dan upstream
/// menolak (berarti YouTube/UA/URL). Tanpa ini kita hanya bisa menebak.
#[derive(Default)]
pub struct StatusProxy {
    /// Request terakhir yang MASUK ke proxy, apa pun hasilnya.
    /// "belum dihubungi" artinya WebView tidak pernah mengirim request sama
    /// sekali — petunjuk kuat bahwa pemblokiran terjadi di sisi WebView.
    pub request_terakhir: String,
    /// Hasil upstream terakhir (status + tipe + panjang), atau alasan gagal.
    pub upstream_terakhir: String,
    /// Jumlah request sejak aplikasi start.
    pub jumlah_request: u64,
}

struct Proxy {
    port: u16,
    /// Status diagnostik, dibagikan dengan `AppState` supaya bisa dibaca command.
    pub status: Arc<RwLock<StatusProxy>>,
    registry: RwLock<Registry>,
    /// Client HTTP upstream. Dibuat sekali: connection pool-nya dipakai ulang
    /// antar request, termasuk request `Range` berikutnya dari satu lagu.
    client: reqwest::Client,
    /// Tempat menuliskan kegagalan upstream supaya terlihat di panel DBG.
    /// Dibagi dengan `AppState.last_resolver_error`.
    error_sink: Arc<RwLock<Option<String>>>,
}

static PROXY: OnceLock<Arc<Proxy>> = OnceLock::new();

/// Jalankan proxy. Aman dipanggil lebih dari sekali; hanya pemanggilan pertama yang efektif.
///
/// Mengembalikan port yang didapat, atau `None` kalau sudah berjalan / gagal
/// bind. Gagal bind bukan error fatal: pemutaran kembali ke URL langsung
/// (perilaku lama), jadi aplikasi tidak boleh mati karena ini.
pub async fn mulai(
    error_sink: Arc<RwLock<Option<String>>>,
    status: Arc<RwLock<StatusProxy>>,
) -> Option<u16> {
    if PROXY.get().is_some() {
        return None;
    }

    // Port 0 = kernel memilih port bebas. Bind eksplisit ke loopback.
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

    // Timeout upstream: gunakan connect_timeout 15 detik TANPA total timeout
    // body supaya lagu berdurasi panjang (>30 detik) tidak terputus di tengah jalan.
    // Memakai client streaming IPv4 yang konsisten dengan InnerTubeResolver
    // untuk mencegah mismatch dual-stack IPv4/IPv6 yang memicu 403 Forbidden.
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
        // Sudah diisi oleh pemanggilan lain yang berlomba.
        return None;
    }

    tracing::info!(port, "proxy audio lokal aktif");

    // Terima koneksi. Tiap koneksi jadi task sendiri: WebView membuka beberapa
    // koneksi sekaligus (satu per range request) dan tidak boleh saling tunggu.
    tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((stream, _peer)) => {
                    let p = proxy.clone();
                    tokio::spawn(async move {
                        if let Err(e) = layani(p, stream).await {
                            // Klien menutup koneksi di tengah (seek/skip) itu
                            // normal, jadi cukup level debug.
                            tracing::debug!(error = %e, "koneksi proxy audio berakhir");
                        }
                    });
                }
                Err(e) => {
                    tracing::warn!(error = %e, "proxy audio gagal accept");
                    // Jeda sebentar agar tidak membanjiri log kalau error menetap.
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
            }
        }
    });

    Some(port)
}

/// Deteksi label client YouTube untuk diagnostik DBG panel
fn deteksi_client(client_opt: Option<&str>, user_agent: &str, url: &str) -> String {
    if let Some(c) = client_opt {
        if !c.trim().is_empty() {
            return c.trim().to_string();
        }
    }
    if user_agent.contains("com.google.android.apps.youtube.vr.oculus/1.71")
        || user_agent.contains("com.google.android.apps.youtube.vr.oculus/1.65")
    {
        "ANDROID_VR".to_string()
    } else if user_agent.contains("com.google.android.apps.youtube.vr.oculus") {
        "ANDROID_VR_ALT".to_string()
    } else if user_agent.contains("SamsungBrowser") || user_agent.contains("SMART-TV") {
        "TV_EMBEDDED".to_string()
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

/// Daftarkan stream dan kembalikan URL lokalnya, atau `None` kalau proxy tidak
/// berjalan.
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

/// Catat bahwa sebuah request MASUK ke proxy.
///
/// Dipanggil paling awal di `layani`, sebelum apa pun bisa gagal. Kalau panel
/// DBG menampilkan "belum dihubungi" padahal lagu sudah ditekan, berarti
/// WebView tidak pernah sampai ke sini — pemblokirannya di CSP/mixed-content,
/// bukan di proxy.
fn catat_request(status: &Arc<RwLock<StatusProxy>>, metode: &str, path: &str) {
    let mut s = status.write();
    s.jumlah_request += 1;
    // Path dipotong: id UUID panjang tidak menambah informasi.
    let p = if path.len() > 32 { &path[..32] } else { path };
    s.request_terakhir = format!("#{} {metode} {p}", s.jumlah_request);
}

/// Catat hasil upstream (atau alasan gagal) untuk request terakhir.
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

/// Tangani satu koneksi HTTP menggunakan StreamBuffer in-memory.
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

    // Pastikan downloader background berjalan (maks 1 per entri).
    pastikan_mengunduh(proxy.clone(), entri.clone());

    let buf = &entri.buffer;

    // Tunggu sampai total_len diketahui (downloader mengisi dari header upstream).
    // Timeout 15 detik: jika upstream tidak merespons sama sekali, bail out.
    let total_len = {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
        loop {
            // Cek error terlebih dahulu: clone pesan lalu drop guard sebelum .await.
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
                return balas_kosong(&mut stream, kode_resp, "Upstream Error").await;
            }
            let tl = buf.total_len.load(Ordering::Relaxed);
            if tl > 0 {
                break tl;
            }
            if tokio::time::Instant::now() >= deadline {
                catat_upstream(&proxy.status, "timeout menunggu total_len".into());
                return balas_kosong(&mut stream, 504, "Gateway Timeout").await;
            }
            tokio::select! {
                _ = buf.notify.notified() => {}
                _ = tokio::time::sleep(Duration::from_millis(200)) => {}
            }
        }
    };

    let range = cari_header(&mentah, "range");
    let (req_start, req_end_opt) = match range.as_deref().and_then(parse_range_header) {
        Some((s, e)) => (s, e),
        None => (0, None),
    };

    // Hitung rencana respons.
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

    let _ = (req_start, req_end_opt); // dipakai lewat target_start/target_end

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

    // Stream dari buffer in-memory, tunggu byte baru jika belum tersedia.
    let mut cursor = target_start;
    loop {
        if cursor > target_end {
            break;
        }

        // Cek error downloader.
        {
            let gagal = buf.gagal.read();
            if gagal.is_some() {
                tracing::warn!(
                    cursor,
                    target_end,
                    "downloader gagal saat streaming ke klien"
                );
                break;
            }
        }

        let tersedia = {
            let data = buf.data.read();
            data.len() as u64
        };

        if cursor < tersedia {
            // Ada data untuk dibaca.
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
        } else if buf.selesai.load(Ordering::Relaxed) {
            // Buffer selesai tapi cursor sudah di ujung data.
            break;
        } else {
            // Tunggu byte baru dari downloader.
            tokio::select! {
                _ = buf.notify.notified() => {}
                _ = tokio::time::sleep(Duration::from_millis(100)) => {}
            }
        }
    }

    let _ = stream.flush().await;
    Ok(())
}

/// Pastikan tepat 1 background downloader berjalan untuk entri ini.
/// Jika sudah berjalan (flag `downloader_aktif`), tidak melakukan apa-apa.
fn pastikan_mengunduh(proxy: Arc<Proxy>, entri: Arc<Entri>) {
    if entri
        .buffer
        .downloader_aktif
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return; // Sudah ada downloader berjalan.
    }
    tokio::spawn(async move {
        jalankan_downloader(proxy, entri).await;
    });
}

/// Background downloader: satu koneksi upstream kontinu dari byte 0,
/// mengisi `StreamBuffer`. Mendukung 2x retry jika koneksi putus di tengah.
async fn jalankan_downloader(proxy: Arc<Proxy>, entri: Arc<Entri>) {
    let buf = &entri.buffer;
    let mut offset: u64 = 0;
    let mut percobaan: u32 = 0;

    loop {
        match buka_koneksi_upstream(&proxy.client, &entri.url, &entri.user_agent, offset).await {
            Err((kode, pesan)) => {
                tracing::warn!(kode, %pesan, "downloader gagal membuka koneksi upstream");
                *buf.gagal.write() = Some(pesan);
                buf.kode_gagal.store(kode, Ordering::Relaxed);
                buf.notify.notify_waiters();
                return;
            }
            Ok((total, mime, mut resp)) => {
                // Set total_len dan content_type dari respons pertama.
                if buf.total_len.load(Ordering::Relaxed) == 0 {
                    buf.total_len.store(total, Ordering::Relaxed);
                    *buf.content_type.write() = mime;
                    buf.notify.notify_waiters();
                }

                // Baca stream chunk demi chunk dan append ke buffer.
                loop {
                    match resp.chunk().await {
                        Ok(Some(chunk)) => {
                            {
                                let mut data = buf.data.write();
                                data.extend_from_slice(&chunk);
                            }
                            offset += chunk.len() as u64;
                            buf.notify.notify_waiters();
                        }
                        Ok(None) => {
                            // Stream selesai.
                            buf.selesai.store(true, Ordering::Relaxed);
                            buf.notify.notify_waiters();
                            tracing::debug!(
                                offset,
                                total,
                                client = %entri.client,
                                "downloader selesai"
                            );
                            return;
                        }
                        Err(e) => {
                            tracing::warn!(
                                offset,
                                total,
                                percobaan,
                                error = %e,
                                "koneksi upstream terputus; mencoba lanjut"
                            );
                            break; // Coba lagi dari offset saat ini.
                        }
                    }
                }

                percobaan += 1;
                if percobaan >= 3 {
                    let msg =
                        format!("upstream terputus setelah {percobaan}x retry di offset={offset}");
                    *buf.gagal.write() = Some(msg);
                    buf.notify.notify_waiters();
                    return;
                }
                tokio::time::sleep(Duration::from_millis(300 * percobaan as u64)).await;
            }
        }
    }
}

/// Buka koneksi HTTP upstream dari `offset` ke atas (open-ended).
/// Mengembalikan (total_len, content_type, response) atau (kode_error, pesan).
async fn buka_koneksi_upstream(
    client: &reqwest::Client,
    url: &str,
    user_agent: &str,
    offset: u64,
) -> Result<(u64, String, reqwest::Response), (u16, String)> {
    // Coba header Range dulu; jika 403, fallback ke &range= query param.
    let range_header = format!("bytes={offset}-");
    let req = client
        .get(url)
        .header(reqwest::header::USER_AGENT, user_agent)
        .header(reqwest::header::ACCEPT, "*/*")
        .header(reqwest::header::RANGE, &range_header);

    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => return Err((502, format!("koneksi upstream gagal: {e}"))),
    };

    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN && offset == 0 {
        // Coba fallback query param &range=0-
        let url_fallback = pasang_param_range(url, 0, u64::MAX);
        let req2 = client
            .get(&url_fallback)
            .header(reqwest::header::USER_AGENT, user_agent)
            .header(reqwest::header::ACCEPT, "*/*");
        let resp2 = match req2.send().await {
            Ok(r) => r,
            Err(e) => return Err((502, format!("koneksi upstream fallback gagal: {e}"))),
        };
        let st2 = resp2.status();
        if !st2.is_success() {
            let kode = st2.as_u16();
            let body = resp2.text().await.unwrap_or_default();
            return Err((kode, crate::resolver::innertube::ringkas_body(&body)));
        }
        return ekstrak_meta_dan_resp(resp2, offset).await;
    }

    if !status.is_success() {
        let kode = status.as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err((kode, crate::resolver::innertube::ringkas_body(&body)));
    }

    ekstrak_meta_dan_resp(resp, offset).await
}

/// Ekstrak total_len dan content_type dari respons upstream.
async fn ekstrak_meta_dan_resp(
    resp: reqwest::Response,
    offset: u64,
) -> Result<(u64, String, reqwest::Response), (u16, String)> {
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("audio/mp4")
        .to_string();

    // Coba ambil total dari Content-Range, lalu Content-Length.
    let total_len = resp
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_content_range_total)
        .or_else(|| resp.content_length().map(|l| offset + l))
        .unwrap_or(0);

    Ok((total_len, content_type, resp))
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
///
/// Penjaga open proxy: id hanya dipakai sebagai kunci registry (bukan path
/// filesystem), tapi tetap divalidasi supaya tidak ada celah traversal maupun
/// id kosong yang bisa dipetakan ke entri tak terduga. Hanya segmen hex UUID
/// sederhana yang diterima.
fn ekstrak_id(path: &str) -> Option<&str> {
    let id = path.strip_prefix("/stream/")?;
    if id.is_empty() || id.len() > 64 {
        return None;
    }
    // Tolak pemisah path, traversal, dan karakter kontrol.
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
/// Mengembalikan (start, Option<end>).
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
/// Memisahkan query string setelah `?` dan sebelum `#` agar parameter pertama tidak terlewat.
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
#[allow(dead_code)]
fn ekstrak_clen(url: &str) -> Option<u64> {
    ekstrak_query_param(url, "clen").and_then(|v| v.parse::<u64>().ok())
}

/// Ambil parameter `itag` dari URL jika ada untuk keperluan diagnostik.
fn ekstrak_itag(url: &str) -> Option<u32> {
    ekstrak_query_param(url, "itag").and_then(|v| v.parse::<u32>().ok())
}

/// Pasang parameter query `&range=<start>-<end>` ke URL googlevideo
/// untuk fallback jika header HTTP Range ditolak 403.
/// Jika `end` adalah `u64::MAX`, parameter `range=` tidak menyertakan end byte (open-ended).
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
    let range_param = if end == u64::MAX {
        format!("range={start}-")
    } else {
        format!("range={start}-{end}")
    };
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
        404 => "Not Found",
        405 => "Method Not Allowed",
        416 => "Range Not Satisfiable",
        502 => "Bad Gateway",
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
        // Lima pertama sudah ter-evict, sisanya masih ada.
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
        // clen berada tepat di awal query string setelah '?'
        let url1 = "https://rr.googlevideo.com/videoplayback?clen=3542123&itag=140&expire=123";
        assert_eq!(ekstrak_clen(url1), Some(3542123));
        assert_eq!(ekstrak_itag(url1), Some(140));

        // itag berada tepat di awal query string setelah '?'
        let url2 = "https://rr.googlevideo.com/videoplayback?itag=251&clen=4200000";
        assert_eq!(ekstrak_itag(url2), Some(251));
        assert_eq!(ekstrak_clen(url2), Some(4200000));

        // URL dengan fragment di akhir
        let url3 = "https://rr.googlevideo.com/videoplayback?clen=999999&itag=140#section";
        assert_eq!(ekstrak_clen(url3), Some(999999));
        assert_eq!(ekstrak_itag(url3), Some(140));

        // URL tanpa query string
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
        // Sah: hex UUID simple yang dihasilkan `daftar`.
        assert_eq!(
            ekstrak_id("/stream/9f1c2ab3d4e5f60718293a4b5c6d7e8f"),
            Some("9f1c2ab3d4e5f60718293a4b5c6d7e8f")
        );
        // Tolak: prefix salah, id kosong, traversal, query, karakter aneh.
        assert_eq!(ekstrak_id("/"), None);
        assert_eq!(ekstrak_id("/proxy"), None);
        assert_eq!(ekstrak_id("/stream/"), None);
        assert_eq!(ekstrak_id("/stream/../../etc"), None);
        assert_eq!(ekstrak_id("/stream/abc?x=1"), None);
        assert_eq!(ekstrak_id("/stream/a.b"), None);
        assert_eq!(ekstrak_id("/stream/a/b"), None);
        assert_eq!(ekstrak_id("/stream/%20"), None);
    }

    // SATU test async, bukan dua: `PROXY` adalah OnceLock global dan accept
    // loop-nya hidup di runtime tempat `mulai` pertama dipanggil. Kalau dipisah
    // jadi dua `#[tokio::test]`, runtime pertama drop saat testnya selesai —
    // accept loop ikut mati, tapi OnceLock tetap memegang port, sehingga test
    // kedua connect ke listener yang sudah mati (ConnectionRefused). Digabung
    // supaya bind, daftar, dan request TCP nyata berbagi satu runtime hidup.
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

        // Panggilan kedua tidak boleh bind ulang.
        assert!(mulai(
            Arc::new(RwLock::new(None)),
            Arc::new(RwLock::new(StatusProxy::default()))
        )
        .await
        .is_none());

        // Request ke path tak dikenal harus dijawab 404 (penjaga open proxy),
        // diuji lewat koneksi TCP nyata ke listener yang sedang hidup.
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        stream
            .write_all(b"GET /bukan-stream HTTP/1.1\r\nHost: x\r\n\r\n")
            .await
            .unwrap();
        let mut buf = [0u8; 64];
        let n = stream.read(&mut buf).await.unwrap();
        let resp = String::from_utf8_lossy(&buf[..n]);
        assert!(resp.starts_with("HTTP/1.1 404"), "dapat: {resp}");

        // Diagnostik harus mencatat request itu: inilah bukti yang membedakan
        // "WebView memblokir" dari "YouTube menolak".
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

    /// Verifikasi bahwa StreamBuffer mendukung multi-range read saat data
    /// diisi secara bertahap: satu producer append 200 byte ke buffer,
    /// dua reader meminta rentang [0-99] dan [100-199] secara terpisah,
    /// keduanya harus mendapat data yang benar.
    #[tokio::test]
    async fn stream_buffer_multi_range_read() {
        let buf = Arc::new(StreamBuffer::baru("audio/webm".into()));

        // Producer: append 100 byte pertama lalu notify, lalu 100 byte berikutnya.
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

        // Tunggu total_len tersedia.
        loop {
            if buf.total_len.load(Ordering::Relaxed) > 0 {
                break;
            }
            buf.notify.notified().await;
        }

        // Reader 1: baca rentang [0, 99].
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

        // Reader 2: baca rentang [100, 199].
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
}
