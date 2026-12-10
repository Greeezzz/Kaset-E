//! Primitif SQL untuk sinkronisasi cloud dua arah (kontrak `docs/SYNC-CONTRACT.md`).
//!
//! Desktop GPUI menjalankan query sync-nya sendiri di `crates/kaset-desktop`;
//! modul ini menyediakan primitif yang sama untuk klien lain (jembatan UniFFI
//! Android) supaya aturan tombstone + last-write-wins tidak ditulis dua kali
//! dengan dua tafsir berbeda.
//!
//! Aturan yang dijaga di sini:
//! - identitas playlist = `uuid`, bukan nama;
//! - baris yang pernah dihapus dihidupkan lagi (`deleted_at = NULL`), tidak
//!   pernah dibuat baris kedua;
//! - cloud hanya menang kalau `updated_at` cloud lebih baru.

use rusqlite::params;

use crate::db::{playlist, Db};
use crate::error::{AppError, AppResult};
use crate::models::Track;
use serde::Serialize;

/// Satu baris `playlist_tracks` hidup, siap dikirim ke cloud.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncTrackRow {
    pub playlist_uuid: String,
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: i64,
    pub position: i64,
    pub updated_at: i64,
}

/// Satu baris `favorites` hidup, siap dikirim ke cloud.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncFavoriteRow {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: i64,
    pub updated_at: i64,
}

