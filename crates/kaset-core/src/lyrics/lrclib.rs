//! Klien LRCLIB (FEATURES-V3 §4 L5).
//!
//! Spesifikasi LRCLIB (https://lrclib.net/docs):
//! - Endpoint GET `/api/get` (pencocokan persis): `track_name`, `artist_name`, `duration` (detik).
//! - Endpoint GET `/api/search`: pencarian fleksibel (`q`, atau `track_name` + `artist_name`).
//! - Aturan privasi: jalur otomatis HANYA dipanggil saat setting `lirik.lrclib` bernilai `"1"`.
//!   Pencarian manual dipicu klik user, jadi tidak butuh setting itu.
//! - User-Agent sopan dan jujur: `Kaset-MusicPlayer/0.0.0 (https://github.com/Greeezzz/Kaset-E)`.
//! - Timeout pendek per permintaan + anggaran total, penanganan error jinak.
//!
//! ## Kenapa modul ini punya lapisan sanitasi
//!
//! Track YouTube biasa (bukan `- Topic`) punya judul kotor dan nama channel yang
//! bukan nama artis: `【MV】Artis - Judul (Official Music Video)` diunggah channel
//! re-upload. `/api/get` dengan judul + channel seperti itu hampir selalu 404,
//! sementara nama artis asli justru ada di dalam judul. Modul ini membersihkan
//! metadata dulu, menurunkan beberapa kandidat kueri, lalu memilih hasil
//! `/api/search` lewat skor — bukan mengambil elemen pertama.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::{Duration, Instant};

const LRCLIB_API_BASE: &str = "https://lrclib.net/api";
const USER_AGENT: &str = "Kaset-MusicPlayer/0.0.0 (https://github.com/Greeezzz/Kaset-E)";
const TIMEOUT_PERMINTAAN: Duration = Duration::from_secs(5);
/// Anggaran total untuk satu resolusi otomatis, supaya UI tidak menunggu terlalu lama.
const ANGGARAN_TOTAL: Duration = Duration::from_secs(12);
/// Batas jumlah permintaan HTTP per resolusi (termasuk dedup).
const MAKS_PERMINTAAN: usize = 10;
/// Skor minimum supaya kandidat `/api/search` dianggap layak dipakai.
const SKOR_MINIMUM: i32 = 40;
/// Batas hasil untuk panel pencarian manual.
const MAKS_HASIL_MANUAL: usize = 20;

#[derive(Debug, Clone, Deserialize)]
pub struct LrclibResponse {
    pub id: Option<i64>,
    #[serde(rename = "trackName")]
    pub track_name: Option<String>,
    #[serde(rename = "artistName")]
    pub artist_name: Option<String>,
    #[serde(rename = "albumName")]
    pub album_name: Option<String>,
    pub duration: Option<f64>,
    pub instrumental: Option<bool>,
    #[serde(rename = "plainLyrics")]
    pub plain_lyrics: Option<String>,
    #[serde(rename = "syncedLyrics")]
    pub synced_lyrics: Option<String>,
}

/// Modifikasi tempo yang tertulis di judul video.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum TempoMod {
    Normal,
    /// `sped up`, `speed up`, `nightcore`, `pitched`, `tiktok version`.
    SpedUp,
    /// `slowed`, `slowed + reverb`, `slowed down`, `reverb`, `8d`.
    Slowed,
}

/// Metadata yang sudah dibersihkan, siap dipakai untuk membangun kueri.
#[derive(Debug, Clone, Serialize)]
pub struct MetadataLagu {
    /// Judul setelah tag video dibuang (masih mungkin memuat `Artis - `).
    pub judul_bersih: String,
    /// Nama channel setelah akhiran YouTube dibuang.
    pub artis_bersih: String,
    /// Artis hasil parser `Artis - Judul`, kalau ada.
    pub parsed_artist: Option<String>,
    /// Judul hasil parser `Artis - Judul`, kalau ada.
    pub parsed_title: Option<String>,
    /// Judul tanpa nama artis; ini yang dibandingkan saat skor.
    pub judul_saja: String,
    /// Penanda tempo di judul asli (sudah dibuang dari field lain).
    pub tempo: TempoMod,
}

/// Satu kandidat lirik untuk panel pencarian manual.
#[derive(Debug, Clone, Serialize)]
pub struct KandidatLirik {
    pub id: Option<i64>,
    pub track_name: String,
    pub artist_name: String,
    pub album_name: Option<String>,
    pub duration: Option<f64>,
    pub instrumental: bool,
    /// `true` kalau lirik punya timestamp (LRC), `false` kalau teks polos.
    pub synced: bool,
    pub lrc: String,
}

/// Kata kunci yang menandai isi kurung sebagai noise video, bukan bagian judul.
const KATA_NOISE: &[&str] = &[
    "official",
    "music video",
    "mv",
    "m/v",
    "pv",
    "amv",
    "lyric",
    "lyrics",
    "audio",
    "visualizer",
    "hd",
    "4k",
    "hq",
    "full",
    "ver",
    "version",
    "short",
    "tv size",
    "live",
    "cover",
    "sub",
    "eng",
    "indo",
    "romaji",
    "kanji",
    "color coded",
    "ost",
    "ep",
    "theme",
    "teaser",
    "trailer",
    "lirik",
    "sub indo",
    "full song",
    "sped up",
    "speed up",
    "slowed",
    "nightcore",
    "reverb",
    "pitched",
    "tiktok",
    "daycore",
    "8d",
];

/// Pasangan kurung yang dipakai judul YouTube: ASCII dan CJK.
const PASANGAN_KURUNG: &[(char, char)] = &[
    ('(', ')'),
    ('[', ']'),
    ('【', '】'),
    ('〔', '〕'),
    ('（', '）'),
];

/// Penanda tempo (bisa muncul di luar kurung, mis. `Judul slowed reverb`).
const PENANDA_TEMPO: &[&str] = &[
    "sped up",
    "speed up",
    "slowed",
    "slowed down",
    "nightcore",
    "pitched",
    "tiktok",
    "daycore",
    "8d",
    "reverb",
];

