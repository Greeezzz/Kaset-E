//! Tabel `playlists` dan `playlist_tracks`.
//!
//! Dua aturan yang menjaga tabel ini sehat:
//!
//! 1. `position` selalu rapat dari 0 tanpa lubang. Hapus di tengah harus
//!    menggeser sisanya, kalau tidak urutan akan berhenti bekerja setelah
//!    beberapa kali hapus.
//! 2. `(playlist_id, position)` adalah primary key, jadi dua lagu tidak boleh
//!    menempati posisi yang sama. Setiap penulisan posisi dilakukan dalam satu
//!    transaksi untuk menghindari tabrakan sementara.

use rusqlite::params;
use serde::Serialize;

use crate::db::now_ms;
use crate::error::{AppError, AppResult};
use crate::models::Track;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: i64,
    pub uuid: Option<String>,
    pub name: String,
    pub track_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
    /// Kunci cover 4 lagu pertama, untuk mosaik di sidebar.
    ///
    /// Diambil dalam query yang sama dengan daftar playlist: kalau UI harus
    /// memanggil `playlist_tracks` untuk tiap playlist, membuka aplikasi
    /// dengan 30 playlist berarti 30 query tambahan sebelum sidebar selesai
    /// dirender.
    pub cover_keys: Vec<String>,
    /// Deskripsi bebas (maks 200 karakter di UI). NULL = tidak ada deskripsi.
    pub description: Option<String>,
    /// `auto` (mosaik), `custom` (upload), atau `generative` (placeholder).
    pub cover_mode: String,
    /// Nama file relatif di `<data_dir>/playlist_covers/`, bukan path absolut.
    pub cover_path: Option<String>,
    /// URL publik Supabase Storage untuk sinkronisasi cover kustom lintas perangkat.
    pub cover_url: Option<String>,
    /// Sumber eksternal lokal (mis. `"youtube:LL"`), tidak dikirim ke cloud.
    pub source_id: Option<String>,
}

pub fn create(db: &crate::db::Db, name: &str) -> AppResult<Playlist> {
    let now = now_ms();
    let pl_uuid = uuid::Uuid::new_v4().to_string();
    let uuid_copy = pl_uuid.clone();
    db.with(|c| {
        c.execute(
            "INSERT INTO playlists (name, created_at, updated_at, uuid) VALUES (?1, ?2, ?2, ?3)",
            params![name, now, pl_uuid],
        )?;
        let id = c.last_insert_rowid();
        Ok(Playlist {
            id,
            uuid: Some(uuid_copy),
            name: name.to_string(),
            track_count: 0,
            created_at: now,
            updated_at: now,
            cover_keys: Vec::new(),
            description: None,
            cover_mode: "auto".to_string(),
            cover_path: None,
            cover_url: None,
            source_id: None,
        })
    })
}

/// Buat playlist baru dengan UUID spesifik dari cloud sync (atau kembalikan yang
/// sudah ada jika UUID-nya sudah terdaftar), mencegah duplikasi lintas perangkat.
pub fn create_with_uuid(
    db: &crate::db::Db,
    name: &str,
    pl_uuid: &str,
    description: Option<&str>,
) -> AppResult<Playlist> {
    let trimmed_uuid = pl_uuid.trim();
    if trimmed_uuid.is_empty() {
        return create(db, name);
    }
    let existing: Option<(i64, Option<i64>)> = db.with(|c| {
        let mut stmt = c.prepare("SELECT id, deleted_at FROM playlists WHERE uuid = ?1 LIMIT 1")?;
        let mut rows = stmt.query([trimmed_uuid])?;
        if let Some(row) = rows.next()? {
            Ok(Some((row.get(0)?, row.get(1)?)))
        } else {
            Ok(None)
        }
    })?;
    if let Some((id, deleted_at)) = existing {
        if deleted_at.is_some() {
            // Playlist yang pernah dihapus bisa hidup lagi kalau cloud masih
            // menganggapnya ada. Kosongkan tombstone, jangan buat baris baru.
            let now = now_ms();
            let desc = description
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            db.with(|c| {
                c.execute(
                    "UPDATE playlists
                     SET name = ?1, description = ?2, deleted_at = NULL, updated_at = ?3
                     WHERE id = ?4 AND deleted_at IS NOT NULL",
                    params![name, desc, now, id],
                )?;
                Ok(())
            })?;
        }
        return get(db, id);
    }

    let now = now_ms();
    let desc = description
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    db.with(|c| {
        c.execute(
            "INSERT INTO playlists (name, description, created_at, updated_at, uuid)
             VALUES (?1, ?2, ?3, ?3, ?4)",
            params![name, desc, now, trimmed_uuid],
        )?;
        let id = c.last_insert_rowid();
        Ok(Playlist {
            id,
            uuid: Some(trimmed_uuid.to_string()),
            name: name.to_string(),
            track_count: 0,
            created_at: now,
            updated_at: now,
            cover_keys: Vec::new(),
            description: desc,
            cover_mode: "auto".to_string(),
            cover_path: None,
            cover_url: None,
            source_id: None,
        })
    })
}

pub fn rename(db: &crate::db::Db, id: i64, name: &str) -> AppResult<Playlist> {
    let now = now_ms();
    let berubah = db.with(|c| {
        let n = c.execute(
            "UPDATE playlists SET name = ?1, updated_at = ?2 WHERE id = ?3",
            params![name, now, id],
        )?;
        Ok(n > 0)
    })?;
    if !berubah {
        return Err(AppError::NotFound(format!("playlist {id} tidak ada")));
    }
    // Dibaca setelah lock dilepas: `get` mengambil lock yang sama, jadi
    // memanggilnya di dalam closure akan deadlock.
    get(db, id)
}

