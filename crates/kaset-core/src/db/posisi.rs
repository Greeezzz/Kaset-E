//! Posisi putar terakhir: lagu + milidetik, supaya sesi berikutnya bisa
//! dilanjutkan dalam keadaan jeda (Desktop & Android).
//!
//! Disimpan sebagai SATU baris `settings` (`"<ms>:<video_id>"`) supaya
//! pasangannya tidak pernah setengah tertulis.

use crate::db::{get_setting, set_setting, Db};
use crate::error::AppResult;

const KUNCI: &str = "player.posisi_terakhir";

/// Sisa sependek ini (atau kurang) dianggap "lagu sudah habis".
pub const MARGIN_AKHIR_MS: u64 = 3_000;

/// Titik lanjut yang aman: kembali ke `0` kalau sudah mepet akhir lagu atau
/// melewati durasi. Durasi `0`/tidak diketahui tidak membatasi apa pun.
pub fn posisi_aman(posisi_ms: u64, durasi_ms: Option<u64>) -> u64 {
    match durasi_ms {
        Some(d) if d > 0 && posisi_ms.saturating_add(MARGIN_AKHIR_MS) > d => 0,
        _ => posisi_ms,
    }
}

/// Catat posisi lagu aktif. `video_id` kosong diabaikan.
pub fn simpan(db: &Db, video_id: &str, posisi_ms: u64) -> AppResult<()> {
    if video_id.trim().is_empty() {
        return Ok(());
    }
    set_setting(db, KUNCI, &format!("{posisi_ms}:{video_id}"))
}

/// `(video_id, posisi_ms)` terakhir, atau `None` bila belum pernah dicatat.
pub fn muat(db: &Db) -> AppResult<Option<(String, u64)>> {
    Ok(get_setting(db, KUNCI)?.and_then(|nilai| {
        let (ms, id) = nilai.split_once(':')?;
        let ms = ms.parse().ok()?;
        (!id.is_empty()).then(|| (id.to_string(), ms))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simpan_lalu_muat() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(muat(&db).unwrap(), None);
        simpan(&db, "abc", 120_000).unwrap();
        assert_eq!(muat(&db).unwrap(), Some(("abc".to_string(), 120_000)));
        // Video id kosong tidak menimpa catatan yang ada.
        simpan(&db, "", 5).unwrap();
        assert_eq!(muat(&db).unwrap(), Some(("abc".to_string(), 120_000)));
    }

    #[test]
    fn posisi_mepet_akhir_atau_lewat_durasi_kembali_ke_nol() {
        let d = Some(200_000);
        assert_eq!(posisi_aman(120_000, d), 120_000);
        assert_eq!(posisi_aman(197_000, d), 197_000);
        assert_eq!(posisi_aman(197_001, d), 0);
        assert_eq!(posisi_aman(250_000, d), 0);
        assert_eq!(posisi_aman(120_000, None), 120_000);
        assert_eq!(posisi_aman(120_000, Some(0)), 120_000);
    }
}