/// Token nama channel yang bukan nama artis. Kalau semua token generik,
/// channel diabaikan sebagai kandidat artis.
const ARTIS_GENERIK: &[&str] = &[
    "lyrics",
    "lyric",
    "lirik",
    "music",
    "records",
    "record",
    "official",
    "vevo",
    "audio",
    "channel",
    "topic",
    "songs",
    "song",
    "visualizer",
    "nightcore",
    "slowed",
    "sped",
    "up",
    "vibes",
    "playlist",
    "indonesia",
    "hd",
    "tiktok",
    "nightcore",
];

/// Akhiran nama channel YouTube yang bukan bagian nama artis.
const AKHIRAN_ARTIS: &[&str] = &[
    "- topic",
    "official channel",
    "official",
    "vevo",
    "channel",
    "records",
    "music",
];

/// Pemisah `Artis - Judul` yang lazim, berurutan dari yang paling aman.
const PEMISAH: &[&str] = &[" - ", " – ", " — ", " | ", "｜"];

// ---------------------------------------------------------------------------
// 1. Sanitasi metadata
// ---------------------------------------------------------------------------

/// Membersihkan nama channel: `Artist - Topic` -> `Artist`, `Artist VEVO` -> `Artist`.
pub fn bersihkan_artis(mentah: &str) -> String {
    let mut hasil = mentah.trim().to_string();

    // Ulangi supaya "Artist Official Channel" ikut bersih, bukan cuma satu akhiran.
    for _ in 0..3 {
        let kecil = hasil.to_lowercase();
        let mut dipotong = false;
        for akhiran in AKHIRAN_ARTIS {
            if kecil.ends_with(akhiran) && kecil.len() > akhiran.len() {
                let sisa = &hasil[..hasil.len() - akhiran.len()];
                hasil = sisa.trim().to_string();
                dipotong = true;
                break;
            }
        }
        if !dipotong {
            break;
        }
    }

    rapikan_separator(&hasil)
}

/// Membersihkan judul video: buang kurung noise + penanda tempo di luar kurung.
pub fn bersihkan_judul(judul: &str) -> String {
    let tanpa_kurung = hapus_kurung_noise(judul);
    rapikan_separator(&hapus_ekor_noise(&hapus_penanda_tempo(
        &hapus_segmen_noise(&tanpa_kurung),
    )))
}

/// Membuang kata noise yang menggantung di ekor judul (`Song HD`, `Song 4K`).
fn hapus_ekor_noise(teks: &str) -> String {
    let mut kata: Vec<&str> = teks.split_whitespace().collect();
    while kata.len() > 1 {
        let terakhir = kata
            .last()
            .map(|k| normalisasi_generik(k))
            .unwrap_or_default();
        if KATA_NOISE.contains(&terakhir.as_str()) || PENANDA_TEMPO.contains(&terakhir.as_str()) {
            kata.pop();
        } else {
            break;
        }
    }
    kata.join(" ")
}

/// Membuang segmen `|` yang isinya murni kata noise (`Song | Lyrics | 4K`),
/// tanpa menyentuh segmen yang memuat nama artis/judul.
fn hapus_segmen_noise(teks: &str) -> String {
    let segmen: Vec<&str> = teks.split('|').collect();
    if segmen.len() < 2 {
        return teks.to_string();
    }
    let total = segmen.len();
    let hasil: Vec<&str> = segmen
        .into_iter()
        .enumerate()
        .filter(|(idx, seg)| {
            let bersih = normalisasi_generik(seg);
            // Segmen pertama dipertahankan walau pendek: biasanya judul.
            *idx == 0
                || (!bersih.is_empty()
                    && !bersih.split_whitespace().all(|k| KATA_NOISE.contains(&k)))
                || seg.trim().is_empty()
        })
        .map(|(_, seg)| seg)
        .collect();
    if hasil.len() == total {
        teks.to_string()
    } else {
        hasil.join(" | ")
    }
}

/// Mendeteksi modifikasi tempo dari judul mentah.
pub fn deteksi_tempo_mod(judul: &str) -> TempoMod {
    let kecil = judul.to_lowercase();
    let ada = |p: &str| kecil.contains(p);

    if ada("slowed") || ada("daycore") || ada("reverb") || ada("8d ") || kecil.ends_with("8d") {
        return TempoMod::Slowed;
    }
    if ada("sped up") || ada("speed up") || ada("nightcore") || ada("pitched") || ada("tiktok") {
        return TempoMod::SpedUp;
    }
    TempoMod::Normal
}

/// Membuang frasa penanda tempo (1–2 kata) dari judul, termasuk `+`/`&` yatim.
fn hapus_penanda_tempo(teks: &str) -> String {
    let asli: Vec<&str> = teks.split_whitespace().collect();
    let kecil: Vec<String> = asli.iter().map(|k| k.to_lowercase()).collect();
    let mut buang = vec![false; asli.len()];
    let mut i = 0;

    while i < asli.len() {
        let mut cocok = 0usize;
        for panjang in (1..=2).rev() {
            if i + panjang <= asli.len() {
                let frasa = kecil[i..i + panjang].join(" ");
                if PENANDA_TEMPO.contains(&frasa.as_str()) {
                    cocok = panjang;
                    break;
                }
            }
        }
        if cocok > 0 {
            for slot in buang.iter_mut().skip(i).take(cocok) {
                *slot = true;
            }
            i += cocok;
        } else {
            i += 1;
        }
    }

    let mut hasil: Vec<&str> = Vec::new();
    for (idx, kata) in asli.iter().enumerate() {
        if buang[idx] {
            continue;
        }
        // Buang penghubung yang kehilangan salah satu sisinya.
        if matches!(*kata, "+" | "&" | "-" | "–" | "—") && hasil.is_empty() {
            continue;
        }
        hasil.push(kata);
    }
    while matches!(hasil.last(), Some(&"+" | &"&" | &"-" | &"–" | &"—")) {
        hasil.pop();
    }
    hasil.join(" ")
}

/// `true` kalau nama channel tidak layak dipakai sebagai nama artis.
pub fn artis_generik(artis: &str) -> bool {
    let bersih = normalisasi_generik(artis);
    if bersih.is_empty() {
        return true;
    }
    bersih
        .split_whitespace()
        .all(|k| ARTIS_GENERIK.contains(&k))
}

