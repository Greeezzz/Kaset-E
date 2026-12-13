//! Profil artis (v1.3.0 Batch 1, poin #5).
//!
//! Profil digabung dari dua sumber:
//!
//! 1. **Online** (YouTube Music): nama, foto, deskripsi, lagu populer, album
//!    dan single. Diambil lewat `browse` InnerTube; bila artis tidak punya
//!    halaman kanal (mis. artis yang hanya punya kanal "- Topic") atau
//!    permintaan gagal/lambat, jatuh ke pencarian lagu terstruktur.
//! 2. **Lokal** (SQLite): lagu artis itu di Favorit/Playlist/Unduhan Offline,
//!    plus statistik mendengar (jumlah putaran dan total durasi) dari
//!    `db::stats` — pakai penghitung SESI yang sama dengan layar Statistik,
//!    jadi angkanya tidak pernah bertentangan.
//!
//! Profil selalu bisa dibangun dari data lokal saja, jadi halaman artis tetap
//! berguna saat offline. Seluruh bagian online dibatasi timeout.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use serde_json::Value;

use crate::catalog::MusicCatalog;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::Track;

/// Batas waktu seluruh pengambilan data online untuk satu profil.
pub const TIMEOUT_ONLINE: Duration = Duration::from_secs(12);

const MAKS_LAGU_POPULER: usize = 20;
const MAKS_RILISAN: usize = 24;
const MAKS_DESKRIPSI: usize = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JenisRilisan {
    Album,
    Single,
}

/// Satu album/single dari halaman artis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rilisan {
    pub judul: String,
    pub tahun: Option<String>,
    pub jenis: JenisRilisan,
    /// `browseId` album di YouTube Music (`MPREb_…`); kosong bila tidak ada.
    pub id: String,
    pub gambar_url: Option<String>,
}

/// Data online sebuah artis (belum digabung dengan data lokal).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfilOnline {
    pub nama: String,
    pub channel_id: Option<String>,
    pub deskripsi: Option<String>,
    pub gambar_url: Option<String>,
    /// Teks jumlah pelanggan apa adanya dari YouTube ("1,2 jt pelanggan").
    pub pelanggan: Option<String>,
    pub lagu_populer: Vec<Track>,
    pub rilisan: Vec<Rilisan>,
}

/// Dari mana bagian online profil berasal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SumberProfil {
    /// Halaman artis YouTube Music (lengkap).
    Katalog,
    /// Halaman artis tidak tersedia; lagu populer dari pencarian lagu.
    PencarianLagu,
    /// Online gagal/offline; hanya data lokal.
    HanyaLokal,
}

/// Ringkasan koleksi & kebiasaan mendengar artis ini di perangkat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatLokal {
    /// Lagu artis ini yang tersimpan (favorit ∪ playlist ∪ offline).
    pub lagu_tersimpan: usize,
    pub favorit: usize,
    pub di_playlist: usize,
    pub offline: usize,
    /// Lagu artis ini yang pernah didengar (≥ 1 sesi).
    pub lagu_didengar: usize,
    /// Sesi mendengar ≥ 30 detik (definisi "putaran" layar Statistik).
    pub total_putaran: i64,
    pub total_ms: i64,
}

/// Profil lengkap untuk UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfilArtis {
    pub nama: String,
    pub channel_id: Option<String>,
    pub deskripsi: Option<String>,
    pub gambar_url: Option<String>,
    pub pelanggan: Option<String>,
    pub lagu_populer: Vec<Track>,
    pub rilisan: Vec<Rilisan>,
    /// Lagu artis di koleksi lokal, urut: paling sering diputar dulu.
    pub koleksi_lokal: Vec<Track>,
    pub statistik: StatLokal,
    pub sumber: SumberProfil,
    /// Penjelasan singkat bila bagian online tidak lengkap.
    pub catatan: Option<String>,
}

// ───────────────────────── Nama artis ─────────────────────────

