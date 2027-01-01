//! Mesin rekomendasi v2: profil selera berbobot lokal + grafik Radio YouTube Music.
//!
//! Seluruh logika rekomendasi, lagu terkait, saran Beranda, dan Autoplay berada di
//! `kaset-core` agar Desktop dan Android mendapat kualitas rekomendasi yang sama.
//!
//! ## Sinyal yang dipakai
//! 1. **Grafik Radio / Up-Next YouTube Music** (`MusicCatalog::radio`):
//!    menghasilkan lagu lintas artis yang se-vibe/se-genre dengan lagu benih.
//! 2. **Profil selera lokal (`ProfilSelera`)**: menggabungkan sesi selesai, rasio
//!    dengar, penalti skip (`listen_events`), lagu Favorit, serta *time decay*
//!    (lagu yang baru disukai lebih relevan dari berbulan-bulan lalu).
//! 3. **Kebersihan & anti-duplikat**: dedup berbasis `(artis_utama, judul_bersih)`
//!    sehingga versi ulangan/lyric video tidak lolos ganda, serta penalti untuk
//!    versi turunan (`sped up`, `slowed`, `karaoke`, `nightcore`, `1 hour`, dsb.)
//!    dan durasi non-musik.
//! 4. **Diversity re-ranking**: batasi maksimal 2 lagu per artis dan cegah artis
//!    yang sama muncul berurutan agar rekomendasi terasa segar dan variatif.

use std::collections::{HashMap, HashSet};

use crate::catalog::MusicCatalog;
use crate::db::Db;
use crate::error::AppResult;
use crate::models::Track;
use crate::queue::smart::RiwayatLagu;

/// Batas riwayat yang dibaca untuk menghitung profil selera.
const RIWAYAT_DIBACA: usize = 160;
/// Maksimum artis/benih yang dijadikan kueri jaringan.
pub const MAKS_ARTIS: usize = 3;
/// Durasi minimum wajar sebuah lagu musik (45 detik).
const MIN_DURASI_MUSIK_MS: u64 = 45_000;
/// Durasi maksimum wajar sebuah lagu musik (12 menit).
const MAKS_DURASI_MUSIK_MS: u64 = 12 * 60_000;
/// Cooldown lagu baru diputar (3 jam) agar tidak cepat diulang di rekomendasi.
const COOLDOWN_BARU_PUTAR_MS: i64 = 3 * 3_600_000;

/// Kata kunci versi turunan/sampah yang menurunkan skor kecuali benih sendiri memuatnya.
const KATA_TURUNAN: &[&str] = &[
    "sped up",
    "speed up",
    "slowed",
    "nightcore",
    "karaoke",
    "instrumental",
    "8d audio",
    "1 hour",
    "10 hours",
    "bass boosted",
    "ringtone",
    "reaction",
    "tutorial",
    "piano cover",
    "guitar cover",
    "drum cover",
    "vocal cover",
];

/// Frasa noise di dalam tanda kurung/siku yang dibersihkan untuk dedup judul.
const NOISE_KURUNG: &[&str] = &[
    "official",
    "video",
    "audio",
    "lyric",
    "lyrics",
    "mv",
    "m/v",
    "hd",
    "4k",
    "hq",
    "visualizer",
    "remaster",
    "explicit",
    "clean",
    "music video",
    "lirik",
];

/// Ringkasan profil selera lokal yang diekstrak dari SQLite.
#[derive(Debug, Default)]
struct ProfilSelera {
    /// Skor afinitas per artis utama (sudah dinormalisasi huruf kecil).
    skor_artis: HashMap<String, f64>,
    /// Nama tampilan terbaik untuk setiap kunci artis normalisasi.
    nama_artis: HashMap<String, String>,
    /// Artis dengan rasio skip tinggi (sinyal negatif).
    artis_sering_skip: HashSet<String>,
    /// Lagu yang sering di-skip atau baru saja diputar (video_id -> penalti).
    penalti_lagu: HashMap<String, f64>,
    /// Lagu-lagu benih terbaik lintas artis untuk Radio Beranda.
    benih_terbaik: Vec<Track>,
}