fn normalisasi_generik(teks: &str) -> String {
    teks.chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Versi fallback: buang semua kurung, apa pun isinya.
pub fn bersihkan_judul_tanpa_kurung(judul: &str) -> String {
    rapikan_separator(&hapus_kurung(judul, None))
}

/// Membuang segmen berkurung yang isinya mengandung salah satu kata noise.
fn hapus_kurung_noise(judul: &str) -> String {
    hapus_kurung(judul, Some(KATA_NOISE))
}

/// `kata_kunci = None` berarti buang semua kurung tanpa memeriksa isinya.
fn hapus_kurung(judul: &str, kata_kunci: Option<&[&str]>) -> String {
    let chars: Vec<char> = judul.chars().collect();
    let mut out = String::with_capacity(judul.len());
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        let pasangan = PASANGAN_KURUNG.iter().find(|(buka, _)| *buka == c);

        if let Some((_, tutup)) = pasangan {
            if let Some(offset) = chars[i + 1..].iter().position(|x| x == tutup) {
                let akhir = i + 1 + offset;
                let isi: String = chars[i + 1..akhir].iter().collect();
                let noise = match kata_kunci {
                    None => true,
                    Some(kunci) => {
                        let kecil = isi.to_lowercase();
                        kunci.iter().any(|k| kecil.contains(k))
                    }
                };
                if noise {
                    i = akhir + 1;
                    continue;
                }
            }
        }

        out.push(c);
        i += 1;
    }

    out
}

