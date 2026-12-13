//! "Bersihkan Entri Non-Musik" untuk playlist YouTube Liked (v1.3.0 Batch 1, poin #6).
//!
//! Sinkronisasi memfilter video saat ditarik, tetapi entri yang sudah terlanjur
//! masuk (mis. saat filter dimatikan atau aturannya masih longgar) tetap ada di
//! playlist. Modul ini memindai ulang entri tersimpan dengan aturan
//! `import::filter_musik::nilai_tersimpan` dan bisa menghapus yang tertangkap.
//!
//! ## Jaminan keamanan
//!
//! - Hanya playlist dengan `source_id = youtube:LL` yang boleh dipindai atau
//!   dibersihkan. Playlist buatan pengguna tidak pernah tersentuh.
//! - Penghapusan memakai soft-delete (`db::playlist::remove_track`), jadi
//!   tombstone ikut tersinkron antarperangkat dan sinkronisasi YouTube
//!   berikutnya tidak menghidupkannya kembali.
//! - Setiap entri yang dihapus dikembalikan bersama posisi aslinya, sehingga UI
//!   bisa menawarkan URUNGKAN ([`pulihkan`]) yang mengembalikan urutan semula.
//! - `Mati` tidak pernah dipakai di sini: pembersihan adalah permintaan manual,
//!   jadi mode minimal `Seimbang` ([`ModeFilter::atau_seimbang`]).

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::import::filter_musik::{self, AlasanTolak, ModeFilter};
use crate::import::youtube_liked::YOUTUBE_LIKED_SOURCE_ID;
use crate::models::Track;

/// Satu entri yang tertangkap sebagai non-musik.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KandidatNonMusik {
    pub track: Track,
    /// Indeks 0-based di playlist (baris hidup) saat dipindai.
    pub posisi: usize,
    pub alasan: AlasanTolak,
}

/// Hasil pemindaian (pratinjau, tidak mengubah database).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HasilPindai {
    pub playlist_id: i64,
    /// Mode efektif yang dipakai (tidak pernah `Mati`).
    pub mode: ModeFilter,
    /// Jumlah seluruh lagu di playlist saat dipindai.
    pub total: usize,
    pub kandidat: Vec<KandidatNonMusik>,
}

/// Entri yang baru dihapus, lengkap dengan posisi aslinya untuk URUNGKAN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntriDihapus {
    pub track: Track,
    pub posisi: usize,
}

/// Hasil pembersihan. `galat` terisi bila proses berhenti di tengah jalan;
/// entri di `dihapus` tetap valid untuk diurungkan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HasilBersih {
    pub playlist_id: i64,
    pub mode: ModeFilter,
    pub dihapus: Vec<EntriDihapus>,
    pub galat: Option<String>,
}

/// Mode filter yang tersimpan di pengaturan (saklar lama + mode baru).
pub fn mode_tersimpan(db: &Db) -> ModeFilter {
    let aktif = crate::db::get_setting(db, ModeFilter::SETTING_AKTIF)
        .ok()
        .flatten()
        .map(|v| v != "0")
        .unwrap_or(true);
    let mode = crate::db::get_setting(db, ModeFilter::SETTING_MODE)
        .ok()
        .flatten();
    ModeFilter::dari_pengaturan(aktif, mode.as_deref())
}

/// Simpan saklar + mode ke pengaturan. `Mati` hanya mematikan saklar lama dan
/// membiarkan mode terakhir (balanced/strict) supaya menyalakan ulang
/// mengembalikan pilihan sebelumnya.
pub fn simpan_mode(db: &Db, mode: ModeFilter) -> AppResult<()> {
    crate::db::set_setting(
        db,
        ModeFilter::SETTING_AKTIF,
        if mode.aktif() { "1" } else { "0" },
    )?;
    if mode.aktif() {
        crate::db::set_setting(db, ModeFilter::SETTING_MODE, mode.kode())?;
    }
    Ok(())
}

/// Id playlist YouTube Liked lokal (hidup), kalau sudah pernah tersinkron.
pub fn id_playlist_liked(db: &Db) -> AppResult<Option<i64>> {
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT id FROM playlists
             WHERE source_id = ?1 AND deleted_at IS NULL
             ORDER BY id ASC LIMIT 1",
        )?;
        let mut rows = stmt.query([YOUTUBE_LIKED_SOURCE_ID])?;
        Ok(rows.next()?.map(|r| r.get::<_, i64>(0)).transpose()?)
    })
}

