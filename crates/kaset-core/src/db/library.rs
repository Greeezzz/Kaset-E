//! Tabel `favorites` dan `history`.
//!
//! Keduanya hanya menyimpan `video_id` + waktu; metadata lagu tinggal di
//! `tracks`. Pemisahan ini penting: satu lagu yang difavoritkan, diputar
//! sepuluh kali, dan ada di tiga playlist tetap punya satu baris metadata.

use rusqlite::params;

use crate::db::now_ms;
use crate::error::AppResult;
use crate::models::{HistoryEntry, Track};

/// Tambahkan lagu ke favorit. Idempoten: memfavoritkan dua kali bukan error.
///
/// Mengembalikan `true` kalau baris baru benar-benar ditambahkan, `false` kalau
/// lagu sudah ada di favorit. UI memakai ini untuk memutuskan apakah akan
/// menampilkan "ditambahkan" atau "sudah ada".
pub fn add_favorite(db: &crate::db::Db, track: &Track) -> AppResult<bool> {
    crate::db::ensure_track(db, track)?;
    let now = now_ms();
    db.with(|c| {
        let n = c.execute(
            "INSERT INTO favorites (video_id, added_at, updated_at) VALUES (?1, ?2, ?2)
             ON CONFLICT(video_id) DO UPDATE SET
               added_at = excluded.added_at,
               updated_at = excluded.updated_at,
               deleted_at = NULL
             WHERE favorites.deleted_at IS NOT NULL",
            params![track.video_id, now],
        )?;
        Ok(n > 0)
    })
}

/// Hapus lagu dari favorit secara lunak. Mengembalikan `true` kalau ada baris
/// hidup yang benar-benar dihapus.
pub fn remove_favorite(db: &crate::db::Db, video_id: &str) -> AppResult<bool> {
    let now = now_ms();
    db.with(|c| {
        Ok(c.execute(
            "UPDATE favorites SET deleted_at = ?1, updated_at = ?1
             WHERE video_id = ?2 AND deleted_at IS NULL",
            params![now, video_id],
        )? > 0)
    })
}

pub fn hard_delete_favorite(db: &crate::db::Db, video_id: &str) -> AppResult<bool> {
    db.with(|c| {
        Ok(c.execute(
            "DELETE FROM favorites WHERE video_id = ?1 AND deleted_at IS NOT NULL",
            [video_id],
        )? > 0)
    })
}

/// Tombstone favorit untuk dikirim ke cloud.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FavoriteTombstone {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: i64,
    pub deleted_at: i64,
}