/// Semua lagu playlist hidup yang punya UUID (playlist tanpa UUID tidak bisa
/// dicocokkan lintas perangkat, jadi tidak ikut dikirim).
pub fn tracks(db: &Db) -> AppResult<Vec<SyncTrackRow>> {
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT p.uuid, pt.video_id, t.title, t.artist, t.album,
                    COALESCE(t.duration_ms, 0), pt.position, pt.updated_at
             FROM playlist_tracks pt
             JOIN playlists p ON p.id = pt.playlist_id
             JOIN tracks t ON t.video_id = pt.video_id
             WHERE pt.deleted_at IS NULL AND p.deleted_at IS NULL AND p.uuid IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SyncTrackRow {
                playlist_uuid: r.get(0)?,
                video_id: r.get(1)?,
                title: r.get(2)?,
                artist: r.get(3)?,
                album: r.get(4)?,
                duration_ms: r.get(5)?,
                position: r.get(6)?,
                updated_at: r.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

/// Semua favorit hidup beserta `updated_at` (yang tidak diekspos `Track`).
pub fn favorites(db: &Db) -> AppResult<Vec<SyncFavoriteRow>> {
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT f.video_id, t.title, t.artist, t.album,
                    COALESCE(t.duration_ms, 0), f.updated_at
             FROM favorites f JOIN tracks t ON t.video_id = f.video_id
             WHERE f.deleted_at IS NULL",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SyncFavoriteRow {
                video_id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_ms: r.get(4)?,
                updated_at: r.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

/// Terapkan playlist dari cloud. `true` kalau lokal benar-benar berubah.
pub fn apply_playlist(
    db: &Db,
    uuid: &str,
    name: &str,
    description: Option<&str>,
    cover_mode: &str,
    updated_at: i64,
) -> AppResult<bool> {
    let uuid = uuid.trim();
    if uuid.is_empty() {
        return Err(AppError::invalid("client_uuid kosong"));
    }
    let cover = if cover_mode.trim().is_empty() {
        "auto"
    } else {
        cover_mode.trim()
    };
    let desk = description.map(str::trim).filter(|s| !s.is_empty());

    match playlist::id_by_uuid(db, uuid)? {
        Some(id) => {
            // Query `updated_at` langsung tanpa `playlist::get` karena baris yang
            // sudah di-soft-delete (`deleted_at IS NOT NULL`) tetap harus bisa
            // dihidupkan lagi jika snapshot cloud lebih baru.
            let lokal_updated_at: i64 = db.with(|c| {
                Ok(c.query_row(
                    "SELECT updated_at FROM playlists WHERE id = ?1",
                    [id],
                    |r| r.get(0),
                )?)
            })?;
            if lokal_updated_at >= updated_at {
                return Ok(false);
            }
            db.with(|c| {
                c.execute(
                    "UPDATE playlists
                     SET name = ?1, description = ?2, cover_mode = ?3,
                         updated_at = ?4, deleted_at = NULL
                     WHERE id = ?5",
                    params![name, desk, cover, updated_at, id],
                )?;
                Ok(())
            })?;
            Ok(true)
        }
        None => {
            playlist::create_with_uuid(db, name, uuid, desk)?;
            let id = playlist::id_by_uuid(db, uuid)?.ok_or_else(|| {
                AppError::NotFound(format!("playlist {uuid} hilang setelah dibuat"))
            })?;
            db.with(|c| {
                c.execute(
                    "UPDATE playlists SET cover_mode = ?1, updated_at = ?2 WHERE id = ?3",
                    params![cover, updated_at, id],
                )?;
                Ok(())
            })?;
            Ok(true)
        }
    }
}

/// Satu baris `playlist_tracks` dari cloud, siap diterapkan ke lokal.
///
/// Dipakai `apply_track` alih-alih delapan parameter terpisah; struct ini juga
/// dipakai jembatan UniFFI Android, jadi urutan field adalah kontrak.
/// `position` negatif berarti "di akhir"; `duration_ms` negatif berarti tidak
/// diketahui (keduanya berasal dari kolom cloud yang boleh `NULL`).
pub struct BarisTrackSync<'a> {
    pub playlist_uuid: &'a str,
    pub video_id: &'a str,
    pub title: &'a str,
    pub artist: &'a str,
    pub album: Option<&'a str>,
    pub duration_ms: i64,
    pub position: i64,
    pub updated_at: i64,
}

/// Terapkan satu lagu playlist dari cloud (hidupkan baris lama bila ada).
pub fn apply_track(db: &Db, baris: &BarisTrackSync<'_>) -> AppResult<bool> {
    let Some(pl_id) = playlist::id_by_uuid(db, baris.playlist_uuid.trim())? else {
        return Ok(false);
    };

    let lokal: Option<(Option<i64>, i64, i64)> = db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT deleted_at, updated_at, position FROM playlist_tracks
             WHERE playlist_id = ?1 AND video_id = ?2",
        )?;
        let mut rows = stmt.query(params![pl_id, baris.video_id])?;
        Ok(rows.next()?.map(|r| {
            (
                r.get(0).unwrap_or(None),
                r.get(1).unwrap_or(0),
                r.get(2).unwrap_or(0),
            )
        }))
    })?;

    if let Some((local_deleted_at, up, _)) = lokal {
        let local_ts = local_deleted_at.map_or(up, |del| up.max(del));
        if local_ts >= baris.updated_at {
            return Ok(false);
        }
    }

    let track = Track {
        video_id: baris.video_id.to_string(),
        title: baris.title.to_string(),
        artist: baris.artist.to_string(),
        album: baris.album.map(str::to_string),
        duration_ms: (baris.duration_ms >= 0).then_some(baris.duration_ms as u64),
        cover_key: Track::cover_key_for(baris.video_id),
    };
    crate::db::ensure_track(db, &track)?;

    if let Some((_, _, local_pos)) = lokal {
        db.with(|c| {
            if local_pos < 0 {
                let next_pos: i64 = c.query_row(
                    "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_tracks
                     WHERE playlist_id = ?1 AND deleted_at IS NULL AND position >= 0",
                    [pl_id],
                    |r| r.get(0),
                )?;
                c.execute(
                    "UPDATE playlist_tracks SET deleted_at = NULL, updated_at = ?1, position = ?2
                     WHERE playlist_id = ?3 AND video_id = ?4",
                    params![baris.updated_at, next_pos, pl_id, baris.video_id],
                )?;
            } else {
                c.execute(
                    "UPDATE playlist_tracks SET deleted_at = NULL, updated_at = ?1
                     WHERE playlist_id = ?2 AND video_id = ?3",
                    params![baris.updated_at, pl_id, baris.video_id],
                )?;
            }
            Ok(())
        })?;
        return Ok(true);
    }

    let pos: i64 = db.with(|c| {
        let max: i64 = c.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_tracks WHERE playlist_id = ?1",
            [pl_id],
            |r| r.get(0),
        )?;
        // `position` negatif berarti "tidak ditentukan": taruh di akhir.
        let target = if baris.position < 0 {
            max
        } else {
            baris.position
        };
        let taken: i64 = c.query_row(
            "SELECT COUNT(*) FROM playlist_tracks WHERE playlist_id = ?1 AND position = ?2",
            params![pl_id, target],
            |r| r.get(0),
        )?;
        Ok(if taken > 0 { max } else { target })
    })?;

    db.with(|c| {
        c.execute(
            "INSERT OR IGNORE INTO playlist_tracks
                (playlist_id, video_id, position, added_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            params![pl_id, baris.video_id, pos, baris.updated_at],
        )?;
        Ok(())
    })?;
    Ok(true)
}

