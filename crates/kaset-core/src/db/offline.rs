//! Tabel `offline_downloads` — audio yang sudah disimpan di disk.
//!
//! `file_name` sengaja RELATIF terhadap `<data_dir>/downloads`, bukan path
//! absolut: database + folder bisa dipindah/di-backup tanpa rusak.

use rusqlite::{params, OptionalExtension};

use crate::db::now_ms;
use crate::error::AppResult;

/// Satu baris unduhan offline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineDownload {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: i64,
    pub cover_url: String,
    pub file_name: String,
    pub mime_type: String,
    pub file_size_bytes: i64,
    pub downloaded_at: i64,
}

/// Data yang disimpan saat unduhan selesai.
#[derive(Debug, Clone)]
pub struct UnduhanBaru<'a> {
    pub video_id: &'a str,
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
    pub duration_secs: i64,
    pub cover_url: &'a str,
    pub file_name: &'a str,
    pub mime_type: &'a str,
    pub file_size_bytes: i64,
}

/// `INSERT OR REPLACE` — aman dipanggil ulang untuk video yang sama.
pub fn simpan_unduhan_offline(db: &crate::db::Db, data: &UnduhanBaru<'_>) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "INSERT OR REPLACE INTO offline_downloads
                (video_id, title, artist, album, duration_secs, cover_url,
                 file_name, mime_type, file_size_bytes, downloaded_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                data.video_id,
                data.title,
                data.artist,
                data.album,
                data.duration_secs.max(0),
                data.cover_url,
                data.file_name,
                data.mime_type,
                data.file_size_bytes.max(0),
                now_ms() / 1000,
            ],
        )?;
        Ok(())
    })
}

pub fn ambil_unduhan_offline(
    db: &crate::db::Db,
    video_id: &str,
) -> AppResult<Option<OfflineDownload>> {
    db.with(|c| {
        let row = c
            .query_row(
                "SELECT video_id, title, artist, album, duration_secs, cover_url,
                        file_name, mime_type, file_size_bytes, downloaded_at
                 FROM offline_downloads WHERE video_id = ?1",
                [video_id],
                baris,
            )
            .optional()?;
        Ok(row)
    })
}

/// Semua unduhan, terbaru dulu.
pub fn daftar_unduhan_offline(db: &crate::db::Db) -> AppResult<Vec<OfflineDownload>> {
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT video_id, title, artist, album, duration_secs, cover_url,
                    file_name, mime_type, file_size_bytes, downloaded_at
             FROM offline_downloads
             ORDER BY downloaded_at DESC, video_id ASC",
        )?;
        let rows = stmt.query_map([], baris)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

/// Ringan untuk badge UI: hanya id.
pub fn daftar_id_unduhan_offline(db: &crate::db::Db) -> AppResult<Vec<String>> {
    db.with(|c| {
        let mut stmt = c.prepare("SELECT video_id FROM offline_downloads")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

/// `true` bila baris benar-benar dihapus.
pub fn hapus_unduhan_offline(db: &crate::db::Db, video_id: &str) -> AppResult<bool> {
    db.with(|c| {
        Ok(c.execute(
            "DELETE FROM offline_downloads WHERE video_id = ?1",
            [video_id],
        )? > 0)
    })
}

/// Hapus semua baris, mengembalikan jumlah yang dihapus.
pub fn hapus_semua_unduhan_offline(db: &crate::db::Db) -> AppResult<usize> {
    db.with(|c| Ok(c.execute("DELETE FROM offline_downloads", [])?))
}

/// `(jumlah_lagu, total_bytes)`.
pub fn statistik_unduhan_offline(db: &crate::db::Db) -> AppResult<(i64, i64)> {
    db.with(|c| {
        let (jumlah, bytes) = c.query_row(
            "SELECT COUNT(*), COALESCE(SUM(file_size_bytes), 0) FROM offline_downloads",
            [],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
        )?;
        Ok((jumlah, bytes))
    })
}

fn baris(r: &rusqlite::Row<'_>) -> rusqlite::Result<OfflineDownload> {
    Ok(OfflineDownload {
        video_id: r.get(0)?,
        title: r.get(1)?,
        artist: r.get(2)?,
        album: r.get(3)?,
        duration_secs: r.get(4)?,
        cover_url: r.get(5)?,
        file_name: r.get(6)?,
        mime_type: r.get(7)?,
        file_size_bytes: r.get(8)?,
        downloaded_at: r.get(9)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn baru<'a>(id: &'a str, size: i64) -> UnduhanBaru<'a> {
        UnduhanBaru {
            video_id: id,
            title: "Clarity",
            artist: "Zedd",
            album: "Clarity",
            duration_secs: 274,
            cover_url: "https://i.ytimg.com/vi/x/hqdefault.jpg",
            file_name: "Lur-rvf6A1c.m4a",
            mime_type: "audio/mp4",
            file_size_bytes: size,
        }
    }

    #[test]
    fn crud_dan_statistik() {
        let db = Db::open_in_memory().unwrap();
        simpan_unduhan_offline(&db, &baru("Lur-rvf6A1c", 1000)).unwrap();
        simpan_unduhan_offline(&db, &baru("IxxstCcJlsc", 2500)).unwrap();

        let (jumlah, bytes) = statistik_unduhan_offline(&db).unwrap();
        assert_eq!(jumlah, 2);
        assert_eq!(bytes, 3500);

        assert_eq!(daftar_unduhan_offline(&db).unwrap().len(), 2);
        assert_eq!(daftar_id_unduhan_offline(&db).unwrap().len(), 2);
        assert!(ambil_unduhan_offline(&db, "Lur-rvf6A1c").unwrap().is_some());

        assert!(hapus_unduhan_offline(&db, "Lur-rvf6A1c").unwrap());
        assert!(!hapus_unduhan_offline(&db, "Lur-rvf6A1c").unwrap());
        assert!(ambil_unduhan_offline(&db, "Lur-rvf6A1c").unwrap().is_none());

        assert_eq!(hapus_semua_unduhan_offline(&db).unwrap(), 1);
        assert_eq!(statistik_unduhan_offline(&db).unwrap(), (0, 0));
    }

    #[test]
    fn simpan_ulang_idempoten() {
        let db = Db::open_in_memory().unwrap();
        simpan_unduhan_offline(&db, &baru("Lur-rvf6A1c", 1000)).unwrap();
        simpan_unduhan_offline(&db, &baru("Lur-rvf6A1c", 2000)).unwrap();
        assert_eq!(statistik_unduhan_offline(&db).unwrap(), (1, 2000));
    }
}