pub fn list_tombstones(db: &crate::db::Db) -> AppResult<Vec<FavoriteTombstone>> {
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT f.video_id, t.title, t.artist, t.album,
                    COALESCE(t.duration_ms, 0), f.deleted_at
             FROM favorites f
             JOIN tracks t ON t.video_id = f.video_id
             WHERE f.deleted_at IS NOT NULL
             ORDER BY f.deleted_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(FavoriteTombstone {
                video_id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_ms: r.get(4)?,
                deleted_at: r.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

pub fn is_favorite(db: &crate::db::Db, video_id: &str) -> AppResult<bool> {
    db.with(|c| {
        let mut stmt =
            c.prepare("SELECT 1 FROM favorites WHERE video_id = ?1 AND deleted_at IS NULL")?;
        Ok(stmt.exists([video_id])?)
    })
}

/// Daftar favorit, terbaru dulu.
pub fn list_favorites(db: &crate::db::Db) -> AppResult<Vec<Track>> {
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT t.video_id, t.title, t.artist, t.album, t.duration_ms
             FROM favorites f
             JOIN tracks t ON t.video_id = f.video_id
             WHERE f.deleted_at IS NULL
             ORDER BY f.added_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Track {
                video_id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_ms: r.get::<_, Option<i64>>(4)?.map(|d| d as u64),
                cover_key: Track::cover_key_for(&r.get::<_, String>(0)?),
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

/// Catat satu pemutaran ke `history`.
///
/// Ditulis saat lagu benar-benar mulai diputar, bukan saat diklik — pemutaran
/// yang gagal resolve tidak boleh mengotori riwayat.
pub fn record_play(db: &crate::db::Db, track: &Track) -> AppResult<()> {
    crate::db::ensure_track(db, track)?;
    let played_at = crate::clock::trusted_now_ms(db);
    db.with(|c| {
        c.execute(
            "INSERT INTO history (video_id, played_at) VALUES (?1, ?2)",
            params![track.video_id, played_at],
        )?;
        Ok(())
    })
}

/// Daftar riwayat, terbaru dulu, dengan lagu yang sama digabung.
///
/// `history` menyimpan setiap pemutaran (dibutuhkan statistik Fase 4), tapi
/// daftar untuk manusia harus unik — memutar satu lagu 20 kali tidak boleh
/// memenuhi seluruh layar. `MAX(played_at)` memberi waktu putar terakhir.
pub fn list_history(db: &crate::db::Db, limit: usize) -> AppResult<Vec<Track>> {
    let limit = limit.clamp(1, 500) as i64;
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT t.video_id, t.title, t.artist, t.album, t.duration_ms, MAX(h.played_at) AS terakhir
             FROM history h
             JOIN tracks t ON t.video_id = h.video_id
             GROUP BY t.video_id
             ORDER BY terakhir DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |r| {
            Ok(Track {
                video_id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_ms: r.get::<_, Option<i64>>(4)?.map(|d| d as u64),
                cover_key: Track::cover_key_for(&r.get::<_, String>(0)?),
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

/// Daftar setiap pemutaran dengan `played_at` eksplisit untuk sinkronisasi.
/// UI memakai `list_history` yang sudah digabung per lagu; fungsi ini tidak.
pub fn history_entries(db: &crate::db::Db, limit: usize) -> AppResult<Vec<HistoryEntry>> {
    let limit = limit.clamp(1, 5000) as i64;
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT h.video_id, t.title, t.artist, t.album, t.duration_ms, h.played_at
             FROM history h
             JOIN tracks t ON t.video_id = h.video_id
             ORDER BY h.played_at DESC, h.id DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |r| {
            Ok(HistoryEntry {
                video_id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_ms: r.get::<_, Option<i64>>(4)?.map(|d| d as u64),
                played_at: r.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

/// Impor satu pemutaran dari cloud tanpa `record_play` (played_at asli).
/// Idempoten berdasarkan pasangan `(video_id, played_at)`: impor ulang tidak
/// menambah baris. Mengembalikan `true` kalau baris baru ditulis.
pub fn import_history(db: &crate::db::Db, entry: &HistoryEntry) -> AppResult<bool> {
    crate::db::ensure_track(db, &entry.as_track())?;
    db.with(|c| {
        let inserted = c.execute(
            "INSERT INTO history (video_id, played_at)
             SELECT ?1, ?2
             WHERE NOT EXISTS (
                 SELECT 1 FROM history WHERE video_id = ?1 AND played_at = ?2
             )",
            params![entry.video_id, entry.played_at],
        )?;
        Ok(inserted > 0)
    })
}

/// Hapus seluruh riwayat. Disediakan untuk pengaturan privasi.
pub fn clear_history(db: &crate::db::Db) -> AppResult<usize> {
    db.with(|c| Ok(c.execute("DELETE FROM history", [])?))
}

/// Hapus seluruh riwayat putar dan statistik mendengar lokal.
///
/// Tombol "hapus riwayat" adalah janji privasi, jadi dua tabel yang menyimpan
/// jejak dengar dihapus satu paket. Mengembalikan `(riwayat, statistik)`.
pub fn clear_history_dan_stats(db: &crate::db::Db) -> AppResult<(usize, usize)> {
    let riwayat = clear_history(db)?;
    let statistik = crate::db::listen::hapus_semua(db)?;
    Ok((riwayat, statistik))
}

/// Jumlah baris riwayat (setiap pemutaran, bukan lagu unik).
pub fn history_count(db: &crate::db::Db) -> AppResult<i64> {
    db.with(|c| Ok(c.query_row("SELECT COUNT(*) FROM history", [], |r| r.get(0))?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn track(id: &str, title: &str) -> Track {
        Track {
            video_id: id.to_string(),
            title: title.to_string(),
            artist: "Artis".to_string(),
            album: None,
            duration_ms: Some(180_000),
            cover_key: Track::cover_key_for(id),
        }
    }

    #[test]
    fn favorit_tambah_idempoten_dan_hapus() {
        let db = Db::open_in_memory().unwrap();
        let t = track("a1", "Satu");

        assert!(add_favorite(&db, &t).unwrap(), "pertama kali = baru");
        assert!(
            !add_favorite(&db, &t).unwrap(),
            "kedua kali bukan baris baru"
        );
        assert_eq!(list_favorites(&db).unwrap().len(), 1, "tidak boleh ganda");
        assert!(is_favorite(&db, "a1").unwrap());

        assert!(remove_favorite(&db, "a1").unwrap());
        assert!(
            !remove_favorite(&db, "a1").unwrap(),
            "hapus dua kali bukan error"
        );
        assert!(!is_favorite(&db, "a1").unwrap());
    }

    #[test]
    fn favorit_tombstone_dan_hidup_lagi() {
        let db = Db::open_in_memory().unwrap();
        let t = track("a1", "Satu");
        add_favorite(&db, &t).unwrap();
        assert!(remove_favorite(&db, "a1").unwrap());
        assert!(!is_favorite(&db, "a1").unwrap());

        // Baris tombstone tetap ada sampai hard-delete.
        let tombstone: i64 = db
            .with(|c| {
                Ok(c.query_row(
                    "SELECT COUNT(*) FROM favorites WHERE video_id = 'a1' AND deleted_at IS NOT NULL",
                    [],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(tombstone, 1);

        // Tambah lagi harus menghidupkan baris yang sama.
        assert!(add_favorite(&db, &t).unwrap());
        assert!(is_favorite(&db, "a1").unwrap());
        let baris: i64 = db
            .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM favorites", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(baris, 1);
    }

    #[test]
    fn hard_delete_favorite_hanya_menghapus_tombstone() {
        let db = Db::open_in_memory().unwrap();
        let t = track("a1", "Satu");
        add_favorite(&db, &t).unwrap();
        assert!(!hard_delete_favorite(&db, "a1").unwrap());
        assert!(is_favorite(&db, "a1").unwrap());

        remove_favorite(&db, "a1").unwrap();
        assert!(hard_delete_favorite(&db, "a1").unwrap());
        let baris: i64 = db
            .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM favorites", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(baris, 0);
    }

    #[test]
    fn favorit_otomatis_menulis_metadata_lagu() {
        let db = Db::open_in_memory().unwrap();
        // Lagu belum ada di `tracks`; add_favorite harus mengurusnya sendiri.
        add_favorite(&db, &track("baru", "Belum Dikenal")).unwrap();
        assert_eq!(crate::db::track_count(&db).unwrap(), 1);
    }

    #[test]
    fn favorit_urut_terbaru_dulu() {
        let db = Db::open_in_memory().unwrap();
        for (i, id) in ["a", "b", "c"].iter().enumerate() {
            add_favorite(&db, &track(id, &format!("Lagu {i}"))).unwrap();
            // `added_at` presisi milidetik; tanpa jeda, tiga baris bisa punya
            // waktu sama dan urutannya ditentukan SQLite secara sembarang.
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        let list = list_favorites(&db).unwrap();
        assert_eq!(
            list.iter().map(|t| t.video_id.as_str()).collect::<Vec<_>>(),
            vec!["c", "b", "a"]
        );
    }

    #[test]
    fn history_mencatat_setiap_putar_tapi_daftar_unik() {
        let db = Db::open_in_memory().unwrap();
        let t = track("x", "Diulang");
        record_play(&db, &t).unwrap();
        record_play(&db, &t).unwrap();
        record_play(&db, &t).unwrap();

        assert_eq!(history_count(&db).unwrap(), 3, "setiap putar tercatat");
        assert_eq!(
            list_history(&db, 50).unwrap().len(),
            1,
            "daftar untuk user harus unik"
        );
    }

    #[test]
    fn history_menghormati_limit_dan_urutan() {
        let db = Db::open_in_memory().unwrap();
        for (i, id) in ["p", "q", "r"].iter().enumerate() {
            record_play(&db, &track(id, &format!("Lagu {i}"))).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        let list = list_history(&db, 2).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].video_id, "r", "terbaru dulu");
    }

    #[test]
    fn history_bisa_dikosongkan() {
        let db = Db::open_in_memory().unwrap();
        record_play(&db, &track("z", "Z")).unwrap();
        assert_eq!(clear_history(&db).unwrap(), 1);
        assert_eq!(history_count(&db).unwrap(), 0);
        assert!(list_history(&db, 10).unwrap().is_empty());
    }

    #[test]
    fn clear_history_dan_stats_menghapus_riwayat_dan_statistik() {
        let db = Db::open_in_memory().unwrap();
        record_play(&db, &track("z", "Z")).unwrap();
        crate::db::listen::simpan(
            &db,
            &crate::db::listen::Potongan {
                video_id: "z".into(),
                started_at: 1_700_000_000_000,
                delta_ms: 30_000,
            },
        )
        .unwrap();

        assert_eq!(clear_history_dan_stats(&db).unwrap(), (1, 1));
        assert_eq!(history_count(&db).unwrap(), 0);
        let statistik: i64 = db
            .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM listen_events", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(statistik, 0);
    }

    #[test]
    fn import_history_mempertahankan_played_at_dan_idempoten() {
        let db = Db::open_in_memory().unwrap();
        let entry = HistoryEntry {
            video_id: "imp".into(),
            title: "Impor".into(),
            artist: "Artis".into(),
            album: Some("Album".into()),
            duration_ms: Some(123_000),
            played_at: 1_700_000_000_123,
        };

        assert!(import_history(&db, &entry).unwrap());
        assert!(
            !import_history(&db, &entry).unwrap(),
            "impor ulang idempoten"
        );
        assert_eq!(history_count(&db).unwrap(), 1);

        let rows = history_entries(&db, 10).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].played_at, entry.played_at);
        assert_eq!(rows[0].title, "Impor");
    }

    #[test]
    fn import_history_menerima_dua_putar_dengan_played_at_berbeda() {
        let db = Db::open_in_memory().unwrap();
        let mut a = HistoryEntry {
            video_id: "multi".into(),
            title: "Multi".into(),
            artist: "Artis".into(),
            album: None,
            duration_ms: None,
            played_at: 100,
        };
        assert!(import_history(&db, &a).unwrap());
        a.played_at = 200;
        assert!(import_history(&db, &a).unwrap());
        assert_eq!(history_count(&db).unwrap(), 2);
        assert_eq!(history_entries(&db, 10).unwrap().len(), 2);
    }
}
