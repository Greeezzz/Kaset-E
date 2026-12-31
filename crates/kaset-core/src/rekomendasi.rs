//! Sinyal rekomendasi lokal: artis yang sering diputar, lagu terkait, dan
//! saran Beranda.
//!
//! Modul ini murni terhadap I/O katalog: database hanya dibaca lewat repository
//! yang sudah ada, katalog dikirim pemanggil. Dengan begitu Desktop dan Android
//! memakai urutan dan aturan yang sama tanpa menyalin heuristik ke Kotlin/GPUI.

use std::collections::{HashMap, HashSet};

use crate::catalog::MusicCatalog;
use crate::db::Db;
use crate::error::AppResult;
use crate::models::Track;

/// Batas riwayat yang dibaca untuk menghitung artis (cukup 120, sama desktop).
const RIWAYAT_DIBACA: usize = 120;
/// Maksimum artis yang dijadikan kueri. Tiga cukup: satu artis menghasilkan
/// beberapa lagu, dan tiap kueri adalah satu request jaringan.
pub const MAKS_ARTIS: usize = 3;

/// Artis yang paling sering muncul di riwayat putar, urut dari tersering.
pub fn artis_sering(db: &Db, batas: usize) -> AppResult<Vec<String>> {
    let hist = crate::db::library::list_history(db, RIWAYAT_DIBACA)?;
    let mut freq: HashMap<String, usize> = HashMap::new();
    for t in &hist {
        let a = t.artist.trim();
        if !a.is_empty() {
            *freq.entry(a.to_string()).or_insert(0) += 1;
        }
    }
    let mut daftar: Vec<(String, usize)> = freq.into_iter().collect();
    // Stabil: jumlah terbanyak dulu, lalu nama, supaya hasil deterministik.
    daftar.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(daftar
        .into_iter()
        .take(batas.clamp(1, MAKS_ARTIS))
        .map(|(a, _)| a)
        .collect())
}

/// Lagu lain dari artis yang sama.
///
/// Kalau lagu tidak dikenal di `tracks`, hasilnya kosong — UI menampilkan
/// keadaan kosong, bukan menebak dari judul.
pub async fn lagu_terkait(
    katalog: &dyn MusicCatalog,
    db: &Db,
    video_id: &str,
    batas: usize,
) -> AppResult<Vec<Track>> {
    let Some(t) = crate::db::tracks::get_track(db, video_id)? else {
        return Ok(Vec::new());
    };
    if t.artist.trim().is_empty() {
        return Ok(Vec::new());
    }
    let hasil = katalog.search(&t.artist).await?;
    Ok(hasil
        .tracks
        .into_iter()
        .filter(|x| x.video_id != video_id)
        .take(batas.clamp(1, 50))
        .collect())
}

/// Saran Beranda dari artis yang sering diputar.
///
/// `kecualikan` dipakai agar lagu yang sudah difavoritkan/ada di pustaka tidak
/// muncul lagi sebagai "saran" — desktop memakai aturan yang sama.
pub async fn saran_home(
    katalog: &dyn MusicCatalog,
    db: &Db,
    kecualikan: &HashSet<String>,
    batas: usize,
) -> AppResult<Vec<Track>> {
    let mut hasil: Vec<Track> = Vec::new();
    let mut sudah: HashSet<String> = HashSet::new();
    for artis in artis_sering(db, MAKS_ARTIS)? {
        if hasil.len() >= batas {
            break;
        }
        let res = match katalog.search(&artis).await {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!(artis = %artis, error = %e, "saran home: pencarian artis gagal");
                continue;
            }
        };
        for t in res.tracks {
            if hasil.len() >= batas {
                break;
            }
            if kecualikan.contains(&t.video_id) || !sudah.insert(t.video_id.clone()) {
                continue;
            }
            hasil.push(t);
        }
    }
    hasil.truncate(batas.clamp(1, 50));
    Ok(hasil)
}