fn norm_artis(raw: &str) -> String {
    let utama = crate::db::stats::artis_utama(raw);
    let sumber = if utama.is_empty() { raw.trim() } else { utama };
    sumber
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Bersihkan judul dari embel-embel seperti `(Official Video)`, `[Lyrics]`,
/// `- Topic`, dll. agar dedup lintas `video_id` akurat.
pub(crate) fn judul_bersih(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '(' || ch == '[' || ch == '【' {
            let close = match ch {
                '(' => ')',
                '[' => ']',
                _ => '】',
            };
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == close) {
                let inner: String = chars[i + 1..i + 1 + rel_end].iter().collect();
                let lower = inner.to_lowercase();
                let is_noise = NOISE_KURUNG.iter().any(|k| lower.contains(k));
                if is_noise {
                    i = i + 2 + rel_end;
                    continue;
                }
            }
        }
        cleaned.push(ch);
        i += 1;
    }

    let mut out = String::with_capacity(cleaned.len());
    let mut prev_space = true;
    for ch in cleaned.chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_string()
}

/// Kunci dedup semantik `(artis_utama_norm, judul_bersih)`.
pub(crate) fn kunci_lagu_norm(t: &Track) -> String {
    format!("{}|{}", norm_artis(&t.artist), judul_bersih(&t.title))
}

fn cek_kata_turunan(title: &str) -> Option<&'static str> {
    let lower = title.to_lowercase();
    KATA_TURUNAN.iter().copied().find(|kw| lower.contains(kw))
}

fn penalti_kualitas(kandidat: &Track, benih: Option<&Track>) -> f64 {
    let mut penalti = 0.0;

    // Penalti versi turunan (sped up, slowed, karaoke, cover, dsb.), kecuali
    // benih sendiri memang versi tersebut.
    if let Some(kw) = cek_kata_turunan(&kandidat.title) {
        let benih_punya = benih
            .map(|b| b.title.to_lowercase().contains(kw))
            .unwrap_or(false);
        if !benih_punya {
            penalti += 4.0;
        }
    }

    // Penalti durasi di luar rentang lagu musik normal (<45 detik atau >12 menit),
    // kecuali benih sendiri memang berdurasi panjang.
    if let Some(dur) = kandidat.duration_ms {
        let benih_panjang = benih
            .and_then(|b| b.duration_ms)
            .is_some_and(|d| d > MAKS_DURASI_MUSIK_MS);
        if dur > 0 && dur < MIN_DURASI_MUSIK_MS {
            penalti += 3.2;
        } else if dur > MAKS_DURASI_MUSIK_MS && !benih_panjang {
            penalti += 3.0;
        }
    }

    penalti
}

