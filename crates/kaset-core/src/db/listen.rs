//! Pencatat waktu mendengar (Fase 4a).
//!
//! Kenapa DELTA dan bukan "satu baris per lagu yang selesai":
//! sesi mendengar sering berakhir karena app ditutup, lagu di-skip, atau
//! playlist diganti di tengah jalan. Kalau baru menulis saat lagu selesai,
//! semua sesi yang terputus hilang. Dengan menyimpan potongan waktu yang
//! benar-benar diputar, tidak ada yang hilang.
//!
//! Aturan yang dipegang di sini:
//!
//! 1. **Seek tidak dihitung sebagai waktu mendengar.** Loncat dari 0:10 ke
//!    3:00 bukan berarti menikmati 2:50. Pencatat menerima `posisi` sekarang
//!    dan menghitung delta dari posisi sebelumnya; loncatan besar ditolak.
//! 2. **Pause tidak menambah waktu.** Delta = perubahan posisi pada elemen
//!    audio, bukan perubahan jam dinding.
//! 3. **Ada ambang minimum.** Geser 1 detik tidak layak jadi baris database.
//!
//! Logika akumulasi (`Akumulator`) sengaja murni — tanpa database, tanpa
//! Tauri — supaya bisa dipakai ulang oleh engine Android nanti dan diuji
//! tanpa menyentuh SQLite.

use rusqlite::params;
use serde::Serialize;

use crate::db::now_ms;
use crate::error::AppResult;

/// Geser posisi di bawah ini dianggap kelanjutan pemutaran biasa.
///
/// `timeupdate` datang ~4x/detik, jadi delta normal 200-300 ms. Loncatan
/// di atas 2 detik hampir selalu berarti seek (atau stall jaringan yang
/// tidak boleh dihitung sebagai waktu mendengar).
const AMBANG_SEEK_MS: i64 = 2_000;

/// Potongan waktu di bawah ini tidak disimpan. Menyimpan setiap 200 ms akan
/// menghasilkan ~18.000 baris per jam untuk satu lagu.
const MIN_SIMPAN_MS: i64 = 5_000;

/// Satu potongan waktu mendengar yang siap ditulis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Potongan {
    pub video_id: String,
    pub started_at: i64,
    pub delta_ms: i64,
}

/// Akumulator delta murni: tanpa database, tanpa jam dinding.
///
/// Pemakaian: panggil `catat(posisi_ms, sekarang_ms)` setiap event posisi.
/// Hasilnya `Some(Potongan)` kalau sudah cukup untuk disimpan, atau `None`
/// kalau masih terkumpul / ternyata seek.
#[derive(Debug, Default)]
pub struct Akumulator {
    video_id: Option<String>,
    posisi_terakhir: Option<i64>,
    /// Awal potongan yang sedang dikumpulkan (epoch ms dari pemanggil).
    mulai: i64,
    terkumpul: i64,
}

