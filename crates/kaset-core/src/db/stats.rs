//! Statistik mendengar untuk layar Stats (Fase 4b).
//!
//! Semua perhitungan dikerjakan SQLite, bukan di Rust, karena datanya bisa
//! puluhan ribu baris dan yang dibutuhkan cuma agregat.
//!
//! ## Dua hal yang mudah salah di sini
//!
//! **1. Satu baris `listen_events` BUKAN satu kali putar.** Pencatat menulis
//! potongan tiap ~5 detik, jadi satu lagu 3 menit menghasilkan ~36 baris.
//! `COUNT(*)` akan melaporkan "36 kali putar" untuk satu lagu. Karena itu
//! potongan digabung dulu menjadi SESI: potongan berurutan untuk lagu yang sama
//! dianggap satu sesi selama jedanya kurang dari [`JEDA_SESI_MS`]. Baru sesi
//! yang dihitung sebagai putaran.
//!
//! **2. Waktu lokal bukan UTC.** `started_at` disimpan epoch ms UTC, tetapi
//! "mendengar jam 21:00" dan "streak harian" hanya bermakna dalam zona waktu
//! pengguna. Offset zona dikirim pemanggil (`tz_offset_min`, menit ke timur
//! UTC — WIB = 420) dan ditambahkan sebelum dipecah jadi hari/jam. Tanpa ini,
//! pengguna WIB akan melihat lagu tengah malamnya tercatat di hari sebelumnya.

use serde::{Deserialize, Serialize};

use crate::error::AppResult;

/// Jeda maksimum antar potongan agar masih dianggap satu sesi mendengar.
///
/// Pencatat menulis tiap 5 detik. Jeda 30 detik memberi ruang untuk pause
/// sebentar, seek, atau frame yang lambat tanpa memecah sesi — tapi cukup
/// ketat supaya memutar lagu yang sama besoknya dihitung sebagai sesi baru.
const JEDA_SESI_MS: i64 = 30_000;

/// Ambang minimum agar sesi dihitung sebagai satu "putaran".
///
/// Sama dengan definisi di `FEATURES-V2.md` §1.3: 30 detik, atau separuh
/// durasi lagu kalau lagunya lebih pendek dari 60 detik.
const AMBANG_PUTAR_MS: i64 = 30_000;

/// Toleransi batas atas (5 menit) agar baris `listen_events` yang terlanjur
/// bertanggal masa depan (akibat manipulasi jam OS) tidak ikut dihitung.
const TOLERANSI_MASA_DEPAN_MS: i64 = 300_000;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rentang {
    Hari,
    Minggu,
    Bulan,
    Tahun,
    Semua,
}