/// Bangun profil selera lokal dari `listen_events`, `favorites`, dan `play_history`.
fn hitung_profil_selera(db: &Db) -> AppResult<ProfilSelera> {
    let sekarang_ms = crate::db::listen::sekarang_ms();
    let riwayat_map: HashMap<String, RiwayatLagu> =
        crate::db::listen::riwayat_untuk_shuffle(db).unwrap_or_default();
    let favs = crate::db::library::list_favorites(db).unwrap_or_default();
    let hist = crate::db::library::list_history(db, RIWAYAT_DIBACA)?;

    let mut fav_ids: HashSet<String> = HashSet::with_capacity(favs.len());
    let mut katalog_lokal: HashMap<String, Track> = HashMap::new();
    for t in favs {
        fav_ids.insert(t.video_id.clone());
        katalog_lokal.entry(t.video_id.clone()).or_insert(t);
    }
    for t in &hist {
        katalog_lokal
            .entry(t.video_id.clone())
            .or_insert_with(|| t.clone());
    }

    let mut profil = ProfilSelera::default();
    let mut skor_lagu: Vec<(Track, f64)> = Vec::new();
    let mut skip_per_artis: HashMap<String, (u32, u32)> = HashMap::new(); // (skip, sesi)

    // Hitung frekuensi riwayat sebagai fallback saat `listen_events` masih kosong
    // (mis. pengguna baru / unit test yang hanya memanggil `record_play`).
    let mut freq_hist: HashMap<String, usize> = HashMap::new();
    for t in &hist {
        *freq_hist.entry(t.video_id.clone()).or_insert(0) += 1;
    }

    for (vid, trk) in &katalog_lokal {
        let a_key = norm_artis(&trk.artist);
        let is_fav = fav_ids.contains(vid);
        let count_hist = *freq_hist.get(vid).unwrap_or(&0) as f64;

        let mut skor = 0.0;
        if is_fav {
            skor += 2.2;
        }
        if let Some(r) = riwayat_map.get(vid) {
            let rasio_dengar = if r.durasi_ms > 0 {
                (r.total_ms as f64 / r.durasi_ms as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let hari = if r.terakhir_ms > 0 {
                (sekarang_ms.saturating_sub(r.terakhir_ms) as f64 / 86_400_000.0).max(0.0)
            } else {
                14.0
            };
            // Time decay: lagu yang sering didengar 1-21 hari terakhir jauh lebih segar.
            let decay = (-hari / 21.0).exp().clamp(0.25, 1.0);
            let positif = (f64::from(r.selesai) * 1.4
                + rasio_dengar * 1.5
                + f64::from(r.sesi).min(6.0) * 0.25)
                * decay;
            let rasio_skip = if r.sesi > 0 {
                f64::from(r.skip) / f64::from(r.sesi)
            } else {
                0.0
            };
            let negatif = rasio_skip * 2.5;
            skor += positif - negatif;

            if !a_key.is_empty() {
                let entry = skip_per_artis.entry(a_key.clone()).or_insert((0, 0));
                entry.0 += r.skip;
                entry.1 += r.sesi;
            }

            // Lagu yang sering di-skip atau barusan diputar kena penalti saat muncul lagi.
            let mut pen = 0.0;
            if r.sesi >= 2 && rasio_skip >= 0.65 {
                pen += 3.0;
            }
            if r.terakhir_ms > 0
                && sekarang_ms.saturating_sub(r.terakhir_ms) < COOLDOWN_BARU_PUTAR_MS
            {
                pen += 2.2;
            }
            if pen > 0.0 {
                profil.penalti_lagu.insert(vid.clone(), pen);
            }
        } else if count_hist > 0.0 {
            skor += count_hist.min(10.0) * 0.9;
        }

        if !a_key.is_empty() {
            let label = crate::db::stats::artis_utama(&trk.artist);
            let display = if label.is_empty() {
                trk.artist.trim().to_string()
            } else {
                label.to_string()
            };
            profil.nama_artis.entry(a_key.clone()).or_insert(display);
            *profil.skor_artis.entry(a_key).or_insert(0.0) += skor.max(0.0);
        }

        if skor > 0.2 {
            skor_lagu.push((trk.clone(), skor));
        }
    }

    for (a_key, (skip, sesi)) in skip_per_artis {
        if sesi >= 2 && (f64::from(skip) / f64::from(sesi)) >= 0.65 {
            profil.artis_sering_skip.insert(a_key);
        }
    }

    // Urutkan kandidat benih terbaik, lalu ambil benih lintas artis (maks 1 per artis).
    skor_lagu.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.video_id.cmp(&b.0.video_id))
    });
    let mut artis_benih_terpakai = HashSet::new();
    for (trk, _) in skor_lagu {
        let a_key = norm_artis(&trk.artist);
        if !a_key.is_empty() && !artis_benih_terpakai.insert(a_key) {
            continue;
        }
        profil.benih_terbaik.push(trk);
        if profil.benih_terbaik.len() >= 8 {
            break;
        }
    }

    Ok(profil)
}