impl Akumulator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ganti lagu: potongan yang sedang berjalan dikembalikan supaya tidak
    /// hilang saat lagu di-skip di tengah.
    pub fn ganti_lagu(&mut self, video_id: &str, sekarang_ms: i64) -> Option<Potongan> {
        let sisa = self.ambil();
        if self.video_id.as_deref() != Some(video_id) {
            self.video_id = Some(video_id.to_string());
            self.posisi_terakhir = None;
        }
        self.mulai = sekarang_ms;
        self.terkumpul = 0;
        sisa
    }

    /// Catat posisi saat ini. Mengembalikan potongan kalau ambang simpan
    /// tercapai.
    ///
    /// `sekarang_ms` dipakai sebagai `started_at` potongan — bukan waktu
    /// perangkat saat menulis, supaya potongan yang tertunda beberapa detik
    /// tetap tercatat pada waktu mendengarnya.
    pub fn catat(&mut self, posisi_ms: i64, sekarang_ms: i64) -> Option<Potongan> {
        let sebelum = self.posisi_terakhir;
        self.posisi_terakhir = Some(posisi_ms);

        let Some(sebelum) = sebelum else {
            // Titik pertama: belum ada delta yang bisa dihitung.
            if self.mulai == 0 {
                self.mulai = sekarang_ms;
            }
            return None;
        };

        let delta = posisi_ms - sebelum;
        // Delta negatif (mundur) atau terlalu besar (seek) tidak dihitung.
        // Pemutaran normal selalu maju sedikit-sedikit.
        if delta <= 0 || delta > AMBANG_SEEK_MS {
            // Seek: potongan yang terkumpul tetap disimpan, lalu mulai lagi
            // dari posisi baru supaya waktu setelah seek tetap tercatat.
            let selesai = self.ambil();
            self.mulai = sekarang_ms;
            return selesai;
        }

        self.terkumpul += delta;
        if self.terkumpul >= MIN_SIMPAN_MS {
            let p = self.ambil();
            // Potongan berikutnya HARUS punya `started_at` baru; kalau tetap
            // memakai `mulai` lama, baris kedua lagu yang sama bertabrakan
            // dengan UNIQUE(user_id, video_id, started_at) di cloud dan
            // durasinya membeku di potongan pertama.
            self.mulai = sekarang_ms;
            return p;
        }
        None
    }

    /// Ambil potongan yang terkumpul (kalau ada) dan reset penghitung.
    fn ambil(&mut self) -> Option<Potongan> {
        let vid = self.video_id.clone()?;
        let terkumpul = self.terkumpul;
        // Reset selalu, termasuk saat tidak ada yang dikembalikan — kalau
        // tidak, sisa lama akan ikut terhitung di potongan berikutnya.
        self.terkumpul = 0;
        if terkumpul <= 0 {
            return None;
        }
        Some(Potongan {
            video_id: vid,
            started_at: self.mulai,
            delta_ms: terkumpul,
        })
    }
}

/// Tulis satu potongan ke database.
pub fn simpan(db: &crate::db::Db, p: &Potongan) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "INSERT INTO listen_events (video_id, started_at, delta_ms) VALUES (?1, ?2, ?3)",
            params![p.video_id, p.started_at, p.delta_ms],
        )?;
        Ok(())
    })
}

/// Hitung dan simpan delta dalam satu langkah untuk pemanggil yang tidak mau
/// mengurus akumulator sendiri.
pub fn catat_delta(
    db: &crate::db::Db,
    video_id: &str,
    delta_ms: i64,
    started_at: i64,
) -> AppResult<()> {
    if delta_ms <= 0 || video_id.trim().is_empty() {
        return Ok(());
    }
    simpan(
        db,
        &Potongan {
            video_id: video_id.to_string(),
            started_at,
            delta_ms,
        },
    )
}

/// Pencatatan statistik mendengar aktif otomatis di perangkat.
pub fn aktif(_db: &crate::db::Db) -> bool {
    true
}

/// Hapus seluruh data statistik.
pub fn hapus_semua(db: &crate::db::Db) -> AppResult<usize> {
    db.with(|c| {
        let n = c.execute("DELETE FROM listen_events", [])?;
        Ok(n)
    })
}

/// Satu baris peristiwa mendengar lengkap dengan metadata lagu untuk sinkronisasi cloud.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListenEventSync {
    pub video_id: String,
    pub started_at: i64,
    pub delta_ms: i64,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: i64,
}