/// Huruf/angka kecil dipisah satu spasi — kunci perbandingan nama.
pub fn normal_nama(s: &str) -> String {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Pecah kolom artis menjadi nama-nama terpisah.
///
/// Aturannya sengaja hati-hati agar nama majemuk ("Simon & Garfunkel") tidak
/// terpotong: " & " hanya dianggap pemisah bila kolom sudah memakai koma
/// ("A, B & C"). "feat." / "ft." / "featuring" / "x" / ";" selalu memisah.
pub fn pecah_artis(mentah: &str) -> Vec<String> {
    let mut s = mentah.trim().to_string();
    for sep in [
        " feat. ",
        " feat ",
        " ft. ",
        " ft ",
        " featuring ",
        " Feat. ",
        " Ft. ",
        " Featuring ",
        " x ",
        " X ",
        ";",
    ] {
        s = s.replace(sep, ",");
    }
    if s.contains(',') {
        s = s.replace(" & ", ",").replace(" and ", ",");
    }
    s.split(',')
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Artis utama untuk membuka profil: bagian pertama dari [`pecah_artis`].
pub fn artis_utama(mentah: &str) -> String {
    pecah_artis(mentah)
        .into_iter()
        .next()
        .unwrap_or_else(|| mentah.trim().to_string())
}

/// Apakah kolom artis sebuah lagu memuat artis `nama`?
///
/// Cocok bila seluruh kolom sama dengan `nama`, atau salah satu bagian hasil
/// [`pecah_artis`] sama (tanpa membedakan huruf/tanda baca).
pub fn artis_cocok(kolom: &str, nama: &str) -> bool {
    let target = normal_nama(nama);
    if target.is_empty() {
        return false;
    }
    if normal_nama(kolom) == target {
        return true;
    }
    pecah_artis(kolom).iter().any(|p| normal_nama(p) == target)
}

/// Inisial untuk avatar pengganti ("Band Senja" → "BS", maksimal 2 huruf).
pub fn inisial(nama: &str) -> String {
    let mut out = String::new();
    for kata in nama
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        if let Some(c) = kata.chars().next() {
            out.extend(c.to_uppercase());
        }
        if out.chars().count() >= 2 {
            break;
        }
    }
    if out.is_empty() {
        "?".to_string()
    } else {
        out
    }
}

/// Pilih hasil pencarian artis yang benar-benar artis yang dimaksud.
///
/// Prioritas: nama sama persis dengan `mentah`, lalu sama dengan artis utama.
/// Tidak ada kecocokan → `None` (lebih baik jatuh ke pencarian lagu daripada
/// membuka artis yang salah).
pub fn pilih_artis_terbaik(kandidat: &[&str], mentah: &str) -> Option<usize> {
    let penuh = normal_nama(mentah);
    let utama = normal_nama(&artis_utama(mentah));
    [penuh, utama]
        .into_iter()
        .filter(|n| !n.is_empty())
        .find_map(|n| kandidat.iter().position(|k| normal_nama(k) == n))
}

/// URL gambar terbesar dari daftar `(lebar, tinggi, url)`.
pub fn pilih_gambar(daftar: &[(u64, u64, String)]) -> Option<String> {
    daftar
        .iter()
        .filter(|(_, _, u)| !u.trim().is_empty())
        .max_by_key(|(w, h, _)| w.saturating_mul(*h))
        .map(|(_, _, u)| u.trim().to_string())
}

/// Potong deskripsi di batas kata dan beri elipsis.
pub fn ringkas_deskripsi(teks: &str) -> Option<String> {
    let t = teks.trim();
    if t.is_empty() {
        return None;
    }
    if t.chars().count() <= MAKS_DESKRIPSI {
        return Some(t.to_string());
    }
    let potong: String = t.chars().take(MAKS_DESKRIPSI).collect();
    let rapi = match potong.rfind(char::is_whitespace) {
        Some(i) if i > MAKS_DESKRIPSI / 2 => potong[..i].trim_end().to_string(),
        _ => potong.trim_end().to_string(),
    };
    Some(format!("{rapi}…"))
}

// ───────────────────────── Parser halaman artis ─────────────────────────

fn teks_runs(v: &Value) -> String {
    if let Some(s) = v.get("simpleText").and_then(Value::as_str) {
        return s.to_string();
    }
    v.get("runs")
        .and_then(Value::as_array)
        .map(|runs| {
            runs.iter()
                .filter_map(|r| r.get("text").and_then(Value::as_str))
                .collect::<String>()
        })
        .unwrap_or_default()
}

fn teks_di(v: &Value, ptr: &str) -> Option<String> {
    v.pointer(ptr)
        .map(teks_runs)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn daftar_gambar(v: &Value) -> Vec<(u64, u64, String)> {
    v.as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|t| {
                    let url = t.get("url").and_then(Value::as_str)?.to_string();
                    let w = t.get("width").and_then(Value::as_u64).unwrap_or(0);
                    let h = t.get("height").and_then(Value::as_u64).unwrap_or(0);
                    Some((w, h, url))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn gambar_dari_renderer(v: &Value) -> Option<String> {
    // Dua bentuk: `…/musicThumbnailRenderer/thumbnail/thumbnails` (header, kartu
    // album lewat `thumbnailRenderer`).
    let th = v
        .pointer("/musicThumbnailRenderer/thumbnail/thumbnails")
        .or_else(|| v.pointer("/thumbnails"))?;
    pilih_gambar(&daftar_gambar(th))
}

fn baris_lagu(item: &Value, nama_artis: &str) -> Option<Track> {
    let r = item.get("musicResponsiveListItemRenderer")?;
    let video_id = r
        .pointer("/playlistItemData/videoId")
        .or_else(|| {
            r.pointer(
                "/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId",
            )
        })
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    let kolom = |i: usize| -> Option<&Value> {
        r.pointer(&format!(
            "/flexColumns/{i}/musicResponsiveListItemFlexColumnRenderer/text"
        ))
    };
    let judul = kolom(0).map(teks_runs).map(|s| s.trim().to_string())?;
    if judul.is_empty() {
        return None;
    }
    // Artis = run yang menautkan ke halaman artis (UC…); tanpa itu pakai nama profil.
    let artis: Vec<String> = kolom(1)
        .and_then(|c| c.get("runs"))
        .and_then(Value::as_array)
        .map(|runs| {
            runs.iter()
                .filter(|run| {
                    run.pointer("/navigationEndpoint/browseEndpoint/browseId")
                        .and_then(Value::as_str)
                        .is_some_and(|id| id.starts_with("UC"))
                })
                .filter_map(|run| run.get("text").and_then(Value::as_str))
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let artis = if artis.is_empty() {
        nama_artis.to_string()
    } else {
        artis.join(", ")
    };
    let album = kolom(3)
        .and_then(|c| c.pointer("/runs/0/text"))
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Some(Track {
        cover_key: Track::cover_key_for(&video_id),
        video_id,
        title: judul,
        artist: artis,
        album,
        duration_ms: None,
    })
}

fn kartu_rilisan(item: &Value, jenis: JenisRilisan) -> Option<Rilisan> {
    let r = item.get("musicTwoRowItemRenderer")?;
    let judul = teks_di(r, "/title")?;
    let id = r
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    // Subjudul bisa "2021", "Album • 2021", atau "Single • 2021": ambil token tahun.
    let subjudul = r.get("subtitle").map(teks_runs).unwrap_or_default();
    let tahun = subjudul
        .split(|c: char| !c.is_ascii_digit())
        .find(|t| t.len() == 4 && (t.starts_with("19") || t.starts_with("20")))
        .map(str::to_string);
    let gambar = r.get("thumbnailRenderer").and_then(gambar_dari_renderer);
    Some(Rilisan {
        judul,
        tahun,
        jenis,
        id,
        gambar_url: gambar,
    })
}

fn jenis_dari_judul_rak(judul: &str) -> Option<JenisRilisan> {
    let l = judul.trim().to_lowercase();
    if l.contains("single") || l == "eps" || l.ends_with(" eps") {
        Some(JenisRilisan::Single)
    } else if l.contains("album") {
        Some(JenisRilisan::Album)
    } else {
        None
    }
}

/// Parse respons `browse` halaman artis YouTube Music (klien `WEB_REMIX`).
///
/// Toleran: setiap bagian opsional. Galat hanya bila bentuknya tidak dikenali
/// sama sekali (tanpa header dan tanpa daftar bagian).
pub fn parse_halaman_artis(json: &str, nama_diminta: &str) -> AppResult<ProfilOnline> {
    let root: Value = serde_json::from_str(json)
        .map_err(|e| AppError::catalog(format!("respons artis bukan JSON: {e}")))?;

    let header = root
        .pointer("/header/musicImmersiveHeaderRenderer")
        .or_else(|| root.pointer("/header/musicVisualHeaderRenderer"))
        .or_else(|| root.pointer("/header/musicHeaderRenderer"));
    let bagian = root
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array);

    if header.is_none() && bagian.is_none() {
        return Err(AppError::catalog("halaman artis tidak dikenali"));
    }

    let mut p = ProfilOnline {
        nama: header
            .and_then(|h| teks_di(h, "/title"))
            .unwrap_or_else(|| nama_diminta.trim().to_string()),
        ..Default::default()
    };

    if let Some(h) = header {
        p.gambar_url = h
            .get("thumbnail")
            .and_then(gambar_dari_renderer)
            .or_else(|| h.get("foregroundThumbnail").and_then(gambar_dari_renderer));
        p.channel_id = h
            .pointer("/subscriptionButton/subscribeButtonRenderer/channelId")
            .and_then(Value::as_str)
            .map(str::to_string);
        p.pelanggan = teks_di(
            h,
            "/subscriptionButton/subscribeButtonRenderer/subscriberCountText",
        );
        p.deskripsi = h
            .get("description")
            .map(teks_runs)
            .and_then(|t| ringkas_deskripsi(&t));
    }

    for b in bagian.map(Vec::as_slice).unwrap_or_default() {
        if let Some(rak) = b.get("musicShelfRenderer") {
            if p.lagu_populer.is_empty() {
                p.lagu_populer = rak
                    .get("contents")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(|it| baris_lagu(it, &p.nama))
                            .take(MAKS_LAGU_POPULER)
                            .collect()
                    })
                    .unwrap_or_default();
            }
        } else if let Some(rak) = b.get("musicCarouselShelfRenderer") {
            let judul = teks_di(rak, "/header/musicCarouselShelfBasicHeaderRenderer/title")
                .unwrap_or_default();
            let Some(jenis) = jenis_dari_judul_rak(&judul) else {
                continue;
            };
            if let Some(items) = rak.get("contents").and_then(Value::as_array) {
                for it in items {
                    if p.rilisan.len() >= MAKS_RILISAN {
                        break;
                    }
                    if let Some(r) = kartu_rilisan(it, jenis) {
                        p.rilisan.push(r);
                    }
                }
            }
        } else if let Some(rak) = b.get("musicDescriptionShelfRenderer") {
            if let Some(d) = rak
                .get("description")
                .map(teks_runs)
                .and_then(|t| ringkas_deskripsi(&t))
            {
                p.deskripsi = Some(d);
            }
        }
    }
    Ok(p)
}

// ───────────────────────── Data lokal ─────────────────────────

/// Kumpulkan koleksi lokal + statistik mendengar untuk satu artis.
pub fn gabung_lokal(db: &Db, nama: &str) -> AppResult<(Vec<Track>, StatLokal)> {
    struct Baris {
        track: Track,
        fav: bool,
        playlist: bool,
        offline: bool,
    }
    let baris: Vec<Baris> = db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT t.video_id, t.title, t.artist, t.album, t.duration_ms,
                    EXISTS(SELECT 1 FROM favorites f
                           WHERE f.video_id = t.video_id AND f.deleted_at IS NULL),
                    EXISTS(SELECT 1 FROM playlist_tracks pt
                           JOIN playlists p ON p.id = pt.playlist_id
                           WHERE pt.video_id = t.video_id
                             AND pt.deleted_at IS NULL AND p.deleted_at IS NULL),
                    EXISTS(SELECT 1 FROM offline_downloads o WHERE o.video_id = t.video_id)
             FROM tracks t",
        )?;
        let rows = stmt.query_map([], |r| {
            let video_id: String = r.get(0)?;
            Ok(Baris {
                track: Track {
                    cover_key: Track::cover_key_for(&video_id),
                    video_id,
                    title: r.get(1)?,
                    artist: r.get(2)?,
                    album: r.get(3)?,
                    duration_ms: r.get::<_, Option<i64>>(4)?.map(|d| d.max(0) as u64),
                },
                fav: r.get(5)?,
                playlist: r.get(6)?,
                offline: r.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            let b = r?;
            if (b.fav || b.playlist || b.offline) && artis_cocok(&b.track.artist, nama) {
                out.push(b);
            }
        }
        Ok(out)
    })?;

    let mut stat = StatLokal {
        lagu_tersimpan: baris.len(),
        favorit: baris.iter().filter(|b| b.fav).count(),
        di_playlist: baris.iter().filter(|b| b.playlist).count(),
        offline: baris.iter().filter(|b| b.offline).count(),
        ..Default::default()
    };

    // Statistik mendengar: pakai penghitung sesi yang sama dengan layar Statistik.
    let sekarang = crate::db::listen::sekarang_ms_terpercaya(db);
    let statistik = crate::db::stats::hitung(
        db,
        crate::db::stats::Rentang::Semua,
        0,
        sekarang,
        usize::MAX,
    )?;
    let mut putar: HashMap<String, (i64, i64)> = HashMap::new();
    for l in &statistik.lagu_teratas {
        if artis_cocok(&l.artis, nama) {
            stat.lagu_didengar += 1;
            stat.total_putaran += l.putaran;
            stat.total_ms += l.total_ms;
            putar.insert(l.video_id.clone(), (l.putaran, l.total_ms));
        }
    }

    let mut lagu: Vec<Track> = baris.into_iter().map(|b| b.track).collect();
    lagu.sort_by(|a, b| {
        let pa = putar.get(&a.video_id).copied().unwrap_or((0, 0));
        let pb = putar.get(&b.video_id).copied().unwrap_or((0, 0));
        pb.cmp(&pa)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    Ok((lagu, stat))
}

/// Simpan lagu hasil online ke `tracks` TANPA menimpa metadata yang sudah ada.
///
/// Halaman artis tidak membawa durasi; `ensure_tracks` biasa akan menimpa
/// durasi lagu yang sudah dikenal (mis. favorit) dengan NULL. Di sini baris
/// yang sudah ada dibiarkan, hanya lagu baru yang ditambahkan.
pub fn simpan_lagu_online(db: &Db, lagu: &[Track]) -> AppResult<()> {
    if lagu.is_empty() {
        return Ok(());
    }
    db.with(|c| {
        let tx = c.unchecked_transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO tracks
                   (video_id, title, artist, album, duration_ms, thumbnail, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6)",
            )?;
            let sekarang = crate::db::now_ms();
            for t in lagu {
                stmt.execute(rusqlite::params![
                    t.video_id,
                    t.title,
                    t.artist,
                    t.album,
                    t.duration_ms.map(|d| d as i64),
                    sekarang,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    })
}

// ───────────────────────── Penggabung ─────────────────────────

fn dari_pencarian(nama: &str, tracks: Vec<Track>) -> ProfilOnline {
    let mut sudah = HashSet::new();
    let lagu_populer = tracks
        .into_iter()
        .filter(|t| artis_cocok(&t.artist, nama))
        .filter(|t| sudah.insert(t.video_id.clone()))
        .take(MAKS_LAGU_POPULER)
        .collect();
    ProfilOnline {
        nama: nama.to_string(),
        lagu_populer,
        ..Default::default()
    }
}

impl ProfilArtis {
    /// Profil yang hanya berisi data lokal (belum/tanpa data online).
    pub fn hanya_lokal(
        nama: &str,
        koleksi_lokal: Vec<Track>,
        statistik: StatLokal,
        catatan: Option<String>,
    ) -> Self {
        Self {
            nama: nama.to_string(),
            channel_id: None,
            deskripsi: None,
            gambar_url: None,
            pelanggan: None,
            lagu_populer: Vec::new(),
            rilisan: Vec::new(),
            koleksi_lokal,
            statistik,
            sumber: SumberProfil::HanyaLokal,
            catatan,
        }
    }
}

/// Bangun profil lengkap: data lokal selalu ada, bagian online dibatasi
/// `timeout` dan jatuh ke pencarian lagu lalu ke "hanya lokal".
pub async fn muat_profil_artis(
    catalog: &dyn MusicCatalog,
    db: &Db,
    mentah: &str,
    timeout: Duration,
) -> AppResult<ProfilArtis> {
    muat_profil_artis_bertahap(catalog, db, mentah, timeout, |_| {}).await
}

/// Seperti [`muat_profil_artis`], tetapi memanggil `sebagian` SEGERA setelah
/// data lokal siap (profil `HanyaLokal`) — UI bisa menampilkan koleksi dan
/// statistik lokal tanpa menunggu jaringan. Hasil akhir tetap dikembalikan.
pub async fn muat_profil_artis_bertahap(
    catalog: &dyn MusicCatalog,
    db: &Db,
    mentah: &str,
    timeout: Duration,
    mut sebagian: impl FnMut(ProfilArtis),
) -> AppResult<ProfilArtis> {
    let nama = artis_utama(mentah);
    if normal_nama(&nama).is_empty() {
        return Err(AppError::invalid("nama artis kosong"));
    }

    let (koleksi_lokal, statistik) = gabung_lokal(db, &nama).unwrap_or_else(|e| {
        tracing::warn!(artis = %nama, error = %e, "data lokal artis gagal dibaca");
        (Vec::new(), StatLokal::default())
    });
    sebagian(ProfilArtis::hanya_lokal(
        &nama,
        koleksi_lokal.clone(),
        statistik.clone(),
        None,
    ));

    // Satu anggaran waktu untuk seluruh bagian online: halaman artis mendapat
    // sebagian besar, sisanya (atau seluruh sisa bila gagal cepat) untuk pencarian.
    let batas = std::time::Instant::now() + timeout;
    let jatah_halaman = timeout.mul_f32(0.6);

    let mut catatan = None;
    let katalog = tokio::time::timeout(jatah_halaman, catalog.profil_artis_online(&nama)).await;
    let (online, sumber) = match katalog {
        Ok(Ok(p)) => (p, SumberProfil::Katalog),
        hasil => {
            let alasan = match hasil {
                Ok(Err(e)) => e.to_string(),
                _ => "waktu tunggu habis".to_string(),
            };
            tracing::info!(artis = %nama, alasan = %alasan, "halaman artis tidak tersedia, pakai pencarian");
            let sisa = batas.saturating_duration_since(std::time::Instant::now());
            let cari = tokio::time::timeout(sisa, catalog.search(&nama)).await;
            match cari {
                Ok(Ok(res)) => {
                    let p = dari_pencarian(&nama, res.tracks);
                    if p.lagu_populer.is_empty() {
                        catatan = Some(format!("Tidak ada lagu online ditemukan ({alasan})."));
                        (p, SumberProfil::HanyaLokal)
                    } else {
                        catatan = Some(
                            "Halaman artis resmi tidak tersedia; menampilkan hasil pencarian lagu."
                                .to_string(),
                        );
                        (p, SumberProfil::PencarianLagu)
                    }
                }
                _ => {
                    catatan = Some(format!(
                        "Tidak bisa memuat data online ({alasan}). Menampilkan koleksi lokal."
                    ));
                    (dari_pencarian(&nama, Vec::new()), SumberProfil::HanyaLokal)
                }
            }
        }
    };

    // Lagu online harus ada di `tracks` supaya bisa diputar/difavoritkan/ditambah
    // ke playlist (FK). Gagal menyimpan tidak membatalkan profil.
    if let Err(e) = simpan_lagu_online(db, &online.lagu_populer) {
        tracing::warn!(artis = %nama, error = %e, "gagal menyimpan lagu populer artis");
    }

    Ok(ProfilArtis {
        nama: if online.nama.trim().is_empty() {
            nama
        } else {
            online.nama
        },
        channel_id: online.channel_id,
        deskripsi: online.deskripsi,
        gambar_url: online.gambar_url,
        pelanggan: online.pelanggan,
        lagu_populer: online.lagu_populer,
        rilisan: online.rilisan,
        koleksi_lokal,
        statistik,
        sumber,
        catatan,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::offline::{simpan_unduhan_offline, UnduhanBaru};
    use crate::models::SearchResults;
    use async_trait::async_trait;

    fn lagu(id: &str, judul: &str, artis: &str) -> Track {
        Track {
            video_id: id.to_string(),
            title: judul.to_string(),
            artist: artis.to_string(),
            album: None,
            duration_ms: Some(200_000),
            cover_key: Track::cover_key_for(id),
        }
    }

    // ── nama artis ──

    #[test]
    fn pecah_artis_hati_hati_dengan_nama_majemuk() {
        assert_eq!(pecah_artis("Simon & Garfunkel"), vec!["Simon & Garfunkel"]);
        assert_eq!(pecah_artis("A, B & C"), vec!["A", "B", "C"]);
        assert_eq!(
            pecah_artis("Hindia feat. Lomba Sihir"),
            vec!["Hindia", "Lomba Sihir"]
        );
        assert_eq!(pecah_artis("A x B"), vec!["A", "B"]);
        assert_eq!(pecah_artis("  "), Vec::<String>::new());
        assert_eq!(artis_utama("A, B & C"), "A");
        assert_eq!(artis_utama("Simon & Garfunkel"), "Simon & Garfunkel");
        assert_eq!(artis_utama(" Tulus "), "Tulus");
    }

    #[test]
    fn artis_cocok_tanpa_peduli_huruf_dan_tanda_baca() {
        assert!(artis_cocok("Tulus", "tulus"));
        assert!(artis_cocok("Hindia, Lomba Sihir", "Lomba Sihir"));
        assert!(artis_cocok("Simon & Garfunkel", "Simon & Garfunkel"));
        assert!(!artis_cocok("Simon & Garfunkel", "Simon"));
        assert!(artis_cocok("Guns N' Roses", "guns n roses"));
        assert!(!artis_cocok("Tulus", "Tulus Rusydi"));
        assert!(!artis_cocok("Tulus", ""));
        assert!(!artis_cocok("", "Tulus"));
    }

    #[test]
    fn pilih_artis_terbaik_tidak_menebak() {
        let k = ["Tulus Rusydi", "Tulus", "Tulus Band"];
        assert_eq!(pilih_artis_terbaik(&k, "Tulus"), Some(1));
        assert_eq!(pilih_artis_terbaik(&k, "tulus, Raisa"), Some(1));
        assert_eq!(pilih_artis_terbaik(&k, "Raisa"), None);
        assert_eq!(pilih_artis_terbaik(&[], "Tulus"), None);
        // Nama penuh didahulukan atas artis utama.
        let k2 = ["Simon", "Simon & Garfunkel"];
        assert_eq!(pilih_artis_terbaik(&k2, "Simon & Garfunkel"), Some(1));
    }

    #[test]
    fn inisial_dan_gambar_dan_deskripsi() {
        assert_eq!(inisial("Band Senja"), "BS");
        assert_eq!(inisial("tulus"), "T");
        assert_eq!(inisial("The Rolling Stones"), "TR");
        assert_eq!(inisial("  "), "?");
        assert_eq!(inisial("!!"), "?");

        let gambar = vec![
            (60, 60, "https://x/kecil".to_string()),
            (544, 544, " https://x/besar ".to_string()),
            (0, 0, String::new()),
        ];
        assert_eq!(pilih_gambar(&gambar).as_deref(), Some("https://x/besar"));
        assert_eq!(pilih_gambar(&[]), None);

        assert_eq!(ringkas_deskripsi("  "), None);
        assert_eq!(ringkas_deskripsi(" Singkat ").as_deref(), Some("Singkat"));
        let panjang = "kata ".repeat(300);
        let r = ringkas_deskripsi(&panjang).unwrap();
        assert!(r.ends_with('…'));
        assert!(r.chars().count() <= MAKS_DESKRIPSI + 1);
        assert!(!r.contains("kat…"), "tidak memotong di tengah kata");
    }

    // ── parser halaman artis ──

    fn fixture() -> String {
        serde_json::json!({
            "header": { "musicImmersiveHeaderRenderer": {
                "title": { "runs": [{ "text": "Tulus" }] },
                "description": { "runs": [{ "text": "Penyanyi dari Bandung." }] },
                "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                    { "url": "https://img/kecil", "width": 100, "height": 100 },
                    { "url": "https://img/besar", "width": 800, "height": 800 }
                ]}}},
                "subscriptionButton": { "subscribeButtonRenderer": {
                    "channelId": "UCabc123",
                    "subscriberCountText": { "runs": [{ "text": "1,2 jt pelanggan" }] }
                }}
            }},
            "contents": { "singleColumnBrowseResultsRenderer": { "tabs": [{ "tabRenderer": {
                "content": { "sectionListRenderer": { "contents": [
                    { "musicShelfRenderer": {
                        "title": { "runs": [{ "text": "Songs" }] },
                        "contents": [
                            { "musicResponsiveListItemRenderer": {
                                "playlistItemData": { "videoId": "vid1" },
                                "flexColumns": [
                                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Monokrom" }] }}},
                                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [
                                        { "text": "Tulus", "navigationEndpoint": { "browseEndpoint": { "browseId": "UCabc123" }}},
                                        { "text": " & " },
                                        { "text": "Raisa", "navigationEndpoint": { "browseEndpoint": { "browseId": "UCraisa" }}}
                                    ]}}},
                                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "50 jt putaran" }] }}},
                                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Monokrom" }] }}}
                                ]
                            }},
                            { "musicResponsiveListItemRenderer": {
                                "overlay": { "musicItemThumbnailOverlayRenderer": { "content": { "musicPlayButtonRenderer": {
                                    "playNavigationEndpoint": { "watchEndpoint": { "videoId": "vid2" }}}}}},
                                "flexColumns": [
                                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Hati-Hati di Jalan" }] }}}
                                ]
                            }},
                            { "musicResponsiveListItemRenderer": {
                                "flexColumns": [
                                    { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Tanpa Id" }] }}}
                                ]
                            }}
                        ]
                    }},
                    { "musicCarouselShelfRenderer": {
                        "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": { "runs": [{ "text": "Albums" }] }}},
                        "contents": [
                            { "musicTwoRowItemRenderer": {
                                "title": { "runs": [{ "text": "Manusia" }] },
                                "subtitle": { "runs": [{ "text": "Album" }, { "text": " • " }, { "text": "2022" }] },
                                "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_manusia" }},
                                "thumbnailRenderer": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                                    { "url": "https://img/album", "width": 226, "height": 226 }
                                ]}}}
                            }}
                        ]
                    }},
                    { "musicCarouselShelfRenderer": {
                        "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": { "runs": [{ "text": "Singles & EPs" }] }}},
                        "contents": [
                            { "musicTwoRowItemRenderer": {
                                "title": { "runs": [{ "text": "Interaksi" }] },
                                "subtitle": { "runs": [{ "text": "Single" }, { "text": " • " }, { "text": "2020" }] },
                                "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_interaksi" }}
                            }}
                        ]
                    }},
                    { "musicCarouselShelfRenderer": {
                        "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": { "runs": [{ "text": "Fans might also like" }] }}},
                        "contents": [
                            { "musicTwoRowItemRenderer": { "title": { "runs": [{ "text": "Raisa" }] }}}
                        ]
                    }},
                    { "musicDescriptionShelfRenderer": {
                        "description": { "runs": [{ "text": "Tulus Rusdi, penyanyi dan penulis lagu asal Bandung." }] }
                    }}
                ]}}
            }}]}}
        })
        .to_string()
    }

    #[test]
    fn parse_halaman_artis_memetakan_semua_bagian() {
        let p = parse_halaman_artis(&fixture(), "Tulus").unwrap();
        assert_eq!(p.nama, "Tulus");
        assert_eq!(p.channel_id.as_deref(), Some("UCabc123"));
        assert_eq!(p.pelanggan.as_deref(), Some("1,2 jt pelanggan"));
        assert_eq!(p.gambar_url.as_deref(), Some("https://img/besar"));
        // Deskripsi dari rak deskripsi menggantikan deskripsi header.
        assert_eq!(
            p.deskripsi.as_deref(),
            Some("Tulus Rusdi, penyanyi dan penulis lagu asal Bandung.")
        );

        // Lagu tanpa videoId dibuang; id bisa dari overlay.
        assert_eq!(p.lagu_populer.len(), 2);
        assert_eq!(p.lagu_populer[0].video_id, "vid1");
        assert_eq!(p.lagu_populer[0].title, "Monokrom");
        assert_eq!(p.lagu_populer[0].artist, "Tulus, Raisa");
        assert_eq!(p.lagu_populer[0].album.as_deref(), Some("Monokrom"));
        assert_eq!(p.lagu_populer[0].cover_key, "v:vid1");
        assert_eq!(p.lagu_populer[1].video_id, "vid2");
        assert_eq!(
            p.lagu_populer[1].artist, "Tulus",
            "tanpa tautan artis → nama profil"
        );

        // Album & single; rak lain diabaikan.
        assert_eq!(p.rilisan.len(), 2);
        assert_eq!(p.rilisan[0].judul, "Manusia");
        assert_eq!(p.rilisan[0].jenis, JenisRilisan::Album);
        assert_eq!(p.rilisan[0].tahun.as_deref(), Some("2022"));
        assert_eq!(p.rilisan[0].id, "MPREb_manusia");
        assert_eq!(
            p.rilisan[0].gambar_url.as_deref(),
            Some("https://img/album")
        );
        assert_eq!(p.rilisan[1].judul, "Interaksi");
        assert_eq!(p.rilisan[1].jenis, JenisRilisan::Single);
        assert_eq!(p.rilisan[1].tahun.as_deref(), Some("2020"));
        assert_eq!(p.rilisan[1].gambar_url, None);
    }

    #[test]
    fn parse_halaman_artis_header_visual_dan_bagian_kosong() {
        let json = serde_json::json!({
            "header": { "musicVisualHeaderRenderer": {
                "title": { "runs": [{ "text": "Artis Kecil" }] },
                "foregroundThumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                    { "url": "https://img/fg", "width": 400, "height": 400 }
                ]}}}
            }}
        })
        .to_string();
        let p = parse_halaman_artis(&json, "Artis Kecil").unwrap();
        assert_eq!(p.nama, "Artis Kecil");
        assert_eq!(p.gambar_url.as_deref(), Some("https://img/fg"));
        assert!(p.lagu_populer.is_empty() && p.rilisan.is_empty());
        assert_eq!(p.deskripsi, None);
    }

    #[test]
    fn parse_halaman_artis_menolak_bentuk_asing_dan_json_rusak() {
        assert!(parse_halaman_artis("{}", "X").is_err());
        assert!(parse_halaman_artis("bukan json", "X").is_err());
        assert!(parse_halaman_artis(r#"{"error":{"code":404}}"#, "X").is_err());
    }

    #[test]
    fn parse_halaman_artis_membatasi_jumlah() {
        let kartu = |i: usize| {
            serde_json::json!({ "musicTwoRowItemRenderer": {
                "title": { "runs": [{ "text": format!("Album {i}") }] },
                "subtitle": { "runs": [{ "text": "2020" }] }
            }})
        };
        let json = serde_json::json!({
            "header": { "musicImmersiveHeaderRenderer": { "title": { "runs": [{ "text": "A" }] }}},
            "contents": { "singleColumnBrowseResultsRenderer": { "tabs": [{ "tabRenderer": { "content": {
                "sectionListRenderer": { "contents": [{ "musicCarouselShelfRenderer": {
                    "header": { "musicCarouselShelfBasicHeaderRenderer": { "title": { "runs": [{ "text": "Albums" }] }}},
                    "contents": (0..60).map(kartu).collect::<Vec<_>>()
                }}]}
            }}}]}}
        })
        .to_string();
        let p = parse_halaman_artis(&json, "A").unwrap();
        assert_eq!(p.rilisan.len(), MAKS_RILISAN);
    }

    // ── data lokal ──

    fn siapkan_lokal() -> Db {
        let db = Db::open_in_memory().unwrap();
        let tulus = [
            lagu("t1", "Monokrom", "Tulus"),
            lagu("t2", "Sepatu", "Tulus"),
            lagu("t3", "Pamit", "Tulus"),
            lagu("t4", "Duet", "Raisa, Tulus"),
            lagu("t5", "Tidak Disimpan", "Tulus"),
        ];
        let lain = lagu("r1", "Kali Kedua", "Raisa");
        let mirip = lagu("m1", "Mirip Nama", "Tulus Band");
        crate::db::ensure_tracks(&db, &tulus).unwrap();
        crate::db::ensure_tracks(&db, &[lain.clone(), mirip.clone()]).unwrap();

        crate::db::library::add_favorite(&db, &tulus[0]).unwrap();
        crate::db::library::add_favorite(&db, &lain).unwrap();
        let pl = crate::db::playlist::create(&db, "Santai").unwrap();
        crate::db::playlist::add_track(&db, pl.id, &tulus[1]).unwrap();
        crate::db::playlist::add_track(&db, pl.id, &tulus[3]).unwrap();
        crate::db::playlist::add_track(&db, pl.id, &mirip).unwrap();
        simpan_unduhan_offline(
            &db,
            &UnduhanBaru {
                video_id: "t3",
                title: "Pamit",
                artist: "Tulus",
                album: "",
                duration_secs: 200,
                cover_url: "",
                file_name: "t3.m4a",
                mime_type: "audio/mp4",
                file_size_bytes: 1000,
            },
        )
        .unwrap();
        db
    }

    fn dengar(db: &Db, id: &str, detik: i64) {
        let mulai = crate::db::now_ms() - 3_600_000;
        let mut t = mulai;
        let mut sisa = detik * 1000;
        while sisa > 0 {
            let d = sisa.min(5_000);
            crate::db::listen::catat_delta(db, id, d, t).unwrap();
            t += 5_000;
            sisa -= d;
        }
    }

    #[test]
    fn gabung_lokal_hanya_lagu_tersimpan_milik_artis() {
        let db = siapkan_lokal();
        let (lagu, stat) = gabung_lokal(&db, "Tulus").unwrap();
        let id: HashSet<&str> = lagu.iter().map(|t| t.video_id.as_str()).collect();
        // t5 tidak disimpan di mana pun; "Tulus Band" dan Raisa bukan Tulus.
        assert_eq!(id, HashSet::from(["t1", "t2", "t3", "t4"]));
        assert_eq!(stat.lagu_tersimpan, 4);
        assert_eq!(stat.favorit, 1);
        assert_eq!(stat.di_playlist, 2);
        assert_eq!(stat.offline, 1);
        assert_eq!(stat.total_putaran, 0);
        assert_eq!(stat.lagu_didengar, 0);
    }

    #[test]
    fn gabung_lokal_menghitung_putaran_dengan_sesi_dan_mengurutkan() {
        let db = siapkan_lokal();
        dengar(&db, "t2", 120); // satu sesi 2 menit → 1 putaran
        dengar(&db, "t4", 40); // satu sesi 40 dtk → 1 putaran
        dengar(&db, "t1", 10); // 10 dtk → bukan putaran, tapi waktu terhitung
        dengar(&db, "r1", 300); // artis lain, tidak ikut
        let (lagu, stat) = gabung_lokal(&db, "Tulus").unwrap();
        assert_eq!(stat.lagu_didengar, 3);
        assert_eq!(
            stat.total_putaran, 2,
            "satu sesi = satu putaran, bukan jumlah baris"
        );
        assert_eq!(stat.total_ms, 170_000);
        // Urutan: paling sering/lama diputar dulu, sisanya alfabetis.
        let urut: Vec<&str> = lagu.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(urut, vec!["t2", "t4", "t1", "t3"]);
    }

    #[test]
    fn gabung_lokal_mengabaikan_tombstone() {
        let db = siapkan_lokal();
        crate::db::library::remove_favorite(&db, "t1").unwrap();
        let (lagu, stat) = gabung_lokal(&db, "Tulus").unwrap();
        assert_eq!(stat.favorit, 0);
        assert!(!lagu.iter().any(|t| t.video_id == "t1"));
    }

    // ── penggabung dengan katalog palsu ──

    #[derive(Clone, Copy)]
    enum Perilaku {
        Katalog,
        KatalogGagalCariOk,
        Lambat,
        SemuaGagal,
    }

    struct KatalogPalsu(Perilaku);

    #[async_trait]
    impl MusicCatalog for KatalogPalsu {
        async fn search(&self, _q: &str) -> AppResult<SearchResults> {
            match self.0 {
                Perilaku::KatalogGagalCariOk => Ok(SearchResults {
                    tracks: vec![
                        lagu("s1", "Hasil Cari", "Tulus"),
                        lagu("s2", "Bukan Dia", "Orang Lain"),
                        lagu("s1", "Hasil Cari (dobel)", "Tulus"),
                    ],
                    ..Default::default()
                }),
                Perilaku::Lambat => {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    Ok(SearchResults::default())
                }
                _ => Err(AppError::catalog("offline")),
            }
        }
        async fn suggestions(&self, _q: &str) -> AppResult<Vec<String>> {
            Ok(Vec::new())
        }
        async fn track(&self, _id: &str) -> AppResult<Track> {
            Err(AppError::invalid("tidak dipakai"))
        }
        async fn profil_artis_online(&self, nama: &str) -> AppResult<ProfilOnline> {
            match self.0 {
                Perilaku::Katalog => Ok(ProfilOnline {
                    nama: nama.to_string(),
                    lagu_populer: vec![lagu("p1", "Populer", nama)],
                    ..Default::default()
                }),
                Perilaku::Lambat => {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    Ok(ProfilOnline::default())
                }
                _ => Err(AppError::catalog("tidak ada halaman artis")),
            }
        }
    }

    #[tokio::test]
    async fn muat_profil_memakai_halaman_katalog_bila_ada() {
        let db = siapkan_lokal();
        let p = muat_profil_artis(
            &KatalogPalsu(Perilaku::Katalog),
            &db,
            "Tulus, Raisa",
            TIMEOUT_ONLINE,
        )
        .await
        .unwrap();
        assert_eq!(p.sumber, SumberProfil::Katalog);
        assert_eq!(p.nama, "Tulus", "memakai artis utama");
        assert_eq!(p.lagu_populer.len(), 1);
        assert_eq!(p.koleksi_lokal.len(), 4);
        assert!(p.catatan.is_none());
    }

    #[tokio::test]
    async fn muat_profil_jatuh_ke_pencarian_lagu() {
        let db = siapkan_lokal();
        let p = muat_profil_artis(
            &KatalogPalsu(Perilaku::KatalogGagalCariOk),
            &db,
            "Tulus",
            TIMEOUT_ONLINE,
        )
        .await
        .unwrap();
        assert_eq!(p.sumber, SumberProfil::PencarianLagu);
        let id: Vec<&str> = p.lagu_populer.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(id, vec!["s1"], "hanya lagu artis ini, tanpa duplikat");
        assert!(p.catatan.is_some());
        assert_eq!(p.koleksi_lokal.len(), 4);
    }

    #[tokio::test]
    async fn muat_profil_timeout_dan_offline_tetap_menampilkan_lokal() {
        let db = siapkan_lokal();
        let t0 = std::time::Instant::now();
        let p = muat_profil_artis(
            &KatalogPalsu(Perilaku::Lambat),
            &db,
            "Tulus",
            Duration::from_millis(60),
        )
        .await
        .unwrap();
        assert!(
            t0.elapsed() < Duration::from_millis(400),
            "timeout harus memotong"
        );
        assert_eq!(p.sumber, SumberProfil::HanyaLokal);
        assert_eq!(p.koleksi_lokal.len(), 4);
        assert!(p.catatan.as_deref().unwrap().contains("lokal"));

        let p = muat_profil_artis(
            &KatalogPalsu(Perilaku::SemuaGagal),
            &db,
            "Tulus",
            TIMEOUT_ONLINE,
        )
        .await
        .unwrap();
        assert_eq!(p.sumber, SumberProfil::HanyaLokal);
        assert_eq!(p.nama, "Tulus");
        assert!(p.lagu_populer.is_empty());
    }

    #[tokio::test]
    async fn muat_profil_menyimpan_lagu_online_tanpa_menimpa_metadata() {
        let db = siapkan_lokal();
        // t1 sudah dikenal dengan durasi; katalog mengirim lagu yang sama tanpa durasi.
        let mut sama = lagu("t1", "Judul Online Beda", "Tulus");
        sama.duration_ms = None;
        simpan_lagu_online(&db, &[sama, lagu("baru1", "Lagu Baru", "Tulus")]).unwrap();
        let kini = crate::db::tracks::get_track(&db, "t1").unwrap().unwrap();
        assert_eq!(kini.title, "Monokrom", "metadata lama dipertahankan");
        assert_eq!(kini.duration_ms, Some(200_000));
        let baru = crate::db::tracks::get_track(&db, "baru1").unwrap().unwrap();
        assert_eq!(baru.title, "Lagu Baru");

        // Lewat jalur penuh: lagu populer katalog (p1) ikut tersimpan.
        muat_profil_artis(
            &KatalogPalsu(Perilaku::Katalog),
            &db,
            "Tulus",
            TIMEOUT_ONLINE,
        )
        .await
        .unwrap();
        assert!(crate::db::tracks::get_track(&db, "p1").unwrap().is_some());
    }

    #[tokio::test]
    async fn muat_profil_bertahap_memberi_data_lokal_lebih_dulu() {
        let db = siapkan_lokal();
        let mut tahap: Vec<(SumberProfil, usize, usize)> = Vec::new();
        let akhir = muat_profil_artis_bertahap(
            &KatalogPalsu(Perilaku::Katalog),
            &db,
            "Tulus",
            TIMEOUT_ONLINE,
            |p| tahap.push((p.sumber, p.koleksi_lokal.len(), p.lagu_populer.len())),
        )
        .await
        .unwrap();
        assert_eq!(tahap, vec![(SumberProfil::HanyaLokal, 4, 0)]);
        assert_eq!(akhir.sumber, SumberProfil::Katalog);
        assert_eq!(akhir.lagu_populer.len(), 1);
    }

    #[test]
    fn future_profil_artis_bisa_di_spawn_di_runtime_tokio() {
        // Desktop menjalankannya lewat `rt.spawn(async move { .. })`: future harus Send + 'static.
        fn butuh_send<F: std::future::Future + Send + 'static>(_: F) {}
        let db = std::sync::Arc::new(Db::open_in_memory().unwrap());
        let katalog: std::sync::Arc<dyn MusicCatalog> =
            std::sync::Arc::new(KatalogPalsu(Perilaku::Katalog));
        butuh_send(async move {
            let _ = muat_profil_artis_bertahap(&*katalog, &db, "x", TIMEOUT_ONLINE, |_| {}).await;
        });
    }

    #[tokio::test]
    async fn muat_profil_menolak_nama_kosong() {
        let db = Db::open_in_memory().unwrap();
        let err = muat_profil_artis(
            &KatalogPalsu(Perilaku::Katalog),
            &db,
            "  ,  ",
            TIMEOUT_ONLINE,
        )
        .await;
        assert!(err.is_err());
    }
}
