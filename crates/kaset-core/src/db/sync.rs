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

/// Terapkan tombstone playlist dari cloud dengan aturan last-write-wins.
///
/// `dihapus_ms` adalah waktu penghapusan di cloud. Playlist lokal dihapus
/// permanen hanya bila TIDAK lebih baru dari penghapusan itu; kalau lokal
/// diubah/dibuat ulang sesudahnya, lokal menang dan push berikutnya
/// menegaskannya ke cloud. Baris lokal yang masih hidup di-soft-delete dulu
/// (lihat [`hapus_permanen_playlist`]): memanggil `playlist::hard_delete_by_uuid`
/// langsung tidak menghapus apa pun dari baris hidup, lalu push menghidupkan
/// kembali playlist yang sudah dihapus di perangkat lain.
///
/// `true` kalau baris lokal benar-benar dihapus.
pub fn terapkan_tombstone_playlist(db: &Db, uuid: &str, dihapus_ms: i64) -> AppResult<bool> {
    let uuid = uuid.trim();
    let Some(id) = playlist::id_by_uuid(db, uuid)? else {
        return Ok(false);
    };
    let lokal_ts: i64 = db.with(|c| {
        Ok(c.query_row(
            "SELECT MAX(COALESCE(updated_at, 0), COALESCE(deleted_at, 0))
             FROM playlists WHERE id = ?1",
            [id],
            |r| r.get(0),
        )?)
    })?;
    if lokal_ts > dihapus_ms {
        return Ok(false);
    }
    Ok(hapus_permanen_playlist(db, uuid)? > 0)
}

/// Seperti [`terapkan_tombstone_playlist`], untuk satu lagu playlist.
pub fn terapkan_tombstone_track(
    db: &Db,
    playlist_uuid: &str,
    video_id: &str,
    dihapus_ms: i64,
) -> AppResult<bool> {
    let Some(pl_id) = playlist::id_by_uuid(db, playlist_uuid.trim())? else {
        return Ok(false);
    };
    let lokal_ts: Option<i64> = db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT MAX(COALESCE(updated_at, 0), COALESCE(deleted_at, 0))
             FROM playlist_tracks WHERE playlist_id = ?1 AND video_id = ?2",
        )?;
        let mut rows = stmt.query(params![pl_id, video_id])?;
        Ok(rows.next()?.map(|r| r.get(0)).transpose()?)
    })?;
    match lokal_ts {
        Some(ts) if ts <= dihapus_ms => Ok(hapus_permanen_track(db, playlist_uuid, video_id)? > 0),
        _ => Ok(false),
    }
}

/// Seperti [`terapkan_tombstone_playlist`], untuk satu favorit.
pub fn terapkan_tombstone_favorit(db: &Db, video_id: &str, dihapus_ms: i64) -> AppResult<bool> {
    let lokal_ts: Option<i64> = db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT MAX(COALESCE(updated_at, 0), COALESCE(deleted_at, 0))
             FROM favorites WHERE video_id = ?1",
        )?;
        let mut rows = stmt.query([video_id])?;
        Ok(rows.next()?.map(|r| r.get(0)).transpose()?)
    })?;
    match lokal_ts {
        Some(ts) if ts <= dihapus_ms => Ok(hapus_permanen_favorit(db, video_id)? > 0),
        _ => Ok(false),
    }
}