/// Artis yang paling relevan di riwayat & favorit pengguna, urut dari skor tertinggi.
pub fn artis_sering(db: &Db, batas: usize) -> AppResult<Vec<String>> {
    let profil = hitung_profil_selera(db)?;
    let mut daftar: Vec<(String, f64)> = profil
        .skor_artis
        .into_iter()
        .filter(|(k, v)| *v > 0.0 && !profil.artis_sering_skip.contains(k))
        .filter_map(|(k, v)| profil.nama_artis.get(&k).cloned().map(|nama| (nama, v)))
        .collect();
    // Stabil: skor tertinggi dulu, lalu nama alfabetis agar deterministik.
    daftar.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });
    Ok(daftar
        .into_iter()
        .take(batas.clamp(1, MAKS_ARTIS))
        .map(|(a, _)| a)
        .collect())
}

struct KandidatSkor {
    track: Track,
    skor: f64,
    artis_norm: String,
}

fn jitter_ringan(seed: u64, video_id: &str) -> f64 {
    let mut h = seed ^ 0x9E37_79B9_7F4A_7C15;
    for b in video_id.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x1000_0000_01B3);
    }
    h ^= h >> 33;
    h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    h ^= h >> 33;
    let frac = (h & 0xFFFF) as f64 / 65535.0; // 0.0..=1.0
    (frac - 0.5) * 0.85 // -0.425..=+0.425
}

/// Susun daftar akhir dengan *diversity re-ranking*:
/// - Maksimal `maks_per_artis` lagu dari artis yang sama (dan `maks_artis_benih`
///   bila artis sama dengan lagu benih).
/// - Cegah dua lagu berturut-turut dari artis yang sama bila masih ada kandidat lain.
fn susun_beragam(
    mut kandidat: Vec<KandidatSkor>,
    batas: usize,
    artis_benih_norm: Option<&str>,
    maks_per_artis: usize,
    maks_artis_benih: usize,
) -> Vec<Track> {
    kandidat.sort_by(|a, b| {
        b.skor
            .partial_cmp(&a.skor)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.track.video_id.cmp(&b.track.video_id))
    });

    let mut hasil: Vec<Track> = Vec::with_capacity(batas);
    let mut hitung_artis: HashMap<String, usize> = HashMap::new();
    let mut artis_terakhir: Option<String> = None;

    while hasil.len() < batas && !kandidat.is_empty() {
        // Utamakan kandidat skor tertinggi yang tidak menyalahi batas artis dan
        // tidak sama persis dengan artis tepat sebelumnya.
        let mut pilih_idx: Option<usize> = None;
        for (idx, k) in kandidat.iter().enumerate() {
            let cap = if !k.artis_norm.is_empty()
                && artis_benih_norm.is_some_and(|b| !b.is_empty() && b == k.artis_norm)
            {
                maks_artis_benih
            } else {
                maks_per_artis
            };
            let dipakai = if k.artis_norm.is_empty() {
                0
            } else {
                *hitung_artis.get(&k.artis_norm).unwrap_or(&0)
            };
            if dipakai >= cap {
                continue;
            }
            let sama_sebelum = !k.artis_norm.is_empty()
                && artis_terakhir.as_deref() == Some(k.artis_norm.as_str());
            if !sama_sebelum {
                pilih_idx = Some(idx);
                break;
            }
        }

        // Fallback lunak: kalau semua sisa kandidat artisnya sama dengan sebelumnya
        // tetapi masih di bawah cap, ambil yang skornya tertinggi.
        if pilih_idx.is_none() {
            for (idx, k) in kandidat.iter().enumerate() {
                let cap = if !k.artis_norm.is_empty()
                    && artis_benih_norm.is_some_and(|b| !b.is_empty() && b == k.artis_norm)
                {
                    maks_artis_benih
                } else {
                    maks_per_artis
                };
                let dipakai = if k.artis_norm.is_empty() {
                    0
                } else {
                    *hitung_artis.get(&k.artis_norm).unwrap_or(&0)
                };
                if dipakai < cap {
                    pilih_idx = Some(idx);
                    break;
                }
            }
        }

        let Some(idx) = pilih_idx else {
            break;
        };
        let picked = kandidat.remove(idx);
        if !picked.artis_norm.is_empty() {
            *hitung_artis.entry(picked.artis_norm.clone()).or_insert(0) += 1;
            artis_terakhir = Some(picked.artis_norm);
        } else {
            artis_terakhir = None;
        }
        hasil.push(picked.track);
    }

    hasil
}