/// Terapkan satu favorit dari cloud. `true` kalau lokal berubah.
pub fn apply_favorite(
    db: &Db,
    video_id: &str,
    title: &str,
    artist: &str,
    album: Option<&str>,
    duration_ms: Option<i64>,
    updated_at: i64,
) -> AppResult<bool> {
    // Tombstone lokal ikut dibandingkan: hapus di perangkat ini tidak boleh
    // dihidupkan lagi oleh baris cloud yang lebih lama.
    let lokal: Option<i64> = db.with(|c| {
        let mut stmt = c.prepare("SELECT updated_at FROM favorites WHERE video_id = ?1")?;
        let mut rows = stmt.query([video_id])?;
        Ok(rows.next()?.map(|r| r.get(0).unwrap_or(0)))
    })?;
    if lokal.map(|up| up >= updated_at).unwrap_or(false) {
        return Ok(false);
    }

    let track = Track {
        video_id: video_id.to_string(),
        title: title.to_string(),
        artist: artist.to_string(),
        album: album.map(str::to_string),
        duration_ms: duration_ms.filter(|d| *d >= 0).map(|d| d as u64),
        cover_key: Track::cover_key_for(video_id),
    };
    crate::db::library::add_favorite(db, &track)?;
    db.with(|c| {
        c.execute(
            "UPDATE favorites SET updated_at = ?1 WHERE video_id = ?2",
            params![updated_at, video_id],
        )?;
        Ok(())
    })?;
    Ok(true)
}

/// Hapus permanen playlist lokal yang mungkin masih hidup.
///
/// Tombstone cloud hanya menghapus baris yang **sudah** ber-`deleted_at`.
/// Baris hidup di perangkat ini harus di-soft-delete dulu, baru di-hard-delete,
/// supaya penghapusan dari perangkat lain tidak berbalik jadi push `deleted_at
/// = null` yang menghidupkan item di semua device. Idempoten.
pub fn hapus_permanen_playlist(db: &Db, uuid: &str) -> AppResult<usize> {
    playlist::soft_delete_by_uuid(db, uuid)?;
    playlist::hard_delete_by_uuid(db, uuid)
}

/// Hapus permanen satu track playlist lokal (soft-delete dulu). Idempoten.
pub fn hapus_permanen_track(db: &Db, playlist_uuid: &str, video_id: &str) -> AppResult<usize> {
    let Some(id) = playlist::id_by_uuid(db, playlist_uuid.trim())? else {
        return Ok(0);
    };
    playlist::remove_track(db, id, video_id)?;
    Ok(usize::from(playlist::hard_delete_track(db, id, video_id)?))
}

/// Hapus permanen satu favorit lokal (soft-delete dulu). Idempoten.
pub fn hapus_permanen_favorit(db: &Db, video_id: &str) -> AppResult<usize> {
    crate::db::library::remove_favorite(db, video_id)?;
    Ok(usize::from(crate::db::library::hard_delete_favorite(
        db, video_id,
    )?))
}

/// Timestamp sinkron terakhir yang disimpan di `settings` (0 = belum pernah).
const SETTING_SYNC_TERAKHIR: &str = "sync_terakhir_ms";

pub fn set_last_sync(db: &Db, ms: i64) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![SETTING_SYNC_TERAKHIR, ms.to_string()],
        )?;
        Ok(())
    })
}