/// Hapus playlist secara lunak. Baris tetap ada sebagai tombstone supaya
/// penghapusan bisa dikirim ke cloud dan tidak dihidupkan lagi oleh perangkat
/// lain. `playlist_tracks` tidak ikut dihapus; query baca menyaring tombstone.
pub fn delete(db: &crate::db::Db, id: i64) -> AppResult<()> {
    let now = now_ms();
    db.with(|c| {
        let ada: Option<Option<i64>> = {
            let mut stmt = c.prepare("SELECT deleted_at FROM playlists WHERE id = ?1")?;
            let mut rows = stmt.query([id])?;
            rows.next()?.map(|r| r.get(0)).transpose()?
        };
        let Some(deleted_at) = ada else {
            return Err(AppError::NotFound(format!("playlist {id} tidak ada")));
        };
        if deleted_at.is_some() {
            return Ok(());
        }
        c.execute(
            "UPDATE playlists SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        Ok(())
    })
}

/// Perbarui nama, deskripsi, mode cover, dan/atau nama file cover.
///
/// Semua argumen opsional: `None` berarti "jangan ubah". Ini menghindari UI
/// harus mengirim ulang semua field hanya untuk mengganti satu.
///
/// `cover_path` sengaja menerima `Option<Option<String>>` supaya bisa
/// membedakan "jangan sentuh" (`None`) dari "kosongkan" (`Some(None)`).
pub fn update_details(
    db: &crate::db::Db,
    id: i64,
    name: Option<&str>,
    description: Option<Option<&str>>,
    cover_mode: Option<&str>,
    cover_path: Option<Option<&str>>,
) -> AppResult<()> {
    let now = now_ms();
    db.with(|c| {
        let n = c.execute(
            "UPDATE playlists SET
                name        = COALESCE(?1, name),
                description = CASE WHEN ?2 THEN ?3 ELSE description END,
                cover_mode  = COALESCE(?4, cover_mode),
                cover_path  = CASE WHEN ?5 THEN ?6 ELSE cover_path END,
                updated_at  = ?7
             WHERE id = ?8",
            params![
                name,
                description.is_some(),
                description.flatten(),
                cover_mode,
                cover_path.is_some(),
                cover_path.flatten(),
                now,
                id
            ],
        )?;
        if n == 0 {
            return Err(AppError::NotFound(format!("playlist {id} tidak ada")));
        }
        Ok(())
    })
}

/// Rapikan posisi baris hidup menjadi 0..n-1.
///
/// Tombstone dipindah ke posisi negatif saat dihapus, jadi tidak bentrok dengan
/// `(playlist_id, position)`. Dua langkah dipakai supaya update posisi tidak
/// bertabrakan dengan baris hidup lain yang masih memakai posisi lama.
fn compact_positions(c: &rusqlite::Connection, playlist_id: i64) -> rusqlite::Result<()> {
    // Pindahkan tombstone (`deleted_at IS NOT NULL`) ke rentang negatif unik
    // berbasis `rowid` lebih dulu agar tidak pernah membentur `UNIQUE(playlist_id, position)`
    // saat baris hidup dipadatkan ke `0..n-1` atau saat lagu baru ditambahkan.
    c.execute(
        "UPDATE playlist_tracks
         SET position = -2000000000 - rowid
         WHERE playlist_id = ?1 AND deleted_at IS NOT NULL AND position >= -1999999999",
        [playlist_id],
    )?;
    // Snapshot urutan hidup sebelum posisi diubah. Update berurutan tanpa
    // snapshot bisa memberi dua baris nomor yang sama karena baris yang sudah
    // diubah tidak lagi terhitung oleh subquery baris berikutnya.
    c.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS _kaset_compact (rid INTEGER PRIMARY KEY, pos INTEGER);
         DELETE FROM _kaset_compact;",
    )?;
    c.execute(
        "INSERT INTO _kaset_compact (rid, pos)
         SELECT rowid, ROW_NUMBER() OVER (ORDER BY position, rowid) - 1
         FROM playlist_tracks
         WHERE playlist_id = ?1 AND deleted_at IS NULL",
        [playlist_id],
    )?;
    // Pindahkan baris hidup ke posisi negatif unik berbasis `rowid` supaya
    // update ke `0..n-1` tidak bertabrakan dengan posisi lama atau tombstone.
    c.execute(
        "UPDATE playlist_tracks
         SET position = -1000000000 - rowid
         WHERE playlist_id = ?1 AND deleted_at IS NULL",
        [playlist_id],
    )?;
    c.execute(
        "UPDATE playlist_tracks
         SET position = (SELECT pos FROM _kaset_compact WHERE rid = playlist_tracks.rowid)
         WHERE playlist_id = ?1 AND deleted_at IS NULL",
        [playlist_id],
    )?;
    c.execute("DROP TABLE _kaset_compact", [])?;
    Ok(())
}

fn cover_keys_for(c: &rusqlite::Connection, playlist_id: i64) -> rusqlite::Result<Vec<String>> {
    let mut stmt = c.prepare(
        "SELECT video_id FROM playlist_tracks
         WHERE playlist_id = ?1 AND deleted_at IS NULL AND position < 4
         ORDER BY position",
    )?;
    let rows = stmt.query_map([playlist_id], |r| {
        let vid: String = r.get(0)?;
        Ok(Track::cover_key_for(&vid))
    })?;
    let mut keys = Vec::new();
    for row in rows {
        keys.push(row?);
    }
    Ok(keys)
}

/// Simpan `cover_url` cloud tanpa mengubah `updated_at` (setelah upload/pull selesai).
pub fn set_cover_url(db: &crate::db::Db, id: i64, cover_url: Option<&str>) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE playlists SET cover_url = ?1 WHERE id = ?2",
            params![cover_url, id],
        )?;
        Ok(())
    })
}

/// Simpan `cover_path` dan `cover_url` hasil unduhan pull cloud tanpa menaikkan `updated_at`.
pub fn set_downloaded_cover(
    db: &crate::db::Db,
    id: i64,
    cover_path: &str,
    cover_url: &str,
) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE playlists SET cover_path = ?1, cover_url = ?2 WHERE id = ?3",
            params![cover_path, cover_url, id],
        )?;
        Ok(())
    })
}

pub fn get(db: &crate::db::Db, id: i64) -> AppResult<Playlist> {
    db.with(|c| {
        let mut pl = {
            let mut stmt = c.prepare(
                "SELECT p.id, p.name, p.created_at, p.updated_at,
                        (SELECT COUNT(*) FROM playlist_tracks pt
                         WHERE pt.playlist_id = p.id AND pt.deleted_at IS NULL),
                        p.description, p.cover_mode, p.cover_path, p.uuid, p.source_id, p.cover_url
                 FROM playlists p WHERE p.id = ?1 AND p.deleted_at IS NULL",
            )?;
            let mut rows = stmt.query([id])?;
            match rows.next()? {
                Some(r) => Playlist {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    created_at: r.get(2)?,
                    updated_at: r.get(3)?,
                    track_count: r.get(4)?,
                    cover_keys: Vec::new(),
                    description: r.get(5)?,
                    cover_mode: r.get(6)?,
                    cover_path: r.get(7)?,
                    uuid: r.get(8)?,
                    source_id: r.get(9)?,
                    cover_url: r.get(10)?,
                },
                None => return Err(AppError::NotFound(format!("playlist {id} tidak ada"))),
            }
        };
        pl.cover_keys = cover_keys_for(c, id)?;
        Ok(pl)
    })
}