/// Membuang separator menggantung di pinggir dan merapikan spasi ganda.
fn rapikan_separator(teks: &str) -> String {
    let hasil = teks
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(|c: char| {
            matches!(
                c,
                '|' | '-' | '–' | '—' | '~' | '/' | '\\' | ':' | '·' | '"' | '\'' | '「' | '」'
            )
        })
        .trim()
        .to_string();

    hasil.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Mencari pasangan `(artis, judul)` dari judul video.
///
/// Dua pola yang ditangani: `Artis - Judul` (pemisah ASCII) dan
/// `Artis「Judul」` (pola unggahan Jepang/Tiongkok).
pub fn parse_artis_judul(judul: &str) -> Option<(String, String)> {
    // Pola kutipan Jepang/Tiongkok: アーティスト「曲名」
    for (buka, tutup) in [('「', '」'), ('『', '』')] {
        if let Some(awal) = judul.find(buka) {
            if let Some(akhir_rel) = judul[awal..].find(tutup) {
                let akhir = awal + akhir_rel;
                let artis = judul[..awal].trim();
                let judul_lagu = judul[awal + buka.len_utf8()..akhir].trim();
                if sah_artis(artis) && !judul_lagu.is_empty() {
                    return Some((artis.to_string(), bersihkan_judul(judul_lagu)));
                }
            }
        }
    }

    for pemisah in PEMISAH {
        if let Some((kiri, kanan)) = judul.split_once(pemisah) {
            let artis = kiri.trim();
            let judul_lagu = kanan.trim();
            if sah_artis(artis) && !judul_lagu.is_empty() {
                return Some((artis.to_string(), bersihkan_judul(judul_lagu)));
            }
        }
    }

    None
}

/// Nama artis yang masuk akal: tidak kosong, tidak kepanjangan, dan bukan deskripsi.
fn sah_artis(artis: &str) -> bool {
    let jumlah = artis.chars().count();
    !artis.is_empty() && jumlah <= 60 && !artis.contains("http")
}

/// Membangun metadata lengkap dari judul + nama channel mentah.
pub fn metadata_lagu(judul: &str, artis: &str) -> MetadataLagu {
    let tempo = deteksi_tempo_mod(judul);
    let judul_bersih = bersihkan_judul(judul);
    let artis_bersih = bersihkan_artis(artis);
    let parsed = parse_artis_judul(&judul_bersih);

    let (parsed_artist, parsed_title) = match parsed {
        Some((a, t)) => (Some(a), Some(t)),
        None => (None, None),
    };

    let judul_saja = parsed_title.clone().unwrap_or_else(|| judul_bersih.clone());

    MetadataLagu {
        judul_bersih,
        artis_bersih,
        parsed_artist,
        parsed_title,
        judul_saja,
        tempo,
    }
}

// ---------------------------------------------------------------------------
// 2. Kandidat kueri
// ---------------------------------------------------------------------------

/// Kandidat pasangan `(judul, artis)` untuk `/api/get` dan `/api/search`.
///
/// Urutannya sengaja begini: track resmi YTM dulu, lalu hasil parser, lalu versi
/// terbalik (unggahan JP/KR/CN yang menaruh judul di depan).
pub fn kandidat_pasangan(meta: &MetadataLagu) -> Vec<(String, String)> {
    let mut hasil: Vec<(String, String)> = Vec::new();
    let mut kunci: HashSet<String> = HashSet::new();

    let mut tambah = |judul: &str, artis: &str| {
        let judul = judul.trim();
        let artis = artis.trim();
        if judul.is_empty() || artis.is_empty() {
            return;
        }
        let k = format!("{}\u{1}{}", judul.to_lowercase(), artis.to_lowercase());
        if kunci.insert(k) {
            hasil.push((judul.to_string(), artis.to_string()));
        }
    };

    // 1. Jalur resmi YouTube Music — channel generik (lyrics/reuploader)
    //    justru merusak `/api/get`, jadi dilewati.
    let channel_layak = !artis_generik(&meta.artis_bersih);
    if channel_layak {
        tambah(&meta.judul_bersih, &meta.artis_bersih);
    }

    // 2. Hasil parser `Artis - Judul`.
    if let (Some(a), Some(t)) = (&meta.parsed_artist, &meta.parsed_title) {
        tambah(t, a);
        // 3. Versi terbalik untuk unggahan yang menaruh judul lebih dulu.
        tambah(a, t);
        // 4. Judul bersih + artis hasil parser (channel uploader tetap dipakai
        //    kalau judulnya tidak memuat nama artis).
        tambah(&meta.judul_bersih, a);
    }

    // 5. Judul tanpa semua kurung, sebagai upaya terakhir.
    let tanpa_kurung = bersihkan_judul_tanpa_kurung(&meta.judul_bersih);
    if tanpa_kurung != meta.judul_bersih {
        if channel_layak {
            tambah(&tanpa_kurung, &meta.artis_bersih);
        }
        if let Some(a) = &meta.parsed_artist {
            tambah(&tanpa_kurung, a);
        }
    }

    hasil
}

/// Kueri bebas `q=` untuk `/api/search`, dari yang paling spesifik.
pub fn kandidat_kueri(meta: &MetadataLagu) -> Vec<String> {
    let mut hasil: Vec<String> = Vec::new();
    let mut kunci: HashSet<String> = HashSet::new();

    let mut tambah = |teks: String| {
        let teks = teks.split_whitespace().collect::<Vec<_>>().join(" ");
        if teks.is_empty() {
            return;
        }
        if kunci.insert(teks.to_lowercase()) {
            hasil.push(teks);
        }
    };

    if !artis_generik(&meta.artis_bersih) {
        tambah(format!("{} {}", meta.artis_bersih, meta.judul_bersih));
    }

    if let (Some(a), Some(t)) = (&meta.parsed_artist, &meta.parsed_title) {
        tambah(format!("{t} {a}"));
        tambah(format!("{a} {t}"));
    }

    // Judul saja: penting untuk channel uploader/game yang namanya tidak relevan.
    tambah(meta.judul_saja.clone());
    if meta.judul_saja != meta.judul_bersih {
        tambah(meta.judul_bersih.clone());
    }

    hasil
}

// ---------------------------------------------------------------------------
// 3. Skor kandidat
// ---------------------------------------------------------------------------

/// Menormalkan teks untuk perbandingan: huruf kecil, tanpa tanda baca, spasi rapi.
fn normalisasi(teks: &str) -> String {
    let mut out = String::with_capacity(teks.len());
    for c in teks.chars() {
        if c.is_alphanumeric() {
            for kecil in c.to_lowercase() {
                out.push(kecil);
            }
        } else if c.is_whitespace() {
            out.push(' ');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn teks_lirik(item: &LrclibResponse) -> Option<(&str, bool)> {
    if let Some(synced) = item.synced_lyrics.as_deref() {
        if !synced.trim().is_empty() {
            return Some((synced, true));
        }
    }
    if let Some(plain) = item.plain_lyrics.as_deref() {
        if !plain.trim().is_empty() {
            return Some((plain, false));
        }
    }
    None
}

/// Skor kelayakan kandidat `/api/search`.
///
/// Format lirik menang dulu (synced > plain), lalu kemiripan judul/artis, lalu
/// durasi sebagai penalti lunak — MV dengan intro/outro panjang tidak dibuang,
/// hanya turun peringkat.
pub fn skor_kandidat(item: &LrclibResponse, meta: &MetadataLagu, durasi: Option<f64>) -> i32 {
    let Some((_, synced)) = teks_lirik(item) else {
        return i32::MIN;
    };

    let mut skor = if synced { 50 } else { 15 };

    if item.instrumental == Some(true) {
        skor -= 60;
    }

    let judul = normalisasi(item.track_name.as_deref().unwrap_or(""));
    let target_saja = normalisasi(&meta.judul_saja);
    let target_penuh = normalisasi(&meta.judul_bersih);

    if !judul.is_empty() {
        if judul == target_saja || judul == target_penuh {
            skor += 40;
        } else if cocok_sebagian(&judul, &target_saja) || cocok_sebagian(&judul, &target_penuh) {
            skor += 25;
        }
    }

    let artis = normalisasi(item.artist_name.as_deref().unwrap_or(""));
    if !artis.is_empty() {
        let target_artis = [
            normalisasi(&meta.artis_bersih),
            meta.parsed_artist
                .as_deref()
                .map(normalisasi)
                .unwrap_or_default(),
        ];
        if target_artis.iter().any(|t| !t.is_empty() && *t == artis) {
            skor += 25;
        } else if target_artis.iter().any(|t| cocok_sebagian(&artis, t)) {
            skor += 15;
        }
    }

    if let (Some(target), Some(kandidat)) = (durasi, item.duration) {
        if target > 0.0 && kandidat > 0.0 {
            if meta.tempo == TempoMod::Normal {
                let selisih = (target - kandidat).abs();
                skor += if selisih <= 5.0 {
                    25
                } else if selisih <= 15.0 {
                    10
                } else if selisih <= 35.0 {
                    0
                } else if selisih > 60.0 {
                    -30
                } else {
                    0
                };
            } else {
                // Sped up / slowed memang mengubah durasi 15–35%: penalti
                // absolut akan membuang versi studio yang justru benar.
                let relatif = (target - kandidat).abs() / kandidat;
                skor += if relatif <= 0.40 {
                    20
                } else if relatif <= 0.60 {
                    5
                } else {
                    0
                };
            }
        }
    }

    skor
}

/// Kecocokan longgar, tapi tidak untuk target kosong.
fn cocok_sebagian(a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && (a.contains(b) || b.contains(a))
}

/// Rentang rasio durasi yang masuk akal untuk tiap modifikasi tempo.
fn rasio_tempo_masuk_akal(tempo: TempoMod, rasio: f64) -> bool {
    match tempo {
        TempoMod::Normal => false,
        TempoMod::SpedUp => (0.62..=0.96).contains(&rasio),
        TempoMod::Slowed => (1.04..=1.45).contains(&rasio),
    }
}

/// Menyesuaikan seluruh timestamp LRC dengan `rasio` (dipakai untuk sped up /
/// slowed). Lagu normal tidak pernah masuk ke sini.
pub fn skalakan_lrc(lrc: &str, rasio: f64) -> String {
    if !(rasio.is_finite() && rasio > 0.0 && (rasio - 1.0).abs() > f64::EPSILON) {
        return lrc.to_string();
    }

    lrc.split_inclusive('\n')
        .map(|baris| {
            let (isi, akhir) = match baris.strip_suffix('\n') {
                Some(t) => (t, "\n"),
                None => (baris, ""),
            };
            let (isi, akhir) = match isi.strip_suffix('\r') {
                Some(t) => (t, "\r\n"),
                None => (isi, akhir),
            };
            format!("{}{akhir}", skalakan_baris(isi, rasio))
        })
        .collect()
}

fn skalakan_baris(baris: &str, rasio: f64) -> String {
    let chars: Vec<char> = baris.chars().collect();
    let mut out = String::with_capacity(baris.len());
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '[' {
            if let Some(offset) = chars[i + 1..].iter().position(|c| *c == ']') {
                let akhir = i + 1 + offset;
                let isi: String = chars[i + 1..akhir].iter().collect();
                if let Some(ms) = parse_stempel_ms(&isi) {
                    out.push_str(&format_stempel((ms as f64 * rasio).round() as i64, &isi));
                    i = akhir + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }

    out
}

/// `mm:ss.xx` / `mm:ss.xxx` -> milidetik. Tag non-waktu (`ar:`) menghasilkan None.
fn parse_stempel_ms(isi: &str) -> Option<i64> {
    let (menit, sisa) = isi.split_once(':')?;
    let menit: i64 = menit.trim().parse().ok()?;
    let (detik, pecahan) = match sisa.split_once(['.', ':']) {
        Some((d, p)) => (d, Some(p)),
        None => (sisa, None),
    };
    let detik: i64 = detik.trim().parse().ok()?;
    let ms = match pecahan {
        Some(p) if !p.is_empty() => {
            let digit: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
            let nilai: i64 = digit.parse().ok()?;
            match digit.len() {
                1 => nilai * 100,
                2 => nilai * 10,
                _ => nilai / 10,
            }
        }
        _ => 0,
    };
    Some(menit * 60_000 + detik * 1_000 + ms)
}

fn format_stempel(ms: i64, asal: &str) -> String {
    let ms = ms.max(0);
    let menit = ms / 60_000;
    let detik = (ms % 60_000) / 1_000;
    let sisa = ms % 1_000;
    let tiga_digit = asal
        .rsplit_once('.')
        .map(|(_, p)| p.chars().filter(|c| c.is_ascii_digit()).count())
        .unwrap_or(0)
        == 3;
    if tiga_digit {
        format!("[{menit:02}:{detik:02}.{sisa:03}]")
    } else {
        format!("[{menit:02}:{detik:02}.{:02}]", sisa / 10)
    }
}

/// Pilih kandidat terbaik. Instrumental diabaikan selama masih ada pilihan lain.
fn pilih_terbaik<'a>(
    items: &'a [LrclibResponse],
    meta: &MetadataLagu,
    durasi: Option<f64>,
    abaikan_instrumental: bool,
) -> Option<&'a LrclibResponse> {
    items
        .iter()
        .filter(|it| !abaikan_instrumental || it.instrumental != Some(true))
        .map(|it| (skor_kandidat(it, meta, durasi), it))
        .filter(|(skor, _)| *skor >= SKOR_MINIMUM)
        .max_by_key(|(skor, it)| (*skor, it.synced_lyrics.is_some() as i32))
        .map(|(_, it)| it)
}

fn cari_yang_layak<'a>(
    items: &'a [LrclibResponse],
    meta: &MetadataLagu,
    durasi: Option<f64>,
) -> Option<&'a LrclibResponse> {
    pilih_terbaik(items, meta, durasi, true).or_else(|| pilih_terbaik(items, meta, durasi, false))
}

// ---------------------------------------------------------------------------
// 4. Waterfall resolusi otomatis
// ---------------------------------------------------------------------------

/// Mengambil lirik dari LRCLIB untuk satu track.
///
/// Bertingkat: `/api/get` (track resmi) -> `/api/search` per pasangan -> `q=`
/// bebas. Berhenti di tahap pertama yang menghasilkan kandidat layak.
pub async fn fetch_lrclib(
    title: &str,
    artist: &str,
    duration_secs: Option<f64>,
) -> Result<Option<String>, String> {
    let client = crate::http_client::new_client_builder()
        .user_agent(USER_AGENT)
        .timeout(TIMEOUT_PERMINTAAN)
        .build()
        .map_err(|e| format!("Gagal inisialisasi HTTP client: {e}"))?;

    let meta = metadata_lagu(title, artist);
    let mulai = Instant::now();
    let mut jumlah = 0usize;
    let mut sudah: HashSet<String> = HashSet::new();

    // Tahap 1: /api/get, pencocokan persis dengan durasi bulat.
    for (judul, artis) in kandidat_pasangan(&meta) {
        if jumlah >= MAKS_PERMINTAAN || mulai.elapsed() > ANGGARAN_TOTAL {
            break;
        }
        jumlah += 1;

        let durasi_teks;
        let mut query: Vec<(&str, &str)> = vec![("track_name", &judul), ("artist_name", &artis)];
        // Sped up / slowed: durasi track tidak sama dengan versi studio, jadi
        // parameter `duration` justru membuat `/api/get` 404.
        if meta.tempo == TempoMod::Normal {
            if let Some(d) = duration_secs.filter(|d| *d > 0.0) {
                durasi_teks = format!("{}", d.round() as i64);
                query.push(("duration", &durasi_teks));
            }
        }

        let kunci = format!("get?{judul}\u{1}{artis}");
        if !sudah.insert(kunci) {
            continue;
        }

        let Ok(res) = client
            .get(format!("{LRCLIB_API_BASE}/get"))
            .query(&query)
            .send()
            .await
        else {
            continue;
        };
        if !res.status().is_success() {
            continue;
        }
        let Ok(data) = res.json::<LrclibResponse>().await else {
            continue;
        };
        if let Some(teks) = siapkan_teks(&data, &meta, duration_secs) {
            return Ok(Some(teks));
        }
    }

    // Tahap 2: /api/search dengan track_name + artist_name (tanpa durasi ketat).
    for (judul, artis) in kandidat_pasangan(&meta) {
        if let Some(teks) = cari_dan_pilih(
            &client,
            &[("track_name", &judul), ("artist_name", &artis)],
            &meta,
            duration_secs,
            &mut sudah,
            &mut jumlah,
            mulai,
        )
        .await
        {
            return Ok(Some(teks));
        }
    }

    // Tahap 3: kueri bebas `q=`, termasuk judul saja tanpa nama channel.
    for q in kandidat_kueri(&meta) {
        if let Some(teks) = cari_dan_pilih(
            &client,
            &[("q", &q)],
            &meta,
            duration_secs,
            &mut sudah,
            &mut jumlah,
            mulai,
        )
        .await
        {
            return Ok(Some(teks));
        }
    }

    Ok(None)
}

#[allow(clippy::too_many_arguments)]
async fn cari_dan_pilih(
    client: &reqwest::Client,
    params: &[(&str, &str)],
    meta: &MetadataLagu,
    durasi: Option<f64>,
    sudah: &mut HashSet<String>,
    jumlah: &mut usize,
    mulai: Instant,
) -> Option<String> {
    if *jumlah >= MAKS_PERMINTAAN || mulai.elapsed() > ANGGARAN_TOTAL {
        return None;
    }

    let kunci = format!(
        "search?{}",
        params
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&")
    );
    if !sudah.insert(kunci) {
        return None;
    }
    *jumlah += 1;

    let res = client
        .get(format!("{LRCLIB_API_BASE}/search"))
        .query(params)
        .send()
        .await
        .ok()?;
    if !res.status().is_success() {
        return None;
    }
    let items = res.json::<Vec<LrclibResponse>>().await.ok()?;

    cari_yang_layak(&items, meta, durasi).and_then(|it| siapkan_teks(it, meta, durasi))
}

/// Teks final untuk satu kandidat: dipangkas, dan timestamp diskalakan bila
/// track ini `SpedUp`/`Slowed` dan durasi LRCLIB memberi rasio yang masuk akal.
fn siapkan_teks(
    item: &LrclibResponse,
    meta: &MetadataLagu,
    durasi_track: Option<f64>,
) -> Option<String> {
    let (teks, synced) = teks_lirik(item)?;
    let teks = teks.trim();
    if !synced || meta.tempo == TempoMod::Normal {
        return Some(teks.to_string());
    }

    let (Some(track), Some(lrclib)) = (durasi_track, item.duration) else {
        return Some(teks.to_string());
    };
    if track <= 0.0 || lrclib <= 0.0 {
        return Some(teks.to_string());
    }

    let rasio = track / lrclib;
    if rasio_tempo_masuk_akal(meta.tempo, rasio) {
        Some(skalakan_lrc(teks, rasio))
    } else {
        Some(teks.to_string())
    }
}

// ---------------------------------------------------------------------------
// 5. Pencarian manual (panel CARI LIRIK)
// ---------------------------------------------------------------------------

/// Mencari kandidat lirik untuk panel manual.
///
/// Dipicu klik user, jadi tidak butuh setting opt-in. Hasil sudah diurutkan
/// dengan skor yang sama seperti jalur otomatis, sehingga item teratas adalah
/// yang paling mungkin cocok.
pub async fn cari_lrclib(
    query: &str,
    duration_secs: Option<f64>,
) -> Result<Vec<KandidatLirik>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }

    let client = crate::http_client::new_client_builder()
        .user_agent(USER_AGENT)
        .timeout(TIMEOUT_PERMINTAAN)
        .build()
        .map_err(|e| format!("Gagal inisialisasi HTTP client: {e}"))?;

    let res = client
        .get(format!("{LRCLIB_API_BASE}/search"))
        .query(&[("q", q)])
        .send()
        .await
        .map_err(|e| format!("Gagal menghubungi LRCLIB: {e}"))?;

    if !res.status().is_success() {
        return Err(format!(
            "LRCLIB menolak permintaan (HTTP {})",
            res.status().as_u16()
        ));
    }

    let items = res
        .json::<Vec<LrclibResponse>>()
        .await
        .map_err(|e| format!("Respons LRCLIB tidak dapat dibaca: {e}"))?;

    // Metadata dari kueri dipakai sebagai pembanding skor.
    let meta = metadata_lagu(q, "");

    let mut hasil: Vec<(i32, KandidatLirik)> = items
        .into_iter()
        .filter_map(|item| {
            let (teks, synced) = teks_lirik(&item)?;
            // Kloning dulu supaya pinjaman ke `item` berakhir sebelum field-nya dipindah.
            let lrc = teks.trim().to_string();
            let skor = skor_kandidat(&item, &meta, duration_secs);
            Some((
                skor,
                KandidatLirik {
                    id: item.id,
                    track_name: item.track_name.unwrap_or_default(),
                    artist_name: item.artist_name.unwrap_or_default(),
                    album_name: item.album_name,
                    duration: item.duration,
                    instrumental: item.instrumental.unwrap_or(false),
                    synced,
                    lrc,
                },
            ))
        })
        .collect();

    hasil.sort_by_key(|(skor, _)| -skor);
    hasil.truncate(MAKS_HASIL_MANUAL);

    Ok(hasil.into_iter().map(|(_, k)| k).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kandidat(
        judul: &str,
        artis: &str,
        durasi: f64,
        synced: Option<&str>,
        instrumental: bool,
    ) -> LrclibResponse {
        LrclibResponse {
            id: None,
            track_name: Some(judul.to_string()),
            artist_name: Some(artis.to_string()),
            album_name: None,
            duration: Some(durasi),
            instrumental: Some(instrumental),
            plain_lyrics: if synced.is_none() {
                Some("lirik polos".to_string())
            } else {
                None
            },
            synced_lyrics: synced.map(str::to_string),
        }
    }

    #[test]
    fn test_bersihkan_artis() {
        assert_eq!(bersihkan_artis("Artist - Topic"), "Artist");
        assert_eq!(bersihkan_artis("Artist VEVO"), "Artist");
        assert_eq!(bersihkan_artis("Artist Official"), "Artist");
        assert_eq!(bersihkan_artis("Artist Official Channel"), "Artist");
        assert_eq!(bersihkan_artis("Sony Music"), "Sony");
        assert_eq!(bersihkan_artis("  mr kitty  "), "mr kitty");
    }

    #[test]
    fn test_bersihkan_judul() {
        assert_eq!(
            bersihkan_judul("【MV】YOASOBI - Racing into the Night (Official Music Video)"),
            "YOASOBI - Racing into the Night"
        );
        assert_eq!(
            bersihkan_judul("house of memories [4K] [Lyrics]"),
            "house of memories"
        );
        assert_eq!(bersihkan_judul("Song (Short Ver.)"), "Song");
        assert_eq!(bersihkan_judul("Song 〔TV size〕"), "Song");
        // Kurung yang bukan noise dipertahankan.
        assert_eq!(
            bersihkan_judul("Song (feat. Hatsune Miku)"),
            "Song (feat. Hatsune Miku)"
        );
        assert_eq!(bersihkan_judul("| Song |"), "Song");
    }

    #[test]
    fn test_bersihkan_judul_tanpa_kurung() {
        assert_eq!(
            bersihkan_judul_tanpa_kurung("Song (feat. Hatsune Miku) [MV]"),
            "Song"
        );
    }

    #[test]
    fn test_parse_artis_judul() {
        assert_eq!(
            parse_artis_judul("YOASOBI - Racing into the Night"),
            Some(("YOASOBI".to_string(), "Racing into the Night".to_string()))
        );
        assert_eq!(
            parse_artis_judul("Panic! At The Disco — House of Memories"),
            Some((
                "Panic! At The Disco".to_string(),
                "House of Memories".to_string()
            ))
        );
        assert_eq!(
            parse_artis_judul("YOASOBI「夜に駆ける」"),
            Some(("YOASOBI".to_string(), "夜に駆ける".to_string()))
        );
        assert_eq!(parse_artis_judul("Just a Title"), None);
    }

    #[test]
    fn test_kandidat_pasangan_urutan() {
        let meta = metadata_lagu(
            "【MV】mr kitty - after dark (Official Music Video)",
            "bluuthetic",
        );
        let pasangan = kandidat_pasangan(&meta);
        // Jalur resmi dulu: judul bersih + nama channel.
        assert_eq!(
            pasangan[0],
            (
                "mr kitty - after dark".to_string(),
                "bluuthetic".to_string()
            )
        );
        // Lalu hasil parser, lalu versi terbalik.
        assert!(pasangan.contains(&("after dark".to_string(), "mr kitty".to_string())));
        assert!(pasangan.contains(&("mr kitty".to_string(), "after dark".to_string())));
    }

    #[test]
    fn test_kandidat_kueri_menyertakan_judul_saja() {
        let meta = metadata_lagu("Mr Kitty - After Dark [MV]", "Some Game Channel");
        let kueri: Vec<String> = kandidat_kueri(&meta)
            .into_iter()
            .map(|k| k.to_lowercase())
            .collect();
        assert!(kueri.contains(&"after dark".to_string()));
        assert!(kueri.contains(&"mr kitty after dark".to_string()));
    }

    #[test]
    fn test_skor_synced_menang_atas_plain() {
        let meta = metadata_lagu("Artist - Song", "Artist - Topic");
        let durasi = Some(200.0);
        let synced = kandidat("Song", "Artist", 201.0, Some("[00:01.00]lirik"), false);
        let plain = kandidat("Song", "Artist", 201.0, None, false);
        assert!(skor_kandidat(&synced, &meta, durasi) > skor_kandidat(&plain, &meta, durasi));
    }

    #[test]
    fn test_skor_durasi_lunak_bukan_tolak() {
        let meta = metadata_lagu("Artist - Song", "Artist");
        let dekat = kandidat("Song", "Artist", 200.0, Some("[00:01.00]x"), false);
        let mv = kandidat("Song", "Artist", 225.0, Some("[00:01.00]x"), false);
        let jauh = kandidat("Song", "Artist", 300.0, Some("[00:01.00]x"), false);
        let skor_dekat = skor_kandidat(&dekat, &meta, Some(200.0));
        let skor_mv = skor_kandidat(&mv, &meta, Some(200.0));
        let skor_jauh = skor_kandidat(&jauh, &meta, Some(200.0));
        assert!(skor_dekat > skor_mv);
        assert!(skor_mv > skor_jauh);
        // MV dengan intro 25 detik tetap layak.
        assert!(skor_mv >= SKOR_MINIMUM);
    }

    #[test]
    fn test_instrumental_diabaikan() {
        let meta = metadata_lagu("Artist - Song", "Artist");
        let items = vec![
            kandidat("Song", "Artist", 200.0, Some("[00:01.00]x"), true),
            kandidat("Song", "Artist", 200.0, None, false),
        ];
        let terpilih = cari_yang_layak(&items, &meta, Some(200.0)).expect("ada kandidat");
        assert_eq!(terpilih.instrumental, Some(false));
    }

    #[test]
    fn test_tidak_ada_lirik_ditolak() {
        let meta = metadata_lagu("Artist - Song", "Artist");
        let kosong = LrclibResponse {
            id: None,
            track_name: Some("Song".into()),
            artist_name: Some("Artist".into()),
            album_name: None,
            duration: Some(200.0),
            instrumental: Some(true),
            plain_lyrics: None,
            synced_lyrics: None,
        };
        assert_eq!(skor_kandidat(&kosong, &meta, Some(200.0)), i32::MIN);
        assert!(cari_yang_layak(&[kosong], &meta, Some(200.0)).is_none());
    }

    #[test]
    fn test_judul_youtube_berisik_bersih() {
        assert_eq!(
            bersihkan_judul("Artist - Song (Official Music Video) [4K] | Lyrics"),
            "Artist - Song"
        );
        assert_eq!(
            bersihkan_judul("Artist – Song (Official Lyric Video) HD"),
            "Artist – Song"
        );
        assert_eq!(
            bersihkan_judul("【MV】Artist - Song (Color Coded Lyrics) Sub Indo"),
            "Artist - Song"
        );
        assert_eq!(bersihkan_judul("Song (Visualizer) [Full Song]"), "Song");
        assert_eq!(bersihkan_judul("Song (Audio) 4K"), "Song");
        assert_eq!(
            bersihkan_judul("Song (feat. Hatsune Miku)"),
            "Song (feat. Hatsune Miku)"
        );
    }

    #[test]
    fn test_channel_generik_bukan_artis() {
        assert!(artis_generik(""));
        assert!(artis_generik("TikTok Songs"));
        assert!(artis_generik("Lyrics"));
        assert!(artis_generik("Music Records Official"));
        assert!(!artis_generik("mr kitty"));
        assert!(!artis_generik("Panic! At The Disco"));

        let meta = metadata_lagu("Song Title [MV]", "Lyrics");
        let pasangan = kandidat_pasangan(&meta);
        assert!(
            pasangan.iter().all(|(_, a)| a != "Lyrics"),
            "channel generik tidak boleh jadi artis: {pasangan:?}"
        );
        let kueri = kandidat_kueri(&meta);
        assert!(kueri
            .iter()
            .all(|q| !q.to_lowercase().starts_with("lyrics ")));
        assert!(kueri.iter().any(|q| q.eq_ignore_ascii_case("song title")));
    }

    #[test]
    fn test_deteksi_tempo_mod() {
        assert_eq!(deteksi_tempo_mod("Artist - Song"), TempoMod::Normal);
        assert_eq!(
            deteksi_tempo_mod("Artist - Song (Sped Up)"),
            TempoMod::SpedUp
        );
        assert_eq!(deteksi_tempo_mod("Song speed up version"), TempoMod::SpedUp);
        assert_eq!(deteksi_tempo_mod("Song nighcore"), TempoMod::Normal);
        assert_eq!(deteksi_tempo_mod("Song (Nightcore)"), TempoMod::SpedUp);
        assert_eq!(
            deteksi_tempo_mod("Song (Slowed + Reverb)"),
            TempoMod::Slowed
        );
        assert_eq!(deteksi_tempo_mod("Song slowed down"), TempoMod::Slowed);
        assert_eq!(deteksi_tempo_mod("Song reverb version"), TempoMod::Slowed);
        assert_eq!(deteksi_tempo_mod("Song [8D Audio]"), TempoMod::Slowed);
        assert_eq!(deteksi_tempo_mod("Song Pitched"), TempoMod::SpedUp);
    }

    #[test]
    fn test_kueri_bebas_dari_penanda_tempo() {
        let meta = metadata_lagu("Artist - Song (Sped Up)", "Some Channel");
        assert_eq!(meta.tempo, TempoMod::SpedUp);
        assert_eq!(meta.judul_saja, "Song");
        assert!(kandidat_kueri(&meta)
            .iter()
            .all(|q| !q.to_lowercase().contains("sped")));

        let meta = metadata_lagu("Artist - Song slowed reverb", "Some Channel");
        assert_eq!(meta.tempo, TempoMod::Slowed);
        assert_eq!(meta.judul_bersih, "Artist - Song");
    }

    #[test]
    fn test_skor_durasi_adaptif_tempo() {
        let normal = metadata_lagu("Artist - Song", "Artist");
        let sped = metadata_lagu("Artist - Song (Sped Up)", "Artist");
        assert_eq!(sped.tempo, TempoMod::SpedUp);

        // Track sped up ~35% lebih pendek dari versi studio di LRCLIB.
        let studio = kandidat("Song", "Artist", 200.0, Some("[00:01.00]x"), false);
        let skor_normal = skor_kandidat(&studio, &normal, Some(130.0));
        let skor_sped = skor_kandidat(&studio, &sped, Some(130.0));
        assert!(
            skor_sped > skor_normal,
            "durasi harus dilonggarkan untuk sped up ({skor_sped} vs {skor_normal})"
        );
        assert!(skor_sped >= SKOR_MINIMUM);

        // Slowed ~20% lebih panjang juga tetap layak.
        let slowed = metadata_lagu("Artist - Song (Slowed + Reverb)", "Artist");
        assert!(skor_kandidat(&studio, &slowed, Some(240.0)) >= SKOR_MINIMUM);
    }

    #[test]
    fn test_skala_timestamp_spedup_dan_slowed() {
        let studio = kandidat(
            "Song",
            "Artist",
            200.0,
            Some("[00:20.00]satu\n[01:00.50]dua"),
            false,
        );

        let sped = metadata_lagu("Artist - Song (Sped Up)", "Artist");
        let teks = super::siapkan_teks(&studio, &sped, Some(160.0)).expect("lirik");
        assert_eq!(teks, "[00:16.00]satu\n[00:48.40]dua");

        let slowed = metadata_lagu("Artist - Song (Slowed + Reverb)", "Artist");
        let teks = super::siapkan_teks(&studio, &slowed, Some(240.0)).expect("lirik");
        assert_eq!(teks, "[00:24.00]satu\n[01:12.60]dua");
    }

    #[test]
    fn test_tempo_normal_tidak_diskalakan() {
        let studio = kandidat("Song", "Artist", 200.0, Some("[00:20.00]satu"), false);
        let normal = metadata_lagu("Artist - Song", "Artist");
        let teks = super::siapkan_teks(&studio, &normal, Some(100.0)).expect("lirik");
        assert_eq!(teks, "[00:20.00]satu");
        assert_eq!(skalakan_lrc("[00:20.00]x", 0.8), "[00:16.00]x");
    }

    #[test]
    fn test_rasio_tidak_masuk_akal_tidak_diskalakan() {
        let studio = kandidat("Song", "Artist", 200.0, Some("[00:20.00]satu"), false);
        let sped = metadata_lagu("Artist - Song (Sped Up)", "Artist");
        // 100/200 = 0.5 → di bawah rentang 0.62..=0.96.
        let teks = super::siapkan_teks(&studio, &sped, Some(100.0)).expect("lirik");
        assert_eq!(teks, "[00:20.00]satu");
        assert!(!rasio_tempo_masuk_akal(TempoMod::Normal, 1.0));
    }

    #[test]
    fn test_skala_lrc_multi_stempel() {
        assert_eq!(
            skalakan_lrc("[00:10.00][00:20.00] lirik sama", 0.8),
            "[00:08.00][00:16.00] lirik sama"
        );
        // Tag metadata tidak diubah.
        assert_eq!(skalakan_lrc("[ar:Artist]", 0.8), "[ar:Artist]");
    }
}
