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
//!
//! **Tidur HP.** `Instant` memakai `CLOCK_MONOTONIC` yang berhenti selama
//! perangkat suspend/Doze. Jangkar yang dipasang sore hari lalu dibaca pagi
//! berikutnya akan tertinggal sebanyak lamanya HP tidur, sehingga `played_at`
//! dan peristiwa dengar berlabel jam-jam di masa lalu (riwayat dan statistik
//! salah hari/jam). Jangkar karena itu juga mencatat `CLOCK_BOOTTIME`
//! (ikut berjalan saat tidur) dan selisih yang terbesar dari keduanya yang
//! dipakai. `CLOCK_BOOTTIME` tidak bisa dimanipulasi lewat pengaturan jam OS,
//! jadi perlindungan terhadap manipulasi waktu tetap utuh.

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
    /// Jangkar waktu server.
    anchor: Option<Anchor>,
}

#[derive(Debug, Clone, Copy)]
struct Anchor {
    instant: Instant,
    /// `CLOCK_BOOTTIME` (ms) saat jangkar dipasang; `None` di platform tanpa
    /// jam itu atau pada jangkar buatan tes.
    boot_ms: Option<i64>,
    server_ms: i64,
}

/// Lama waktu yang berlalu sejak jangkar, memakai yang lebih besar dari jam
/// monotonik dan `CLOCK_BOOTTIME` (selisih keduanya = lamanya perangkat tidur).
/// Selisih boottime negatif/tak masuk akal diabaikan.
fn elapsed_sejak_jangkar_ms(mono_ms: i64, boot_delta_ms: Option<i64>) -> i64 {
    let mono_ms = mono_ms.max(0);
    match boot_delta_ms {
        Some(b) if b > mono_ms => b,
        _ => mono_ms,
    }
}

/// `CLOCK_BOOTTIME` dalam ms: waktu sejak boot **termasuk** saat suspend.
// `c_long` selebar 32 bit di Android armv7 dan 64 bit di arm64/x86_64, jadi
// `i64::from` perlu di satu target dan "sia-sia" di target lain.
#[allow(clippy::useless_conversion)]
#[cfg(any(target_os = "linux", target_os = "android"))]
fn boottime_ms() -> Option<i64> {
    use std::os::raw::{c_int, c_long};

    #[repr(C)]
    struct Timespec {
        tv_sec: c_long,
        tv_nsec: c_long,
    }
    extern "C" {
        fn clock_gettime(clk_id: c_int, tp: *mut Timespec) -> c_int;
    }
    const CLOCK_BOOTTIME: c_int = 7;

    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `clock_gettime` hanya menulis ke `ts`, struct dengan tata letak
    // `timespec` Linux/Android (dua `long`) yang hidup sepanjang pemanggilan.
    // Fungsi libc ini sudah ditautkan oleh std.
    let rc = unsafe { clock_gettime(CLOCK_BOOTTIME, &mut ts) };
    if rc != 0 {
        return None;
    }
    let ms = i64::from(ts.tv_sec)
        .checked_mul(1_000)?
        .checked_add(i64::from(ts.tv_nsec) / 1_000_000)?;
    Some(ms)
}

