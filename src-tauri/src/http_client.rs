use std::time::Duration;

/// Membangun rustls::ClientConfig murni Rust dengan root CA webpki
/// tanpa ketergantungan pada verifier native platform (JNI Android).
fn make_webpki_rustls_config() -> rustls::ClientConfig {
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
    new_client_builder()
        .http2_max_header_list_size(HTTP2_MAX_HEADER_LIST_SIZE)
        .build()
}
