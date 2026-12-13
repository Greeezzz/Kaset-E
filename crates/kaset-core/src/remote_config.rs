//! Remote Config ringan untuk fitur Arsip Pita Bulanan (Monthly Recap).
//!
//! Nilai terbaru ditarik secara *best-effort* dari tabel publik Supabase
//! `remote_config` (`key=eq.monthly_recap`) dan di-cache ke tabel `settings`
//! SQLite (`remote_config.monthly_recap`) agar tetap terbaca saat offline.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::db::{get_setting, set_setting, Db};
use crate::error::AppResult;

/// Kunci cache lokal di tabel `settings` SQLite.
pub const SETTINGS_KEY_MONTHLY_RECAP: &str = "remote_config.monthly_recap";

/// Timeout singkat agar fetch remote config tidak pernah memblokir startup/sync.
const FETCH_TIMEOUT: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecapRemoteConfig {
    #[serde(default)]
    pub banner_enabled: bool,
    #[serde(default)]
    pub featured_month: Option<String>,
    #[serde(default)]
    pub banner_title: String,
    #[serde(default)]
    pub banner_subtitle: String,
}

#[derive(Debug, Deserialize)]
struct RemoteConfigRow {
    #[allow(dead_code)]
    key: Option<String>,
    value: serde_json::Value,
    #[allow(dead_code)]
    updated_at: Option<String>,
}

/// Baca cache `RecapRemoteConfig` dari tabel `settings` SQLite.
/// Mengembalikan nilai default (banner nonaktif) jika belum ada cache atau JSON rusak.
pub fn muat_recap_config(db: &Db) -> RecapRemoteConfig {
    get_setting(db, SETTINGS_KEY_MONTHLY_RECAP)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<RecapRemoteConfig>(&raw).ok())
        .unwrap_or_default()
}

/// Simpan `RecapRemoteConfig` ke cache `settings` SQLite.
pub fn simpan_recap_config(db: &Db, cfg: &RecapRemoteConfig) -> AppResult<()> {
    let json = serde_json::to_string(cfg)?;
    set_setting(db, SETTINGS_KEY_MONTHLY_RECAP, &json)
}

/// Tentukan banner Arsip Pita yang aktif:
/// - Jika `remote_cfg.banner_enabled == true`, gunakan konfigurasi dari server.
/// - Jika `remote_cfg.banner_enabled == false`, cek tanggal lokal sekarang:
///   bila tanggal kalender `1..=5` dan bulan kalender sebelumnya tersedia di
///   `daftar_bulan`, kembalikan banner otomatis untuk bulan sebelumnya.
pub fn resolve_recap_banner(
    remote_cfg: &RecapRemoteConfig,
    daftar_bulan: &[String],
    tz_offset_ms: i64,
    sekarang_ms: i64,
) -> Option<RecapRemoteConfig> {
    if remote_cfg.banner_enabled {
        return Some(remote_cfg.clone());
    }

    let (y, m, d) = crate::db::stats::sipil_dari_hari(crate::db::stats::hari_lokal_ms(
        sekarang_ms,
        tz_offset_ms,
    ));
    if !(1..=5).contains(&d) {
        return None;
    }

    let (prev_y, prev_m) = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
    let prev_periode = format!("{prev_y:04}-{prev_m:02}");
    if !daftar_bulan.iter().any(|b| b == &prev_periode) {
        return None;
    }

    const NAMA_BULAN: [&str; 12] = [
        "JAN", "FEB", "MAR", "APR", "MEI", "JUN", "JUL", "AGU", "SEP", "OKT", "NOV", "DES",
    ];
    let nama = NAMA_BULAN[(prev_m - 1) as usize];
    Some(RecapRemoteConfig {
        banner_enabled: true,
        featured_month: Some(prev_periode),
        banner_title: format!("ARSIP PITA · {nama} {prev_y}"),
        banner_subtitle: "Rangkuman mendengarmu bulan lalu sudah siap diputar.".to_string(),
    })
}

/// Tarik `remote_config` (`monthly_recap`) dari Supabase REST secara *best-effort*
/// dan simpan ke cache lokal `settings`.
///
/// Gagal jaringan, timeout, atau respons tidak valid akan diabaikan secara halus
/// dan mengembalikan `None` tanpa memunculkan error ke pengguna.
pub async fn fetch_dan_simpan_recap_config(
    db: &Db,
    client: &reqwest::Client,
    supabase_url: &str,
    anon_key: &str,
) -> Option<RecapRemoteConfig> {
    let base = supabase_url.trim().trim_end_matches('/');
    let key = anon_key.trim();
    if base.is_empty() || key.is_empty() {
        return None;
    }

    let url =
        format!("{base}/rest/v1/remote_config?key=eq.monthly_recap&select=key,value,updated_at");
    let resp = client
        .get(&url)
        .header("apikey", key)
        .header("Authorization", format!("Bearer {key}"))
        .header("Accept", "application/json")
        .timeout(FETCH_TIMEOUT)
        .send()
        .await
        .ok()?;

    if let Some(date) = resp
        .headers()
        .get(reqwest::header::DATE)
        .and_then(|v| v.to_str().ok())
    {
        crate::clock::sync_from_http_date(date);
    }

    if !resp.status().is_success() {
        return None;
    }

    let rows = resp.json::<Vec<RemoteConfigRow>>().await.ok()?;
    let row = rows.into_iter().next()?;
    let cfg = serde_json::from_value::<RecapRemoteConfig>(row.value).ok()?;
    let _ = simpan_recap_config(db, &cfg);
    Some(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_recap_config_roundtrip() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(muat_recap_config(&db), RecapRemoteConfig::default());

        let cfg = RecapRemoteConfig {
            banner_enabled: true,
            featured_month: Some("2026-11".into()),
            banner_title: "Arsip Pita November".into(),
            banner_subtitle: "Lihat rangkuman mendengarmu bulan lalu".into(),
        };
        simpan_recap_config(&db, &cfg).unwrap();
        assert_eq!(muat_recap_config(&db), cfg);
    }
}
