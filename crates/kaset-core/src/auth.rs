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
}

impl Session {
    /// Token dianggap kedaluwarsa 60 dtk lebih awal supaya request berikutnya
    /// tidak berangkat dengan token yang mati di tengah jalan.
    pub fn kedaluwarsa(&self) -> bool {
        self.expires_at <= sekarang_ms() / 1000 + 60
    }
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
    Ok(Session {
        access_token: r.access_token,
        refresh_token: r.refresh_token,
        expires_at: sekarang_ms() / 1000 + r.expires_in,
        user_id: r.user.id,
        email: r.user.email,
        name,
        avatar_url: meta.avatar_url,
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
}
