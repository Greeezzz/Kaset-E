//! Local HTTP Loopback Server untuk OAuth Callback (Fase 6 Cloud Sync).
//!
//! Mendengarkan di `http://127.0.0.1:3000` saat proses login Google/OAuth berjalan.
//! Mengambil `#access_token` dan `refresh_token`, mengoper ke frontend via Tauri event,
//! lalu menyajikan halaman HTML "Login Berhasil, silakan kembali ke Kaset".

use std::net::SocketAddr;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;

static RUNNING_SERVER: Mutex<Option<tokio::sync::oneshot::Sender<()>>> = Mutex::const_new(None);

/// Bahasa halaman callback (`"en"` atau `"id"`). Disetel frontend saat login;
/// default English supaya halaman tetap masuk akal walau belum pernah disetel.
static CALLBACK_LANG: Mutex<&'static str> = Mutex::const_new("en");

/// Simpan bahasa aplikasi untuk halaman callback. Nilai tak dikenal → English.
pub async fn set_callback_lang(lang: &str) {
    let nilai = if lang == "id" { "id" } else { "en" };
    *CALLBACK_LANG.lock().await = nilai;
}

/// Teks halaman callback per bahasa. Ditaruh di satu tempat supaya template
/// HTML tidak perlu tahu bahasa mana yang sedang dipakai.
struct TeksCallback {
    judul: &'static str,
    h1: &'static str,
    deskripsi: &'static str,
    menyambung: &'static str,
    terhubung: &'static str,
    gagal: &'static str,
    footer: &'static str,
}

fn teks_callback(lang: &str) -> TeksCallback {
    if lang == "id" {
        TeksCallback {
            judul: "Kaset — Login Berhasil",
            h1: "// LOGIN BERHASIL",
            deskripsi: "Autentikasi Google berhasil diterima oleh aplikasi <b>Kaset</b>.",
            menyambung: "Menyambungkan ke aplikasi Kaset...",
            terhubung: "✓ Terhubung! Silakan kembali ke Kaset.",
            gagal: "Gagal mengirim ke Kaset. Coba kembali ke aplikasi.",
            footer: "Kamu bisa menutup tab ini dan kembali ke aplikasi Kaset.",
        }
    } else {
        TeksCallback {
            judul: "Kaset — Signed In",
            h1: "// SIGNED IN",
            deskripsi: "Google authentication was received by the <b>Kaset</b> app.",
            menyambung: "Connecting to Kaset...",
            terhubung: "✓ Connected! Please return to Kaset.",
            gagal: "Could not reach Kaset. Try returning to the app.",
            footer: "You can close this tab and go back to the Kaset app.",
        }
    }
}

/// Template halaman callback. Placeholder diisi oleh `teks_callback`.
const TEMPLATE_CALLBACK: &str = r#"<!DOCTYPE html>
<html lang="__LANG__">
<head>
    <meta charset="utf-8">
    <title>__JUDUL__</title>
    <style>
        body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, monospace; background: #0c0d0e; color: #e5e5e5; display: flex; align-items: center; justify-content: center; height: 100vh; margin: 0; text-align: center; }
        .card { background: #141517; border: 1px solid #ffcc00; padding: 40px; border-radius: 4px; box-shadow: 0 8px 24px rgba(0,0,0,0.5); max-width: 440px; }
        h1 { font-size: 18px; color: #ffcc00; margin-bottom: 12px; letter-spacing: 0.08em; text-transform: uppercase; }
        p { font-size: 13px; color: #888; margin: 0; line-height: 1.6; }
        #status { margin-top: 15px; font-size: 12px; color: #ffcc00; font-family: monospace; }
    </style>
</head>
<body>
    <div class="card">
        <h1>__H1__</h1>
        <p>__DESKRIPSI__</p>
        <div id="status">__MENYAMBUNG__</div>
        <p style="margin-top: 15px; color: #666; font-size: 12px;">__FOOTER__</p>
    </div>
    <script>
        const hash = window.location.hash.substring(1);
        if (hash) {
            fetch('/callback', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({ hash })
            }).then(() => {
                document.getElementById('status').innerText = '__TERHUBUNG__';
                setTimeout(() => { window.close(); }, 1200);
            }).catch(() => {
                document.getElementById('status').innerText = '__GAGAL__';
            });
        }
    </script>
</body>
</html>"#;

/// Halaman callback yang sudah terisi. Dipisah supaya bisa diuji tanpa socket.
fn halaman_callback(lang: &str) -> String {
    let teks = teks_callback(lang);
    TEMPLATE_CALLBACK
        .replace("__LANG__", if lang == "id" { "id" } else { "en" })
        .replace("__JUDUL__", teks.judul)
        .replace("__H1__", teks.h1)
        .replace("__DESKRIPSI__", teks.deskripsi)
        .replace("__MENYAMBUNG__", teks.menyambung)
        .replace("__TERHUBUNG__", teks.terhubung)
        .replace("__GAGAL__", teks.gagal)
        .replace("__FOOTER__", teks.footer)
}

/// Membaca satu HTTP request secara utuh hingga batas header dan seluruh Content-Length terbaca.
async fn read_http_request(stream: &mut TcpStream) -> Result<String, std::io::Error> {
    let mut data = Vec::with_capacity(4096);
    let mut buf = [0u8; 1024];

    // 1. Baca sampai "\r\n\r\n" (akhir header)
    let mut header_end = None;
    while header_end.is_none() {
        let n = stream.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = Some(pos + 4);
        }
        if data.len() > 32 * 1024 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "HTTP request header terlalu besar",
            ));
        }
    }

    let end_pos = match header_end {
        Some(pos) => pos,
        None => return Ok(String::from_utf8_lossy(&data).to_string()),
    };

    let header_str = String::from_utf8_lossy(&data[..end_pos]).to_string();
    let mut content_length: usize = 0;
    for line in header_str.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                if let Ok(len) = v.trim().parse::<usize>() {
                    content_length = len;
                }
            }
        }
    }

    // 2. Baca sisa body sesuai Content-Length
    let current_body_len = data.len() - end_pos;
    if current_body_len < content_length {
        let remaining = content_length - current_body_len;
        let mut body_buf = vec![0u8; remaining];
        stream.read_exact(&mut body_buf).await?;
        data.extend_from_slice(&body_buf);
    }

    Ok(String::from_utf8_lossy(&data).to_string())
}