/// Siapkan lagu rekomendasi untuk **Autoplay** ketika playlist/antrean habis
/// (`RepeatMode::Off`).
///
/// Mengambil kandidat dari artis utama `benih` (plus judul bila artis kosong),
/// lalu melengkapi dari artis favorit lokal ([`saran_home`]) jika masih kurang.
/// Seluruh `video_id` di `kecualikan` (termasuk `benih.video_id`) dilewati, dan
/// urutan diacak ringan berdasarkan `benih_acak` supaya tidak monoton.
pub async fn autoplay_berikutnya(
    katalog: &dyn MusicCatalog,
    db: &Db,
    benih: &Track,
    kecualikan: &HashSet<String>,
    batas: usize,
    benih_acak: u64,
) -> AppResult<Vec<Track>> {
    let batas = batas.clamp(1, 25);
    let mut tolak = kecualikan.clone();
    tolak.insert(benih.video_id.clone());

    let mut kandidat: Vec<Track> = Vec::new();
    let mut sudah: HashSet<String> = HashSet::new();

    // 1) Cari berdasarkan artis utama lagu terakhir (atau judul bila artis kosong).
    let artis_utama = crate::db::stats::artis_utama(&benih.artist);
    let kueri = if !artis_utama.is_empty() {
        artis_utama
    } else if !benih.artist.trim().is_empty() {
        benih.artist.trim()
    } else {
        benih.title.trim()
    };

    if !kueri.is_empty() {
        if let Ok(res) = katalog.search(kueri).await {
            for t in res.tracks {
                if tolak.contains(&t.video_id) || !sudah.insert(t.video_id.clone()) {
                    continue;
                }
                kandidat.push(t);
            }
        }
    }

    // 2) Lengkapi dari artis tersering di riwayat bila kandidat masih sedikit.
    if kandidat.len() < batas {
        let mut tolak_saran = tolak;
        tolak_saran.extend(sudah.iter().cloned());
        if let Ok(tambahan) = saran_home(katalog, db, &tolak_saran, batas * 2).await {
            for t in tambahan {
                if sudah.insert(t.video_id.clone()) {
                    kandidat.push(t);
                }
            }
        }
    }

    // Acak deterministik ringan (xorshift64) agar urutan rekomendasi bervariasi.
    if kandidat.len() > 1 {
        let mut s = if benih_acak == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            benih_acak
        };
        for i in (1..kandidat.len()).rev() {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let j = (s as usize) % (i + 1);
            kandidat.swap(i, j);
        }
    }

    kandidat.truncate(batas);
    Ok(kandidat)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::mock::MockCatalog;
    use crate::db::Db;
    use crate::models::Track;

    fn lagu(id: &str, artis: &str) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Lagu {id}"),
            artist: artis.into(),
            album: None,
            duration_ms: Some(200_000),
            cover_key: Track::cover_key_for(id),
        }
    }

    #[test]
    fn artis_sering_urut_dan_abaikan_kosong() {
        let db = Db::open_in_memory().expect("db");
        for (i, artis) in ["A", "B", "A", "", "A", "B"].iter().enumerate() {
            let t = lagu(&format!("v{i}"), artis);
            crate::db::library::record_play(&db, &t).expect("catat");
        }
        let hasil = artis_sering(&db, 3).expect("artis");
        assert_eq!(hasil, vec!["A".to_string(), "B".to_string()]);
    }

    #[test]
    fn artis_sering_dibatasi_ke_tiga() {
        let db = Db::open_in_memory().expect("db");
        for (i, artis) in ["A", "B", "C", "D"].iter().enumerate() {
            crate::db::library::record_play(&db, &lagu(&format!("v{i}"), artis)).expect("catat");
        }
        assert_eq!(artis_sering(&db, 10).expect("artis").len(), MAKS_ARTIS);
    }

    #[tokio::test]
    async fn lagu_terkait_mengecualikan_lagu_aktif() {
        let db = Db::open_in_memory().expect("db");
        let katalog = MockCatalog::default();
        crate::db::tracks::ensure_track(&db, &lagu("mock0000001", "Artis Contoh")).expect("track");

        let hasil = lagu_terkait(&katalog, &db, "mock0000001", 10)
            .await
            .expect("terkait");
        assert!(!hasil.is_empty(), "mock punya artis yang sama");
        assert!(hasil.iter().all(|t| t.video_id != "mock0000001"));
    }

    #[tokio::test]
    async fn lagu_terkait_kosong_untuk_lagu_tak_dikenal() {
        let db = Db::open_in_memory().expect("db");
        let katalog = MockCatalog::default();
        assert!(lagu_terkait(&katalog, &db, "tidak-ada", 10)
            .await
            .expect("terkait")
            .is_empty());
    }

    #[tokio::test]
    async fn saran_home_menghormati_kecualikan() {
        let db = Db::open_in_memory().expect("db");
        crate::db::library::record_play(&db, &lagu("mock0000001", "Artis Contoh")).expect("catat");
        let katalog = MockCatalog::default();
        let kecualikan: HashSet<String> = ["mock0000003".to_string(), "mock0000001".to_string()]
            .into_iter()
            .collect();

        let hasil = saran_home(&katalog, &db, &kecualikan, 10)
            .await
            .expect("saran");
        assert!(hasil.iter().all(|t| t.video_id != "mock0000003"));
        assert!(!hasil.iter().any(|t| t.video_id == "mock0000001"));
        assert!(
            hasil.iter().any(|t| t.video_id == "mock0000002"),
            "lagu yang tidak dikecualikan harus muncul: {hasil:?}"
        );
    }

    #[tokio::test]
    async fn autoplay_berikutnya_kecualikan_benih_dan_antrean() {
        let db = Db::open_in_memory().expect("db");
        let katalog = MockCatalog::default();
        let benih = lagu("mock0000001", "Artis Contoh");
        let kecualikan: HashSet<String> = ["mock0000003".to_string()].into_iter().collect();

        let hasil = autoplay_berikutnya(&katalog, &db, &benih, &kecualikan, 5, 42)
            .await
            .expect("autoplay");
        assert!(!hasil.is_empty());
        assert!(hasil.iter().all(|t| t.video_id != "mock0000001"));
        assert!(hasil.iter().all(|t| t.video_id != "mock0000003"));
    }
}