fn pastikan_playlist_liked(db: &Db, playlist_id: i64) -> AppResult<()> {
    let sumber: Option<String> = db.with(|c| {
        let mut stmt =
            c.prepare("SELECT source_id FROM playlists WHERE id = ?1 AND deleted_at IS NULL")?;
        let mut rows = stmt.query([playlist_id])?;
        match rows.next()? {
            Some(r) => Ok(r.get::<_, Option<String>>(0)?),
            None => Err(AppError::NotFound(format!(
                "playlist {playlist_id} tidak ada"
            ))),
        }
    })?;
    if sumber.as_deref() == Some(YOUTUBE_LIKED_SOURCE_ID) {
        Ok(())
    } else {
        Err(AppError::invalid(
            "pembersihan hanya untuk playlist YouTube Liked hasil sinkronisasi",
        ))
    }
}

/// Pindai playlist YouTube Liked dan kembalikan entri yang tertangkap.
pub fn pindai(db: &Db, playlist_id: i64, mode: ModeFilter) -> AppResult<HasilPindai> {
    pastikan_playlist_liked(db, playlist_id)?;
    let mode = mode.atau_seimbang();
    let lagu = crate::db::playlist::tracks(db, playlist_id)?;
    let total = lagu.len();
    let kandidat = lagu
        .into_iter()
        .enumerate()
        .filter_map(|(posisi, track)| {
            filter_musik::nilai_track(&track, mode).map(|alasan| KandidatNonMusik {
                track,
                posisi,
                alasan,
            })
        })
        .collect();
    Ok(HasilPindai {
        playlist_id,
        mode,
        total,
        kandidat,
    })
}

/// Pindai ulang lalu hapus (soft-delete) semua entri yang tertangkap.
///
/// Dipindai ulang di sini (bukan memakai daftar lama dari pratinjau) supaya
/// tidak pernah menghapus lagu yang sudah berubah sejak pratinjau dibuat.
pub fn bersihkan(db: &Db, playlist_id: i64, mode: ModeFilter) -> AppResult<HasilBersih> {
    let hasil = pindai(db, playlist_id, mode)?;
    let mut dihapus = Vec::with_capacity(hasil.kandidat.len());
    let mut galat = None;
    for k in hasil.kandidat {
        match crate::db::playlist::remove_track(db, playlist_id, &k.track.video_id) {
            Ok(true) => dihapus.push(EntriDihapus {
                track: k.track,
                posisi: k.posisi,
            }),
            Ok(false) => {}
            Err(e) => {
                galat = Some(e.to_string());
                break;
            }
        }
    }
    Ok(HasilBersih {
        playlist_id,
        mode: hasil.mode,
        dihapus,
        galat,
    })
}