/// Mulai loopback listener di port 3000 (jika belum berjalan).
pub async fn start_oauth_listener(app: AppHandle) -> Result<(), String> {
    let mut lock = RUNNING_SERVER.lock().await;
    if lock.is_some() {
        return Ok(()); // Sudah berjalan
    }

    let addr: SocketAddr = "127.0.0.1:3000".parse().unwrap();
    let listener = match TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => return Err(format!("Gagal membuka port 3000: {e}")),
    };

    let (shutdown_tx, mut shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    *lock = Some(shutdown_tx);

    let app_clone = Arc::new(app);

    tokio::spawn(async move {
        tracing::info!("OAuth local server mendengarkan di http://127.0.0.1:3000");

        loop {
            tokio::select! {
                _ = &mut shutdown_rx => {
                    tracing::info!("OAuth local server dihentikan.");
                    break;
                }
                accept_res = listener.accept() => {
                    let (mut stream, _) = match accept_res {
                        Ok(pair) => pair,
                        Err(_) => continue,
                    };

                    let req = match tokio::time::timeout(
                        std::time::Duration::from_secs(5),
                        read_http_request(&mut stream),
                    ).await {
                        Ok(Ok(r)) => r,
                        _ => continue,
                    };

                    // Jika ini adalah request POST yang membawa hash fragment via JavaScript
                    if req.starts_with("POST /callback") {
                        if let Some(body_start) = req.find("\r\n\r\n") {
                            let body = &req[body_start + 4..];
                            let _ = app_clone.emit("oauth://token", body.trim().to_string());

                            // Bawa jendela Kaset ke depan
                            if let Some(w) = app_clone.get_webview_window("main") {
                                let _ = w.unminimize();
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }

                        let resp = "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nConnection: close\r\nAccess-Control-Allow-Origin: *\r\n\r\nOK";
                        let _ = stream.write_all(resp.as_bytes()).await;
                        continue;
                    }

                    // Halaman landing pertama untuk menangkap `#access_token` di URL fragment.
                    // Bahasanya mengikuti bahasa aplikasi; default English bila belum disetel.
                    let lang = *CALLBACK_LANG.lock().await;
                    let html = halaman_callback(lang);

                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=UTF-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        html.len(),
                        html
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                }
            }
        }

        let mut lock = RUNNING_SERVER.lock().await;
        *lock = None;
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::halaman_callback;

    #[test]
    fn halaman_default_english() {
        let html = halaman_callback("en");
        assert!(html.contains("lang=\"en\""));
        assert!(html.contains("// SIGNED IN"));
        assert!(html.contains("Connecting to Kaset"));
        assert!(!html.contains("__"));
        assert!(!html.contains("Menyambungkan"));
    }

    #[test]
    fn halaman_bahasa_indonesia() {
        let html = halaman_callback("id");
        assert!(html.contains("lang=\"id\""));
        assert!(html.contains("// LOGIN BERHASIL"));
        assert!(html.contains("Menyambungkan ke aplikasi Kaset"));
        assert!(!html.contains("__"));
    }

    #[test]
    fn bahasa_tak_dikenal_jadi_english() {
        let html = halaman_callback("fr");
        assert!(html.contains("lang=\"en\""));
        assert!(html.contains("// SIGNED IN"));
    }
}