fn skor_kandidat(
    track: &Track,
    skor_sumber: f64,
    profil: &ProfilSelera,
    benih: Option<&Track>,
    artis_benih_norm: Option<&str>,
    benih_acak: Option<u64>,
) -> KandidatSkor {
    let a_norm = norm_artis(&track.artist);
    let mut skor = skor_sumber;

    if !a_norm.is_empty() {
        if profil.artis_sering_skip.contains(&a_norm) {
            skor -= 3.0;
        } else if let Some(&afinitas) = profil.skor_artis.get(&a_norm) {
            // Bonus moderat untuk artis yang cocok dengan selera pengguna.
            skor += (afinitas.ln_1p() * 0.75).min(1.8);
        } else {
            // Discovery bonus: dorong artis baru lintas grafik Radio supaya
            // pengguna menemukan musik baru, bukan terjebak bubble yang sama.
            skor += 0.85;
        }

        if artis_benih_norm.is_some_and(|b| !b.is_empty() && b == a_norm) {
            skor -= 1.25;
        }
    }

    if let Some(&pen) = profil.penalti_lagu.get(&track.video_id) {
        skor -= pen;
    }

    skor -= penalti_kualitas(track, benih);

    if let Some(seed) = benih_acak {
        skor += jitter_ringan(seed, &track.video_id);
    }

    KandidatSkor {
        track: track.clone(),
        skor,
        artis_norm: a_norm,
    }
}

/// Lagu terkait yang se-vibe dengan `video_id` (mengutamakan Radio YouTube Music
/// lintas artis, lalu melengkapi lewat pencarian artis bila Radio tidak tersedia).
pub async fn lagu_terkait(
    katalog: &dyn MusicCatalog,
    db: &Db,
    video_id: &str,
    batas: usize,
) -> AppResult<Vec<Track>> {
    let Some(benih) = crate::db::tracks::get_track(db, video_id)? else {
        return Ok(Vec::new());
    };
    let batas = batas.clamp(1, 50);
    let profil = hitung_profil_selera(db).unwrap_or_default();
    let artis_benih = norm_artis(&benih.artist);
    let kunci_benih = kunci_lagu_norm(&benih);

    let mut seen_id: HashSet<String> = HashSet::new();
    let mut seen_kunci: HashSet<String> = HashSet::new();
    seen_id.insert(video_id.to_string());
    seen_kunci.insert(kunci_benih);

    let mut kandidat: Vec<KandidatSkor> = Vec::new();

    // 1) Grafik Radio YouTube Music (lintas artis se-vibe).
    if let Ok(radio_list) = katalog.radio(video_id, (batas * 2).min(30)).await {
        for (idx, trk) in radio_list.into_iter().enumerate() {
            if !seen_id.insert(trk.video_id.clone()) {
                continue;
            }
            let k = kunci_lagu_norm(&trk);
            if !seen_kunci.insert(k) {
                continue;
            }
            let base = (5.0 - idx as f64 * 0.14).max(1.4);
            kandidat.push(skor_kandidat(
                &trk,
                base,
                &profil,
                Some(&benih),
                Some(artis_benih.as_str()),
                None,
            ));
        }
    }

    // 2) Fallback / pelengkap dari artis yang sama bila Radio kosong/sedikit.
    if kandidat.len() < batas && !benih.artist.trim().is_empty() {
        let q = crate::db::stats::artis_utama(&benih.artist);
        let query = if q.is_empty() { benih.artist.trim() } else { q };
        if let Ok(hasil) = katalog.search(query).await {
            for (idx, trk) in hasil.tracks.into_iter().enumerate() {
                if !seen_id.insert(trk.video_id.clone()) {
                    continue;
                }
                let k = kunci_lagu_norm(&trk);
                if !seen_kunci.insert(k) {
                    continue;
                }
                let base = (2.4 - idx as f64 * 0.08).max(0.6);
                kandidat.push(skor_kandidat(&trk, base, &profil, Some(&benih), None, None));
            }
        }
    }

    let cap_artis = if kandidat.len() <= batas { batas } else { 2 };
    Ok(susun_beragam(
        kandidat,
        batas,
        Some(artis_benih.as_str()),
        cap_artis,
        cap_artis,
    ))
}