/// Platform lain (Windows/macOS): tidak ada jam boottime yang dipakai; jam
/// monotonik bawaan sistem dipakai apa adanya.
#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn boottime_ms() -> Option<i64> {
    None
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
        self.state.lock().anchor = Some(Anchor {
            instant: Instant::now(),
            boot_ms: boottime_ms(),
            server_ms,
        });
        Some(server_ms)
    }

    /// Set jangkar secara eksplisit (berguna untuk pengujian deterministik).
    pub fn set_anchor(&self, instant: Instant, server_ms: i64) {
        self.set_anchor_boot(instant, None, server_ms);
    }

    /// Seperti [`Self::set_anchor`] dengan `CLOCK_BOOTTIME` (ms) saat jangkar.
    pub fn set_anchor_boot(&self, instant: Instant, boot_ms: Option<i64>, server_ms: i64) {
        self.state.lock().anchor = Some(Anchor {
            instant,
            boot_ms,
            server_ms,
        });
    }

    /// Ambil waktu tepercaya (epoch ms) menggunakan `SystemTime::now()` dan
    /// `Instant::now()`.
    pub fn now_ms(&self, db: &Db) -> i64 {
        let sys_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        self.now_ms_at_boot(db, sys_ms, Instant::now(), boottime_ms())
    }

    /// Versi deterministik dari [`Self::now_ms`] yang menerima `system_now_ms`
    /// dan `now_instant` dari pemanggil.
    pub fn now_ms_at(&self, db: &Db, system_now_ms: i64, now_instant: Instant) -> i64 {
        self.now_ms_at_boot(db, system_now_ms, now_instant, None)
    }

    /// [`Self::now_ms_at`] dengan pembacaan `CLOCK_BOOTTIME` (ms) dari pemanggil.
    pub fn now_ms_at_boot(
        &self,
        db: &Db,
        system_now_ms: i64,
        now_instant: Instant,
        now_boot_ms: Option<i64>,
    ) -> i64 {
        let anchor = self.state.lock().anchor;
        let stored_hwm = read_hwm(db);

        let trusted = if let Some(a) = anchor {
            let mono_ms = now_instant.saturating_duration_since(a.instant).as_millis() as i64;
            let boot_delta = match (a.boot_ms, now_boot_ms) {
                (Some(awal), Some(kini)) => Some(kini.saturating_sub(awal)),
                _ => None,
            };
            a.server_ms
                .saturating_add(elapsed_sejak_jangkar_ms(mono_ms, boot_delta))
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

    #[test]
    fn elapsed_memilih_yang_terbesar_dan_mengabaikan_nilai_aneh() {
        // Tanpa pembacaan boottime: jam monotonik apa adanya.
        assert_eq!(elapsed_sejak_jangkar_ms(5_000, None), 5_000);
        // HP tidur 8 jam: monotonik hanya maju 3 dtk, boottime 8 jam + 3 dtk.
        let delapan_jam = 8 * 3_600_000;
        assert_eq!(
            elapsed_sejak_jangkar_ms(3_000, Some(delapan_jam + 3_000)),
            delapan_jam + 3_000
        );
        // Boottime tidak pernah mengecilkan hasil (selisih kecil karena
        // pembulatan ms) dan tidak boleh negatif.
        assert_eq!(elapsed_sejak_jangkar_ms(5_000, Some(4_999)), 5_000);
        assert_eq!(elapsed_sejak_jangkar_ms(5_000, Some(-10)), 5_000);
        assert_eq!(elapsed_sejak_jangkar_ms(-1, None), 0);
    }

    /// Bug asli: jangkar server dipasang sore, HP tidur semalaman (jam
    /// monotonik berhenti), pagi harinya `updated_at` berlabel sore kemarin.
    #[test]
    fn jam_tepercaya_ikut_maju_saat_hp_tidur() {
        let db = Db::open_in_memory().expect("db in-memory");
        let clock = TrustedClock::new();
        let t0 = Instant::now();
        let server_ms = 1_797_000_000_000_i64;
        let boot0 = 500_000_i64;
        clock.set_anchor_boot(t0, Some(boot0), server_ms);

        // Pagi: monotonik hanya maju 2 menit, boottime maju 9 jam.
        let t1 = t0 + Duration::from_secs(120);
        let sembilan_jam = 9 * 3_600_000;
        let pagi = clock.now_ms_at_boot(
            &db,
            1_580_000_000_000, // jam OS ngawur tidak berpengaruh
            t1,
            Some(boot0 + sembilan_jam),
        );
        assert_eq!(pagi, server_ms + sembilan_jam);

        // Tanpa boottime (jangkar/tes lama) perilaku lama tidak berubah.
        let c2 = TrustedClock::new();
        c2.set_anchor(t0, server_ms);
        assert_eq!(
            c2.now_ms_at_boot(&db, 0, t1, Some(boot0 + sembilan_jam)),
            server_ms + 120_000
        );
    }

    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[test]
    fn boottime_nyata_terbaca_dan_tidak_pernah_mundur() {
        let a = boottime_ms().expect("CLOCK_BOOTTIME tersedia di Linux/Android");
        let b = boottime_ms().expect("CLOCK_BOOTTIME tersedia di Linux/Android");
        assert!(a > 0);
        assert!(b >= a);
    }

    #[test]
    fn jam_global_sinkron_dari_header_memasang_jangkar() {
        let db = Db::open_in_memory().expect("db in-memory");
        let clock = TrustedClock::new();
        let server = clock
            .sync_from_http_date("Fri, 11 Dec 2026 08:23:14 GMT")
            .unwrap();
        let sekarang = clock.now_ms(&db);
        assert!(sekarang >= server && sekarang - server < 5_000);
    }
}