pub fn last_sync(db: &Db) -> AppResult<i64> {
    db.with(|c| {
        let mut stmt = c.prepare("SELECT value FROM settings WHERE key = ?1")?;
        let mut rows = stmt.query([SETTING_SYNC_TERAKHIR])?;
        let Some(row) = rows.next()? else {
            return Ok(0);
        };
        let raw: String = row.get(0)?;
        Ok(raw.trim().parse().unwrap_or(0))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Db {
        Db::open_in_memory().expect("db memori")
    }

    #[test]
    fn playlist_cloud_lebih_baru_menang_dan_lama_diabaikan() {
        let db = db();
        assert!(apply_playlist(&db, "u-1", "Malam", Some("desk"), "auto", 1_000).unwrap());
        let id = playlist::id_by_uuid(&db, "u-1").unwrap().unwrap();
        assert_eq!(playlist::get(&db, id).unwrap().name, "Malam");

        // Cloud lebih lama: nama lokal tidak boleh tertimpa.
        assert!(!apply_playlist(&db, "u-1", "Lama", None, "auto", 500).unwrap());
        assert_eq!(playlist::get(&db, id).unwrap().name, "Malam");

        // Cloud lebih baru: menang.
        assert!(apply_playlist(&db, "u-1", "Pagi", None, "custom", 2_000).unwrap());
        let pl = playlist::get(&db, id).unwrap();
        assert_eq!(pl.name, "Pagi");
        assert_eq!(pl.updated_at, 2_000);
    }

    #[test]
    fn track_cloud_menghidupkan_baris_yang_pernah_dihapus() {
        let db = db();
        apply_playlist(&db, "u-2", "Mix", None, "auto", 1_000).unwrap();
        assert!(apply_track(
            &db,
            &BarisTrackSync {
                playlist_uuid: "u-2",
                video_id: "vid-1",
                title: "Judul",
                artist: "Artis",
                album: None,
                duration_ms: 120_000,
                position: 0,
                updated_at: 1_100,
            },
        )
        .unwrap());
        let id = playlist::id_by_uuid(&db, "u-2").unwrap().unwrap();
        assert_eq!(playlist::tracks(&db, id).unwrap().len(), 1);

        playlist::remove_track(&db, id, "vid-1").unwrap();
        assert!(playlist::tracks(&db, id).unwrap().is_empty());

        // Snapshot cloud lebih lama dari tombstone lokal: tidak boleh menghidupkan.
        assert!(!apply_track(
            &db,
            &BarisTrackSync {
                playlist_uuid: "u-2",
                video_id: "vid-1",
                title: "Judul",
                artist: "Artis",
                album: None,
                duration_ms: 120_000,
                position: -1,
                updated_at: 2_000,
            },
        )
        .unwrap());
        assert!(playlist::tracks(&db, id).unwrap().is_empty());

        // Baris hidup lagi saat cloud lebih baru, bukan duplikat, dengan position >= 0.
        assert!(apply_track(
            &db,
            &BarisTrackSync {
                playlist_uuid: "u-2",
                video_id: "vid-1",
                title: "Judul",
                artist: "Artis",
                album: None,
                duration_ms: 120_000,
                position: -1,
                updated_at: i64::MAX,
            },
        )
        .unwrap());
        assert_eq!(playlist::tracks(&db, id).unwrap().len(), 1);
        let synced = tracks(&db).unwrap();
        assert_eq!(synced.len(), 1);
        assert!(synced[0].position >= 0, "position harus non-negatif setelah pulih");
    }

    fn sync_tracks_count(db: &Db) -> usize {
        tracks(db).unwrap().len()
    }

    #[test]
    fn favorit_lww_dan_hapus_lunak_bisa_hidup_lagi() {
        let db = db();
        assert!(apply_favorite(&db, "v1", "A", "B", None, Some(1000), 500).unwrap());
        assert!(crate::db::library::is_favorite(&db, "v1").unwrap());
        assert!(!apply_favorite(&db, "v1", "A", "B", None, Some(1000), 400).unwrap());

        crate::db::library::remove_favorite(&db, "v1").unwrap();
        assert!(!crate::db::library::is_favorite(&db, "v1").unwrap());

        // Harus lebih baru dari tombstone (waktu hapus) agar hidup lagi.
        assert!(apply_favorite(&db, "v1", "A", "B", None, Some(1000), i64::MAX).unwrap());
        assert!(crate::db::library::is_favorite(&db, "v1").unwrap());
        assert_eq!(favorites(&db).unwrap().len(), 1);
    }

    #[test]
    fn hapus_permanen_playlist_menghapus_baris_hidup() {
        let db = db();
        apply_playlist(&db, "u-hp", "Hapus", None, "auto", 1_000).unwrap();
        assert_eq!(hapus_permanen_playlist(&db, "u-hp").unwrap(), 1);
        assert!(playlist::id_by_uuid(&db, "u-hp").unwrap().is_none());
        // Idempoten: baris yang sudah hilang tidak dihitung lagi.
        assert_eq!(hapus_permanen_playlist(&db, "u-hp").unwrap(), 0);
    }

    #[test]
    fn hapus_permanen_track_menghapus_baris_hidup() {
        let db = db();
        apply_playlist(&db, "u-ht", "Mix", None, "auto", 1_000).unwrap();
        apply_track(
            &db,
            &BarisTrackSync {
                playlist_uuid: "u-ht",
                video_id: "vid-ht",
                title: "Judul",
                artist: "Artis",
                album: None,
                duration_ms: 1_000,
                position: 0,
                updated_at: 1_100,
            },
        )
        .unwrap();
        assert_eq!(hapus_permanen_track(&db, "u-ht", "vid-ht").unwrap(), 1);
        let id = playlist::id_by_uuid(&db, "u-ht").unwrap().unwrap();
        assert!(playlist::tracks(&db, id).unwrap().is_empty());
        assert_eq!(hapus_permanen_track(&db, "u-ht", "vid-ht").unwrap(), 0);
    }

    #[test]
    fn hapus_permanen_favorit_menghapus_baris_hidup() {
        let db = db();
        apply_favorite(&db, "v-hp", "A", "B", None, Some(1_000), 500).unwrap();
        assert_eq!(hapus_permanen_favorit(&db, "v-hp").unwrap(), 1);
        let sisa: i64 = db
            .with(|c| {
                Ok(c.query_row(
                    "SELECT COUNT(*) FROM favorites WHERE video_id = ?1",
                    ["v-hp"],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(sisa, 0);
        assert_eq!(hapus_permanen_favorit(&db, "v-hp").unwrap(), 0);
    }

    #[test]
    fn favorit_tombstone_lokal_tidak_dihidupkan_cloud_yang_lama() {
        let db = db();
        apply_favorite(&db, "v2", "A", "B", None, Some(1000), 500).unwrap();
        crate::db::library::remove_favorite(&db, "v2").unwrap();

        // Tombstone lokal lebih baru dari baris cloud: cloud tidak boleh
        // menghidupkan kembali favorit.
        assert!(!apply_favorite(&db, "v2", "A", "B", None, Some(1000), 400).unwrap());
        assert!(!crate::db::library::is_favorite(&db, "v2").unwrap());

        // Cloud yang lebih baru tetap menang.
        assert!(apply_favorite(&db, "v2", "A", "B", None, Some(1000), i64::MAX).unwrap());
        assert!(crate::db::library::is_favorite(&db, "v2").unwrap());
    }

    #[test]
    fn favorit_sinkron_membawa_updated_at_asli() {
        let db = db();
        apply_favorite(&db, "v-up", "A", "B", None, Some(1_000), 1_700_000_000_123).unwrap();
        let rows = favorites(&db).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].video_id, "v-up");
        assert_eq!(
            rows[0].updated_at, 1_700_000_000_123,
            "timestamp push harus milik baris lokal, bukan waktu sync"
        );
    }

    #[test]
    fn last_sync_tersimpan_di_settings() {
        let db = db();
        assert_eq!(last_sync(&db).unwrap(), 0);
        set_last_sync(&db, 1_700_000_000_000).unwrap();
        assert_eq!(last_sync(&db).unwrap(), 1_700_000_000_000);
    }

    #[test]
    fn pull_playlist_baru_dari_remote_beserta_lagu() {
        let db = db();
        assert!(playlist::list(&db).unwrap().is_empty());

        // Simulasikan playlist baru dibuat di Android dan ditarik ke Desktop.
        assert!(apply_playlist(&db, "android-uuid-1", "Mix HP", Some("Dari Android"), "auto", 5_000).unwrap());
        assert!(apply_track(
            &db,
            &BarisTrackSync {
                playlist_uuid: "android-uuid-1",
                video_id: "vid-hp-1",
                title: "Lagu HP",
                artist: "Artis HP",
                album: None,
                duration_ms: 180_000,
                position: 0,
                updated_at: 5_001,
            },
        )
        .unwrap());

        let daftar = playlist::list(&db).unwrap();
        assert_eq!(daftar.len(), 1);
        assert_eq!(daftar[0].name, "Mix HP");
        assert_eq!(daftar[0].uuid.as_deref(), Some("android-uuid-1"));
        assert_eq!(daftar[0].track_count, 1);

        let isi = playlist::tracks(&db, daftar[0].id).unwrap();
        assert_eq!(isi.len(), 1);
        assert_eq!(isi[0].video_id, "vid-hp-1");
    }

    #[test]
    fn apply_playlist_menghidupkan_tombstone_jika_cloud_lebih_baru() {
        let db = db();
        apply_playlist(&db, "u-revive", "Awal", None, "auto", 1_000).unwrap();
        playlist::soft_delete_by_uuid(&db, "u-revive").unwrap();
        assert!(playlist::list(&db).unwrap().is_empty());

        // Snapshot cloud lebih lama dari waktu hapus → diabaikan.
        assert!(!apply_playlist(&db, "u-revive", "Lama", None, "auto", 500).unwrap());
        assert!(playlist::list(&db).unwrap().is_empty());

        // Snapshot cloud lebih baru dari tombstone → dihidupkan kembali.
        assert!(apply_playlist(&db, "u-revive", "Hidup Lagi", None, "auto", i64::MAX).unwrap());
        let daftar = playlist::list(&db).unwrap();
        assert_eq!(daftar.len(), 1);
        assert_eq!(daftar[0].name, "Hidup Lagi");
    }
}