/// Kembalikan entri yang baru dihapus ke posisi aslinya (URUNGKAN).
///
/// Dikembalikan berurutan dari posisi terkecil: setiap sisipan memakai indeks
/// asli di daftar penuh, sehingga urutan akhir identik dengan sebelum dihapus.
pub fn pulihkan(db: &Db, playlist_id: i64, entri: &[EntriDihapus]) -> AppResult<usize> {
    pastikan_playlist_liked(db, playlist_id)?;
    let mut urut: Vec<&EntriDihapus> = entri.iter().collect();
    urut.sort_by_key(|e| e.posisi);
    let mut pulih = 0usize;
    for e in urut {
        crate::db::playlist::restore_track_at(db, playlist_id, &e.track, e.posisi)?;
        pulih += 1;
    }
    Ok(pulih)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::playlist;

    fn lagu(id: &str, judul: &str, detik: u64) -> Track {
        Track {
            video_id: id.to_string(),
            title: judul.to_string(),
            artist: "Artis".to_string(),
            album: None,
            duration_ms: Some(detik * 1000),
            cover_key: Track::cover_key_for(id),
        }
    }

    /// Playlist liked berisi 6 lagu: indeks 1, 3, 4 non-musik (mode Seimbang).
    fn siapkan() -> (Db, i64, Vec<Track>) {
        let db = Db::open_in_memory().unwrap();
        let semua = vec![
            lagu("a", "Lagu Pertama", 200),
            lagu("b", "Bass Reaction to Hit Song", 300),
            lagu("c", "Lagu Ketiga (Official Audio)", 210),
            lagu("d", "Daily Vlog Bandung", 400),
            lagu("e", "Lagu Viral #Shorts", 90),
            lagu("f", "Lagu Keenam", 180),
        ];
        let lap = playlist::sync_source_playlist(
            &db,
            YOUTUBE_LIKED_SOURCE_ID,
            "YouTube Liked",
            &semua,
            semua.len(),
            0,
        )
        .unwrap();
        (db, lap.playlist_id, semua)
    }

    fn ids(db: &Db, pid: i64) -> Vec<String> {
        playlist::tracks(db, pid)
            .unwrap()
            .into_iter()
            .map(|t| t.video_id)
            .collect()
    }

    #[test]
    fn pindai_mendaftar_kandidat_tanpa_mengubah_data() {
        let (db, pid, _) = siapkan();
        let h = pindai(&db, pid, ModeFilter::Seimbang).unwrap();
        assert_eq!(h.total, 6);
        let id: Vec<&str> = h
            .kandidat
            .iter()
            .map(|k| k.track.video_id.as_str())
            .collect();
        assert_eq!(id, vec!["b", "d", "e"]);
        let posisi: Vec<usize> = h.kandidat.iter().map(|k| k.posisi).collect();
        assert_eq!(posisi, vec![1, 3, 4]);
        assert_eq!(
            h.kandidat[0].alasan,
            AlasanTolak::KataKunci("reaction to".into())
        );
        assert_eq!(h.kandidat[2].alasan, AlasanTolak::Shorts);
        // Pratinjau tidak mengubah apa pun.
        assert_eq!(ids(&db, pid).len(), 6);
    }

    #[test]
    fn mode_mati_diperlakukan_seimbang_untuk_aksi_manual() {
        let (db, pid, _) = siapkan();
        let h = pindai(&db, pid, ModeFilter::Mati).unwrap();
        assert_eq!(h.mode, ModeFilter::Seimbang);
        assert_eq!(h.kandidat.len(), 3);
    }

    #[test]
    fn bersihkan_menghapus_hanya_kandidat_dan_bisa_diurungkan() {
        let (db, pid, semua) = siapkan();
        let asli = ids(&db, pid);

        let h = bersihkan(&db, pid, ModeFilter::Seimbang).unwrap();
        assert!(h.galat.is_none());
        let hapus: Vec<&str> = h
            .dihapus
            .iter()
            .map(|e| e.track.video_id.as_str())
            .collect();
        assert_eq!(hapus, vec!["b", "d", "e"]);
        // Lagu sah tetap ada, urutannya terjaga.
        assert_eq!(ids(&db, pid), vec!["a", "c", "f"]);

        // Pemindaian berikutnya bersih.
        assert!(pindai(&db, pid, ModeFilter::Seimbang)
            .unwrap()
            .kandidat
            .is_empty());

        // URUNGKAN mengembalikan isi DAN urutan semula.
        let pulih = pulihkan(&db, pid, &h.dihapus).unwrap();
        assert_eq!(pulih, 3);
        assert_eq!(ids(&db, pid), asli);
        // Data lagu utuh setelah dipulihkan.
        let balik = playlist::tracks(&db, pid).unwrap();
        assert_eq!(balik[1].title, semua[1].title);
        assert_eq!(balik[4].duration_ms, semua[4].duration_ms);
    }

    #[test]
    fn pulihkan_tidak_peduli_urutan_masukan() {
        let (db, pid, _) = siapkan();
        let asli = ids(&db, pid);
        let mut h = bersihkan(&db, pid, ModeFilter::Seimbang).unwrap();
        h.dihapus.reverse();
        pulihkan(&db, pid, &h.dihapus).unwrap();
        assert_eq!(ids(&db, pid), asli);
    }

    #[test]
    fn sinkron_berikutnya_tidak_menghidupkan_entri_yang_dibersihkan() {
        let (db, pid, semua) = siapkan();
        bersihkan(&db, pid, ModeFilter::Seimbang).unwrap();
        // Sinkron ulang dengan daftar yang sama (filter fetch longgar) tidak
        // boleh memunculkan lagi entri yang sudah dibersihkan.
        let lap = playlist::sync_source_playlist(
            &db,
            YOUTUBE_LIKED_SOURCE_ID,
            "YouTube Liked",
            &semua,
            semua.len(),
            0,
        )
        .unwrap();
        assert_eq!(lap.added, 0);
        assert_eq!(ids(&db, pid), vec!["a", "c", "f"]);
    }

    #[test]
    fn menolak_playlist_buatan_pengguna_dan_id_tidak_ada() {
        let db = Db::open_in_memory().unwrap();
        let manual = playlist::create(&db, "Favorit Sendiri").unwrap();
        playlist::add_track(&db, manual.id, &lagu("x", "Daily Vlog", 300)).unwrap();
        assert!(pindai(&db, manual.id, ModeFilter::Seimbang).is_err());
        assert!(bersihkan(&db, manual.id, ModeFilter::Ketat).is_err());
        assert!(pulihkan(&db, manual.id, &[]).is_err());
        assert!(pindai(&db, 9999, ModeFilter::Seimbang).is_err());
        // Isi playlist manual tidak berubah.
        assert_eq!(ids(&db, manual.id), vec!["x"]);
    }

    #[test]
    fn mode_ketat_menangkap_lebih_banyak() {
        let db = Db::open_in_memory().unwrap();
        let semua = vec![
            lagu("a", "Lagu Pertama", 200),
            lagu("b", "Lagu Baru (Teaser)", 200),
            lagu("c", "Lagu Pendek", 50),
        ];
        let lap = playlist::sync_source_playlist(
            &db,
            YOUTUBE_LIKED_SOURCE_ID,
            "YouTube Liked",
            &semua,
            3,
            0,
        )
        .unwrap();
        // Seimbang: hanya durasi < 45 dtk yang jelas salah; "Teaser" butuh data channel.
        let seimbang = pindai(&db, lap.playlist_id, ModeFilter::Seimbang).unwrap();
        assert!(seimbang.kandidat.is_empty());
        let ketat = pindai(&db, lap.playlist_id, ModeFilter::Ketat).unwrap();
        let id: Vec<&str> = ketat
            .kandidat
            .iter()
            .map(|k| k.track.video_id.as_str())
            .collect();
        assert_eq!(id, vec!["b", "c"]);
    }

    #[test]
    fn entri_tanpa_durasi_tidak_pernah_ditandai_karena_durasi() {
        let db = Db::open_in_memory().unwrap();
        let mut t = lagu("a", "Lagu Lama", 200);
        t.duration_ms = None;
        let lap = playlist::sync_source_playlist(
            &db,
            YOUTUBE_LIKED_SOURCE_ID,
            "YouTube Liked",
            &[t],
            1,
            0,
        )
        .unwrap();
        for mode in [ModeFilter::Seimbang, ModeFilter::Ketat] {
            assert!(pindai(&db, lap.playlist_id, mode)
                .unwrap()
                .kandidat
                .is_empty());
        }
    }

    #[test]
    fn pengaturan_mode_bolak_balik() {
        let db = Db::open_in_memory().unwrap();
        // Tanpa pengaturan: default hidup + Seimbang (perilaku v1.2.0).
        assert_eq!(mode_tersimpan(&db), ModeFilter::Seimbang);
        simpan_mode(&db, ModeFilter::Ketat).unwrap();
        assert_eq!(mode_tersimpan(&db), ModeFilter::Ketat);
        // Mati hanya mematikan saklar; mode terakhir diingat.
        simpan_mode(&db, ModeFilter::Mati).unwrap();
        assert_eq!(mode_tersimpan(&db), ModeFilter::Mati);
        crate::db::set_setting(&db, ModeFilter::SETTING_AKTIF, "1").unwrap();
        assert_eq!(mode_tersimpan(&db), ModeFilter::Ketat);
        // Pengaturan v1.2.0 (hanya saklar lama) tetap terbaca.
        let lama = Db::open_in_memory().unwrap();
        crate::db::set_setting(&lama, "yt_liked_music_only", "0").unwrap();
        assert_eq!(mode_tersimpan(&lama), ModeFilter::Mati);
    }

    #[test]
    fn id_playlist_liked_hanya_untuk_sumber_youtube() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(id_playlist_liked(&db).unwrap(), None);
        playlist::create(&db, "Manual").unwrap();
        assert_eq!(id_playlist_liked(&db).unwrap(), None);
        let (db2, pid, _) = siapkan();
        assert_eq!(id_playlist_liked(&db2).unwrap(), Some(pid));
    }
}