/// Ekspor peristiwa mendengar untuk dikirim ke cloud Supabase.
/// `limit == 0` mengekspor seluruh baris tanpa batas.
pub fn ekspor_event(db: &crate::db::Db, limit: usize) -> AppResult<Vec<ListenEventSync>> {
    let lim: i64 = if limit == 0 {
        -1
    } else {
        limit.min(i64::MAX as usize) as i64
    };
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT le.video_id, le.started_at, le.delta_ms,
                    t.title, t.artist, t.album, COALESCE(t.duration_ms, 0)
             FROM listen_events le
             JOIN tracks t ON t.video_id = le.video_id
             ORDER BY le.started_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([lim], |r| {
            Ok(ListenEventSync {
                video_id: r.get(0)?,
                started_at: r.get(1)?,
                delta_ms: r.get(2)?,
                title: r.get(3)?,
                artist: r.get(4)?,
                album: r.get(5)?,
                duration_ms: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

/// Impor peristiwa mendengar dari cloud secara idempoten (tidak menggandakan pasangan video_id + started_at).
pub fn impor_event(db: &crate::db::Db, events: &[ListenEventSync]) -> AppResult<usize> {
    if events.is_empty() {
        return Ok(0);
    }
    let now = crate::clock::trusted_now_ms(db);
    db.with(|c| {
        let tx = c.unchecked_transaction()?;
        let mut inserted = 0usize;
        for ev in events.iter() {
            if ev.video_id.trim().is_empty() || ev.delta_ms <= 0 || ev.started_at <= 0 {
                continue;
            }
            tx.execute(
                "INSERT INTO tracks (video_id, title, artist, album, duration_ms, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(video_id) DO NOTHING",
                rusqlite::params![
                    ev.video_id,
                    ev.title,
                    ev.artist,
                    ev.album,
                    ev.duration_ms,
                    now
                ],
            )?;
            let exists: i64 = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM listen_events WHERE video_id = ?1 AND started_at = ?2)",
                rusqlite::params![ev.video_id, ev.started_at],
                |r| r.get(0),
            )?;
            if exists == 0 {
                tx.execute(
                    "INSERT INTO listen_events (video_id, started_at, delta_ms)
                     VALUES (?1, ?2, ?3)",
                    rusqlite::params![ev.video_id, ev.started_at, ev.delta_ms],
                )?;
                inserted += 1;
            }
        }
        tx.commit()?;
        Ok(inserted)
    })
}

/// Ringkasan yang dikirim ke UI (dipakai Fase 4b).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ringkasan {
    pub total_ms: i64,
    pub jumlah_lagu_unik: i64,
    pub jumlah_putar: i64,
}

pub fn ringkasan(db: &crate::db::Db) -> AppResult<Ringkasan> {
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT COALESCE(SUM(delta_ms), 0),
                    COUNT(DISTINCT video_id),
                    COUNT(*)
             FROM listen_events",
        )?;
        let r = stmt.query_row([], |r| {
            Ok(Ringkasan {
                total_ms: r.get(0)?,
                jumlah_lagu_unik: r.get(1)?,
                jumlah_putar: r.get(2)?,
            })
        })?;
        Ok(r)
    })
}