/// Saran Beranda cerdas: memadukan grafik Radio dari lagu-lagu benih terbaik
/// pengguna (rotasi harian lintas artis) + pencarian artis berbobot bila perlu,
/// bebas duplikat judul dan bebas lagu yang sudah tersimpan di `kecualikan`.
pub async fn saran_home(
    katalog: &dyn MusicCatalog,
    db: &Db,
    kecualikan: &HashSet<String>,
    batas: usize,
) -> AppResult<Vec<Track>> {
    let batas = batas.clamp(1, 50);
    let profil = hitung_profil_selera(db)?;
    let hari_rotasi = (crate::db::listen::sekarang_ms() / 86_400_000).max(0) as u64;

    let mut seen_id: HashSet<String> = kecualikan.clone();
    let mut seen_kunci: HashSet<String> = HashSet::new();
    let mut kandidat: Vec<KandidatSkor> = Vec::new();

    // 1) Pilih hingga 3 lagu benih lintas artis (rotasi ringan harian) lalu
    //    panggil Radio YouTube Music secara paralel.
    let mut seeds: Vec<&Track> = Vec::new();
    if !profil.benih_terbaik.is_empty() {
        let total = profil.benih_terbaik.len();
        let offset = (hari_rotasi as usize) % total;
        for step in 0..total.min(3) {
            let t = &profil.benih_terbaik[(offset + step) % total];
            seen_id.insert(t.video_id.clone());
            seen_kunci.insert(kunci_lagu_norm(t));
            seeds.push(t);
        }
    }

    let (r0, r1, r2) = tokio::join!(
        async {
            match seeds.first() {
                Some(t) => katalog.radio(&t.video_id, 15).await.unwrap_or_default(),
                None => Vec::new(),
            }
        },
        async {
            match seeds.get(1) {
                Some(t) => katalog.radio(&t.video_id, 15).await.unwrap_or_default(),
                None => Vec::new(),
            }
        },
        async {
            match seeds.get(2) {
                Some(t) => katalog.radio(&t.video_id, 15).await.unwrap_or_default(),
                None => Vec::new(),
            }
        }
    );

    for (seed_idx, list) in [r0, r1, r2].into_iter().enumerate() {
        let seed_trk = seeds.get(seed_idx).copied();
        let seed_artist = seed_trk.map(|t| norm_artis(&t.artist));
        for (idx, trk) in list.into_iter().enumerate() {
            if !seen_id.insert(trk.video_id.clone()) {
                continue;
            }
            if !seen_kunci.insert(kunci_lagu_norm(&trk)) {
                continue;
            }
            let base = (4.8 - idx as f64 * 0.16 - seed_idx as f64 * 0.2).max(1.2);
            kandidat.push(skor_kandidat(
                &trk,
                base,
                &profil,
                seed_trk,
                seed_artist.as_deref(),
                Some(hari_rotasi.wrapping_add(17)),
            ));
        }
    }

    // 2) Fallback / pelengkap dari artis favorit berbobot bila Radio kosong/sedikit.
    if kandidat.len() < batas {
        for (a_idx, artis) in artis_sering(db, MAKS_ARTIS)?.into_iter().enumerate() {
            let res = match katalog.search(&artis).await {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!(artis = %artis, error = %e, "saran home: pencarian artis gagal");
                    continue;
                }
            };
            for (idx, trk) in res.tracks.into_iter().enumerate() {
                if !seen_id.insert(trk.video_id.clone()) {
                    continue;
                }
                if !seen_kunci.insert(kunci_lagu_norm(&trk)) {
                    continue;
                }
                let base = (2.6 - idx as f64 * 0.12 - a_idx as f64 * 0.25).max(0.5);
                kandidat.push(skor_kandidat(
                    &trk,
                    base,
                    &profil,
                    None,
                    None,
                    Some(hari_rotasi.wrapping_add(31)),
                ));
            }
        }
    }

    Ok(susun_beragam(kandidat, batas, None, 2, 2))
}