/// Batas bawah `deleted_at` tombstone lokal yang masih harus dikirim ke cloud.
///
/// Tombstone lebih tua dari `umur_ms` tidak perlu dikirim ulang **kalau sudah
/// pernah terkirim**. Tombstone yang dibuat sesudah sync sukses terakhir belum
/// pernah terkirim, jadi harus tetap dikirim berapa pun umurnya — kalau tidak,
/// perangkat yang offline lebih lama dari `umur_ms` kehilangan penghapusannya
/// dan item yang sudah dibuang hidup lagi dari cloud.
///
/// `sync_terakhir_ms` = 0 (belum pernah sync) berarti semua tombstone dikirim.
pub fn batas_tombstone_ms(sekarang_ms: i64, umur_ms: i64, sync_terakhir_ms: i64) -> i64 {
    sekarang_ms
        .saturating_sub(umur_ms)
        .min(sync_terakhir_ms.max(0))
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
        assert!(
            synced[0].position >= 0,
            "position harus non-negatif setelah pulih"
        );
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
        assert!(apply_playlist(
            &db,
            "android-uuid-1",
            "Mix HP",
            Some("Dari Android"),
            "auto",
            5_000
        )
        .unwrap());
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

    // ---- Ronde 2: tombstone vs buat-ulang, offline lama, idempotensi ------

    fn baris<'a>(uuid: &'a str, vid: &'a str, up: i64) -> BarisTrackSync<'a> {
        BarisTrackSync {
            playlist_uuid: uuid,
            video_id: vid,
            title: "Judul",
            artist: "Artis",
            album: None,
            duration_ms: 1_000,
            position: -1,
            updated_at: up,
        }
    }

    fn jumlah_baris(db: &Db, sql: &str) -> i64 {
        db.with(|c| Ok(c.query_row(sql, [], |r| r.get(0))?))
            .unwrap()
    }

    #[test]
    fn tombstone_cloud_menghapus_playlist_hidup_yang_tidak_lebih_baru() {
        let db = db();
        apply_playlist(&db, "u-t1", "Lama", None, "auto", 1_000).unwrap();
        assert!(playlist::id_by_uuid(&db, "u-t1").unwrap().is_some());

        // Dihapus di perangkat lain pada t=2000, lokal terakhir diubah t=1000.
        assert!(terapkan_tombstone_playlist(&db, "u-t1", 2_000).unwrap());
        assert!(
            playlist::id_by_uuid(&db, "u-t1").unwrap().is_none(),
            "baris hidup harus ikut hilang, bukan menunggu hard_delete yang tak berefek"
        );
        // Tidak ada sisa tombstone lokal yang akan dipush balik.
        assert!(playlist::list_tombstones(&db).unwrap().is_empty());
        // Idempoten: panggilan kedua tidak melakukan apa-apa.
        assert!(!terapkan_tombstone_playlist(&db, "u-t1", 2_000).unwrap());
    }

    #[test]
    fn tombstone_cloud_tidak_menghapus_playlist_yang_diubah_sesudahnya() {
        let db = db();
        apply_playlist(&db, "u-t2", "Dibuat ulang", None, "auto", 5_000).unwrap();
        assert!(!terapkan_tombstone_playlist(&db, "u-t2", 2_000).unwrap());
        assert!(playlist::id_by_uuid(&db, "u-t2").unwrap().is_some());
        // Tombstone dengan waktu tak terbaca (0) tidak boleh menghapus apa pun.
        assert!(!terapkan_tombstone_playlist(&db, "u-t2", 0).unwrap());
        assert!(playlist::id_by_uuid(&db, "u-t2").unwrap().is_some());
        // UUID yang tidak ada: bukan galat.
        assert!(!terapkan_tombstone_playlist(&db, "tidak-ada", 9_999).unwrap());
    }

    #[test]
    fn tombstone_playlist_lokal_yang_lebih_baru_dipertahankan_untuk_dipush() {
        let db = db();
        apply_playlist(&db, "u-t3", "X", None, "auto", 1_000).unwrap();
        playlist::soft_delete_by_uuid(&db, "u-t3").unwrap();
        let hapus_lokal = playlist::list_tombstones(&db).unwrap()[0].deleted_at;

        // Tombstone cloud lebih tua dari penghapusan lokal: lokal menang.
        assert!(!terapkan_tombstone_playlist(&db, "u-t3", hapus_lokal - 1).unwrap());
        assert_eq!(playlist::list_tombstones(&db).unwrap().len(), 1);
        // Tombstone cloud yang sama/lebih baru: baris lokal boleh dibuang.
        assert!(terapkan_tombstone_playlist(&db, "u-t3", hapus_lokal).unwrap());
        assert!(playlist::list_tombstones(&db).unwrap().is_empty());
    }

    #[test]
    fn tombstone_track_menghapus_baris_hidup_lama_tapi_tidak_yang_dibuat_ulang() {
        let db = db();
        apply_playlist(&db, "u-t4", "Mix", None, "auto", 500).unwrap();
        apply_track(&db, &baris("u-t4", "lama", 1_000)).unwrap();
        apply_track(&db, &baris("u-t4", "baru", 3_000)).unwrap();
        let id = playlist::id_by_uuid(&db, "u-t4").unwrap().unwrap();
        assert_eq!(playlist::tracks(&db, id).unwrap().len(), 2);

        // Perangkat lain menghapus keduanya pada t=2000.
        assert!(terapkan_tombstone_track(&db, "u-t4", "lama", 2_000).unwrap());
        assert!(
            !terapkan_tombstone_track(&db, "u-t4", "baru", 2_000).unwrap(),
            "'baru' ditambahkan lagi sesudah penghapusan: lokal menang"
        );
        let sisa = playlist::tracks(&db, id).unwrap();
        assert_eq!(sisa.len(), 1);
        assert_eq!(sisa[0].video_id, "baru");
        // Posisi tetap rapat tanpa lubang.
        let synced = tracks(&db).unwrap();
        assert_eq!(synced.len(), 1);
        assert_eq!(synced[0].position, 0);
        // Lagu yang sudah hilang / playlist yang tidak ada → false, bukan galat.
        assert!(!terapkan_tombstone_track(&db, "u-t4", "lama", 2_000).unwrap());
        assert!(!terapkan_tombstone_track(&db, "tidak-ada", "x", 2_000).unwrap());
    }

    #[test]
    fn tombstone_favorit_menghapus_baris_hidup_lama_tapi_tidak_yang_lebih_baru() {
        let db = db();
        apply_favorite(&db, "f-lama", "A", "B", None, Some(1), 1_000).unwrap();
        apply_favorite(&db, "f-baru", "A", "B", None, Some(1), 3_000).unwrap();

        assert!(terapkan_tombstone_favorit(&db, "f-lama", 2_000).unwrap());
        assert!(!terapkan_tombstone_favorit(&db, "f-baru", 2_000).unwrap());
        assert!(!crate::db::library::is_favorite(&db, "f-lama").unwrap());
        assert!(crate::db::library::is_favorite(&db, "f-baru").unwrap());
        // Tidak ada tombstone yang tertinggal untuk dipush balik.
        assert!(crate::db::library::list_tombstones(&db).unwrap().is_empty());
        assert!(!terapkan_tombstone_favorit(&db, "f-lama", 2_000).unwrap());
        assert!(!terapkan_tombstone_favorit(&db, "tidak-ada", 2_000).unwrap());
    }

    /// Skenario laporan: perangkat B offline lama memegang item lama, perangkat
    /// A sudah menghapusnya. Sesudah B online, penghapusan HARUS menang dan
    /// tidak boleh dipush balik sebagai item hidup.
    #[test]
    fn offline_lama_lalu_online_penghapusan_perangkat_lain_tidak_dihidupkan_lagi() {
        let b = db();
        apply_playlist(&b, "u-off", "Mix", None, "auto", 1_000).unwrap();
        apply_track(&b, &baris("u-off", "t-hapus", 1_100)).unwrap();
        apply_track(&b, &baris("u-off", "t-tetap", 1_200)).unwrap();
        apply_favorite(&b, "f-hapus", "A", "B", None, Some(1), 1_300).unwrap();
        apply_playlist(&b, "u-hapus-pl", "Akan hilang", None, "auto", 1_400).unwrap();

        // --- B online: tarik tombstone cloud (A menghapus pada t=50_000).
        assert!(terapkan_tombstone_playlist(&b, "u-hapus-pl", 50_000).unwrap());
        assert!(terapkan_tombstone_track(&b, "u-off", "t-hapus", 50_000).unwrap());
        assert!(terapkan_tombstone_favorit(&b, "f-hapus", 50_000).unwrap());

        // --- Fase push B: daftar yang akan dikirim.
        let push_trk: Vec<String> = tracks(&b)
            .unwrap()
            .into_iter()
            .map(|t| t.video_id)
            .collect();
        assert_eq!(push_trk, vec!["t-tetap".to_string()]);
        assert!(favorites(&b).unwrap().is_empty());
        let uuid_push: Vec<String> = playlist::list(&b)
            .unwrap()
            .into_iter()
            .filter_map(|p| p.uuid)
            .collect();
        assert_eq!(uuid_push, vec!["u-off".to_string()]);
        // Dan B tidak membuat tombstone baru yang tidak perlu.
        assert!(playlist::list_track_tombstones(&b).unwrap().is_empty());
        assert!(crate::db::library::list_tombstones(&b).unwrap().is_empty());
    }

    #[test]
    fn menerapkan_snapshot_cloud_yang_sama_dua_kali_tidak_mengubah_apa_pun() {
        let db = db();
        let putaran = |db: &Db| -> usize {
            let mut n = 0;
            n +=
                usize::from(apply_playlist(db, "u-idem", "Mix", Some("d"), "auto", 7_000).unwrap());
            n += usize::from(apply_track(db, &baris("u-idem", "v1", 7_100)).unwrap());
            n += usize::from(apply_favorite(db, "f-idem", "A", "B", None, Some(1), 7_200).unwrap());
            n += usize::from(terapkan_tombstone_track(db, "u-idem", "v-x", 9_000).unwrap());
            n += usize::from(terapkan_tombstone_favorit(db, "f-x", 9_000).unwrap());
            n += usize::from(terapkan_tombstone_playlist(db, "u-x", 9_000).unwrap());
            n
        };
        assert_eq!(putaran(&db), 3, "putaran pertama: tiga baris baru");
        assert_eq!(
            putaran(&db),
            0,
            "putaran kedua harus nol, kalau tidak sync berputar tanpa henti"
        );
        assert_eq!(jumlah_baris(&db, "SELECT COUNT(*) FROM playlist_tracks"), 1);
    }

    #[test]
    fn baris_cloud_yang_lebih_baru_mengalahkan_tombstone_lokal_lalu_stabil() {
        let db = db();
        apply_playlist(&db, "u-ulang", "Mix", None, "auto", 1_000).unwrap();
        apply_track(&db, &baris("u-ulang", "v", 1_100)).unwrap();
        let id = playlist::id_by_uuid(&db, "u-ulang").unwrap().unwrap();
        playlist::remove_track(&db, id, "v").unwrap();
        assert_eq!(playlist::list_track_tombstones(&db).unwrap().len(), 1);

        // Perangkat lain menambahkan lagi jauh sesudah penghapusan lokal.
        assert!(apply_track(&db, &baris("u-ulang", "v", i64::MAX - 1)).unwrap());
        assert_eq!(playlist::tracks(&db, id).unwrap().len(), 1);
        // Tidak ada baris kedua dan tombstone lama hilang dari daftar push.
        assert_eq!(jumlah_baris(&db, "SELECT COUNT(*) FROM playlist_tracks"), 1);
        assert!(playlist::list_track_tombstones(&db).unwrap().is_empty());
        // Terapkan lagi: stabil.
        assert!(!apply_track(&db, &baris("u-ulang", "v", i64::MAX - 1)).unwrap());
    }

    #[test]
    fn batas_tombstone_mengirim_yang_belum_pernah_terkirim_berapa_pun_umurnya() {
        let hari = 24 * 60 * 60 * 1000_i64;
        let umur = 30 * hari;
        let sekarang = 1_000 * hari;

        // Belum pernah sync: kirim SEMUA tombstone.
        assert_eq!(batas_tombstone_ms(sekarang, umur, 0), 0);

        // Sync kemarin: jendela normal 30 hari.
        assert_eq!(
            batas_tombstone_ms(sekarang, umur, sekarang - hari),
            sekarang - umur
        );

        // Offline 40 hari: tombstone yang dibuat setelah sync terakhir
        // (termasuk yang berumur 35 hari) HARUS ikut, yang lebih lama dari sync
        // terakhir (sudah pernah terkirim) boleh dibuang.
        let sync_terakhir = sekarang - 40 * hari;
        let batas = batas_tombstone_ms(sekarang, umur, sync_terakhir);
        assert_eq!(batas, sync_terakhir);
        assert!(sekarang - 35 * hari >= batas, "tombstone 35 hari ikut");
        assert!(sekarang - 50 * hari < batas, "tombstone 50 hari tidak ikut");

        // Jam sync terakhir di masa depan (jam bergeser): tetap jendela umur.
        assert_eq!(
            batas_tombstone_ms(sekarang, umur, sekarang + hari),
            sekarang - umur
        );
        // Nilai negatif dianggap belum pernah sync.
        assert_eq!(batas_tombstone_ms(sekarang, umur, -5), 0);
    }
}
