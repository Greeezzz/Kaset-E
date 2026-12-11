//! Jam tepercaya (`TrustedClock`) untuk mencegah manipulasi waktu OS
//! mengacaukan `play_history`, `listen_events`, dan statistik.
//!
//! Dua lapis perlindungan:
//! 1. **Jangkar server + jam monotonik**: begitu ada respons HTTP dari server
//!    (Supabase), header `Date` dicatat bersama `Instant::now()`. Selama sesi
//!    berjalan, waktu dihitung dari `anchor_server_ms + elapsed`, sehingga
//!    mengubah jam/kalender OS tidak berpengaruh.
//! 2. **High-Water Mark (HWM) lokal**: disimpan di tabel `settings` SQLite
//!    (`clock_hwm_ms`). Saat offline / belum ada jangkar server, waktu dari
//!    `SystemTime::now()` tidak boleh mundur di bawah HWM (dengan toleransi
//!    wajar 60 detik untuk NTP drift).

use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;

use crate::db::{get_setting, set_setting, Db};

/// Kunci di tabel `settings` untuk menyimpan high-water mark (epoch ms).
pub const SETTINGS_HWM_KEY: &str = "clock_hwm_ms";

/// Toleransi mundur wajar untuk NTP drift saat offline (60 detik).
const NTP_DRIFT_TOLERANCE_MS: i64 = 60_000;

/// Interval minimum pembaruan HWM ke SQLite agar tidak menulis tiap milidetik.
const HWM_WRITE_THROTTLE_MS: i64 = 60_000;

#[derive(Debug, Default)]
struct ClockState {
    /// Jangkar waktu server: `(saat_diterima_monotonik, waktu_server_epoch_ms)`.
    anchor: Option<(Instant, i64)>,
}

/// Sumber waktu tepercaya berbasis jangkar server + high-water mark SQLite.
#[derive(Debug, Default)]
pub struct TrustedClock {
    state: Mutex<ClockState>,
}

static GLOBAL_CLOCK: OnceLock<TrustedClock> = OnceLock::new();

fn global_clock() -> &'static TrustedClock {
    GLOBAL_CLOCK.get_or_init(TrustedClock::default)
}

impl TrustedClock {
    pub fn new() -> Self {
        Self::default()
    }

    /// Catat jangkar waktu server dari nilai header HTTP `Date` (RFC 7231 /
    /// IMF-fixdate, mis. `"Fri, 11 Dec 2026 08:23:14 GMT"`).
    ///
    /// Mengembalikan `Some(server_ms)` jika header berhasil diparsing.
    pub fn sync_from_http_date(&self, date_header: &str) -> Option<i64> {
        let server_ms = parse_http_date_ms(date_header)?;
        self.set_anchor(Instant::now(), server_ms);
        Some(server_ms)
    }

    /// Set jangkar secara eksplisit (berguna untuk pengujian deterministik).
    pub fn set_anchor(&self, instant: Instant, server_ms: i64) {
        self.state.lock().anchor = Some((instant, server_ms));
    }

    /// Ambil waktu tepercaya (epoch ms) menggunakan `SystemTime::now()` dan
    /// `Instant::now()`.
    pub fn now_ms(&self, db: &Db) -> i64 {
        let sys_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        self.now_ms_at(db, sys_ms, Instant::now())
    }

    /// Versi deterministik dari [`Self::now_ms`] yang menerima `system_now_ms`
    /// dan `now_instant` dari pemanggil.
    pub fn now_ms_at(&self, db: &Db, system_now_ms: i64, now_instant: Instant) -> i64 {
        let anchor = self.state.lock().anchor;
        let stored_hwm = read_hwm(db);

        let trusted = if let Some((anchor_instant, anchor_server_ms)) = anchor {
            let elapsed_ms = now_instant
                .saturating_duration_since(anchor_instant)
                .as_millis() as i64;
            anchor_server_ms.saturating_add(elapsed_ms)
        } else if let Some(hwm) = stored_hwm {
            if system_now_ms < hwm.saturating_sub(NTP_DRIFT_TOLERANCE_MS) {
                hwm
            } else {
                system_now_ms
            }
        } else {
            system_now_ms
        };

        let should_write = match stored_hwm {
            None => trusted > 0,
            Some(hwm) => trusted.saturating_sub(hwm) >= HWM_WRITE_THROTTLE_MS,
        };
        if should_write {
            let _ = set_setting(db, SETTINGS_HWM_KEY, &trusted.to_string());
        }

        trusted
    }
}

fn read_hwm(db: &Db) -> Option<i64> {
    get_setting(db, SETTINGS_HWM_KEY)
        .ok()
        .flatten()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .filter(|&v| v > 0)
}

/// Sinkronkan jam global dari header HTTP `Date` (mis. respons Supabase).
pub fn sync_from_http_date(date_header: &str) -> Option<i64> {
    global_clock().sync_from_http_date(date_header)
}