pub fn list(db: &crate::db::Db) -> AppResult<Vec<Playlist>> {
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT p.id, p.name, p.created_at, p.updated_at,
                    (SELECT COUNT(*) FROM playlist_tracks pt
                     WHERE pt.playlist_id = p.id AND pt.deleted_at IS NULL),
                    p.description, p.cover_mode, p.cover_path, p.uuid, p.source_id, p.cover_url
             FROM playlists p WHERE p.deleted_at IS NULL
             ORDER BY p.updated_at DESC, p.id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Playlist {
                id: r.get(0)?,
                name: r.get(1)?,
                created_at: r.get(2)?,
                updated_at: r.get(3)?,
                track_count: r.get(4)?,
                cover_keys: Vec::new(),
                description: r.get(5)?,
                cover_mode: r.get(6)?,
                cover_path: r.get(7)?,
                uuid: r.get(8)?,
                source_id: r.get(9)?,
                cover_url: r.get(10)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }

        // Lengkapi cover_keys dengan satu query untuk semua playlist sekaligus.
        // Empat lagu pertama per playlist cukup untuk mosaik 2x2.
        if !out.is_empty() {
            let mut cov = c.prepare(
                "SELECT playlist_id, video_id FROM playlist_tracks
                 WHERE deleted_at IS NULL AND position < 4 ORDER BY playlist_id, position",
            )?;
            let mut rows = cov.query([])?;
            while let Some(r) = rows.next()? {
                let pid: i64 = r.get(0)?;
                let vid: String = r.get(1)?;
                if let Some(pl) = out.iter_mut().find(|p| p.id == pid) {
                    pl.cover_keys.push(Track::cover_key_for(&vid));
                }
            }
        }

        Ok(out)
    })
}

/// Tambah lagu di akhir playlist.
///
/// Lagu yang sudah ada di playlist itu dilewati (tidak digandakan) — playlist
/// musik hampir selalu berupa kumpulan unik, dan menggandakan tanpa sadar lebih
/// mengganggu daripada menguntungkan.
pub fn add_track(db: &crate::db::Db, playlist_id: i64, track: &Track) -> AppResult<()> {
    crate::db::ensure_track(db, track)?;
    db.with(|c| {
        // Pastikan playlist ada — kalau tidak, FK akan memberi pesan yang
        // membingungkan. Playlist yang sudah bertombstone juga dianggap tidak ada.
        let ada: bool = c
            .prepare("SELECT 1 FROM playlists WHERE id = ?1 AND deleted_at IS NULL")?
            .exists([playlist_id])?;
        if !ada {
            return Err(AppError::NotFound(format!(
                "playlist {playlist_id} tidak ada"
            )));
        }

        let lama: Option<Option<i64>> = {
            let mut stmt = c.prepare(
                "SELECT deleted_at FROM playlist_tracks
                 WHERE playlist_id = ?1 AND video_id = ?2 LIMIT 1",
            )?;
            let mut rows = stmt.query(params![playlist_id, track.video_id])?;
            rows.next()?.map(|r| r.get(0)).transpose()?
        };
        if let Some(deleted_at) = lama {
            if deleted_at.is_none() {
                return Ok(());
            }
            // Hidupkan kembali tombstone di posisi akhir, bukan INSERT yang
            // gagal karena baris lama masih memegang video_id ini.
            // Hitung MAX(position) lintas seluruh baris (termasuk tombstone) agar
            // tidak pernah melanggar UNIQUE(playlist_id, position).
            let next: i64 = c.query_row(
                "SELECT MAX(0, COALESCE(MAX(position), -1) + 1) FROM playlist_tracks
                 WHERE playlist_id = ?1",
                [playlist_id],
                |r| r.get(0),
            )?;
            c.execute(
                "UPDATE playlist_tracks
                 SET deleted_at = NULL, updated_at = ?1, added_at = ?1, position = ?2
                 WHERE playlist_id = ?3 AND video_id = ?4 AND deleted_at IS NOT NULL",
                params![now_ms(), next, playlist_id, track.video_id],
            )?;
        } else {
            let next: i64 = c.query_row(
                "SELECT MAX(0, COALESCE(MAX(position), -1) + 1) FROM playlist_tracks
                 WHERE playlist_id = ?1",
                [playlist_id],
                |r| r.get(0),
            )?;
            c.execute(
                "INSERT INTO playlist_tracks
                   (playlist_id, video_id, position, added_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?4)",
                params![playlist_id, track.video_id, next, now_ms()],
            )?;
        }
        c.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
            params![now_ms(), playlist_id],
        )?;
        Ok(())
    })
}

/// Hapus lagu dari playlist secara lunak, lalu rapikan posisi baris hidup.
pub fn remove_track(db: &crate::db::Db, playlist_id: i64, video_id: &str) -> AppResult<bool> {
    let now = now_ms();
    db.with(|c| {
        let tx = c.unchecked_transaction()?;
        let n = tx.execute(
            "UPDATE playlist_tracks
             SET deleted_at = ?1, updated_at = ?1, position = -rowid
             WHERE playlist_id = ?2 AND video_id = ?3 AND deleted_at IS NULL",
            params![now, playlist_id, video_id],
        )?;
        if n == 0 {
            return Ok(false);
        }
        compact_positions(&tx, playlist_id)?;
        tx.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![now, playlist_id],
        )?;
        tx.commit()?;
        Ok(true)
    })
}

/// Kebalikan [`remove_track`] untuk fitur URUNGKAN di UI: hidupkan lagi lagu
/// yang baru dihapus lalu kembalikan ke `position` semula (0-based di antara
/// baris hidup). Posisi di luar rentang dijepit ke akhir playlist.
///
/// Memakai pola parkir di posisi negatif seperti [`compact_positions`] karena
/// `(playlist_id, position)` adalah PRIMARY KEY: menggeser `position + 1`
/// langsung bisa bertabrakan di tengah UPDATE.
pub fn restore_track_at(
    db: &crate::db::Db,
    playlist_id: i64,
    track: &Track,
    position: usize,
) -> AppResult<()> {
    // Hidupkan tombstone (atau sisipkan) di posisi akhir lebih dulu.
    add_track(db, playlist_id, track)?;
    let now = now_ms();
    db.with(|c| {
        let tx = c.unchecked_transaction()?;
        let sekarang: i64 = match tx.query_row(
            "SELECT position FROM playlist_tracks
             WHERE playlist_id = ?1 AND video_id = ?2 AND deleted_at IS NULL",
            params![playlist_id, track.video_id],
            |r| r.get(0),
        ) {
            Ok(p) => p,
            Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        let target = (position as i64).clamp(0, sekarang);
        if target < sekarang {
            // 1) Parkir lagu yang dipulihkan di posisi negatif unik.
            tx.execute(
                "UPDATE playlist_tracks SET position = -2000000000
                 WHERE playlist_id = ?1 AND video_id = ?2 AND deleted_at IS NULL",
                params![playlist_id, track.video_id],
            )?;
            // 2) Baris [target, sekarang) pindah ke rentang negatif sementara…
            tx.execute(
                "UPDATE playlist_tracks SET position = -1000000000 + position
                 WHERE playlist_id = ?1 AND deleted_at IS NULL
                   AND position >= ?2 AND position < ?3",
                params![playlist_id, target, sekarang],
            )?;
            // 3) …lalu kembali ke posisi lama + 1 (sekarang tak ada tabrakan).
            tx.execute(
                "UPDATE playlist_tracks
                 SET position = position + 1000000000 + 1, updated_at = ?4
                 WHERE playlist_id = ?1 AND deleted_at IS NULL
                   AND position >= -1000000000 + ?2 AND position < -1000000000 + ?3",
                params![playlist_id, target, sekarang, now],
            )?;
            // 4) Taruh lagu di slot yang kini kosong.
            tx.execute(
                "UPDATE playlist_tracks SET position = ?3, updated_at = ?4
                 WHERE playlist_id = ?1 AND video_id = ?2 AND deleted_at IS NULL",
                params![playlist_id, track.video_id, target, now],
            )?;
        }
        tx.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![now, playlist_id],
        )?;
        tx.commit()?;
        Ok(())
    })
}

