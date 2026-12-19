//! Autentikasi Supabase: Email OTP 6 digit (parity `src/` web).
//!
//! Satu sumber untuk desktop & Android: validasi, panggilan HTTP, dan parsing
//! sesi ada di sini. UI hanya memanggil `kirim_otp` / `verifikasi_otp` lalu
//! menyimpan `Session` yang dihasilkan.
//!
//! Skema `Session` sengaja identik dengan `auth.json` lama (Google PKCE):
//! `access_token`, `refresh_token`, `expires_at`, `user_id`, `email`, `name`,
//! `avatar_url`. Karena itu `refresh_session` dan `sync_now` yang sudah ada
//! langsung bekerja tanpa cabang khusus.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Proyek Supabase Kaset. Dipakai juga oleh `crates/kaset-desktop`.
pub const SUPABASE_URL: &str = "https://itqcjpunnnqsnudgbpli.supabase.co";
pub const SUPABASE_ANON_KEY: &str =
    "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6Iml0cWNqcHVubm5xc251ZGdicGxpIiwicm9sZSI6ImFub24iLCJpYXQiOjE3OTU3OTA1ODYsImV4cCI6MjExMTM2NjU4Nn0.eMipMryNEhrBZP8XD0b3WXXPKrjxjqbGMhy3istV2Ow";

/// Batas waktu HTTP. Cukup longgar untuk jaringan seluler, cukup ketat agar UI
/// tidak menggantung saat Supabase tidak merespons.
const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("email tidak valid")]
    EmailTidakValid,
    #[error("kode harus 6 digit angka")]
    KodeTidakValid,
    #[error("Supabase belum dikonfigurasi")]
    SupabaseBelumDikonfigurasi,
    #[error("terlalu banyak percobaan, tunggu sebentar lalu coba lagi")]
    RateLimit,
    #[error("ditolak Supabase: {0}")]
    Ditolak(String),
    #[error("jaringan bermasalah: {0}")]
    Jaringan(String),
    #[error("respons auth tidak valid: {0}")]
    Payload(String),
}

/// Sesi Supabase standar. Field-nya sama persis dengan `auth.json` versi PKCE.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: i64,
    pub user_id: String,
    pub email: Option<String>,
    pub name: String,
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub provider_token: Option<String>,
    #[serde(default)]
    pub provider_token_expires_at: Option<i64>,
}

impl Session {
    /// Token dianggap kedaluwarsa 60 dtk lebih awal supaya request berikutnya
    /// tidak berangkat dengan token yang mati di tengah jalan.
    pub fn kedaluwarsa(&self) -> bool {
        self.expires_at <= sekarang_ms() / 1000 + 60
    }

    /// Kembalikan `provider_token` Google jika ada, tidak kosong, dan belum
    /// mendekati kedaluwarsa (margin 60 detik).
    pub fn valid_provider_token(&self) -> Option<&str> {
        let tok = self
            .provider_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())?;
        let masih_valid = self
            .provider_token_expires_at
            .map(|exp| exp > sekarang_ms() / 1000 + 60)
            .unwrap_or(true);
        masih_valid.then_some(tok)
    }

    /// Pertahankan `provider_token` dari sesi sebelumnya saat `refresh_token`
    /// Supabase tidak mengembalikan token provider baru (selama belum kedaluwarsa);
    /// bersihkan bila sudah kedaluwarsa.
    pub fn merge_provider_token_from(&mut self, prev: &Session) {
        if self.provider_token.is_none() && prev.valid_provider_token().is_some() {
            self.provider_token = prev.provider_token.clone();
            self.provider_token_expires_at = prev.provider_token_expires_at;
        }
        if self.valid_provider_token().is_none() {
            self.provider_token = None;
            self.provider_token_expires_at = None;
        }
    }
}

/// Bangun URL otorisasi Google OAuth PKCE lewat Supabase GoTrue.
/// Catatan: parameter GoTrue bernama `scopes` (bukan `scope`).
pub fn build_google_oauth_url(
    supabase_url: &str,
    redirect_to: &str,
    code_challenge: &str,
    scopes: Option<&str>,
    prompt_consent: bool,
) -> String {
    let base = format!("{}/auth/v1/authorize", supabase_url.trim_end_matches('/'));
    let mut params: Vec<(&str, &str)> = vec![
        ("provider", "google"),
        ("redirect_to", redirect_to),
        ("code_challenge", code_challenge),
        ("code_challenge_method", "s256"),
    ];
    if let Some(sc) = scopes.map(str::trim).filter(|s| !s.is_empty()) {
        params.push(("scopes", sc));
    }
    // Selalu paksa pemilih akun Google (`select_account`) agar browser tidak diam-diam
    // login ulang ke akun lama setelah pengguna logout atau ingin ganti akun.
    let prompt = if prompt_consent {
        "select_account consent"
    } else {
        "select_account"
    };
    params.push(("prompt", prompt));
    reqwest::Url::parse_with_params(&base, &params)
        .map(|u| u.to_string())
        .unwrap_or(base)
}