/// Helper untuk langsung menyinkronkan jam global dari `HeaderMap` respons HTTP.
pub fn sync_from_headers(headers: &reqwest::header::HeaderMap) -> Option<i64> {
    let val = headers.get(reqwest::header::DATE)?.to_str().ok()?;
    sync_from_http_date(val)
}

/// Ambil waktu tepercaya (epoch ms) menggunakan jam global dan HWM di `db`.
pub fn trusted_now_ms(db: &Db) -> i64 {
    global_clock().now_ms(db)
}

/// Parse header HTTP `Date` format IMF-fixdate (RFC 7231 §7.1.1.1), contoh:
/// `"Sun, 06 Nov 1994 08:49:37 GMT"` -> epoch milliseconds UTC.
pub fn parse_http_date_ms(header: &str) -> Option<i64> {
    // Format: "Day, DD Mon YYYY HH:MM:SS GMT"
    let s = header.trim();
    let (_, rest) = s.split_once(',')?;
    let mut parts = rest.split_whitespace();
    let day: u32 = parts.next()?.parse().ok()?;
    let mon_str = parts.next()?;
    let year: i64 = parts.next()?.parse().ok()?;
    let time_str = parts.next()?;
    let tz = parts.next()?;
    if !tz.eq_ignore_ascii_case("GMT") && !tz.eq_ignore_ascii_case("UTC") {
        return None;
    }

    let month: u32 = match mon_str {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };

    let mut tparts = time_str.split(':');
    let hour: u32 = tparts.next()?.parse().ok()?;
    let min: u32 = tparts.next()?.parse().ok()?;
    let sec: u32 = tparts.next()?.parse().ok()?;
    if tparts.next().is_some() {
        return None;
    }

    if !(1..=31).contains(&day) || hour > 23 || min > 59 || sec > 60 {
        return None;
    }

    let days = days_from_civil(year, month, day);
    let secs = days
        .checked_mul(86_400)?
        .checked_add(i64::from(hour) * 3_600 + i64::from(min) * 60 + i64::from(sec))?;
    secs.checked_mul(1_000)
}

/// Kebalikan `sipil_dari_hari` (Howard Hinnant): `(y, m, d)` -> hari sejak 1970-01-01.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400) as u64;
    let m_adj = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * m_adj + 2) / 5 + u64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn parse_http_date_imf_fixdate() {
        // 1970-01-01 00:00:00 GMT -> 0
        assert_eq!(parse_http_date_ms("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        // 2024-10-04 00:00:00 GMT -> 20_000 hari * 86_400_000 ms
        assert_eq!(
            parse_http_date_ms("Fri, 04 Oct 2024 00:00:00 GMT"),
            Some(20_000 * 86_400_000)
        );
        // 2026-12-11 08:23:14 GMT
        assert!(parse_http_date_ms("Fri, 11 Dec 2026 08:23:14 GMT").is_some());
        assert_eq!(parse_http_date_ms("bukan tanggal"), None);
    }

    #[test]
    fn jam_os_mundur_ter_clamp_ke_hwm() {
        let db = Db::open_in_memory().expect("db in-memory");
        let clock = TrustedClock::new();
        let t0 = Instant::now();

        // Seed HWM di 2026 (epoch ms).
        let hwm = 1_797_000_000_000_i64;
        assert_eq!(clock.now_ms_at(&db, hwm, t0), hwm);

        // Jam OS dimundurkan 1 tahun ke masa lalu: harus ter-clamp ke HWM.
        let mundur_jauh = hwm - 365 * 86_400_000;
        assert_eq!(
            clock.now_ms_at(&db, mundur_jauh, t0),
            hwm,
            "jam OS yang dimundurkan tidak boleh turun di bawah HWM"
        );

        // Drift kecil <= 60 detik (NTP drift wajar) masih diperbolehkan.
        let drift_kecil = hwm - 30_000;
        assert_eq!(clock.now_ms_at(&db, drift_kecil, t0), drift_kecil);
    }

    #[test]
    fn offset_server_dan_monotonic_clock_konsisten() {
        let db = Db::open_in_memory().expect("db in-memory");
        let clock = TrustedClock::new();
        let t0 = Instant::now();
        let server_ms = 1_797_000_000_000_i64;
        clock.set_anchor(t0, server_ms);

        // Meskipun jam OS di-set ke masa lalu (2020) atau masa depan (2035),
        // waktu tepercaya tetap mengikuti jangkar server + elapsed monotonik.
        let t1 = t0 + Duration::from_secs(12);
        assert_eq!(
            clock.now_ms_at(&db, 1_580_000_000_000, t1),
            server_ms + 12_000
        );

        let t2 = t0 + Duration::from_secs(90);
        assert_eq!(
            clock.now_ms_at(&db, 2_050_000_000_000, t2),
            server_ms + 90_000
        );

        // HWM juga ikut maju karena selisih >= 60 detik.
        assert_eq!(read_hwm(&db), Some(server_ms + 90_000));
    }
}