/// Siapkan lagu rekomendasi untuk **Autoplay** ketika playlist/antrean habis
/// (`RepeatMode::Off`).
///
/// Mengutamakan **YouTube Music Radio** dari lagu terakhir (`benih`) sehingga
/// transisi lintas artis benar-benar se-vibe, lalu diperingkat dengan profil
/// selera lokal (afinitas, discovery bonus, penalti skip & cooldown, filter
/// versi aneh) dan disusun dengan *diversity cap* (maks 1 lagu artis benih,
/// maks 2 lagu per artis lain, tidak pernah artis sama berturut-turut).
pub async fn autoplay_berikutnya(
    katalog: &dyn MusicCatalog,
    db: &Db,
    benih: &Track,
    kecualikan: &HashSet<String>,
    batas: usize,
    benih_acak: u64,
) -> AppResult<Vec<Track>> {
    let batas = batas.clamp(1, 25);
    let profil = hitung_profil_selera(db).unwrap_or_default();
    let artis_benih = norm_artis(&benih.artist);

    let mut seen_id: HashSet<String> = kecualikan.clone();
    seen_id.insert(benih.video_id.clone());
    let mut seen_kunci: HashSet<String> = HashSet::new();
    seen_kunci.insert(kunci_lagu_norm(benih));

    let mut kandidat: Vec<KandidatSkor> = Vec::new();

    // 1) Sinyal utama: Radio / Up-Next YouTube Music berbasis `benih.video_id`.
    if let Ok(radio_list) = katalog.radio(&benih.video_id, 28).await {
        for (idx, trk) in radio_list.into_iter().enumerate() {
            if !seen_id.insert(trk.video_id.clone()) {
                continue;
            }
            if !seen_kunci.insert(kunci_lagu_norm(&trk)) {
                continue;
            }
            let base = (5.2 - idx as f64 * 0.14).max(1.4);
            kandidat.push(skor_kandidat(
                &trk,
                base,
                &profil,
                Some(benih),
                Some(artis_benih.as_str()),
                Some(benih_acak),
            ));
        }
    }

    // 2) Fallback: bila Radio kosong/sedikit, cari dari artis utama benih.
    if kandidat.len() < batas {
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
                for (idx, trk) in res.tracks.into_iter().enumerate() {
                    if !seen_id.insert(trk.video_id.clone()) {
                        continue;
                    }
                    if !seen_kunci.insert(kunci_lagu_norm(&trk)) {
                        continue;
                    }
                    let base = (2.6 - idx as f64 * 0.10).max(0.6);
                    kandidat.push(skor_kandidat(
                        &trk,
                        base,
                        &profil,
                        Some(benih),
                        Some(artis_benih.as_str()),
                        Some(benih_acak),
                    ));
                }
            }
        }
    }

    // 3) Lengkapi dari profil selera lokal bila kandidat masih kurang.
    if kandidat.len() < batas {
        if let Ok(tambahan) = saran_home(katalog, db, &seen_id, batas * 2).await {
            for (idx, trk) in tambahan.into_iter().enumerate() {
                if !seen_id.insert(trk.video_id.clone()) {
                    continue;
                }
                if !seen_kunci.insert(kunci_lagu_norm(&trk)) {
                    continue;
                }
                let base = (2.0 - idx as f64 * 0.10).max(0.4);
                kandidat.push(skor_kandidat(
                    &trk,
                    base,
                    &profil,
                    Some(benih),
                    Some(artis_benih.as_str()),
                    Some(benih_acak),
                ));
            }
        }
    }

    // Diversity cap: maks 1 lagu dari artis benih (supaya Autoplay langsung
    // bereksplorasi lintas artis) dan maks 2 lagu per artis lain.
    let hasil = susun_beragam(kandidat, batas, Some(artis_benih.as_str()), 2, 1);
    Ok(hasil)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::mock::MockCatalog;
    use crate::catalog::MusicCatalog;
    use crate::db::Db;
    use crate::error::AppResult;
    use crate::models::{SearchResults, Track};
    use async_trait::async_trait;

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

    fn lagu_full(id: &str, title: &str, artist: &str, dur_ms: u64) -> Track {
        Track {
            video_id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: None,
            duration_ms: Some(dur_ms),
            cover_key: Track::cover_key_for(id),
        }
    }

    struct RadioMockCatalog {
        radio_tracks: Vec<Track>,
    }

    #[async_trait]
    impl MusicCatalog for RadioMockCatalog {
        async fn search(&self, _query: &str) -> AppResult<SearchResults> {
            Ok(SearchResults::default())
        }
        async fn suggestions(&self, _query: &str) -> AppResult<Vec<String>> {
            Ok(Vec::new())
        }
        async fn track(&self, _video_id: &str) -> AppResult<Track> {
            Err(crate::error::AppError::NotFound("mock".into()))
        }
        async fn radio(&self, _video_id: &str, batas: usize) -> AppResult<Vec<Track>> {
            Ok(self.radio_tracks.iter().take(batas).cloned().collect())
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

    #[test]
    fn judul_bersih_hapus_noise_kurung() {
        assert_eq!(
            judul_bersih("Secukupnya (Official Music Video) [Lyrics]"),
            "secukupnya"
        );
        assert_eq!(
            judul_bersih("Seasons (Live at Tokyo)"),
            "seasons live at tokyo"
        );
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

    #[tokio::test]
    async fn autoplay_utamakan_lintas_artis_dedup_judul_dan_penalti_sped_up() {
        let db = Db::open_in_memory().expect("db");
        let benih = lagu_full("seed01", "Seasons", "wave to earth", 256_000);
        let katalog = RadioMockCatalog {
            radio_tracks: vec![
                // Versi judul sama persis dengan benih (video_id beda) -> harus dibuang!
                lagu_full(
                    "dup01",
                    "Seasons (Official Lyric Video)",
                    "wave to earth",
                    256_000,
                ),
                // Sped up -> harus jatuh ke belakang
                lagu_full("spam01", "Bad (Sped Up)", "wave to earth", 180_000),
                // Lagu lintas artis yang bagus
                lagu_full("r01", "Sienna", "The Marias", 225_000),
                lagu_full("r02", "No One Noticed", "The Marias", 236_000),
                lagu_full("r03", "Carino", "The Marias", 260_000),
                lagu_full("r04", "Lovers Rock", "TV Girl", 213_000),
                lagu_full("r05", "Love.", "wave to earth", 307_000),
                lagu_full("r06", "Light", "wave to earth", 240_000),
            ],
        };

        let hasil = autoplay_berikutnya(&katalog, &db, &benih, &HashSet::new(), 6, 7)
            .await
            .expect("autoplay");

        // Versi duplikat judul benih tidak boleh muncul.
        assert!(hasil.iter().all(|t| t.video_id != "dup01"));
        // Slot #1 harus lintas artis (bukan wave to earth langsung lagi).
        assert_ne!(hasil[0].artist, "wave to earth");
        // Maksimal 1 lagu dari artis benih (wave to earth).
        let jml_benih = hasil.iter().filter(|t| t.artist == "wave to earth").count();
        assert!(jml_benih <= 1, "artis benih maksimal 1, dapat {jml_benih}");
        // Maksimal 2 lagu dari artis yang sama (The Marias punya 3 kandidat -> cap 2).
        let jml_marias = hasil.iter().filter(|t| t.artist == "The Marias").count();
        assert!(jml_marias <= 2, "maks 2 per artis, dapat {jml_marias}");
        // Tidak boleh ada dua artis sama berturut-turut.
        for pair in hasil.windows(2) {
            assert_ne!(
                pair[0].artist, pair[1].artist,
                "artis tidak boleh beruntun: {:?}",
                hasil
            );
        }
    }
}