pub fn sekarang_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Validasi email sederhana: satu `@`, ada teks di kedua sisi, domain ber-titik.
/// Tidak mencoba menjadi parser RFC 5322 — Supabase tetap memvalidasi ulang.
pub fn email_valid(email: &str) -> bool {
    let e = email.trim();
    if e.len() < 5 || e.len() > 254 || e.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((lokal, domain)) = e.split_once('@') else {
        return false;
    };
    !lokal.is_empty()
        && !domain.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// Kode OTP Supabase selalu 6 digit. Spasi/strip dibuang supaya kode yang
/// ditempel dari email tetap diterima.
pub fn kode_valid(kode: &str) -> bool {
    let bersih = normalisasi_kode(kode);
    bersih.len() == 6 && bersih.chars().all(|c| c.is_ascii_digit())
}

pub fn normalisasi_kode(kode: &str) -> String {
    kode.chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect()
}

/// Parsing payload sukses Supabase (`/auth/v1/verify` atau refresh).
pub fn parse_session_payload(text: &str) -> Result<Session, AuthError> {
    #[derive(Deserialize)]
    struct User {
        id: String,
        email: Option<String>,
        user_metadata: Option<Meta>,
    }
    #[derive(Deserialize)]
    struct Meta {
        avatar_url: Option<String>,
        full_name: Option<String>,
        name: Option<String>,
    }
    #[derive(Deserialize)]
    struct Resp {
        access_token: String,
        refresh_token: String,
        expires_in: i64,
        #[serde(default)]
        provider_token: Option<String>,
        user: User,
    }

    let r: Resp = serde_json::from_str(text).map_err(|e| AuthError::Payload(e.to_string()))?;
    if r.access_token.is_empty() || r.refresh_token.is_empty() || r.user.id.is_empty() {
        return Err(AuthError::Payload("token/user kosong".into()));
    }
    let meta = r.user.user_metadata.unwrap_or(Meta {
        avatar_url: None,
        full_name: None,
        name: None,
    });
    let name = meta
        .full_name
        .or(meta.name)
        .or_else(|| r.user.email.clone())
        .unwrap_or_else(|| "Pengguna Kaset".into());
    let now_sec = sekarang_ms() / 1000;
    let provider_token = r
        .provider_token
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let provider_token_expires_at = provider_token.as_ref().map(|_| now_sec + 3300);
    Ok(Session {
        access_token: r.access_token,
        refresh_token: r.refresh_token,
        expires_at: now_sec + r.expires_in,
        user_id: r.user.id,
        email: r.user.email,
        name,
        avatar_url: meta.avatar_url,
        provider_token,
        provider_token_expires_at,
    })
}

/// Ambil pesan error Supabase dari payload JSON (`msg` / `message` /
/// `error_description`), fallback ke teks mentah yang dipotong.
pub fn pesan_error(status: u16, body: &str) -> AuthError {
    if status == 429 {
        return AuthError::RateLimit;
    }
    let bersih = body.trim();
    let pesan = serde_json::from_str::<serde_json::Value>(bersih)
        .ok()
        .and_then(|v| {
            ["msg", "message", "error_description", "error"]
                .iter()
                .find_map(|k| v.get(k).and_then(|s| s.as_str()).map(str::to_string))
        })
        .unwrap_or_else(|| bersih.chars().take(240).collect());
    let pesan = if pesan.is_empty() {
        format!("HTTP {status}")
    } else {
        pesan
    };
    match status {
        401 | 403 => AuthError::Ditolak(pesan),
        _ => AuthError::Ditolak(format!("HTTP {status}: {pesan}")),
    }
}

/// Hapus riwayat putar + statistik mendengar pengguna di cloud memakai
/// konfigurasi proyek Kaset.
pub async fn hapus_riwayat_cloud(access_token: &str, user_id: &str) -> Result<(), AuthError> {
    SupabaseAuth::kaset()?
        .hapus_riwayat(access_token, user_id)
        .await
}

/// Klien Supabase Auth. Dibuat sekali per operasi; `reqwest::Client` sudah
/// memakai connection pool internal.
pub struct SupabaseAuth {
    pub url: String,
    anon_key: String,
    client: reqwest::Client,
}

impl SupabaseAuth {
    /// Konfigurasi proyek Kaset. Mengembalikan error kalau URL/key kosong,
    /// supaya UI bisa menampilkan "Supabase belum dikonfigurasi" alih-alih
    /// request yang pasti gagal.
    pub fn kaset() -> Result<Self, AuthError> {
        Self::dengan_konfigurasi(SUPABASE_URL, SUPABASE_ANON_KEY)
    }

    pub fn dengan_konfigurasi(url: &str, anon_key: &str) -> Result<Self, AuthError> {
        if url.trim().is_empty() || anon_key.trim().is_empty() {
            return Err(AuthError::SupabaseBelumDikonfigurasi);
        }
        let client = crate::http_client::new_client_with_timeout(TIMEOUT)
            .map_err(|e| AuthError::Jaringan(e.to_string()))?;
        Ok(Self {
            url: url.trim_end_matches('/').to_string(),
            anon_key: anon_key.to_string(),
            client,
        })
    }

    /// Hapus riwayat putar dan statistik mendengar milik satu pengguna di
    /// cloud. PostgREST menghapus semua baris yang cocok dalam satu request,
    /// jadi tidak ada paging; kalau tabel pertama ditolak, tabel kedua tidak
    /// dikirim supaya error yang tampil tetap satu.
    pub async fn hapus_riwayat(&self, access_token: &str, user_id: &str) -> Result<(), AuthError> {
        for tabel in ["cloud_play_history", "cloud_listen_events"] {
            let resp = self
                .client
                .delete(format!("{}/rest/v1/{tabel}?user_id=eq.{user_id}", self.url))
                .header("apikey", &self.anon_key)
                .header("Authorization", format!("Bearer {access_token}"))
                .send()
                .await
                .map_err(|e| AuthError::Jaringan(e.to_string()))?;
            let status = resp.status();
            if !status.is_success() {
                let text = resp.text().await.unwrap_or_default();
                return Err(pesan_error(status.as_u16(), &text));
            }
        }
        Ok(())
    }

    /// `POST /auth/v1/otp` — Supabase mengirim kode 6 digit ke email.
    pub async fn kirim_otp(&self, email: &str) -> Result<(), AuthError> {
        let email = email.trim();
        if !email_valid(email) {
            return Err(AuthError::EmailTidakValid);
        }
        let resp = self
            .client
            .post(format!("{}/auth/v1/otp", self.url))
            .header("apikey", &self.anon_key)
            .json(&serde_json::json!({ "email": email }))
            .send()
            .await
            .map_err(|e| AuthError::Jaringan(e.to_string()))?;
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(pesan_error(status.as_u16(), &text));
        }
        Ok(())
    }

    /// `POST /auth/v1/verify` dengan `type: "email"` — tukar kode jadi sesi.
    pub async fn verifikasi_otp(&self, email: &str, kode: &str) -> Result<Session, AuthError> {
        let email = email.trim();
        if !email_valid(email) {
            return Err(AuthError::EmailTidakValid);
        }
        let kode = normalisasi_kode(kode);
        if !kode_valid(&kode) {
            return Err(AuthError::KodeTidakValid);
        }
        let resp = self
            .client
            .post(format!("{}/auth/v1/verify", self.url))
            .header("apikey", &self.anon_key)
            .json(&serde_json::json!({
                "type": "email",
                "email": email,
                "token": kode,
            }))
            .send()
            .await
            .map_err(|e| AuthError::Jaringan(e.to_string()))?;
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(pesan_error(status.as_u16(), &text));
        }
        parse_session_payload(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_valid_menerima_format_normal() {
        for ok in ["a@b.co", "chelo.lagu+kaset@gmail.com", "x@sub.domain.id"] {
            assert!(email_valid(ok), "{ok} harus valid");
        }
        for bad in ["", "a@b", "a b@c.id", "@c.id", "a@", "a@@b.id", "a@b."] {
            assert!(!email_valid(bad), "{bad} harus ditolak");
        }
    }

    #[test]
    fn kode_enam_digit_dinormalisasi() {
        assert!(kode_valid("123456"));
        assert!(kode_valid("123 456"));
        assert!(kode_valid("123-456"));
        assert!(!kode_valid("12345"));
        assert!(!kode_valid("1234567"));
        assert!(!kode_valid("abcdef"));
        assert_eq!(normalisasi_kode(" 1 2-3 4 5 6 "), "123456");
    }

    #[test]
    fn parse_session_sukses_memetakan_metadata() {
        let json = r#"{
            "access_token":"at","refresh_token":"rt","expires_in":3600,
            "user":{"id":"u1","email":"chelo@kaset.id","user_metadata":{
                "full_name":"Chelo","avatar_url":"https://x/a.png"
            }}
        }"#;
        let s = parse_session_payload(json).unwrap();
        assert_eq!(s.access_token, "at");
        assert_eq!(s.refresh_token, "rt");
        assert_eq!(s.user_id, "u1");
        assert_eq!(s.email.as_deref(), Some("chelo@kaset.id"));
        assert_eq!(s.name, "Chelo");
        assert_eq!(s.avatar_url.as_deref(), Some("https://x/a.png"));
        assert!(s.expires_at > sekarang_ms() / 1000);
    }

    #[test]
    fn parse_session_gagal_kalau_payload_tidak_lengkap() {
        assert!(parse_session_payload("{}").is_err());
        assert!(parse_session_payload("bukan json").is_err());
        let kosong = r#"{"access_token":"","refresh_token":"","expires_in":1,
            "user":{"id":""}}"#;
        assert!(parse_session_payload(kosong).is_err());
    }

    #[test]
    fn pesan_error_membaca_json_supabase() {
        match pesan_error(422, r#"{"msg":"Email tidak terdaftar"}"#) {
            AuthError::Ditolak(p) => assert!(p.contains("tidak terdaftar")),
            lain => panic!("harus Ditolak, dapat {lain:?}"),
        }
        assert!(matches!(pesan_error(429, "{}"), AuthError::RateLimit));
        match pesan_error(400, "teks polos") {
            AuthError::Ditolak(p) => assert!(p.contains("teks polos")),
            lain => panic!("harus Ditolak, dapat {lain:?}"),
        }
    }

    #[test]
    fn session_kedaluwarsa_memakai_batas_satu_menit() {
        let mut s = Session {
            expires_at: sekarang_ms() / 1000 + 120,
            ..Default::default()
        };
        assert!(!s.kedaluwarsa());
        s.expires_at = sekarang_ms() / 1000 + 30;
        assert!(s.kedaluwarsa());
    }

    #[test]
    fn session_lama_tanpa_provider_token_tetap_kompatibel_dan_valid_check() {
        let legacy_json = r#"{
            "access_token":"at","refresh_token":"rt","expires_at":9999999999,
            "user_id":"u1","email":"chelo@kaset.id","name":"Chelo","avatar_url":null
        }"#;
        let legacy: Session = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(legacy.provider_token, None);
        assert_eq!(legacy.provider_token_expires_at, None);
        assert_eq!(legacy.valid_provider_token(), None);

        let pkce_json = r#"{
            "access_token":"at","refresh_token":"rt","expires_in":3600,
            "provider_token":"ya29.test-google-token",
            "user":{"id":"u1","email":"chelo@kaset.id","user_metadata":{"full_name":"Chelo"}}
        }"#;
        let mut s = parse_session_payload(pkce_json).unwrap();
        assert_eq!(s.valid_provider_token(), Some("ya29.test-google-token"));
        assert!(s.provider_token_expires_at.unwrap() > sekarang_ms() / 1000 + 3000);

        // Merge mempertahankan provider_token valid bila refresh tidak mengirimnya
        let mut refreshed = parse_session_payload(
            r#"{"access_token":"at2","refresh_token":"rt2","expires_in":3600,"user":{"id":"u1"}}"#,
        )
        .unwrap();
        assert_eq!(refreshed.valid_provider_token(), None);
        refreshed.merge_provider_token_from(&s);
        assert_eq!(
            refreshed.valid_provider_token(),
            Some("ya29.test-google-token")
        );

        // Bila sudah lewat batas, dianggap invalid dan dibersihkan saat merge
        s.provider_token_expires_at = Some(sekarang_ms() / 1000 + 30);
        assert_eq!(s.valid_provider_token(), None);
        let mut refreshed2 = parse_session_payload(
            r#"{"access_token":"at3","refresh_token":"rt3","expires_in":3600,"user":{"id":"u1"}}"#,
        )
        .unwrap();
        refreshed2.merge_provider_token_from(&s);
        assert_eq!(refreshed2.provider_token, None);
    }

    #[test]
    fn build_google_oauth_url_memasang_scopes_dan_consent() {
        let plain = build_google_oauth_url(
            "https://example.supabase.co",
            "http://127.0.0.1:3000/callback",
            "chal123",
            None,
            false,
        );
        assert!(plain.contains("provider=google"));
        assert!(plain.contains("code_challenge=chal123"));
        assert!(!plain.contains("scopes="));
        assert!(plain.contains("prompt=select_account"));
        assert!(!plain.contains("consent"));

        let yt = build_google_oauth_url(
            "https://example.supabase.co",
            "http://127.0.0.1:3000/callback",
            "chal123",
            Some("https://www.googleapis.com/auth/youtube.readonly"),
            true,
        );
        assert!(yt.contains("scopes=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fyoutube.readonly"));
        assert!(
            yt.contains("prompt=select_account+consent")
                || yt.contains("prompt=select_account%20consent")
        );
    }

    /// Server HTTP mini: baca header request, catat, balas `status`, tutup.
    /// Dipakai membuktikan dua DELETE dikirim ke tabel yang benar tanpa
    /// menyentuh Supabase asli.
    async fn layani_hapus(
        status: &'static str,
        jumlah: usize,
    ) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback");
        let alamat = listener.local_addr().expect("alamat");
        let rekaman = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let rek = std::sync::Arc::clone(&rekaman);
        tokio::spawn(async move {
            for _ in 0..jumlah {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let mut buf = Vec::new();
                let mut chunk = [0u8; 1024];
                loop {
                    match stream.read(&mut chunk).await {
                        Ok(0) => break,
                        Ok(n) => {
                            buf.extend_from_slice(&chunk[..n]);
                            if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                if let Ok(mut r) = rek.lock() {
                    r.push(String::from_utf8_lossy(&buf).into_owned());
                }
                let balasan =
                    format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                let _ = stream.write_all(balasan.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        });
        (format!("http://{alamat}"), rekaman)
    }

    #[tokio::test]
    async fn hapus_riwayat_cloud_mengirim_delete_ke_dua_tabel() {
        let (url, rekaman) = layani_hapus("204 No Content", 2).await;
        let auth = SupabaseAuth::dengan_konfigurasi(&url, "anon-uji").expect("klien");

        auth.hapus_riwayat("token-uji", "uid-1")
            .await
            .expect("hapus harus berhasil");

        let reqs = rekaman.lock().expect("rekaman").clone();
        assert_eq!(reqs.len(), 2);
        let teks = reqs.join("\n").to_lowercase();
        assert!(teks.contains("delete /rest/v1/cloud_play_history?user_id=eq.uid-1"));
        assert!(teks.contains("delete /rest/v1/cloud_listen_events?user_id=eq.uid-1"));
        assert!(teks.contains("apikey: anon-uji"));
        assert!(teks.contains("authorization: bearer token-uji"));
    }

    #[tokio::test]
    async fn hapus_riwayat_cloud_berhenti_saat_tabel_pertama_ditolak() {
        let (url, rekaman) = layani_hapus("401 Unauthorized", 1).await;
        let auth = SupabaseAuth::dengan_konfigurasi(&url, "anon").expect("klien");

        let err = auth
            .hapus_riwayat("token", "uid")
            .await
            .expect_err("401 harus gagal");
        assert!(matches!(err, AuthError::Ditolak(_)), "{err:?}");
        assert_eq!(
            rekaman.lock().expect("rekaman").len(),
            1,
            "tabel kedua tidak boleh dikirim setelah error"
        );
    }

    #[test]
    fn oauth_google_selalu_memaksa_select_account() {
        let u1 = build_google_oauth_url(
            "https://contoh.supabase.co",
            "kaset://auth/callback",
            "chal123",
            None,
            false,
        );
        assert!(
            u1.contains("prompt=select_account"),
            "OAuth Google wajib menyertakan prompt=select_account: {u1}"
        );
        let u2 = build_google_oauth_url(
            "https://contoh.supabase.co",
            "kaset://auth/callback",
            "chal123",
            Some("https://www.googleapis.com/auth/youtube.readonly"),
            true,
        );
        assert!(
            u2.contains("prompt=select_account+consent")
                || u2.contains("prompt=select_account%20consent"),
            "OAuth Google dengan consent wajib menyertakan select_account consent: {u2}"
        );
    }
}
