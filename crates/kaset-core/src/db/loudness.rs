//! Cache `loudnessDb` per video (normalisasi volume, v1.3.0 Batch 2).
//!
//! Dipakai saat stream tidak membawa data loudness: berkas offline, atau jalur
//! fallback yt-dlp.

use rusqlite::OptionalExtension;

use super::{now_ms, Db};
use crate::error::AppResult;

/// Simpan loudness. Nilai tak hingga/NaN diabaikan.
pub fn simpan(db: &Db, video_id: &str, loudness_db: f32) -> AppResult<()> {
    if video_id.is_empty() || !loudness_db.is_finite() {
        return Ok(());
    }
    db.with(|c| {
        c.execute(
            "INSERT INTO track_loudness (video_id, loudness_db, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(video_id) DO UPDATE SET
                 loudness_db = excluded.loudness_db,
                 updated_at = excluded.updated_at",
            rusqlite::params![video_id, f64::from(loudness_db), now_ms()],
        )?;
        Ok(())
    })
}

/// Loudness tersimpan, kalau ada.
pub fn ambil(db: &Db, video_id: &str) -> AppResult<Option<f32>> {
    db.with(|c| {
        Ok(c.query_row(
            "SELECT loudness_db FROM track_loudness WHERE video_id = ?1",
            [video_id],
            |r| r.get::<_, f64>(0),
        )
        .optional()?
        .map(|v| v as f32))
    })
}

/// Nilai dari stream bila ada (sekalian di-cache), selain itu dari cache.
/// Kegagalan DB tidak boleh menggagalkan pemutaran, jadi ditelan.
pub fn selesaikan(db: &Db, video_id: &str, dari_stream: Option<f32>) -> Option<f32> {
    match dari_stream.filter(|v| v.is_finite()) {
        Some(v) => {
            if let Err(e) = simpan(db, video_id, v) {
                tracing::warn!(error = %e, "gagal menyimpan loudness");
            }
            Some(v)
        }
        None => ambil(db, video_id).ok().flatten(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simpan_timpa_dan_fallback_cache() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(selesaikan(&db, "a", None), None);
        assert_eq!(selesaikan(&db, "a", Some(2.5)), Some(2.5));
        assert_eq!(selesaikan(&db, "a", None), Some(2.5));
        assert_eq!(selesaikan(&db, "a", Some(f32::NAN)), Some(2.5));
        simpan(&db, "a", -1.25).unwrap();
        assert_eq!(ambil(&db, "a").unwrap(), Some(-1.25));
        assert_eq!(ambil(&db, "b").unwrap(), None);
    }
}