pub fn tracks(db: &crate::db::Db, playlist_id: i64) -> AppResult<Vec<Track>> {
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT t.video_id, t.title, t.artist, t.album, t.duration_ms
             FROM playlist_tracks pt
             JOIN tracks t ON t.video_id = pt.video_id
             WHERE pt.playlist_id = ?1
             AND pt.deleted_at IS NULL
             ORDER BY pt.position",
        )?;
        let rows = stmt.query_map([playlist_id], |r| {
            let video_id: String = r.get(0)?;
            Ok(Track {
                cover_key: Track::cover_key_for(&video_id),
                video_id,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_ms: r.get::<_, Option<i64>>(4)?.map(|d| d as u64),
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

/// Hard-delete playlist yang sudah bertombstone. Hanya dipakai menerapkan
/// tombstone dari cloud; tidak pernah diekspos sebagai tombol UI.
pub fn hard_delete_by_uuid(db: &crate::db::Db, uuid: &str) -> AppResult<usize> {
    db.with(|c| {
        Ok(c.execute(
            "DELETE FROM playlists WHERE uuid = ?1 AND deleted_at IS NOT NULL",
            [uuid],
        )?)
    })
}

/// Tandai playlist berdasarkan UUID sebagai tombstone.
pub fn soft_delete_by_uuid(db: &crate::db::Db, uuid: &str) -> AppResult<usize> {
    let now = now_ms();
    db.with(|c| {
        Ok(c.execute(
            "UPDATE playlists SET deleted_at = ?1, updated_at = ?1
             WHERE uuid = ?2 AND deleted_at IS NULL",
            params![now, uuid],
        )?)
    })
}

/// ID playlist dari UUID, termasuk yang sudah bertombstone (dipakai sync).
pub fn id_by_uuid(db: &crate::db::Db, uuid: &str) -> AppResult<Option<i64>> {
    db.with(|c| {
        let mut stmt = c.prepare("SELECT id FROM playlists WHERE uuid = ?1 LIMIT 1")?;
        let mut rows = stmt.query([uuid])?;
        Ok(rows.next()?.map(|r| r.get(0)).transpose()?)
    })
}

/// Tombstone playlist untuk dikirim ke cloud.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistTombstone {
    pub uuid: String,
    pub name: String,
    pub description: Option<String>,
    pub cover_mode: String,
    pub deleted_at: i64,
}

pub fn list_tombstones(db: &crate::db::Db) -> AppResult<Vec<PlaylistTombstone>> {
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT uuid, name, description, cover_mode, deleted_at
             FROM playlists
             WHERE deleted_at IS NOT NULL AND uuid IS NOT NULL
             ORDER BY deleted_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(PlaylistTombstone {
                uuid: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                cover_mode: r.get(3)?,
                deleted_at: r.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

/// Tombstone lagu playlist untuk dikirim ke cloud.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistTrackTombstone {
    pub playlist_uuid: String,
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: i64,
    pub position: i64,
    pub deleted_at: i64,
}

pub fn list_track_tombstones(db: &crate::db::Db) -> AppResult<Vec<PlaylistTrackTombstone>> {
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT p.uuid, pt.video_id, t.title, t.artist, t.album,
                    COALESCE(t.duration_ms, 0), pt.position, pt.deleted_at
             FROM playlist_tracks pt
             JOIN playlists p ON p.id = pt.playlist_id
             JOIN tracks t ON t.video_id = pt.video_id
             WHERE pt.deleted_at IS NOT NULL AND p.uuid IS NOT NULL
             ORDER BY pt.deleted_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(PlaylistTrackTombstone {
                playlist_uuid: r.get(0)?,
                video_id: r.get(1)?,
                title: r.get(2)?,
                artist: r.get(3)?,
                album: r.get(4)?,
                duration_ms: r.get(5)?,
                position: r.get(6)?,
                deleted_at: r.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

/// Hard-delete satu lagu yang sudah bertombstone, lalu rapatkan posisi hidup.
pub fn hard_delete_track(db: &crate::db::Db, playlist_id: i64, video_id: &str) -> AppResult<bool> {
    db.with(|c| {
        let tx = c.unchecked_transaction()?;
        let n = tx.execute(
            "DELETE FROM playlist_tracks
             WHERE playlist_id = ?1 AND video_id = ?2 AND deleted_at IS NOT NULL",
            params![playlist_id, video_id],
        )?;
        if n == 0 {
            return Ok(false);
        }
        compact_positions(&tx, playlist_id)?;
        tx.commit()?;
        Ok(true)
    })
}

/// Hasil menambahkan sekumpulan lagu ke playlist dalam satu transaksi.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HasilImpor {
    pub playlist_id: i64,
    pub ditambahkan: usize,
    /// Sudah ada di playlist tujuan (atau dobel di daftar sumber).
    pub dobel: usize,
}

/// Tambahkan banyak lagu ke playlist sekaligus, transaksional.
///
/// Dipakai impor dari tautan playlist YouTube, di mana satu playlist bisa
/// berisi ratusan lagu. Menulis satu per satu lewat `add_track` berarti ratusan
/// transaksi terpisah; kalau aplikasi ditutup di tengah jalan, playlist berisi
/// separuh data tanpa penjelasan. Di sini seluruh penulisan (playlist baru,
/// baris `playlist_tracks`, `updated_at`) berada dalam satu transaksi: berhasil
/// semua, atau tidak sama sekali.
///
/// `ensure_tracks` sengaja dipanggil SEBELUM lock diambil. Fungsi itu membuka
/// lock-nya sendiri, dan memanggilnya di dalam `db.with` akan membuat lock
/// bersarang — jalan buntu yang sudah pernah terjadi di proyek ini.
///
/// `playlist_id` kosong berarti playlist baru dibuat dari `nama`.
pub fn impor_lagu(
    db: &crate::db::Db,
    playlist_id: Option<i64>,
    nama: &str,
    lagu: &[Track],
) -> AppResult<HasilImpor> {
    if lagu.is_empty() {
        return Err(AppError::invalid("tidak ada lagu untuk disimpan"));
    }
    crate::db::ensure_tracks(db, lagu)?;

    let nama: String = nama.trim().chars().take(80).collect();
    let nama = if nama.is_empty() {
        "Hasil impor".to_string()
    } else {
        nama
    };

    db.with(|c| {
        let tx = c.unchecked_transaction()?;
        let now = now_ms();

        let pid = match playlist_id {
            Some(id) => {
                let ada: bool = tx
                    .prepare("SELECT 1 FROM playlists WHERE id = ?1")?
                    .exists([id])?;
                if !ada {
                    return Err(AppError::NotFound(format!("playlist {id} tidak ada")));
                }
                id
            }
            None => {
                let pl_uuid = uuid::Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO playlists (name, created_at, updated_at, uuid) VALUES (?1, ?2, ?2, ?3)",
                    params![nama, now, pl_uuid],
                )?;
                tx.last_insert_rowid()
            }
        };

        let mut posisi: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM playlist_tracks WHERE playlist_id = ?1",
            [pid],
            |r| r.get(0),
        )?;

        let mut ditambahkan = 0usize;
        let mut dobel = 0usize;
        {
            let mut sudah = tx.prepare(
                "SELECT 1 FROM playlist_tracks WHERE playlist_id = ?1 AND video_id = ?2",
            )?;
            let mut sisip = tx.prepare(
                "INSERT INTO playlist_tracks (playlist_id, video_id, position, added_at)
                 VALUES (?1, ?2, ?3, ?4)",
            )?;
            for t in lagu {
                if sudah.exists(params![pid, t.video_id])? {
                    dobel += 1;
                    continue;
                }
                sisip.execute(params![pid, t.video_id, posisi, now])?;
                posisi += 1;
                ditambahkan += 1;
            }
        }

        // Hanya sentuh `updated_at` kalau memang ada yang berubah; playlist
        // yang seluruh isinya dobel tidak perlu naik ke atas daftar terbaru.
        if ditambahkan > 0 {
            tx.execute(
                "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
                params![now, pid],
            )?;
        }

        tx.commit()?;
        Ok(HasilImpor {
            playlist_id: pid,
            ditambahkan,
            dobel,
        })
    })
}

/// Ringkasan hasil re-sync playlist sumber eksternal (mis. `youtube:LL`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YouTubeLikedSyncReport {
    pub playlist_id: i64,
    pub total_scanned: usize,
    pub added: usize,
    pub already_present: usize,
    pub skipped_filtered: usize,
    pub synced_at: i64,
}

/// Cari atau buat playlist berdasarkan `source_id` (`youtube:LL`), upsert lagu,
/// dan tambahkan lagu baru secara aditif tanpa menduplikasi atau menghidupkan
/// paksa lagu yang sudah dihapus pengguna (`deleted_at IS NOT NULL`).
pub fn sync_source_playlist(
    db: &crate::db::Db,
    source_id: &str,
    default_name: &str,
    tracks: &[Track],
    total_scanned: usize,
    skipped_filtered_fetch: usize,
) -> AppResult<YouTubeLikedSyncReport> {
    sync_source_playlist_with_prune(
        db,
        source_id,
        default_name,
        tracks,
        total_scanned,
        skipped_filtered_fetch,
        false,
    )
}

/// Sama seperti [`sync_source_playlist`], dengan opsi `prune_stale` untuk
/// melakukan soft-delete (tombstone LWW) pada entri lama di playlist sumber
/// (`source_id`) yang tidak lagi lolos filter. Tidak pernah menyentuh playlist
/// manual milik pengguna.
pub fn sync_source_playlist_with_prune(
    db: &crate::db::Db,
    source_id: &str,
    default_name: &str,
    tracks: &[Track],
    total_scanned: usize,
    skipped_filtered_fetch: usize,
    prune_stale: bool,
) -> AppResult<YouTubeLikedSyncReport> {
    if !tracks.is_empty() {
        crate::db::ensure_tracks(db, tracks)?;
    }

    let source_id = source_id.trim();
    if source_id.is_empty() {
        return Err(AppError::invalid("source_id playlist kosong"));
    }
    let nama: String = default_name.trim().chars().take(80).collect();
    let nama = if nama.is_empty() {
        "YouTube Liked".to_string()
    } else {
        nama
    };

    db.with(|c| {
        let tx = c.unchecked_transaction()?;
        let now = now_ms();

        let existing_pid: Option<i64> = {
            let mut stmt = tx.prepare(
                "SELECT id FROM playlists
                 WHERE source_id = ?1 AND deleted_at IS NULL
                 ORDER BY id ASC LIMIT 1",
            )?;
            let mut rows = stmt.query([source_id])?;
            rows.next()?.map(|r| r.get(0)).transpose()?
        };

        let existing_pid = match existing_pid {
            Some(id) => Some(id),
            None => {
                // Adopsi playlist hasil cloud sync lintas perangkat: di perangkat penerima,
                // kolom lokal `source_id` bernilai NULL meski namanya sudah "YouTube Liked".
                let adopted: Option<i64> = {
                    let mut stmt = tx.prepare(
                        "SELECT p.id FROM playlists p
                         WHERE p.deleted_at IS NULL
                           AND LOWER(TRIM(p.name)) = LOWER(TRIM(?1))
                         ORDER BY (
                             SELECT COUNT(*) FROM playlist_tracks pt
                             WHERE pt.playlist_id = p.id AND pt.deleted_at IS NULL
                         ) DESC, p.id ASC
                         LIMIT 1",
                    )?;
                    let mut rows = stmt.query([&nama])?;
                    rows.next()?.map(|r| r.get(0)).transpose()?
                };
                if let Some(id) = adopted {
                    tx.execute(
                        "UPDATE playlists SET source_id = ?1 WHERE id = ?2",
                        params![source_id, id],
                    )?;
                }
                adopted
            }
        };

        let (pid, created) = match existing_pid {
            Some(id) => (id, false),
            None => {
                let pl_uuid = uuid::Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO playlists
                        (name, created_at, updated_at, uuid, source_id, last_synced_at)
                     VALUES (?1, ?2, ?2, ?3, ?4, ?2)",
                    params![nama, now, pl_uuid, source_id],
                )?;
                (tx.last_insert_rowid(), true)
            }
        };

        let mut existing: std::collections::HashMap<String, Option<i64>> =
            std::collections::HashMap::new();
        {
            let mut stmt = tx.prepare(
                "SELECT video_id, deleted_at FROM playlist_tracks WHERE playlist_id = ?1",
            )?;
            let rows = stmt.query_map([pid], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?))
            })?;
            for row in rows {
                let (vid, del) = row?;
                existing.insert(vid, del);
            }
        }

        // Sembuhkan posisi yang terlanjur bolong / tertahan tombstone sebelum
        // menghitung posisi baru dalam transaksi yang sama.
        compact_positions(&tx, pid)?;

        let mut next_pos: i64 = tx.query_row(
            "SELECT MAX(0, COALESCE(MAX(position), -1) + 1) FROM playlist_tracks
             WHERE playlist_id = ?1",
            [pid],
            |r| r.get(0),
        )?;

        let mut added = 0usize;
        let mut already_present = 0usize;
        let mut skipped_filtered = skipped_filtered_fetch;

        {
            let mut ins = tx.prepare(
                "INSERT INTO playlist_tracks
                    (playlist_id, video_id, position, added_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?4)",
            )?;
            for t in tracks {
                match existing.get(&t.video_id) {
                    Some(None) => {
                        already_present += 1;
                    }
                    Some(Some(_)) => {
                        skipped_filtered += 1;
                    }
                    None => {
                        ins.execute(params![pid, t.video_id, next_pos, now])?;
                        existing.insert(t.video_id.clone(), None);
                        next_pos += 1;
                        added += 1;
                    }
                }
            }
        }

        let mut pruned = 0usize;
        if prune_stale {
            let valid_ids: std::collections::HashSet<&str> =
                tracks.iter().map(|t| t.video_id.as_str()).collect();
            let mut del_stmt = tx.prepare(
                "UPDATE playlist_tracks
                 SET deleted_at = ?1, updated_at = ?1
                 WHERE playlist_id = ?2 AND video_id = ?3 AND deleted_at IS NULL",
            )?;
            for (vid, del_at) in &existing {
                if del_at.is_none() && !valid_ids.contains(vid.as_str()) {
                    let changed = del_stmt.execute(params![now, pid, vid])?;
                    if changed > 0 {
                        pruned += 1;
                    }
                }
            }
            if pruned > 0 {
                compact_positions(&tx, pid)?;
            }
        }

        if !created {
            tx.execute(
                "UPDATE playlists
                 SET last_synced_at = ?1,
                     updated_at = CASE WHEN ?2 THEN ?1 ELSE updated_at END
                 WHERE id = ?3",
                params![now, added > 0 || pruned > 0, pid],
            )?;
        }

        tx.commit()?;
        Ok(YouTubeLikedSyncReport {
            playlist_id: pid,
            total_scanned,
            added,
            already_present,
            skipped_filtered,
            synced_at: now,
        })
    })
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
            duration_ms: Some(200_000),
            cover_key: Track::cover_key_for(id),
        }
    }

    #[test]
    fn restore_track_at_kembali_ke_posisi_semula() {
        let db = Db::open_in_memory().unwrap();
        let p = create(&db, "Urungkan").unwrap();
        for (id, judul) in [("a", "A"), ("b", "B"), ("c", "C"), ("d", "D")] {
            add_track(&db, p.id, &track(id, judul)).unwrap();
        }
        let urut = |db: &Db| -> Vec<String> {
            tracks(db, p.id)
                .unwrap()
                .into_iter()
                .map(|t| t.video_id)
                .collect()
        };
        // Hapus lagu di tengah lalu urungkan: harus kembali ke indeks 1.
        assert!(remove_track(&db, p.id, "b").unwrap());
        assert_eq!(urut(&db), ["a", "c", "d"]);
        restore_track_at(&db, p.id, &track("b", "B"), 1).unwrap();
        assert_eq!(urut(&db), ["a", "b", "c", "d"]);

        // Lagu pertama & terakhir.
        assert!(remove_track(&db, p.id, "a").unwrap());
        restore_track_at(&db, p.id, &track("a", "A"), 0).unwrap();
        assert_eq!(urut(&db), ["a", "b", "c", "d"]);
        assert!(remove_track(&db, p.id, "d").unwrap());
        restore_track_at(&db, p.id, &track("d", "D"), 3).unwrap();
        assert_eq!(urut(&db), ["a", "b", "c", "d"]);

        // Posisi kelewat besar dijepit ke akhir; lagu yang masih hidup tidak digandakan.
        assert!(remove_track(&db, p.id, "c").unwrap());
        restore_track_at(&db, p.id, &track("c", "C"), 99).unwrap();
        assert_eq!(urut(&db), ["a", "b", "d", "c"]);
        restore_track_at(&db, p.id, &track("c", "C"), 0).unwrap();
        assert_eq!(urut(&db), ["c", "a", "b", "d"]);
        assert_eq!(get(&db, p.id).unwrap().track_count, 4);
    }

    #[test]
    fn buat_daftar_ganti_nama_hapus() {
        let db = Db::open_in_memory().unwrap();
        let p = create(&db, "Malam").unwrap();
        assert_eq!(p.name, "Malam");
        assert_eq!(p.track_count, 0);

        let p2 = rename(&db, p.id, "Malam Panjang").unwrap();
        assert_eq!(p2.name, "Malam Panjang");

        assert_eq!(list(&db).unwrap().len(), 1);
        delete(&db, p.id).unwrap();
        assert!(list(&db).unwrap().is_empty());
    }

    #[test]
    fn cover_mode_generative_bolak_balik_dari_db() {
        let db = Db::open_in_memory().unwrap();
        let p = create(&db, "Pola").unwrap();
        assert_eq!(p.cover_mode, "auto");

        update_details(&db, p.id, None, None, Some("generative"), Some(None)).unwrap();
        let lagi = get(&db, p.id).unwrap();
        assert_eq!(lagi.cover_mode, "generative");
        assert!(lagi.cover_path.is_none());

        update_details(
            &db,
            p.id,
            None,
            None,
            Some("custom"),
            Some(Some("p1-x.jpg")),
        )
        .unwrap();
        let custom = get(&db, p.id).unwrap();
        assert_eq!(custom.cover_mode, "custom");
        assert_eq!(custom.cover_path.as_deref(), Some("p1-x.jpg"));
    }

    #[test]
    fn playlist_tidak_ada_menghasilkan_not_found() {
        let db = Db::open_in_memory().unwrap();
        assert!(matches!(get(&db, 999), Err(AppError::NotFound(_))));
        assert!(matches!(delete(&db, 999), Err(AppError::NotFound(_))));
        assert!(matches!(rename(&db, 999, "x"), Err(AppError::NotFound(_))));
        assert!(matches!(
            add_track(&db, 999, &track("a", "A")),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn tambah_lagu_berurutan_dan_tidak_ganda() {
        let db = Db::open_in_memory().unwrap();
        let p = create(&db, "Urut").unwrap();
        add_track(&db, p.id, &track("a", "A")).unwrap();
        add_track(&db, p.id, &track("b", "B")).unwrap();
        add_track(&db, p.id, &track("a", "A")).unwrap(); // duplikat: dilewati

        let list = tracks(&db, p.id).unwrap();
        assert_eq!(
            list.iter().map(|t| t.video_id.as_str()).collect::<Vec<_>>(),
            vec!["a", "b"]
        );
        assert_eq!(get(&db, p.id).unwrap().track_count, 2);
    }

    /// Regresi paling penting di modul ini: setelah hapus di tengah, posisi
    /// harus tetap rapat. Kalau tidak, `(playlist_id, position)` bisa bentrok
    /// dan penambahan lagu berikutnya gagal.
    #[test]
    fn hapus_di_tengah_merapatkan_posisi() {
        let db = Db::open_in_memory().unwrap();
        let p = create(&db, "Rapat").unwrap();
        for id in ["a", "b", "c", "d"] {
            add_track(&db, p.id, &track(id, id)).unwrap();
        }

        assert!(remove_track(&db, p.id, "b").unwrap());
        assert!(!remove_track(&db, p.id, "b").unwrap(), "hapus dua kali");

        let sisa = tracks(&db, p.id).unwrap();
        assert_eq!(
            sisa.iter().map(|t| t.video_id.as_str()).collect::<Vec<_>>(),
            vec!["a", "c", "d"]
        );

        let posisi: Vec<i64> = db
            .with(|c| {
                let mut stmt = c.prepare(
                    "SELECT position FROM playlist_tracks
                     WHERE playlist_id = ?1 AND deleted_at IS NULL ORDER BY position",
                )?;
                let rows = stmt.query_map([p.id], |r| r.get(0))?;
                let mut v = Vec::new();
                for r in rows {
                    v.push(r?);
                }
                Ok(v)
            })
            .unwrap();
        assert_eq!(posisi, vec![0, 1, 2], "posisi harus rapat tanpa lubang");

        // Dan penambahan berikutnya harus tetap berhasil.
        add_track(&db, p.id, &track("e", "E")).unwrap();
        assert_eq!(tracks(&db, p.id).unwrap().len(), 4);
    }

    #[test]
    fn hapus_playlist_membuat_tombstone_dan_hard_delete_menghapus_baris() {
        let db = Db::open_in_memory().unwrap();
        let p = create(&db, "Sementara").unwrap();
        add_track(&db, p.id, &track("a", "A")).unwrap();
        delete(&db, p.id).unwrap();

        assert!(
            list(&db).unwrap().is_empty(),
            "playlist terhapus tidak terlihat"
        );
        assert!(
            matches!(get(&db, p.id), Err(AppError::NotFound(_))),
            "playlist tombstone tidak boleh bisa dibaca"
        );
        // Hapus kedua harus idempoten.
        delete(&db, p.id).unwrap();

        let tombstone: i64 = db
            .with(|c| {
                Ok(c.query_row(
                    "SELECT COUNT(*) FROM playlists WHERE id = ?1 AND deleted_at IS NOT NULL",
                    [p.id],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(tombstone, 1, "baris tombstone harus tetap ada untuk sync");

        assert_eq!(
            hard_delete_by_uuid(&db, &p.uuid.clone().unwrap()).unwrap(),
            1,
            "hard-delete hanya boleh menghapus baris bertombstone"
        );
        let sisa: i64 = db
            .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM playlists", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(sisa, 0, "ON DELETE CASCADE membersihkan playlist_tracks");
    }

    #[test]
    fn hard_delete_tidak_menyentuh_baris_hidup() {
        let db = Db::open_in_memory().unwrap();
        let p = create(&db, "Hidup").unwrap();
        assert_eq!(
            hard_delete_by_uuid(&db, &p.uuid.clone().unwrap()).unwrap(),
            0
        );
        assert_eq!(list(&db).unwrap().len(), 1);
    }

    #[test]
    fn hapus_lagu_soft_delete_lalu_tambah_lagi_mengosongkan_tombstone() {
        let db = Db::open_in_memory().unwrap();
        let p = create(&db, "Tombstone").unwrap();
        add_track(&db, p.id, &track("a", "A")).unwrap();
        add_track(&db, p.id, &track("b", "B")).unwrap();

        assert!(remove_track(&db, p.id, "a").unwrap());
        assert!(
            !remove_track(&db, p.id, "a").unwrap(),
            "hapus kedua bukan error"
        );
        let tombstone: i64 = db
            .with(|c| {
                Ok(c.query_row(
                    "SELECT COUNT(*) FROM playlist_tracks
                     WHERE playlist_id = ?1 AND deleted_at IS NOT NULL",
                    [p.id],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(tombstone, 1, "baris tombstone dipertahankan");

        // Tambah lagi: baris lama harus hidup kembali, bukan INSERT yang gagal.
        add_track(&db, p.id, &track("a", "A")).unwrap();
        let isi = tracks(&db, p.id).unwrap();
        assert_eq!(
            isi.iter().map(|t| t.video_id.as_str()).collect::<Vec<_>>(),
            vec!["b", "a"]
        );
        let baris: i64 = db
            .with(|c| {
                Ok(c.query_row(
                    "SELECT COUNT(*) FROM playlist_tracks WHERE playlist_id = ?1",
                    [p.id],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(baris, 2, "tambah lagi tidak boleh membuat baris ganda");
    }

    #[test]
    fn hard_delete_track_hanya_menghapus_tombstone() {
        let db = Db::open_in_memory().unwrap();
        let p = create(&db, "Hard").unwrap();
        add_track(&db, p.id, &track("a", "A")).unwrap();
        assert!(!hard_delete_track(&db, p.id, "a").unwrap());
        assert_eq!(tracks(&db, p.id).unwrap().len(), 1);

        assert!(remove_track(&db, p.id, "a").unwrap());
        assert!(hard_delete_track(&db, p.id, "a").unwrap());
        let baris: i64 = db
            .with(|c| {
                Ok(c.query_row(
                    "SELECT COUNT(*) FROM playlist_tracks WHERE playlist_id = ?1",
                    [p.id],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(baris, 0);
    }

    #[test]
    fn create_with_uuid_menghidupkan_playlist_tombstone() {
        let db = Db::open_in_memory().unwrap();
        let p = create(&db, "Lama").unwrap();
        let uuid = p.uuid.clone().unwrap();
        delete(&db, p.id).unwrap();
        assert!(list(&db).unwrap().is_empty());

        let hidup = create_with_uuid(&db, "Baru", &uuid, Some("deskripsi")).unwrap();
        assert_eq!(hidup.name, "Baru");
        assert_eq!(list(&db).unwrap().len(), 1);
    }

    #[test]
    fn cover_keys_maksimal_empat_dan_ikut_bergeser() {
        let db = Db::open_in_memory().unwrap();
        let p = create(&db, "Mosaik").unwrap();
        assert!(p.cover_keys.is_empty());

        for id in ["a", "b", "c", "d", "e"] {
            add_track(&db, p.id, &track(id, id)).unwrap();
        }

        let expected = vec!["v:a", "v:b", "v:c", "v:d"];
        assert_eq!(get(&db, p.id).unwrap().cover_keys, expected);
        assert_eq!(list(&db).unwrap()[0].cover_keys, expected);

        // Hapus lagu pertama: posisi merapat dan lagu ke-5 masuk ke slot ke-4.
        assert!(remove_track(&db, p.id, "a").unwrap());
        let shifted = vec!["v:b", "v:c", "v:d", "v:e"];
        assert_eq!(get(&db, p.id).unwrap().cover_keys, shifted);
        assert_eq!(list(&db).unwrap()[0].cover_keys, shifted);
    }

    #[test]
    fn impor_lagu_membuat_playlist_dan_menghitung_dobel() {
        let db = Db::open_in_memory().unwrap();
        let lagu = vec![track("a", "A"), track("b", "B"), track("a", "A")];

        let hasil = impor_lagu(&db, None, "  Dari tautan  ", &lagu).unwrap();
        assert_eq!(hasil.ditambahkan, 2, "yang dobel di daftar sumber dihitung");
        assert_eq!(hasil.dobel, 1);

        let p = get(&db, hasil.playlist_id).unwrap();
        assert_eq!(p.name, "Dari tautan", "nama dirapikan dan dipotong");
        assert_eq!(p.track_count, 2);

        let isi = tracks(&db, hasil.playlist_id).unwrap();
        assert_eq!(
            isi.iter().map(|t| t.video_id.as_str()).collect::<Vec<_>>(),
            vec!["a", "b"]
        );
    }

    #[test]
    fn impor_lagu_menambah_setelah_lagu_lama_tanpa_menggandakan() {
        let db = Db::open_in_memory().unwrap();
        let p = create(&db, "Tujuan").unwrap();
        add_track(&db, p.id, &track("lama", "Lama")).unwrap();

        let hasil = impor_lagu(
            &db,
            Some(p.id),
            "diabaikan",
            &[track("lama", "Lama"), track("baru", "Baru")],
        )
        .unwrap();
        assert_eq!(hasil.playlist_id, p.id);
        assert_eq!(hasil.ditambahkan, 1);
        assert_eq!(hasil.dobel, 1);

        let isi = tracks(&db, p.id).unwrap();
        assert_eq!(
            isi.iter().map(|t| t.video_id.as_str()).collect::<Vec<_>>(),
            vec!["lama", "baru"]
        );
    }

    #[test]
    fn impor_lagu_menolak_playlist_tujuan_yang_tidak_ada() {
        let db = Db::open_in_memory().unwrap();
        let hasil = impor_lagu(&db, Some(999), "x", &[track("a", "A")]);
        assert!(matches!(hasil, Err(AppError::NotFound(_))));
        assert!(
            list(&db).unwrap().is_empty(),
            "tidak boleh ada playlist yatim"
        );
    }

    #[test]
    fn impor_lagu_menolak_daftar_kosong() {
        let db = Db::open_in_memory().unwrap();
        assert!(matches!(
            impor_lagu(&db, None, "x", &[]),
            Err(AppError::Invalid(_))
        ));
    }

    #[test]
    fn sync_source_playlist_idempoten_dan_aman_terhadap_tombstone() {
        let db = Db::open_in_memory().unwrap();
        let lagu_1 = vec![track("a", "Lagu A"), track("b", "Lagu B")];

        let r1 = sync_source_playlist(&db, "youtube:LL", "YouTube Liked", &lagu_1, 3, 1).unwrap();
        assert_eq!(r1.added, 2);
        assert_eq!(r1.already_present, 0);
        assert_eq!(r1.skipped_filtered, 1);

        let pl = get(&db, r1.playlist_id).unwrap();
        assert_eq!(pl.name, "YouTube Liked");
        assert_eq!(pl.track_count, 2);

        // Hapus lagu "a" di lokal (tombstone deleted_at IS NOT NULL).
        assert!(remove_track(&db, pl.id, "a").unwrap());

        // Sync kedua membawa "a" (yang ditombstone), "b" (sudah ada), dan "c" (baru).
        let lagu_2 = vec![
            track("a", "Lagu A"),
            track("b", "Lagu B"),
            track("c", "Lagu C"),
        ];
        let r2 = sync_source_playlist(&db, "youtube:LL", "YouTube Liked", &lagu_2, 4, 1).unwrap();
        assert_eq!(r2.playlist_id, pl.id, "harus memakai playlist yang sama");
        assert_eq!(r2.added, 1, "hanya 'c' yang baru ditambahkan");
        assert_eq!(r2.already_present, 1, "'b' sudah ada");
        assert_eq!(
            r2.skipped_filtered, 2,
            "1 filtered + 1 tombstone 'a' tidak dihidupkan paksa & tidak error PK"
        );

        let isi = tracks(&db, pl.id).unwrap();
        assert_eq!(
            isi.iter().map(|t| t.video_id.as_str()).collect::<Vec<_>>(),
            vec!["b", "c"]
        );
    }

    #[test]
    fn sync_source_playlist_mengadopsi_playlist_cloud_bernama_sama() {
        let db = Db::open_in_memory().unwrap();
        // Simulasikan playlist "YouTube Liked" yang masuk lewat Supabase sync dari
        // perangkat lain: punya `uuid` dan isi lagu, tetapi `source_id` masih NULL.
        let pulled = create_with_uuid(&db, "YouTube Liked", "remote-yt-ll-uuid", None).unwrap();
        assert!(pulled.source_id.is_none());
        add_track(&db, pulled.id, &track("a", "Lagu A")).unwrap();

        let lagu = vec![track("a", "Lagu A"), track("b", "Lagu B")];
        let report = sync_source_playlist(&db, "youtube:LL", "YouTube Liked", &lagu, 2, 0).unwrap();

        assert_eq!(
            report.playlist_id, pulled.id,
            "wajib memakai ulang playlist hasil cloud"
        );
        assert_eq!(report.added, 1);
        assert_eq!(report.already_present, 1);
        assert_eq!(
            list(&db).unwrap().len(),
            1,
            "tidak boleh membuat playlist kedua"
        );

        let adopted = get(&db, pulled.id).unwrap();
        assert_eq!(adopted.source_id.as_deref(), Some("youtube:LL"));
    }

    #[test]
    fn sync_youtube_liked_sembuh_setelah_hapus_di_tengah_dan_sync_ulang() {
        let db = Db::open_in_memory().unwrap();
        let awal = vec![
            track("v1", "Lagu 1"),
            track("v2", "Lagu 2"),
            track("v3", "Lagu 3"),
        ];
        let r1 =
            sync_source_playlist_with_prune(&db, "youtube:LL", "YouTube Liked", &awal, 3, 0, true)
                .unwrap();
        assert_eq!(r1.added, 3);

        // Simulasikan penghapusan di tengah & akhir (seperti BERSIHKAN NON-MUSIK)
        // termasuk kondisi tombstone lama yang masih memegang posisi positif.
        remove_track(&db, r1.playlist_id, "v2").unwrap();
        db.with(|c| {
            c.execute(
                "UPDATE playlist_tracks SET deleted_at = 12345 WHERE playlist_id = ?1 AND video_id = 'v3'",
                [r1.playlist_id],
            )?;
            Ok(())
        })
        .unwrap();

        // Sinkron ulang dengan campuran lagu lama (v1), tombstone (v2/v3), dan lagu baru (v4, v5).
        let ulang = vec![
            track("v1", "Lagu 1"),
            track("v2", "Lagu 2"),
            track("v4", "Lagu 4"),
            track("v5", "Lagu 5"),
        ];
        let r2 =
            sync_source_playlist_with_prune(&db, "youtube:LL", "YouTube Liked", &ulang, 4, 0, true)
                .unwrap();
        assert_eq!(r2.playlist_id, r1.playlist_id);
        assert_eq!(r2.added, 2);
        assert_eq!(r2.already_present, 1);

        let hasil = tracks(&db, r1.playlist_id).unwrap();
        let ids: Vec<&str> = hasil.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, vec!["v1", "v4", "v5"]);
    }
}