/// Riwayat ringkas per lagu untuk smart shuffle.
///
/// Memakai penggabungan sesi yang SAMA dengan `db::stats` (potongan berurutan
/// untuk lagu yang sama digabung bila jedanya < 30 detik). Tanpa itu, satu lagu
/// 3 menit yang dicatat tiap 5 detik akan terlihat seperti 36 "putaran", dan
/// semuanya di bawah 30 detik sehingga dianggap skip — kebalikan dari
/// kenyataan.
///
/// Definisi konsisten dengan `FEATURES-V2.md` §1.3:
/// - **selesai**: sesi mencapai >=90% durasi lagu
/// - **skip**: sesi berhenti sebelum 30 detik
/// - di antaranya tidak dihitung ke keduanya: itu mendengar biasa, bukan bukti
///   suka atau benci, jadi tidak boleh menggeser bobot.
pub fn riwayat_untuk_shuffle(
    db: &crate::db::Db,
) -> AppResult<std::collections::HashMap<String, crate::queue::smart::RiwayatLagu>> {
    use crate::queue::smart::RiwayatLagu;
    let mut out: std::collections::HashMap<String, RiwayatLagu> = Default::default();
    db.with(|c| {
        // Durasi 0/NULL tidak pernah memenuhi 90%, jadi lagu tanpa durasi tidak
        // pernah terhitung "selesai". Lebih baik begitu daripada menganggapnya
        // selesai padahal tidak diketahui.
        let mut stmt = c.prepare(
            "WITH potongan AS (
                SELECT video_id, started_at, delta_ms,
                       started_at + delta_ms AS berakhir
                FROM listen_events
             ),
             bertanda AS (
                SELECT video_id, started_at, delta_ms, berakhir,
                       CASE
                         WHEN LAG(berakhir) OVER (PARTITION BY video_id ORDER BY started_at) IS NULL
                           THEN 1
                         WHEN started_at - LAG(berakhir) OVER (PARTITION BY video_id ORDER BY started_at) > 30000
                           THEN 1
                         ELSE 0
                       END AS sesi_baru
                FROM potongan
             ),
             sesi AS (
                SELECT video_id,
                       started_at, delta_ms,
                       SUM(sesi_baru) OVER (PARTITION BY video_id ORDER BY started_at
                                            ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) AS sesi_id
                FROM bertanda
             ),
             gabung AS (
                SELECT video_id,
                       SUM(delta_ms) AS total,
                       MAX(started_at + delta_ms) AS akhir
                FROM sesi
                GROUP BY video_id, sesi_id
             )
             SELECT g.video_id,
                    SUM(CASE WHEN t.duration_ms > 0 AND g.total >= t.duration_ms * 0.9
                             THEN 1 ELSE 0 END) AS selesai,
                    SUM(CASE WHEN g.total < 30000 THEN 1 ELSE 0 END) AS skip,
                    SUM(g.total)  AS total_dengar,
                    -- Durasi lagu diulang per sesi supaya penyebutnya sepadan
                    -- dengan `total_dengar` (yang juga menjumlah antar sesi).
                    SUM(t.duration_ms) AS total_durasi,
                    COUNT(*)          AS jumlah_sesi,
                    MAX(g.akhir) AS terakhir
             FROM gabung g
             JOIN tracks t ON t.video_id = g.video_id
             GROUP BY g.video_id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                RiwayatLagu {
                    selesai: r.get::<_, i64>(1)? as u32,
                    skip: r.get::<_, i64>(2)? as u32,
                    total_ms: r.get::<_, i64>(3)?,
                    durasi_ms: r.get::<_, i64>(4)?,
                    sesi: r.get::<_, i64>(5)? as u32,
                    terakhir_ms: r.get::<_, i64>(6)?,
                },
            ))
        })?;
        for r in rows {
            let (vid, ri) = r?;
            out.insert(vid, ri);
        }
        Ok(())
    })?;
    Ok(out)
}

/// Waktu sekarang untuk pemanggil yang perlu `started_at`.
pub fn sekarang_ms() -> i64 {
    now_ms()
}

