use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

/// Membangun rustls::ClientConfig murni Rust dengan root CA webpki
/// tanpa ketergantungan pada verifier native platform (JNI Android).
fn make_webpki_rustls_config() -> rustls::ClientConfig {
    // Di workspace ini dua provider ikut terkompilasi (ring lewat gpui,
    // aws-lc-rs lewat rustls default). Tanpa default eksplisit, `builder()`
    // panic "Could not automatically determine the CryptoProvider" saat test
    // gabungan; aplikasi sendiri sudah memasangnya di awal `main`.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let mut root_store = rustls::RootCertStore::empty();
    root_store.add_parsable_certificates(webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter().cloned());

    rustls::ClientConfig::builder()
        .with_root_certificates(root_store)
        .with_no_client_auth()
}

/// Menghasilkan ClientBuilder reqwest yang sudah dikonfigurasi dengan
/// WebPKI TLS murni Rust. Aman dijalankan di Android tanpa JNI init.
pub fn new_client_builder() -> reqwest::ClientBuilder {
    let config = make_webpki_rustls_config();
    reqwest::Client::builder().tls_backend_preconfigured(config)
}

/// Helper untuk membuat `reqwest::Client` standar dengan WebPKI TLS.
pub fn new_client() -> reqwest::Result<reqwest::Client> {
    new_client_builder().build()
}

/// Helper untuk membuat `reqwest::Client` dengan timeout tertentu.
pub fn new_client_with_timeout(timeout: Duration) -> reqwest::Result<reqwest::Client> {
    new_client_builder().timeout(timeout).build()
}

/// Membangun `reqwest::Client` khusus ytmapi-rs (64KiB HTTP2 max header list size)
/// menggunakan WebPKI TLS murni Rust.
pub fn new_ytmapi_client() -> reqwest::Result<reqwest::Client> {
    const HTTP2_MAX_HEADER_LIST_SIZE: u32 = 1024 * 64; // 64KiB
    tahan_koneksi_mati(new_client_builder().http2_max_header_list_size(HTTP2_MAX_HEADER_LIST_SIZE))
        // Client ini hidup selama proses dan tidak punya timeout total, jadi
        // soket zombie (HP tidur / ganti jaringan) bisa menggantung request
        // metadata tanpa batas. 30 dtk tanpa satu byte pun = putus.
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(30))
        .build()
}

/// Membuat koneksi yang mati diam-diam (NAT melepas soket, HP tidur, Wi-Fi ↔
/// 4G) terdeteksi dan dibuang dalam hitungan detik, bukan menit.
///
/// Tanpa ini `reqwest` menyimpan koneksi menganggur 90 detik berdasarkan jam
/// monotonik — yang berhenti saat perangkat tidur — dan tidak pernah mengirim
/// keepalive, sehingga soket zombie tetap di pool dan dipakai request
/// berikutnya.
fn tahan_koneksi_mati(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    let builder = builder
        .pool_idle_timeout(Duration::from_secs(20))
        .tcp_keepalive(Duration::from_secs(30))
        .tcp_keepalive_interval(Duration::from_secs(10))
        .http2_keep_alive_interval(Duration::from_secs(15))
        .http2_keep_alive_timeout(Duration::from_secs(10))
        .http2_keep_alive_while_idle(true);
    // Data terkirim yang tidak di-ACK 30 dtk memutus soket (Linux/Android).
    #[cfg(any(target_os = "android", target_os = "linux"))]
    let builder = builder.tcp_user_timeout(Duration::from_secs(30));
    builder
}

/// Helper client khusus streaming dan InnerTube yang memaksa IPv4.
///
/// Googlevideo mengikat stream URL ke IP yang dipakai saat request `/player`.
/// Pada perangkat Android dual-stack (IPv4/IPv6), jika `/player` lewat IPv6
/// tetapi request proxy lewat IPv4 (atau sebaliknya), googlevideo langsung
/// membalas `403 Forbidden`. Dengan memaksa bind `0.0.0.0` (IPv4 unspecified),
/// semua koneksi handshake dipastikan keluar via interface IPv4 yang konsisten.
pub fn build_streaming_client(
    timeout: Option<Duration>,
    connect_timeout: Option<Duration>,
) -> reqwest::Result<reqwest::Client> {
    let mut builder =
        tahan_koneksi_mati(new_client_builder().local_address(IpAddr::V4(Ipv4Addr::UNSPECIFIED)));

    if let Some(t) = timeout {
        builder = builder.timeout(t);
    }
    if let Some(ct) = connect_timeout {
        builder = builder.connect_timeout(ct);
    }

    match builder.build() {
        Ok(c) => Ok(c),
        Err(e) => {
            tracing::warn!(error = %e, "gagal build streaming client dengan local_address IPv4; mencoba fallback builder normal");
            let mut fallback = tahan_koneksi_mati(new_client_builder());
            if let Some(t) = timeout {
                fallback = fallback.timeout(t);
            }
            if let Some(ct) = connect_timeout {
                fallback = fallback.connect_timeout(ct);
            }
            fallback.build()
        }
    }
}