impl Rentang {
    /// Awal rentang dalam epoch ms, atau `None` untuk "semua".
    ///
    /// Dihitung mundur dari `sekarang` (dikirim pemanggil) supaya tes bisa
    /// memakai waktu tetap, bukan jam dinding.
    fn mulai(self, sekarang_ms: i64) -> Option<i64> {
        let hari_ms = 86_400_000;
        match self {
            Rentang::Semua => None,
            Rentang::Hari => Some(sekarang_ms - hari_ms),
            Rentang::Minggu => Some(sekarang_ms - 7 * hari_ms),
            Rentang::Bulan => Some(sekarang_ms - 30 * hari_ms),
            Rentang::Tahun => Some(sekarang_ms - 365 * hari_ms),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaguTeratas {
    pub video_id: String,
    pub judul: String,
    pub artis: String,
    pub total_ms: i64,
    pub putaran: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtisTeratas {
    pub artis: String,
    pub total_ms: i64,
    pub putaran: i64,
    pub jumlah_lagu: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JamSibuk {
    /// 0-23 dalam waktu LOKAL pengguna.
    pub jam: u8,
    pub total_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HariSibuk {
    /// Tanggal lokal `YYYY-MM-DD`.
    pub tanggal: String,
    pub total_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Statistik {
    pub total_ms: i64,
    pub total_putaran: i64,
    pub total_lagu_unik: i64,
    pub total_artis_unik: i64,
    /// Hari berturut-turut dengan aktivitas mendengar, dihitung mundur dari
    /// hari ini. Nol kalau hari ini belum ada aktivitas.
    pub streak_hari: i64,
    pub lagu_teratas: Vec<LaguTeratas>,
    pub artis_teratas: Vec<ArtisTeratas>,
    /// Selalu 24 entri, termasuk jam yang tidak pernah dipakai (total 0).
    pub per_jam: Vec<JamSibuk>,
    /// Hanya hari yang ada aktivitas, urut naik.
    pub per_hari: Vec<HariSibuk>,
    /// Jumlah baris `listen_events` mentah dalam rentang (diagnostik).
    pub event_rows: i64,
}

/// Baris sesi hasil penggabungan potongan.
struct Sesi {
    video_id: String,
    mulai: i64,
    total_ms: i64,
}

/// CTE yang menggabungkan potongan menjadi sesi.
///
/// `?1` = batas awal (epoch ms) atau `NULL` untuk semua, `?2` = batas atas
/// (epoch ms, toleransi masa depan), `?3` = jeda sesi.
///
/// `LAG(...) OVER (PARTITION BY video_id ORDER BY started_at)` memberi akhir
/// potongan sebelumnya untuk lagu yang sama; selisihnya menentukan potongan itu
/// memulai sesi baru atau melanjutkan yang lama.
const SQL_SESI: &str = r"
WITH potongan AS (
    SELECT video_id, started_at, delta_ms,
           started_at + delta_ms AS berakhir
    FROM listen_events
    WHERE (?1 IS NULL OR started_at >= ?1)
      AND started_at <= ?2
),
bertanda AS (
    SELECT video_id, started_at, delta_ms,
           CASE
             WHEN LAG(berakhir) OVER (PARTITION BY video_id ORDER BY started_at) IS NULL
               THEN 1
             WHEN started_at - LAG(berakhir) OVER (PARTITION BY video_id ORDER BY started_at) > ?3
               THEN 1
             ELSE 0
           END AS sesi_baru
    FROM potongan
),
bernomor AS (
    SELECT video_id, started_at, delta_ms,
           SUM(sesi_baru) OVER (PARTITION BY video_id ORDER BY started_at
                                ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) AS sesi_id
    FROM bertanda
)
SELECT video_id,
       MIN(started_at) AS mulai,
       SUM(delta_ms)   AS total_ms
FROM bernomor
GROUP BY video_id, sesi_id
";

/// Ambil sesi dalam rentang, sudah digabung.
fn ambil_sesi(db: &crate::db::Db, mulai: Option<i64>, batas_atas: i64) -> AppResult<Vec<Sesi>> {
    db.with(|c| {
        let mut stmt = c.prepare(SQL_SESI)?;
        let rows = stmt.query_map(rusqlite::params![mulai, batas_atas, JEDA_SESI_MS], |r| {
            Ok(Sesi {
                video_id: r.get(0)?,
                mulai: r.get(1)?,
                total_ms: r.get(2)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

/// Ubah epoch ms UTC menjadi tanggal lokal `YYYY-MM-DD`.
///
/// Implementasi sipil dari algoritma days-to-civil (Howard Hinnant), tanpa
/// dependensi `chrono` — kebutuhannya cuma memecah hari, bukan zona waktu
/// lengkap dengan DST.
fn tanggal_lokal(ms_utc: i64, offset_min: i32) -> String {
    tanggal_dari_nomor(hari_lokal(ms_utc, offset_min))
}

/// Jam lokal 0-23 dari epoch ms UTC.
fn jam_lokal(ms_utc: i64, offset_min: i32) -> u8 {
    let ms = ms_utc + i64::from(offset_min) * 60_000;
    (ms.rem_euclid(86_400_000) / 3_600_000) as u8
}

/// Algoritma days-to-civil (Hinnant). Hari 0 = 1970-01-01.
pub(crate) fn sipil_dari_hari(hari: i64) -> (i64, u32, u32) {
    let z = hari + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

/// Hitung seluruh statistik untuk satu rentang.
///
/// `sekarang_ms` dikirim pemanggil agar bisa diuji dengan waktu tetap; `limit`
/// membatasi panjang daftar teratas.
pub fn hitung(
    db: &crate::db::Db,
    rentang: Rentang,
    tz_offset_min: i32,
    sekarang_ms: i64,
    limit: usize,
) -> AppResult<Statistik> {
    let mulai = rentang.mulai(sekarang_ms);
    let batas_atas = sekarang_ms.saturating_add(TOLERANSI_MASA_DEPAN_MS);
    let sesi = ambil_sesi(db, mulai, batas_atas)?;
    let event_rows: i64 = db.with(|c| {
        let mut st = c.prepare(
            "SELECT COUNT(*) FROM listen_events
             WHERE (?1 IS NULL OR started_at >= ?1)
               AND started_at <= ?2",
        )?;
        Ok(st.query_row(rusqlite::params![mulai, batas_atas], |r| r.get(0))?)
    })?;

    // Hanya sesi yang cukup panjang dihitung sebagai "putaran". Total waktu
    // tetap menjumlahkan SEMUA sesi: mendengar 10 detik memang bukan putaran,
    // tapi waktunya benar-benar dipakai dan pantas tampil di total.
    let mut total_ms = 0i64;
    let mut total_putaran = 0i64;
    let mut per_lagu_ms: std::collections::HashMap<&str, i64> = Default::default();
    let mut per_lagu_putar: std::collections::HashMap<&str, i64> = Default::default();

    let mut per_jam_ms = [0i64; 24];
    let mut per_hari_ms: std::collections::BTreeMap<String, i64> = Default::default();
    let mut hari_unik: std::collections::BTreeSet<String> = Default::default();

    for s in &sesi {
        total_ms += s.total_ms;
        *per_lagu_ms.entry(s.video_id.as_str()).or_default() += s.total_ms;
        if s.total_ms >= AMBANG_PUTAR_MS {
            total_putaran += 1;
            *per_lagu_putar.entry(s.video_id.as_str()).or_default() += 1;
        }
        per_jam_ms[usize::from(jam_lokal(s.mulai, tz_offset_min))] += s.total_ms;
        let tgl = tanggal_lokal(s.mulai, tz_offset_min);
        *per_hari_ms.entry(tgl.clone()).or_default() += s.total_ms;
        hari_unik.insert(tgl);
    }

    // Metadata lagu diambil sekaligus dengan satu query IN, bukan satu query
    // per lagu — daftar teratas bisa 50 lagu dan N+1 di sini terasa.
    let ids: Vec<&str> = per_lagu_ms.keys().copied().collect();
    let meta = ambil_meta(db, &ids)?;

    let mut lagu: Vec<LaguTeratas> = per_lagu_ms
        .iter()
        .filter_map(|(vid, ms)| {
            let (judul, artis) = meta.get(*vid)?;
            Some(LaguTeratas {
                video_id: (*vid).to_string(),
                judul: judul.clone(),
                artis: artis.clone(),
                total_ms: *ms,
                putaran: per_lagu_putar.get(vid).copied().unwrap_or(0),
            })
        })
        .collect();
    lagu.sort_by_key(|l| std::cmp::Reverse(l.total_ms));
    lagu.truncate(limit);

    let mut per_artis: std::collections::HashMap<
        String,
        (i64, i64, std::collections::HashSet<&str>),
    > = Default::default();
    for (vid, ms) in &per_lagu_ms {
        if let Some((_, artis)) = meta.get(*vid) {
            let e = per_artis
                .entry(artis.clone())
                .or_insert((0, 0, Default::default()));
            e.0 += ms;
            e.1 += per_lagu_putar.get(vid).copied().unwrap_or(0);
            e.2.insert(*vid);
        }
    }
    // Dihitung dari set yang SAMA dengan `artis_teratas`. Sebelumnya memakai
    // query terpisah yang menjumlahkan artis semua lagu di tabel `tracks`,
    // sehingga angkanya bisa lebih besar daripada isi daftar teratas — dua
    // angka di layar yang sama tidak boleh saling bertentangan.
    let total_artis_unik = per_artis.len() as i64;

    let mut artis: Vec<ArtisTeratas> = per_artis
        .into_iter()
        .map(|(artis, (total_ms, putaran, lagu))| ArtisTeratas {
            artis,
            total_ms,
            putaran,
            jumlah_lagu: lagu.len() as i64,
        })
        .collect();
    artis.sort_by_key(|a| std::cmp::Reverse(a.total_ms));
    artis.truncate(limit);

    Ok(Statistik {
        total_ms,
        total_putaran,
        total_lagu_unik: per_lagu_ms.len() as i64,
        total_artis_unik,
        streak_hari: hitung_streak(&hari_unik, tz_offset_min, sekarang_ms),
        lagu_teratas: lagu,
        artis_teratas: artis,
        per_jam: (0..24u8)
            .map(|j| JamSibuk {
                jam: j,
                total_ms: per_jam_ms[usize::from(j)],
            })
            .collect(),
        per_hari: per_hari_ms
            .into_iter()
            .map(|(tanggal, total_ms)| HariSibuk { tanggal, total_ms })
            .collect(),
        event_rows,
    })
}

/// Judul + artis untuk sekumpulan `video_id`.
///
/// SQLite membatasi jumlah parameter (default 999), jadi id diambil bertahap.
fn ambil_meta(
    db: &crate::db::Db,
    ids: &[&str],
) -> AppResult<std::collections::HashMap<String, (String, String)>> {
    let mut out = std::collections::HashMap::new();
    if ids.is_empty() {
        return Ok(out);
    }
    db.with(|c| {
        for bagian in ids.chunks(500) {
            let tanda = vec!["?"; bagian.len()].join(",");
            let sql =
                format!("SELECT video_id, title, artist FROM tracks WHERE video_id IN ({tanda})");
            let mut stmt = c.prepare(&sql)?;
            let rows = stmt.query_map(rusqlite::params_from_iter(bagian.iter()), |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    (r.get::<_, String>(1)?, r.get::<_, String>(2)?),
                ))
            })?;
            for r in rows {
                let (vid, meta) = r?;
                out.insert(vid, meta);
            }
        }
        Ok(out)
    })
}

/// Hari berturut-turut dengan aktivitas, dihitung mundur dari hari ini.
///
/// Kalau hari ini belum ada aktivitas, streak tetap dihitung dari kemarin —
/// kalau tidak, streak pengguna akan tampak 0 setiap pagi sebelum ia memutar
/// lagu, dan itu menyesatkan.
fn hitung_streak(
    hari_unik: &std::collections::BTreeSet<String>,
    tz_offset_min: i32,
    sekarang_ms: i64,
) -> i64 {
    if hari_unik.is_empty() {
        return 0;
    }
    // Bekerja dengan NOMOR HARI, bukan string tanggal dan bukan penambahan
    // offset berulang. Versi sebelumnya menggeser `sekarang` lalu menggeser
    // lagi di dalam loop, sehingga offset WIB terhitung dua kali (7+7 jam) dan
    // streak selalu 0. Nomor hari tidak bisa salah seperti itu.
    let hari_ini = hari_lokal(sekarang_ms, tz_offset_min);
    let ada_hari_ini = hari_unik.contains(&tanggal_lokal(sekarang_ms, tz_offset_min));

    // Kalau hari ini belum ada aktivitas, mulai dari kemarin: streak pengguna
    // tidak boleh tampak 0 hanya karena ia belum memutar lagu pagi ini.
    let mut mulai = if ada_hari_ini { hari_ini } else { hari_ini - 1 };

    let mut n = 0;
    while n <= 3650 && hari_unik.contains(&tanggal_dari_nomor(mulai)) {
        n += 1;
        mulai -= 1;
    }
    n
}

/// Jumlah maksimal entri teratas di rekap bulanan.
const LIMIT_TOP_LAGU_BULANAN: usize = 10;
const LIMIT_TOP_ARTIS_BULANAN: usize = 5;

pub type TopTrackStat = LaguTeratas;
pub type TopArtistStat = ArtisTeratas;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RekapBulanan {
    /// Periode kalender lokal `"YYYY-MM"`.
    pub periode: String,
    pub total_ms: i64,
    pub jumlah_putar: i64,
    pub lagu_unik: i64,
    pub artis_unik: i64,
    pub hari_aktif: i64,
    /// Tanggal lokal paling aktif `"YYYY-MM-DD"`, atau `None` jika kosong.
    pub hari_teraktif: Option<String>,
    pub hari_teraktif_ms: i64,
    /// Jam lokal paling aktif `0..=23`, atau `None` jika kosong.
    pub jam_puncak: Option<u8>,
    /// Distribusi 24 jam (indeks `0..23`), total milidetik per jam lokal.
    pub distribusi_jam: Vec<i64>,
    /// `true` jika `(tahun, bulan)` sama dengan bulan lokal saat ini.
    pub sedang_berjalan: bool,
    /// Nomor seri kaset `"KST-YYMM"`, mis. `"KST-2612"`.
    pub kode_pita: String,
    /// Kode tier pita (`"TYPE I"`, `"TYPE II"`, `"TYPE IV"`, `"MASTER"`).
    pub tier_pita_kode: String,
    /// Label tier pita (`"C-60 NORMAL"`, `"C-90 CHROME"`, `"C-120 METAL"`, `"STUDIO REEL"`).
    pub tier_pita_label: String,
    pub persona_kode: String,
    pub persona_judul: String,
    pub persona_subjudul: String,
    pub top_lagu: Vec<TopTrackStat>,
    pub top_artis: Vec<TopArtistStat>,
    /// Persentase perubahan `total_ms` dibanding bulan sebelumnya (jika bulan
    /// sebelumnya memiliki data > 0).
    pub delta_total_ms_persen: Option<f32>,
}

/// Nomor hari sejak 1970-01-01 menurut waktu LOKAL (offset dalam milidetik).
pub(crate) fn hari_lokal_ms(ms_utc: i64, tz_offset_ms: i64) -> i64 {
    ms_utc.saturating_add(tz_offset_ms).div_euclid(86_400_000)
}

fn tentukan_tier_pita(total_ms: i64) -> (&'static str, &'static str) {
    const JAM_MS: i64 = 3_600_000;
    if total_ms < 10 * JAM_MS {
        ("TYPE I", "C-60 NORMAL")
    } else if total_ms < 25 * JAM_MS {
        ("TYPE II", "C-90 CHROME")
    } else if total_ms < 50 * JAM_MS {
        ("TYPE IV", "C-120 METAL")
    } else {
        ("MASTER", "STUDIO REEL")
    }
}

fn tentukan_persona(
    jam_puncak: Option<u8>,
    jumlah_putar: i64,
    lagu_unik: i64,
    hari_aktif: i64,
) -> (&'static str, &'static str, &'static str) {
    if let Some(j) = jam_puncak {
        if j >= 22 || j <= 4 {
            return (
                "NIGHT OWL",
                "PITA LARUT",
                "Paling aktif memutar musik larut malam",
            );
        }
    }
    let rasio = jumlah_putar as f32 / lagu_unik.max(1) as f32;
    if jumlah_putar >= 20 && rasio >= 3.5 {
        return (
            "AUTO-REVERSE",
            "LOOP ADDICT",
            "Setia memutar ulang lagu favorit berkali-kali",
        );
    }
    if hari_aktif >= 20 {
        return (
            "DAILY DECK",
            "KONSISTEN",
            "Hampir setiap hari memutar kaset bulan ini",
        );
    }
    if lagu_unik >= 30 && rasio <= 1.8 {
        return (
            "CRATE DIGGER",
            "PENJELAJAH",
            "Rajin menggali banyak lagu & katalog baru",
        );
    }
    (
        "SIDE A",
        "SELECTOR",
        "Ritme dengar seimbang sepanjang bulan",
    )
}

/// Jam lokal 0-23 dari epoch ms UTC (offset dalam milidetik).
fn jam_lokal_ms(ms_utc: i64, tz_offset_ms: i64) -> u8 {
    let ms = ms_utc.saturating_add(tz_offset_ms);
    (ms.rem_euclid(86_400_000) / 3_600_000) as u8
}

/// Algoritma civil-to-days (Howard Hinnant), kebalikan [`sipil_dari_hari`].
/// Hari 0 = 1970-01-01.
fn hari_dari_sipil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(m);
    let d = i64::from(d);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Batas `[mulai_utc_ms, akhir_eksklusif_utc_ms)` untuk satu bulan kalender
/// dalam zona waktu `tz_offset_ms`.
fn batas_bulan_utc_ms(tahun: i32, bulan: u32, tz_offset_ms: i64) -> (i64, i64) {
    let hari_awal = hari_dari_sipil(tahun, bulan, 1);
    let (tahun_berikut, bulan_berikut) = if bulan == 12 {
        (tahun + 1, 1)
    } else {
        (tahun, bulan + 1)
    };
    let hari_akhir = hari_dari_sipil(tahun_berikut, bulan_berikut, 1);
    let mulai = hari_awal
        .saturating_mul(86_400_000)
        .saturating_sub(tz_offset_ms);
    let akhir = hari_akhir
        .saturating_mul(86_400_000)
        .saturating_sub(tz_offset_ms);
    (mulai, akhir)
}

/// Kembalikan daftar bulan kalender lokal `"YYYY-MM"` (urut terbaru ke terlama)
/// yang memiliki data valid di `listen_events`.
pub fn daftar_bulan_arsip(
    db: &crate::db::Db,
    tz_offset_ms: i64,
    sekarang_ms: i64,
) -> AppResult<Vec<String>> {
    let batas_atas = sekarang_ms.saturating_add(TOLERANSI_MASA_DEPAN_MS);
    let mut bulan_unik: std::collections::BTreeSet<(i64, u32)> = Default::default();
    db.with(|c| {
        let mut stmt = c.prepare("SELECT started_at FROM listen_events WHERE started_at <= ?1")?;
        let rows = stmt.query_map(rusqlite::params![batas_atas], |r| r.get::<_, i64>(0))?;
        for r in rows {
            let started_at = r?;
            let (y, m, _) = sipil_dari_hari(hari_lokal_ms(started_at, tz_offset_ms));
            bulan_unik.insert((y, m));
        }
        Ok(())
    })?;
    Ok(bulan_unik
        .into_iter()
        .rev()
        .map(|(y, m)| format!("{y:04}-{m:02}"))
        .collect())
}

/// Hitung rekap mendengar untuk satu bulan kalender lokal (`tahun`, `bulan` 1..=12).
pub fn hitung_rekap_bulanan(
    db: &crate::db::Db,
    tahun: i32,
    bulan: u32,
    tz_offset_ms: i64,
    sekarang_ms: i64,
) -> AppResult<RekapBulanan> {
    if !(1..=12).contains(&bulan) {
        return Err(crate::error::AppError::invalid(format!(
            "bulan tidak valid: {bulan} (harus 1..=12)"
        )));
    }

    let periode = format!("{tahun:04}-{bulan:02}");
    let batas_atas_global = sekarang_ms.saturating_add(TOLERANSI_MASA_DEPAN_MS);
    let (mulai_utc, akhir_eksklusif_utc) = batas_bulan_utc_ms(tahun, bulan, tz_offset_ms);
    let batas_atas_bulan = akhir_eksklusif_utc.saturating_sub(1).min(batas_atas_global);

    let sesi = if mulai_utc <= batas_atas_bulan {
        ambil_sesi(db, Some(mulai_utc), batas_atas_bulan)?
    } else {
        Vec::new()
    };

    let mut total_ms = 0i64;
    let mut jumlah_putar = 0i64;
    let mut per_lagu_ms: std::collections::HashMap<&str, i64> = Default::default();
    let mut per_lagu_putar: std::collections::HashMap<&str, i64> = Default::default();
    let mut per_jam_ms = [0i64; 24];
    let mut per_hari_ms: std::collections::BTreeMap<String, i64> = Default::default();

    for s in &sesi {
        total_ms += s.total_ms;
        *per_lagu_ms.entry(s.video_id.as_str()).or_default() += s.total_ms;
        if s.total_ms >= AMBANG_PUTAR_MS {
            jumlah_putar += 1;
            *per_lagu_putar.entry(s.video_id.as_str()).or_default() += 1;
        }
        per_jam_ms[usize::from(jam_lokal_ms(s.mulai, tz_offset_ms))] += s.total_ms;
        let tgl = tanggal_dari_nomor(hari_lokal_ms(s.mulai, tz_offset_ms));
        *per_hari_ms.entry(tgl).or_default() += s.total_ms;
    }

    let ids: Vec<&str> = per_lagu_ms.keys().copied().collect();
    let meta = ambil_meta(db, &ids)?;

    let mut top_lagu: Vec<TopTrackStat> = per_lagu_ms
        .iter()
        .filter_map(|(vid, ms)| {
            let (judul, artis) = meta.get(*vid)?;
            Some(TopTrackStat {
                video_id: (*vid).to_string(),
                judul: judul.clone(),
                artis: artis.clone(),
                total_ms: *ms,
                putaran: per_lagu_putar.get(vid).copied().unwrap_or(0),
            })
        })
        .collect();
    top_lagu.sort_by_key(|l| std::cmp::Reverse(l.total_ms));
    top_lagu.truncate(LIMIT_TOP_LAGU_BULANAN);

    let mut per_artis: std::collections::HashMap<
        String,
        (i64, i64, std::collections::HashSet<&str>),
    > = Default::default();
    for (vid, ms) in &per_lagu_ms {
        if let Some((_, artis)) = meta.get(*vid) {
            let e = per_artis
                .entry(artis.clone())
                .or_insert((0, 0, Default::default()));
            e.0 += ms;
            e.1 += per_lagu_putar.get(vid).copied().unwrap_or(0);
            e.2.insert(*vid);
        }
    }
    let artis_unik = per_artis.len() as i64;

    let mut top_artis: Vec<TopArtistStat> = per_artis
        .into_iter()
        .map(|(artis, (total_ms, putaran, lagu))| TopArtistStat {
            artis,
            total_ms,
            putaran,
            jumlah_lagu: lagu.len() as i64,
        })
        .collect();
    top_artis.sort_by_key(|a| std::cmp::Reverse(a.total_ms));
    top_artis.truncate(LIMIT_TOP_ARTIS_BULANAN);

    let (hari_teraktif, hari_teraktif_ms) = per_hari_ms
        .iter()
        .max_by_key(|(_, ms)| *ms)
        .filter(|(_, ms)| **ms > 0)
        .map(|(tgl, ms)| (Some(tgl.clone()), *ms))
        .unwrap_or((None, 0));

    let jam_puncak = per_jam_ms
        .iter()
        .enumerate()
        .max_by_key(|(_, ms)| *ms)
        .filter(|(_, ms)| **ms > 0)
        .map(|(j, _)| j as u8);

    // Bandingkan total durasi bulan ini terhadap bulan sebelumnya.
    let (tahun_prev, bulan_prev) = if bulan == 1 {
        (tahun - 1, 12)
    } else {
        (tahun, bulan - 1)
    };
    let (prev_mulai, prev_akhir_eksklusif) =
        batas_bulan_utc_ms(tahun_prev, bulan_prev, tz_offset_ms);
    let prev_batas_atas = prev_akhir_eksklusif
        .saturating_sub(1)
        .min(batas_atas_global);
    let prev_total_ms: i64 = if prev_mulai <= prev_batas_atas {
        db.with(|c| {
            let mut st = c.prepare(
                "SELECT COALESCE(SUM(delta_ms), 0) FROM listen_events
                 WHERE started_at >= ?1 AND started_at <= ?2",
            )?;
            Ok(st.query_row(rusqlite::params![prev_mulai, prev_batas_atas], |r| r.get(0))?)
        })?
    } else {
        0
    };
    let delta_total_ms_persen = if prev_total_ms > 0 {
        Some(((total_ms - prev_total_ms) as f64 / prev_total_ms as f64 * 100.0) as f32)
    } else {
        None
    };

    let (y_sekarang, m_sekarang, _) = sipil_dari_hari(hari_lokal_ms(sekarang_ms, tz_offset_ms));
    let sedang_berjalan = y_sekarang == i64::from(tahun) && m_sekarang == bulan;
    let kode_pita = format!("KST-{:02}{:02}", tahun.rem_euclid(100), bulan);
    let (tier_pita_kode, tier_pita_label) = tentukan_tier_pita(total_ms);
    let lagu_unik = per_lagu_ms.len() as i64;
    let hari_aktif = per_hari_ms.len() as i64;
    let (persona_kode, persona_judul, persona_subjudul) =
        tentukan_persona(jam_puncak, jumlah_putar, lagu_unik, hari_aktif);

    Ok(RekapBulanan {
        periode,
        total_ms,
        jumlah_putar,
        lagu_unik,
        artis_unik,
        hari_aktif,
        hari_teraktif,
        hari_teraktif_ms,
        jam_puncak,
        distribusi_jam: per_jam_ms.to_vec(),
        sedang_berjalan,
        kode_pita,
        tier_pita_kode: tier_pita_kode.to_string(),
        tier_pita_label: tier_pita_label.to_string(),
        persona_kode: persona_kode.to_string(),
        persona_judul: persona_judul.to_string(),
        persona_subjudul: persona_subjudul.to_string(),
        top_lagu,
        top_artis,
        delta_total_ms_persen,
    })
}

/// Nomor hari sejak 1970-01-01 menurut waktu LOKAL.
fn hari_lokal(ms_utc: i64, offset_min: i32) -> i64 {
    (ms_utc + i64::from(offset_min) * 60_000).div_euclid(86_400_000)
}

/// Kebalikan `hari_lokal`: nomor hari lokal -> string tanggal lokal.
fn tanggal_dari_nomor(hari: i64) -> String {
    let (y, m, d) = sipil_dari_hari(hari);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tanggal_lokal_wib_bergeser_seven_hours() {
        // 2026-11-15 17:30 UTC = 2026-11-16 00:30 WIB.
        let ms = 1_763_227_800_000;
        assert_eq!(tanggal_lokal(ms, 0), "2025-11-15");
        assert_eq!(jam_lokal(ms, 0), 17);
        // +7 jam melewati batas hari.
        assert_eq!(jam_lokal(ms, 420), 0);
        assert_eq!(tanggal_lokal(ms, 420), "2025-11-16");
    }

    #[test]
    fn tanggal_sebelum_epoch_tidak_panik() {
        // -1 ms = 1969-12-31 23:59:59.999 UTC. `div_euclid` menjaga tetap benar
        // walau negatif; pembagian biasa akan membulat ke arah nol dan salah.
        assert_eq!(tanggal_lokal(-1, 0), "1969-12-31");
        assert_eq!(jam_lokal(-1, 0), 23);
    }

    #[test]
    fn streak_putus_saat_ada_hari_kosong() {
        let mut h = std::collections::BTreeSet::new();
        h.insert("2026-11-15".to_string());
        h.insert("2026-11-14".to_string());
        h.insert("2026-11-12".to_string()); // 13 bolong
                                            // Sekarang: 2026-11-15 10:00 WIB.
        let sekarang = 1_794_711_600_000; // 2026-11-15 10:00 WIB
        assert_eq!(hitung_streak(&h, 420, sekarang), 2);
    }

    #[test]
    fn streak_tetap_dihitung_pagi_sebelum_memutar_lagu() {
        let mut h = std::collections::BTreeSet::new();
        h.insert("2026-11-15".to_string());
        h.insert("2026-11-14".to_string());
        // Sekarang 2026-11-16 06:00 WIB, hari ini belum ada aktivitas.
        let sekarang = 1_794_783_600_000; // 2026-11-16 06:00 WIB
        assert_eq!(hitung_streak(&h, 420, sekarang), 2);
    }

    #[test]
    fn rentang_semua_tidak_membatasi() {
        assert!(Rentang::Semua.mulai(1_000_000).is_none());
        assert_eq!(
            Rentang::Hari.mulai(100_000_000),
            Some(100_000_000 - 86_400_000)
        );
    }

    #[test]
    fn sipil_cocok_untuk_tanggal_yang_dikenal() {
        assert_eq!(sipil_dari_hari(0), (1970, 1, 1));
        assert_eq!(sipil_dari_hari(20_000), (2024, 10, 4));
    }

    #[test]
    fn data_masa_depan_diabaikan_oleh_stats() {
        let db = crate::db::Db::open_in_memory().unwrap();
        let track = crate::models::Track {
            video_id: "vid1".into(),
            title: "Lagu".into(),
            artist: "Artis".into(),
            album: None,
            duration_ms: Some(180_000),
            cover_key: crate::models::Track::cover_key_for("vid1"),
        };
        crate::db::ensure_track(&db, &track).unwrap();

        let sekarang = 1_797_000_000_000_i64;
        // Baris valid (sekarang - 10 detik) -> harus dihitung.
        crate::db::listen::catat_delta(&db, "vid1", 40_000, sekarang - 10_000).unwrap();
        // Baris sedikit di depan (+2 menit, dalam toleransi 5 menit) -> tetap dihitung.
        crate::db::listen::catat_delta(&db, "vid1", 35_000, sekarang + 120_000).unwrap();
        // Baris future-dated (+1 hari, di luar toleransi 5 menit) -> HARUS diabaikan.
        crate::db::listen::catat_delta(&db, "vid1", 90_000, sekarang + 86_400_000).unwrap();

        let st = hitung(&db, Rentang::Semua, 420, sekarang, 10).unwrap();
        assert_eq!(
            st.total_ms, 75_000,
            "baris masa depan tidak boleh ikut dijumlahkan"
        );
        assert_eq!(st.event_rows, 2, "hanya 2 baris valid yang terhitung");
        assert_eq!(
            st.per_hari.len(),
            1,
            "heatmap tidak boleh memuat tanggal masa depan"
        );
    }

    fn seed_track(db: &crate::db::Db, id: &str, title: &str, artist: &str) {
        let track = crate::models::Track {
            video_id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: None,
            duration_ms: Some(180_000),
            cover_key: crate::models::Track::cover_key_for(id),
        };
        crate::db::ensure_track(db, &track).unwrap();
    }

    fn utc_ms(y: i32, m: u32, d: u32, h: i64, min: i64) -> i64 {
        hari_dari_sipil(y, m, d) * 86_400_000 + h * 3_600_000 + min * 60_000
    }

    #[test]
    fn batas_bulan_arsip_mengikuti_tz_offset_wib() {
        let db = crate::db::Db::open_in_memory().unwrap();
        seed_track(&db, "v1", "Lagu Tengah Malam", "Artis A");

        let wib_ms = 7 * 3_600_000_i64;
        // 2026-10-31 18:00 UTC == 2026-11-01 01:00 WIB.
        let t_tengah_malam_wib = utc_ms(2026, 10, 31, 18, 0);
        // 2026-10-15 10:00 UTC == 2026-10-15 17:00 WIB.
        let t_oktober = utc_ms(2026, 10, 15, 10, 0);
        let sekarang = utc_ms(2026, 12, 1, 0, 0);

        crate::db::listen::catat_delta(&db, "v1", 60_000, t_oktober).unwrap();
        crate::db::listen::catat_delta(&db, "v1", 90_000, t_tengah_malam_wib).unwrap();

        // Di UTC, kedua event masuk 2026-10.
        assert_eq!(
            daftar_bulan_arsip(&db, 0, sekarang).unwrap(),
            vec!["2026-10".to_string()]
        );
        // Di WIB (+7h), event 31 Okt 18:00 UTC masuk 2026-11, urut terbaru ke terlama.
        assert_eq!(
            daftar_bulan_arsip(&db, wib_ms, sekarang).unwrap(),
            vec!["2026-11".to_string(), "2026-10".to_string()]
        );

        let rekap_nov = hitung_rekap_bulanan(&db, 2026, 11, wib_ms, sekarang).unwrap();
        assert_eq!(rekap_nov.periode, "2026-11");
        assert_eq!(rekap_nov.total_ms, 90_000);
        assert_eq!(rekap_nov.hari_teraktif.as_deref(), Some("2026-11-01"));
        assert_eq!(rekap_nov.jam_puncak, Some(1));
    }

    #[test]
    fn rekap_bulanan_hitung_metrik_top_dan_delta() {
        let db = crate::db::Db::open_in_memory().unwrap();
        seed_track(&db, "t1", "Lagu Satu", "Artis Alpha");
        seed_track(&db, "t2", "Lagu Dua", "Artis Alpha");
        seed_track(&db, "t3", "Lagu Tiga", "Artis Beta");

        let wib_ms = 7 * 3_600_000_i64;
        let sekarang = utc_ms(2026, 12, 10, 0, 0);

        // Bulan sebelumnya (2026-10): total 100_000 ms.
        crate::db::listen::catat_delta(&db, "t1", 100_000, utc_ms(2026, 10, 10, 5, 0)).unwrap();

        // Bulan 2026-11 (WIB):
        // Hari 2026-11-05 jam 21:00 WIB (14:00 UTC): t1 = 120_000 ms (1 putaran)
        crate::db::listen::catat_delta(&db, "t1", 120_000, utc_ms(2026, 11, 5, 14, 0)).unwrap();
        // Hari 2026-11-05 jam 21:30 WIB (14:30 UTC): t2 = 50_000 ms (1 putaran)
        crate::db::listen::catat_delta(&db, "t2", 50_000, utc_ms(2026, 11, 5, 14, 30)).unwrap();
        // Hari 2026-11-08 jam 08:00 WIB (01:00 UTC): t3 = 80_000 ms (1 putaran)
        crate::db::listen::catat_delta(&db, "t3", 80_000, utc_ms(2026, 11, 8, 1, 0)).unwrap();

        let r = hitung_rekap_bulanan(&db, 2026, 11, wib_ms, sekarang).unwrap();
        assert_eq!(r.periode, "2026-11");
        assert_eq!(r.total_ms, 250_000);
        assert_eq!(r.jumlah_putar, 3);
        assert_eq!(r.lagu_unik, 3);
        assert_eq!(r.artis_unik, 2);
        assert_eq!(r.hari_aktif, 2);
        assert_eq!(r.hari_teraktif.as_deref(), Some("2026-11-05"));
        assert_eq!(r.hari_teraktif_ms, 170_000);
        assert_eq!(r.jam_puncak, Some(21));

        assert_eq!(r.top_lagu.len(), 3);
        assert_eq!(r.top_lagu[0].video_id, "t1");
        assert_eq!(r.top_lagu[0].total_ms, 120_000);
        assert_eq!(r.top_lagu[0].putaran, 1);

        assert_eq!(r.top_artis.len(), 2);
        assert_eq!(r.top_artis[0].artis, "Artis Alpha");
        assert_eq!(r.top_artis[0].total_ms, 170_000);
        assert_eq!(r.top_artis[0].putaran, 2);

        // Delta vs Oktober (100_000 -> 250_000) = +150%.
        let delta = r.delta_total_ms_persen.expect("harus ada delta");
        assert!((delta - 150.0).abs() < 0.01, "delta={delta}");
    }

    #[test]
    fn rekap_bulanan_abaikan_data_masa_depan() {
        let db = crate::db::Db::open_in_memory().unwrap();
        seed_track(&db, "v1", "Lagu", "Artis");

        let wib_ms = 7 * 3_600_000_i64;
        let sekarang = utc_ms(2026, 11, 15, 5, 0);
        // Valid: 2026-11-15 04:00 UTC (11:00 WIB).
        crate::db::listen::catat_delta(&db, "v1", 60_000, utc_ms(2026, 11, 15, 4, 0)).unwrap();
        // Future-dated di bulan yang sama (+2 hari) -> HARUS diabaikan.
        crate::db::listen::catat_delta(&db, "v1", 90_000, utc_ms(2026, 11, 17, 4, 0)).unwrap();
        // Future-dated di bulan depan (2026-12) -> HARUS diabaikan.
        crate::db::listen::catat_delta(&db, "v1", 90_000, utc_ms(2026, 12, 5, 4, 0)).unwrap();

        assert_eq!(
            daftar_bulan_arsip(&db, wib_ms, sekarang).unwrap(),
            vec!["2026-11".to_string()]
        );
        let r = hitung_rekap_bulanan(&db, 2026, 11, wib_ms, sekarang).unwrap();
        assert_eq!(r.total_ms, 60_000);
        assert_eq!(r.jumlah_putar, 1);
    }

    #[test]
    fn rekap_bulanan_distribusi_jam_tier_persona_dan_sedang_berjalan() {
        let db = crate::db::Db::open_in_memory().unwrap();
        seed_track(&db, "v1", "Lagu Malam", "Artis Malam");

        let wib_ms = 7 * 3_600_000_i64;
        // Sekarang: 2026-12-12 10:00 WIB (03:00 UTC) -> 2026-12 sedang berjalan.
        let sekarang = utc_ms(2026, 12, 12, 3, 0);
        // Putar jam 23:00 WIB (16:00 UTC) di 2026-12-10 -> NIGHT OWL.
        crate::db::listen::catat_delta(&db, "v1", 90_000, utc_ms(2026, 12, 10, 16, 0)).unwrap();

        let r = hitung_rekap_bulanan(&db, 2026, 12, wib_ms, sekarang).unwrap();
        assert!(r.sedang_berjalan, "2026-12 harus sedang_berjalan");
        assert_eq!(r.kode_pita, "KST-2612");
        assert_eq!(r.distribusi_jam.len(), 24);
        assert_eq!(r.distribusi_jam[23], 90_000);
        assert_eq!(r.distribusi_jam[10], 0);
        assert_eq!(r.tier_pita_kode, "TYPE I");
        assert_eq!(r.tier_pita_label, "C-60 NORMAL");
        assert_eq!(r.persona_kode, "NIGHT OWL");
        assert_eq!(r.persona_judul, "PITA LARUT");

        // Bulan lalu (2026-11) tidak sedang berjalan.
        let r_nov = hitung_rekap_bulanan(&db, 2026, 11, wib_ms, sekarang).unwrap();
        assert!(!r_nov.sedang_berjalan);
        assert_eq!(r_nov.kode_pita, "KST-2611");

        // Cek ambang tier pita & persona deterministik.
        assert_eq!(
            tentukan_tier_pita(10 * 3_600_000),
            ("TYPE II", "C-90 CHROME")
        );
        assert_eq!(
            tentukan_tier_pita(25 * 3_600_000),
            ("TYPE IV", "C-120 METAL")
        );
        assert_eq!(
            tentukan_tier_pita(50 * 3_600_000),
            ("MASTER", "STUDIO REEL")
        );

        assert_eq!(tentukan_persona(Some(14), 21, 5, 10).0, "AUTO-REVERSE");
        assert_eq!(tentukan_persona(Some(14), 10, 5, 20).0, "DAILY DECK");
        assert_eq!(tentukan_persona(Some(14), 40, 30, 10).0, "CRATE DIGGER");
        assert_eq!(tentukan_persona(Some(14), 10, 5, 5).0, "SIDE A");
    }

    #[test]
    fn resolve_recap_banner_auto_tanggal_1_sampai_5() {
        let wib_ms = 7 * 3_600_000_i64;
        let daftar = vec!["2026-12".to_string(), "2026-11".to_string()];
        let remote_mati = crate::remote_config::RecapRemoteConfig::default();

        // Tanggal 2 Desember 2026 10:00 WIB (03:00 UTC) -> auto-banner untuk 2026-11.
        let tgl_2 = utc_ms(2026, 12, 2, 3, 0);
        let b2 = crate::remote_config::resolve_recap_banner(&remote_mati, &daftar, wib_ms, tgl_2)
            .expect("tanggal 2 harus memicu auto-banner bulan sebelumnya");
        assert!(b2.banner_enabled);
        assert_eq!(b2.featured_month.as_deref(), Some("2026-11"));
        assert_eq!(b2.banner_title, "ARSIP PITA · NOV 2026");

        // Tanggal 15 Desember 2026 10:00 WIB -> tidak memicu auto-banner.
        let tgl_15 = utc_ms(2026, 12, 15, 3, 0);
        assert!(
            crate::remote_config::resolve_recap_banner(&remote_mati, &daftar, wib_ms, tgl_15)
                .is_none()
        );
    }
}