/// Waktu tepercaya (kebal manipulasi jam OS) untuk `started_at`.
pub fn sekarang_ms_terpercaya(db: &crate::db::Db) -> i64 {
    crate::clock::trusted_now_ms(db)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pemutaran normal maju sedikit-sedikit harus terkumpul.
    #[test]
    fn akumulasi_normal_terkumpul() {
        let mut a = Akumulator::new();
        a.ganti_lagu("vid", 1_000);
        assert_eq!(a.catat(0, 1_000), None);
        // 5 detik terkumpul dalam potongan 250 ms.
        let mut hasil = None;
        for i in 1..=20 {
            hasil = a.catat(i * 250, 1_000 + i * 250);
        }
        let p = hasil.expect("harus ada potongan setelah 5 detik");
        assert_eq!(p.video_id, "vid");
        assert_eq!(p.delta_ms, 5_000);
    }

    /// Seek ke depan TIDAK boleh dihitung sebagai waktu mendengar.
    #[test]
    fn seek_tidak_dihitung() {
        let mut a = Akumulator::new();
        a.ganti_lagu("vid", 0);
        a.catat(10_000, 0);
        // Loncat ke 3 menit: delta 170 detik, jelas seek.
        let p = a.catat(180_000, 100);
        // Tidak ada delta yang dicatat dari loncatan itu.
        assert!(p.is_none(), "seek tidak boleh menghasilkan potongan");
    }

    /// Mundur (replay) juga bukan waktu mendengar.
    #[test]
    fn mundur_tidak_dihitung() {
        let mut a = Akumulator::new();
        a.ganti_lagu("vid", 0);
        a.catat(60_000, 0);
        assert_eq!(a.catat(5_000, 100), None);
    }

    /// Pause: posisi tidak berubah, jadi tidak ada delta. Ini yang membuat
    /// waktu jeda tidak ikut terhitung sebagai "mendengar".
    #[test]
    fn pause_tidak_menambah_waktu() {
        let mut a = Akumulator::new();
        a.ganti_lagu("vid", 0);
        a.catat(30_000, 0);
        // Sepuluh event posisi sama (pause 10 detik).
        for i in 0..10 {
            assert_eq!(a.catat(30_000, i * 250), None);
        }
    }

    /// Ganti lagu di tengah harus mengembalikan sisa potongan supaya tidak
    /// hilang — inilah alasan utama memakai delta.
    #[test]
    fn ganti_lagu_mengembalikan_sisa() {
        let mut a = Akumulator::new();
        a.ganti_lagu("lagu-a", 0);
        a.catat(0, 0);
        for i in 1..=24 {
            a.catat(i * 250, i * 250); // 6 detik
        }
        // Skip ke lagu lain sebelum ambang simpan berikutnya.
        let sisa = a
            .ganti_lagu("lagu-b", 7_000)
            .expect("sisa harus dikembalikan");
        assert_eq!(sisa.video_id, "lagu-a");
        assert_eq!(
            sisa.delta_ms, 1_000,
            "sisa 1 detik setelah potongan 5 detik"
        );
    }

    /// Delta di bawah ambang simpan tidak menghasilkan baris.
    #[test]
    fn delta_kecil_tidak_disimpan() {
        let mut a = Akumulator::new();
        a.ganti_lagu("vid", 0);
        a.catat(0, 0);
        assert_eq!(a.catat(250, 250), None);
        assert_eq!(a.catat(500, 500), None);
    }

    /// Seek juga menyimpan waktu yang terkumpul SEBELUM seek, lalu mulai
    /// hitungan baru dari posisi setelah seek.
    #[test]
    fn seek_menyimpan_yang_terkumpul_dulu() {
        let mut a = Akumulator::new();
        a.ganti_lagu("vid", 0);
        a.catat(0, 0);

        // Akumulator mem-flush tiap 5 detik, jadi kumpulkan potongan yang
        // keluar sambil menabung sisa terakhir.
        let mut total_tersimpan = 0;
        let mut terakhir = None;
        for i in 1..=24 {
            if let Some(p) = a.catat(i * 250, i * 250) {
                total_tersimpan += p.delta_ms;
                terakhir = Some(p);
            }
        }
        assert_eq!(total_tersimpan, 5_000, "satu flush di detik ke-5");

        // Saat seek, sisa 1 detik yang belum ter-flush harus dikembalikan —
        // bukan dibuang.
        let p = a.catat(120_000, 6_000).expect("sisa sebelum seek");
        assert_eq!(p.delta_ms, 1_000, "sisa setelah flush terakhir");
        assert_eq!(terakhir.unwrap().delta_ms, 5_000);

        // Setelah seek, hitungan mulai lagi dari posisi baru dan tetap
        // ter-flush saat mencapai 5 detik.
        assert_eq!(a.catat(120_250, 6_250), None);
        let mut setelah_seek = 0;
        for i in 1..=20 {
            if let Some(p) = a.catat(120_250 + i * 250, 6_250 + i * 250) {
                setelah_seek += p.delta_ms;
            }
        }
        assert_eq!(
            setelah_seek, 5_000,
            "waktu setelah seek harus tercatat penuh, bukan hilang"
        );
    }

    /// Setiap potongan hasil flush harus punya `started_at` baru. Kalau tidak,
    /// baris kedua lagu yang sama bertabrakan dengan UNIQUE(user_id, video_id,
    /// started_at) di `cloud_listen_events` dan durasi cloud membeku.
    #[test]
    fn setiap_potongan_punya_started_at_baru() {
        let mut a = Akumulator::new();
        a.ganti_lagu("vid", 1_000);
        a.catat(0, 1_000);
        let mut potongan = Vec::new();
        for i in 1..=60 {
            let ms = i * 250;
            if let Some(p) = a.catat(ms, ms) {
                potongan.push(p);
            }
        }
        assert_eq!(potongan.len(), 3, "60 dtk → 3 potongan 5 dtk");
        let mulai: Vec<i64> = potongan.iter().map(|p| p.started_at).collect();
        assert!(
            mulai.windows(2).all(|w| w[1] > w[0]),
            "started_at harus naik antar potongan, dapat {mulai:?}"
        );
        assert_eq!(potongan.iter().map(|p| p.delta_ms).sum::<i64>(), 15_000);
    }

    /// Impor event harus idempoten: pasangan (video_id, started_at) yang sama
    /// tidak boleh menambah baris kedua, dan ekspor mengembalikan metadata lagu.
    #[test]
    fn impor_event_idempoten_dan_ekspor_metadata() {
        let db = crate::db::Db::open_in_memory().unwrap();
        db.with(|c| {
            c.execute(
                "INSERT INTO tracks (video_id, title, artist, album, duration_ms, updated_at)
                 VALUES ('v1', 'Lagu', 'Artis', NULL, 180000, 1)",
                [],
            )?;
            Ok(())
        })
        .unwrap();

        let ev = ListenEventSync {
            video_id: "v1".into(),
            started_at: 1_000_000,
            delta_ms: 30_000,
            title: "Lagu".into(),
            artist: "Artis".into(),
            album: None,
            duration_ms: 180_000,
        };
        assert_eq!(impor_event(&db, std::slice::from_ref(&ev)).unwrap(), 1);
        assert_eq!(
            impor_event(&db, std::slice::from_ref(&ev)).unwrap(),
            0,
            "pasangan video_id+started_at tidak boleh digandakan"
        );

        let keluar = ekspor_event(&db, 100).unwrap();
        assert_eq!(keluar.len(), 1);
        assert_eq!(keluar[0].delta_ms, 30_000);
        assert_eq!(keluar[0].title, "Lagu");
        assert_eq!(ringkasan(&db).unwrap().total_ms, 30_000);
    }

    /// Event dari perangkat lain harus membuat baris `tracks` yang belum ada,
    /// kalau tidak statistiknya tidak akan pernah ikut di-ekspor balik.
    #[test]
    fn impor_event_membuat_lagu_baru() {
        let db = crate::db::Db::open_in_memory().unwrap();
        let ev = ListenEventSync {
            video_id: "baru".into(),
            started_at: 2_000_000,
            delta_ms: 12_000,
            title: "Dari Desktop".into(),
            artist: "Artis X".into(),
            album: Some("Album".into()),
            duration_ms: 200_000,
        };
        assert_eq!(impor_event(&db, &[ev]).unwrap(), 1);
        let keluar = ekspor_event(&db, 100).unwrap();
        assert_eq!(keluar.len(), 1);
        assert_eq!(keluar[0].title, "Dari Desktop");
        assert_eq!(keluar[0].duration_ms, 200_000);
    }

    /// Ekspor dan impor harus mampu memproses >2.500 baris tanpa terpotong batas 2.000.
    #[test]
    fn ekspor_dan_impor_event_lebih_dari_2500_baris() {
        let db = crate::db::Db::open_in_memory().unwrap();
        let total = 2_600usize;
        let events: Vec<ListenEventSync> = (0..total)
            .map(|i| ListenEventSync {
                video_id: format!("vid_{}", i % 20),
                started_at: 1_700_000_000_000 + (i as i64) * 5_000,
                delta_ms: 5_000,
                title: format!("Lagu {}", i % 20),
                artist: "Artis Uji".into(),
                album: None,
                duration_ms: 180_000,
            })
            .collect();

        let masuk = impor_event(&db, &events).unwrap();
        assert_eq!(
            masuk, total,
            "seluruh 2.600 baris harus masuk tanpa terpotong"
        );

        let keluar = ekspor_event(&db, 0).unwrap();
        assert_eq!(
            keluar.len(),
            total,
            "ekspor penuh harus mengembalikan seluruh 2.600 baris"
        );

        let keluar_besar = ekspor_event(&db, 3_000).unwrap();
        assert_eq!(keluar_besar.len(), total);
    }
}
