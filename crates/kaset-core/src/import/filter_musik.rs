//! Penyaring "bukan musik" untuk YouTube Liked (v1.3.0 Batch 1, poin #6).
//!
//! Modul ini murni: tanpa jaringan dan tanpa database, jadi seluruh aturannya
//! bisa diuji dengan tabel contoh. Dua jalur memakainya:
//!
//! 1. **Saat sinkronisasi** ([`nilai_video`]): metadata lengkap dari YouTube
//!    Data API (kategori, tag, deskripsi, channel, durasi).
//! 2. **Pindai ulang entri tersimpan** ([`nilai_tersimpan`]): hanya judul,
//!    artis, dan durasi yang ada di SQLite. Info kategori/channel sudah hilang
//!    (akhiran " - Topic" dibuang saat disimpan), jadi jalur ini sengaja lebih
//!    konservatif supaya lagu sah tidak ikut terhapus.
//!
//! ## Tiga mode
//!
//! | Mode | Perilaku |
//! |------|----------|
//! | `Mati` (`off`) | Semua video ≤ 30 menit lolos (live/durasi 0 tetap ditolak). |
//! | `Seimbang` (`balanced`) | 45 dtk – 20 mnt, bukan Shorts, channel Topic/VEVO langsung lolos, selain itu wajib kategori Musik + bebas frasa non-musik. |
//! | `Ketat` (`strict`) | 60 dtk – 12 mnt, kategori Musik wajib (kecuali Topic), VEVO ikut diperiksa kata kunci, kata kunci "lemah" ditolak di mana pun, dan kompilasi/livestream ditolak. |
//!
//! ## Kenapa kata kunci dibagi "kuat" dan "lemah"
//!
//! Judul lagu asli sering memuat kata yang juga dipakai video non-musik
//! ("Reaction", "Interview", "Lesson Learned"). Menolak semua kecocokan kata
//! tunggal akan membuang lagu sah. Karena itu:
//!
//! - **Frasa kuat** ("reaction to", "tutorial", "podcast", "gameplay", …) hampir
//!   tidak pernah muncul di judul lagu → selalu ditolak.
//! - **Kata lemah** ("reaction", "interview", "teaser", …) hanya ditolak bila
//!   berada di posisi *label* — di dalam tanda kurung `( [ {` atau sebagai
//!   segmen berdiri sendiri di antara pemisah (`|`, ` - `, `:`). "Lesson
//!   Learned" lolos; "Lagu Baru (Teaser)" ditolak. Mode `Ketat` menolak kata
//!   lemah di mana saja, kecuali judul intinya memang hanya kata itu
//!   ("Reaction (Official Video)" tetap lolos).

use std::fmt;

use crate::models::Track;

const MIN_SEIMBANG_MS: u64 = 45_000;
const MAX_SEIMBANG_MS: u64 = 1_200_000;
const MIN_KETAT_MS: u64 = 60_000;
const MAX_KETAT_MS: u64 = 720_000;
const MAX_MATI_MS: u64 = 1_800_000;

/// Frasa yang (hampir) tidak pernah ada di judul lagu. Selalu ditolak di mode
/// `Seimbang`/`Ketat` untuk channel non-resmi, tanpa perlindungan penanda musik.
const FRASA_KUAT: &[&str] = &[
    "reaction to",
    "reacts to",
    "react to",
    "reacting to",
    "reaction video",
    "full episode",
    "podcast",
    "tutorial",
    "how to play",
    "how to sing",
    "how to make",
    "how to draw",
    "gameplay",
    "walkthrough",
    "let's play",
    "lets play",
    "unboxing",
    "vlog",
    "vlogs",
    "fancam",
    "documentary",
    "mukbang",
    "interview with",
    "q&a",
    "q & a",
    "behind the scenes",
    "making of",
    "official trailer",
    "movie trailer",
    "game trailer",
    "official teaser",
    "teaser trailer",
    "review",
    "reviews",
];

/// Kata yang bisa jadi judul lagu sah. Hanya ditolak di posisi label (mode
/// `Seimbang`) atau di mana saja kecuali judul inti (mode `Ketat`).
const KATA_LEMAH: &[&str] = &[
    "reaction",
    "reacts",
    "lesson",
    "lessons",
    "interview",
    "breakdown",
    "teaser",
    "trailer",
    "parody",
    "explained",
    "recap",
];

/// Penanda "ini rilisan lagu" yang dibuang saat menghitung judul inti.
const PENANDA_MUSIK: &[&str] = &[
    "official music video",
    "official lyric video",
    "official video",
    "official audio",
    "official visualizer",
    "official visualiser",
    "official mv",
    "lyric video",
    "lyrics",
    "visualizer",
    "visualiser",
    "m/v",
];

/// Pola kompilasi/livestream yang hanya ditolak di mode `Ketat`.
const POLA_KOMPILASI: &[&str] = &[
    "full album",
    "compilation",
    "nonstop",
    "non-stop",
    "non stop",
    "megamix",
    "livestream",
    "live stream",
    "24/7",
    "playlist",
];

/// Mode penyaring YouTube Liked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModeFilter {
    Mati,
    #[default]
    Seimbang,
    Ketat,
}

impl ModeFilter {
    /// Kunci pengaturan SQLite: filter aktif atau tidak ("1"/"0"). Nama lama
    /// dipertahankan supaya pengaturan pengguna v1.2.0 tetap berlaku.
    pub const SETTING_AKTIF: &'static str = "yt_liked_music_only";
    /// Kunci pengaturan SQLite: mode saat aktif ("balanced"/"strict").
    pub const SETTING_MODE: &'static str = "yt_liked_filter_mode";

    pub fn aktif(self) -> bool {
        self != ModeFilter::Mati
    }

    /// Kode stabil lintas bahasa/FFI: `off` | `balanced` | `strict`.
    pub fn kode(self) -> &'static str {
        match self {
            ModeFilter::Mati => "off",
            ModeFilter::Seimbang => "balanced",
            ModeFilter::Ketat => "strict",
        }
    }

    /// Label singkat untuk UI.
    pub fn label(self) -> &'static str {
        match self {
            ModeFilter::Mati => "MATI",
            ModeFilter::Seimbang => "SEIMBANG",
            ModeFilter::Ketat => "KETAT",
        }
    }

    /// Terima kode (`off`/`balanced`/`strict`) dan nama Indonesia (`mati`/`seimbang`/`ketat`).
    pub fn dari_kode(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" | "mati" => Some(ModeFilter::Mati),
            "balanced" | "seimbang" => Some(ModeFilter::Seimbang),
            "strict" | "ketat" => Some(ModeFilter::Ketat),
            _ => None,
        }
    }

    /// Gabungkan dua pengaturan tersimpan. Saklar lama `yt_liked_music_only`
    /// = `0` berarti `Mati`; bila `1`, mode diambil dari `yt_liked_filter_mode`
    /// dan nilai yang kosong/tidak dikenal jatuh ke `Seimbang`.
    pub fn dari_pengaturan(aktif: bool, mode: Option<&str>) -> Self {
        if !aktif {
            return ModeFilter::Mati;
        }
        mode.and_then(ModeFilter::dari_kode)
            .filter(|m| m.aktif())
            .unwrap_or(ModeFilter::Seimbang)
    }

    /// Mode untuk aksi pembersihan manual: tidak pernah `Mati` (pengguna
    /// sengaja memintanya, jadi minimal `Seimbang`).
    pub fn atau_seimbang(self) -> Self {
        if self == ModeFilter::Mati {
            ModeFilter::Seimbang
        } else {
            self
        }
    }

    /// Putaran tombol UI: Mati → Seimbang → Ketat → Mati.
    pub fn berikutnya(self) -> Self {
        match self {
            ModeFilter::Mati => ModeFilter::Seimbang,
            ModeFilter::Seimbang => ModeFilter::Ketat,
            ModeFilter::Ketat => ModeFilter::Mati,
        }
    }
}

/// Alasan sebuah entri dianggap bukan musik.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlasanTolak {
    Shorts,
    TerlaluPendek,
    TerlaluPanjang,
    DurasiTakDiketahui,
    SiaranLangsung,
    BukanKategoriMusik,
    KataKunci(String),
    /// Video dihapus/privat atau metadatanya tidak lengkap.
    TidakTersedia,
}

impl AlasanTolak {
    /// Kode stabil (tidak diterjemahkan) untuk FFI/log.
    pub fn kode(&self) -> &'static str {
        match self {
            AlasanTolak::Shorts => "shorts",
            AlasanTolak::TerlaluPendek => "terlalu_pendek",
            AlasanTolak::TerlaluPanjang => "terlalu_panjang",
            AlasanTolak::DurasiTakDiketahui => "durasi_tak_diketahui",
            AlasanTolak::SiaranLangsung => "siaran_langsung",
            AlasanTolak::BukanKategoriMusik => "bukan_kategori_musik",
            AlasanTolak::KataKunci(_) => "kata_kunci",
            AlasanTolak::TidakTersedia => "tidak_tersedia",
        }
    }

    /// Penjelasan singkat berbahasa Indonesia untuk daftar pratinjau.
    pub fn label(&self) -> String {
        match self {
            AlasanTolak::Shorts => "Shorts".to_string(),
            AlasanTolak::TerlaluPendek => "Terlalu pendek".to_string(),
            AlasanTolak::TerlaluPanjang => "Terlalu panjang".to_string(),
            AlasanTolak::DurasiTakDiketahui => "Durasi tidak diketahui".to_string(),
            AlasanTolak::SiaranLangsung => "Siaran langsung".to_string(),
            AlasanTolak::BukanKategoriMusik => "Bukan kategori musik".to_string(),
            AlasanTolak::KataKunci(k) => format!("Kata kunci: {k}"),
            AlasanTolak::TidakTersedia => "Video tidak tersedia".to_string(),
        }
    }
}

impl fmt::Display for AlasanTolak {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label())
    }
}

/// Metadata satu video dari YouTube Data API.
#[derive(Debug, Clone, Copy, Default)]
pub struct MetaVideo<'a> {
    pub judul: &'a str,
    pub channel: &'a str,
    pub deskripsi: Option<&'a str>,
    pub tag: &'a [String],
    pub kategori: Option<&'a str>,
    pub durasi_ms: Option<u64>,
    pub siaran_langsung: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JenisChannel {
    Topic,
    Vevo,
    Lain,
}

fn jenis_channel(channel: &str) -> JenisChannel {
    let lower = channel.trim().to_lowercase();
    if lower.ends_with(" - topic") {
        JenisChannel::Topic
    } else if lower.ends_with("vevo") {
        JenisChannel::Vevo
    } else {
        JenisChannel::Lain
    }
}

/// Judul huruf kecil dengan apostrof melengkung dinormalkan.
fn kecil(judul: &str) -> String {
    judul.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'")
}

/// Cari `frasa` sebagai kata utuh (batas = karakter non-alfanumerik).
fn ada_frasa(lower: &str, frasa: &str) -> bool {
    if frasa.is_empty() {
        return false;
    }
    lower.match_indices(frasa).any(|(i, m)| {
        let kiri = lower[..i].chars().next_back();
        let kanan = lower[i + m.len()..].chars().next();
        !kiri.is_some_and(char::is_alphanumeric) && !kanan.is_some_and(char::is_alphanumeric)
    })
}

/// Huruf/angka saja, dipisah satu spasi.
fn normal(s: &str) -> String {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Isi semua grup kurung terluar: `(..)`, `[..]`, `{..}`.
fn isi_kurung(lower: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut kedalaman = 0usize;
    let mut buf = String::new();
    for c in lower.chars() {
        match c {
            '(' | '[' | '{' => {
                if kedalaman > 0 {
                    buf.push(c);
                }
                kedalaman += 1;
            }
            ')' | ']' | '}' => {
                if kedalaman > 0 {
                    kedalaman -= 1;
                    if kedalaman == 0 {
                        out.push(std::mem::take(&mut buf));
                    } else {
                        buf.push(c);
                    }
                }
            }
            _ if kedalaman > 0 => buf.push(c),
            _ => {}
        }
    }
    out
}

/// Judul tanpa penanda rilisan musik dan tanpa grup kurung.
fn judul_inti(lower: &str) -> String {
    let mut s = lower.to_string();
    for p in PENANDA_MUSIK {
        s = s.replace(p, " ");
    }
    let mut tanpa = String::with_capacity(s.len());
    let mut kedalaman = 0usize;
    for c in s.chars() {
        match c {
            '(' | '[' | '{' => kedalaman += 1,
            ')' | ']' | '}' => kedalaman = kedalaman.saturating_sub(1),
            _ if kedalaman == 0 => tanpa.push(c),
            _ => {}
        }
    }
    normal(&tanpa)
}

/// Kata lemah berada di posisi label: dalam kurung, atau segmen sendirian di
/// antara pemisah (`|`, ` - `, ` – `, ` — `, ` • `, `:`).
fn di_posisi_label(lower: &str, kata: &str) -> bool {
    if isi_kurung(lower).iter().any(|seg| ada_frasa(seg, kata)) {
        return true;
    }
    let datar = lower
        .replace(" - ", "|")
        .replace(" \u{2013} ", "|")
        .replace(" \u{2014} ", "|")
        .replace(" \u{2022} ", "|")
        .replace(':', "|");
    datar.contains('|') && datar.split('|').any(|seg| normal(seg) == kata)
}

fn kata_kunci_kuat(lower: &str) -> Option<&'static str> {
    FRASA_KUAT.iter().copied().find(|k| ada_frasa(lower, k))
}

fn kata_kunci_lemah(lower: &str, ketat: bool) -> Option<&'static str> {
    KATA_LEMAH.iter().copied().find(|k| {
        if !ada_frasa(lower, k) {
            return false;
        }
        if ketat {
            // Judul yang intinya memang kata itu ("Reaction (Official Video)")
            // adalah judul lagu, bukan label video.
            judul_inti(lower) != *k
        } else {
            di_posisi_label(lower, k)
        }
    })
}

/// "N hour(s)" dengan N 1..=12 ("10 Hours of Lofi"), bukan "24 Hours".
fn ada_durasi_jam(lower: &str) -> bool {
    let kata: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    kata.windows(2).any(|w| {
        matches!(w[1], "hour" | "hours") && w[0].parse::<u32>().is_ok_and(|n| (1..=12).contains(&n))
    })
}

fn pola_kompilasi(lower: &str) -> Option<&'static str> {
    if let Some(p) = POLA_KOMPILASI.iter().copied().find(|p| ada_frasa(lower, p)) {
        return Some(p);
    }
    ada_durasi_jam(lower).then_some("N hours")
}

/// `#shorts`, `#short`, `#ytshorts`, … di judul/deskripsi atau tag "shorts".
fn penanda_shorts(lower_judul: &str, deskripsi: Option<&str>, tag: &[String]) -> bool {
    const HASHTAG: &[&str] = &["#shorts", "#ytshorts", "#youtubeshorts", "#shortvideo"];
    let ada = |s: &str| HASHTAG.iter().any(|h| s.contains(h)) || ada_frasa(s, "#short");
    if ada(lower_judul) {
        return true;
    }
    if let Some(d) = deskripsi {
        if ada(&d.to_lowercase()) {
            return true;
        }
    }
    tag.iter().any(|t| {
        let t = t.trim().to_lowercase();
        t == "shorts" || t == "#shorts" || t == "youtube shorts"
    })
}

fn rentang_durasi(mode: ModeFilter) -> (u64, u64) {
    match mode {
        ModeFilter::Mati => (1, MAX_MATI_MS),
        ModeFilter::Seimbang => (MIN_SEIMBANG_MS, MAX_SEIMBANG_MS),
        ModeFilter::Ketat => (MIN_KETAT_MS, MAX_KETAT_MS),
    }
}

fn cek_durasi(durasi: Option<u64>, min: u64, max: u64) -> Option<AlasanTolak> {
    match durasi {
        None | Some(0) => Some(AlasanTolak::DurasiTakDiketahui),
        Some(ms) if ms < min => Some(AlasanTolak::TerlaluPendek),
        Some(ms) if ms > max => Some(AlasanTolak::TerlaluPanjang),
        _ => None,
    }
}

/// Nilai satu video saat sinkronisasi. `None` = lolos.
pub fn nilai_video(m: &MetaVideo<'_>, mode: ModeFilter) -> Option<AlasanTolak> {
    if m.siaran_langsung {
        return Some(AlasanTolak::SiaranLangsung);
    }
    let (min, max) = rentang_durasi(mode);
    if let Some(a) = cek_durasi(m.durasi_ms, min, max) {
        return Some(a);
    }
    if mode == ModeFilter::Mati {
        return None;
    }

    let lower = kecil(m.judul);
    if penanda_shorts(&lower, m.deskripsi, m.tag) {
        return Some(AlasanTolak::Shorts);
    }

    let jenis = jenis_channel(m.channel);
    let ketat = mode == ModeFilter::Ketat;
    let lolos_resmi = match jenis {
        JenisChannel::Topic => true,
        JenisChannel::Vevo => !ketat,
        JenisChannel::Lain => false,
    };
    if lolos_resmi {
        return None;
    }

    if m.kategori.map(str::trim) != Some("10") {
        return Some(AlasanTolak::BukanKategoriMusik);
    }
    if let Some(k) = kata_kunci_kuat(&lower) {
        return Some(AlasanTolak::KataKunci(k.to_string()));
    }
    if let Some(k) = kata_kunci_lemah(&lower, ketat) {
        return Some(AlasanTolak::KataKunci(k.to_string()));
    }
    if ketat {
        if let Some(p) = pola_kompilasi(&lower) {
            return Some(AlasanTolak::KataKunci(p.to_string()));
        }
    }
    None
}

/// Nilai entri yang sudah tersimpan (hanya judul/artis/durasi). `None` = aman.
///
/// Konservatif secara sengaja: tanpa data kategori/channel, mode `Seimbang`
/// hanya memakai frasa kuat, penanda Shorts, dan durasi yang jelas keluar
/// rentang. Kata lemah baru dipakai di mode `Ketat`. Durasi kosong/0 tidak
/// pernah dijadikan alasan (data lama bisa belum punya durasi).
pub fn nilai_tersimpan(
    judul: &str,
    artis: &str,
    durasi_ms: Option<u64>,
    mode: ModeFilter,
) -> Option<AlasanTolak> {
    if mode == ModeFilter::Mati {
        return None;
    }
    let (min, max) = rentang_durasi(mode);
    if let Some(ms) = durasi_ms.filter(|ms| *ms > 0) {
        if ms < min {
            return Some(AlasanTolak::TerlaluPendek);
        }
        if ms > max {
            return Some(AlasanTolak::TerlaluPanjang);
        }
    }

    let lower = kecil(judul);
    if penanda_shorts(&lower, None, &[]) {
        return Some(AlasanTolak::Shorts);
    }

    let ketat = mode == ModeFilter::Ketat;
    // Channel VEVO tersimpan tetap terbaca dari nama artis ("XVEVO").
    if !ketat && jenis_channel(artis) == JenisChannel::Vevo {
        return None;
    }
    if let Some(k) = kata_kunci_kuat(&lower) {
        return Some(AlasanTolak::KataKunci(k.to_string()));
    }
    if ketat {
        if let Some(k) = kata_kunci_lemah(&lower, true) {
            return Some(AlasanTolak::KataKunci(k.to_string()));
        }
        if let Some(p) = pola_kompilasi(&lower) {
            return Some(AlasanTolak::KataKunci(p.to_string()));
        }
    }
    None
}

/// Pembungkus untuk `Track`.
pub fn nilai_track(t: &Track, mode: ModeFilter) -> Option<AlasanTolak> {
    nilai_tersimpan(&t.title, &t.artist, t.duration_ms, mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta<'a>(judul: &'a str, channel: &'a str, kategori: &'a str, detik: u64) -> MetaVideo<'a> {
        MetaVideo {
            judul,
            channel,
            deskripsi: None,
            tag: &[],
            kategori: Some(kategori),
            durasi_ms: Some(detik * 1000),
            siaran_langsung: false,
        }
    }

    fn lolos(judul: &str, channel: &str, mode: ModeFilter) -> bool {
        nilai_video(&meta(judul, channel, "10", 200), mode).is_none()
    }

    #[test]
    fn mode_dari_kode_dan_pengaturan() {
        assert_eq!(
            ModeFilter::dari_kode("Balanced"),
            Some(ModeFilter::Seimbang)
        );
        assert_eq!(ModeFilter::dari_kode(" STRICT "), Some(ModeFilter::Ketat));
        assert_eq!(ModeFilter::dari_kode("mati"), Some(ModeFilter::Mati));
        assert_eq!(ModeFilter::dari_kode("agresif"), None);

        // Saklar lama mati → Mati, apa pun mode tersimpan.
        assert_eq!(
            ModeFilter::dari_pengaturan(false, Some("strict")),
            ModeFilter::Mati
        );
        assert_eq!(
            ModeFilter::dari_pengaturan(true, Some("strict")),
            ModeFilter::Ketat
        );
        // Kosong / tidak dikenal / "off" saat saklar hidup → Seimbang.
        assert_eq!(
            ModeFilter::dari_pengaturan(true, None),
            ModeFilter::Seimbang
        );
        assert_eq!(
            ModeFilter::dari_pengaturan(true, Some("???")),
            ModeFilter::Seimbang
        );
        assert_eq!(
            ModeFilter::dari_pengaturan(true, Some("off")),
            ModeFilter::Seimbang
        );
        assert_eq!(ModeFilter::Mati.atau_seimbang(), ModeFilter::Seimbang);
        assert_eq!(ModeFilter::Ketat.atau_seimbang(), ModeFilter::Ketat);
        assert_eq!(ModeFilter::Mati.berikutnya(), ModeFilter::Seimbang);
        assert_eq!(ModeFilter::Ketat.berikutnya(), ModeFilter::Mati);
        for m in [ModeFilter::Mati, ModeFilter::Seimbang, ModeFilter::Ketat] {
            assert_eq!(ModeFilter::dari_kode(m.kode()), Some(m));
        }
    }

    #[test]
    fn durasi_per_mode() {
        let uji = |detik: u64, mode| nilai_video(&meta("Lagu", "Band", "10", detik), mode);
        assert_eq!(
            uji(30, ModeFilter::Seimbang),
            Some(AlasanTolak::TerlaluPendek)
        );
        assert_eq!(uji(45, ModeFilter::Seimbang), None);
        assert_eq!(uji(1200, ModeFilter::Seimbang), None);
        assert_eq!(
            uji(1201, ModeFilter::Seimbang),
            Some(AlasanTolak::TerlaluPanjang)
        );
        // Ketat lebih sempit.
        assert_eq!(uji(50, ModeFilter::Ketat), Some(AlasanTolak::TerlaluPendek));
        assert_eq!(uji(60, ModeFilter::Ketat), None);
        assert_eq!(
            uji(721, ModeFilter::Ketat),
            Some(AlasanTolak::TerlaluPanjang)
        );
        // Mati: sampai 30 menit, 0 = tidak diketahui.
        assert_eq!(uji(10, ModeFilter::Mati), None);
        assert_eq!(uji(1800, ModeFilter::Mati), None);
        assert_eq!(
            uji(1801, ModeFilter::Mati),
            Some(AlasanTolak::TerlaluPanjang)
        );
        assert_eq!(
            uji(0, ModeFilter::Mati),
            Some(AlasanTolak::DurasiTakDiketahui)
        );

        let tanpa = MetaVideo {
            judul: "Lagu",
            channel: "Band",
            kategori: Some("10"),
            ..Default::default()
        };
        assert_eq!(
            nilai_video(&tanpa, ModeFilter::Seimbang),
            Some(AlasanTolak::DurasiTakDiketahui)
        );
    }

    #[test]
    fn siaran_langsung_selalu_ditolak() {
        let mut m = meta("Radio 24/7", "Lofi", "10", 200);
        m.siaran_langsung = true;
        for mode in [ModeFilter::Mati, ModeFilter::Seimbang, ModeFilter::Ketat] {
            assert_eq!(nilai_video(&m, mode), Some(AlasanTolak::SiaranLangsung));
        }
    }

    #[test]
    fn shorts_dari_judul_deskripsi_dan_tag() {
        let tag_shorts = vec!["Shorts".to_string()];
        let mut m = meta("Lagu Viral #Shorts", "Band", "10", 55);
        assert_eq!(
            nilai_video(&m, ModeFilter::Seimbang),
            Some(AlasanTolak::Shorts)
        );
        m.judul = "Lagu Viral #short";
        assert_eq!(
            nilai_video(&m, ModeFilter::Seimbang),
            Some(AlasanTolak::Shorts)
        );
        m.judul = "Lagu Viral #YTShorts";
        assert_eq!(
            nilai_video(&m, ModeFilter::Seimbang),
            Some(AlasanTolak::Shorts)
        );
        m.judul = "Lagu";
        m.deskripsi = Some("Nonton lagi di #Shorts");
        assert_eq!(
            nilai_video(&m, ModeFilter::Seimbang),
            Some(AlasanTolak::Shorts)
        );
        m.deskripsi = None;
        m.tag = &tag_shorts;
        assert_eq!(
            nilai_video(&m, ModeFilter::Seimbang),
            Some(AlasanTolak::Shorts)
        );
        // Kata "short" biasa di judul bukan Shorts.
        assert!(lolos("Short Skirt", "Band", ModeFilter::Seimbang));
        assert!(lolos(
            "Short Stories (Official Audio)",
            "Band",
            ModeFilter::Ketat
        ));
        // Mode Mati tidak memeriksa Shorts selama durasinya masuk rentang.
        assert!(lolos("Lagu #shorts", "Band", ModeFilter::Mati));
    }

    #[test]
    fn channel_resmi_lolos_di_seimbang_tapi_vevo_diperiksa_di_ketat() {
        // Topic: lolos walau judulnya mengandung frasa kuat & kategori bukan musik.
        let topic = meta("Behind The Scenes (Album Track)", "Band - Topic", "22", 165);
        assert_eq!(nilai_video(&topic, ModeFilter::Seimbang), None);
        assert_eq!(nilai_video(&topic, ModeFilter::Ketat), None);

        let vevo = meta("Behind The Scenes", "BandVEVO", "10", 200);
        assert_eq!(nilai_video(&vevo, ModeFilter::Seimbang), None);
        assert_eq!(
            nilai_video(&vevo, ModeFilter::Ketat),
            Some(AlasanTolak::KataKunci("behind the scenes".into()))
        );
        // Topic/VEVO tetap kena batas durasi & Shorts.
        let pendek = meta("Cuplikan", "Band - Topic", "10", 30);
        assert_eq!(
            nilai_video(&pendek, ModeFilter::Seimbang),
            Some(AlasanTolak::TerlaluPendek)
        );
        let shorts = meta("Lagu #shorts", "Band - Topic", "10", 55);
        assert_eq!(
            nilai_video(&shorts, ModeFilter::Seimbang),
            Some(AlasanTolak::Shorts)
        );
    }

    #[test]
    fn channel_biasa_wajib_kategori_musik() {
        let m = meta("Lagu Indie", "Artis Kecil", "22", 200);
        assert_eq!(
            nilai_video(&m, ModeFilter::Seimbang),
            Some(AlasanTolak::BukanKategoriMusik)
        );
        let tanpa = MetaVideo {
            kategori: None,
            ..meta("Lagu Indie", "Artis Kecil", "10", 200)
        };
        assert_eq!(
            nilai_video(&tanpa, ModeFilter::Seimbang),
            Some(AlasanTolak::BukanKategoriMusik)
        );
        // Mode Mati tidak peduli kategori.
        assert_eq!(nilai_video(&m, ModeFilter::Mati), None);
    }

    #[test]
    fn frasa_kuat_ditolak_tapi_judul_lagu_nyata_lolos() {
        for judul in [
            "Vocal Coach Reaction to Hit Song",
            "Producers React To Metal",
            "Tutorial Gitar Fingerstyle Lengkap",
            "Podcast Musik #12",
            "Gameplay Walkthrough Part 3",
            "Daily Vlog Bandung",
            "Unboxing Gitar Baru",
            "Album Review & Rating",
            "How To Play Wonderwall",
            "Fancam 4K Konser Jakarta",
            "Q&A Bareng Penyanyi",
            "Official Trailer - Konser 2025",
        ] {
            assert!(
                !lolos(judul, "Channel Biasa", ModeFilter::Seimbang),
                "harusnya ditolak: {judul}"
            );
        }
        // Judul lagu sungguhan yang memuat kata mirip.
        for judul in [
            "How To Save A Life",
            "How to Disappear Completely",
            "Lesson Learned",
            "Reaction",
            "Trailer Park Girl",
            "Breakdown",
            "Teaser Love",
            "Parody Of Life",
            "Reaction (Official Video)",
        ] {
            assert!(
                lolos(judul, "Band Indie", ModeFilter::Seimbang),
                "harusnya lolos: {judul}"
            );
        }
    }

    #[test]
    fn kata_lemah_hanya_ditolak_di_posisi_label_pada_seimbang() {
        for judul in [
            "Lagu Baru (Teaser)",
            "Lagu Baru [Trailer]",
            "Penyanyi Papan Atas | Interview",
            "Teaser: Album Kedua",
            "Band - Reaction",
            "Song (Behind The Mix) (Breakdown)",
        ] {
            assert!(
                matches!(
                    nilai_video(&meta(judul, "Channel", "10", 200), ModeFilter::Seimbang),
                    Some(AlasanTolak::KataKunci(_))
                ),
                "harusnya ditolak: {judul}"
            );
        }
        // "Judul - Artis" yang berisi kata lemah di dalam judul tetap lolos.
        assert!(lolos("Lesson Learned - Band", "Band", ModeFilter::Seimbang));
        assert!(lolos(
            "Interview Dengan Mantan",
            "Band",
            ModeFilter::Seimbang
        ));
    }

    #[test]
    fn mode_ketat_lebih_agresif_tapi_melindungi_judul_inti() {
        // Kata lemah di mana saja ditolak.
        assert!(!lolos("Lesson Learned", "Band", ModeFilter::Ketat));
        assert!(!lolos("Interview Dengan Mantan", "Band", ModeFilter::Ketat));
        // Judul inti = kata lemah itu sendiri → tetap lolos.
        assert!(lolos("Reaction", "Band", ModeFilter::Ketat));
        assert!(lolos(
            "Reaction (Official Video)",
            "Band",
            ModeFilter::Ketat
        ));
        assert!(lolos(
            "Breakdown - Official Audio",
            "Band",
            ModeFilter::Ketat
        ));
        assert!(!lolos("Reaction To The Song", "Band", ModeFilter::Ketat));
        // Kompilasi & livestream hanya ditolak di Ketat.
        assert!(lolos("Full Album Indie Pop", "Band", ModeFilter::Seimbang));
        assert!(!lolos("Full Album Indie Pop", "Band", ModeFilter::Ketat));
        assert!(!lolos("Study Playlist 2025", "Band", ModeFilter::Ketat));
        assert!(!lolos("Lofi 10 Hours Sleep", "Band", ModeFilter::Ketat));
        assert!(lolos("24 Hours", "Band", ModeFilter::Ketat));
        assert!(!lolos("Nonstop Dangdut", "Band", ModeFilter::Ketat));
    }

    #[test]
    fn penanda_di_judul_dan_apostrof_melengkung() {
        assert!(!lolos(
            "Let\u{2019}s Play Minecraft",
            "Gamer",
            ModeFilter::Seimbang
        ));
        assert!(!lolos("LET'S PLAY Bareng", "Gamer", ModeFilter::Seimbang));
        // Huruf kapital & Unicode tidak merusak batas kata.
        assert!(!lolos("PODCAST Eps. 4", "Channel", ModeFilter::Seimbang));
        assert!(lolos(
            "Podcasting Blues (Official Audio)",
            "Band",
            ModeFilter::Seimbang
        ));
    }

    #[test]
    fn tersimpan_seimbang_konservatif() {
        let uji = |judul: &str, artis: &str, ms: Option<u64>, mode| {
            nilai_tersimpan(judul, artis, ms, mode)
        };
        // Durasi di luar rentang jelas ditolak.
        assert_eq!(
            uji("Cuplikan", "Band", Some(20_000), ModeFilter::Seimbang),
            Some(AlasanTolak::TerlaluPendek)
        );
        assert_eq!(
            uji("Mix", "Band", Some(2_400_000), ModeFilter::Seimbang),
            Some(AlasanTolak::TerlaluPanjang)
        );
        // Durasi kosong / 0 tidak pernah jadi alasan.
        assert_eq!(uji("Lagu", "Band", None, ModeFilter::Seimbang), None);
        assert_eq!(uji("Lagu", "Band", Some(0), ModeFilter::Seimbang), None);
        // Frasa kuat & Shorts ditolak.
        assert_eq!(
            uji(
                "Bass Reaction to Hit Song",
                "Band",
                Some(300_000),
                ModeFilter::Seimbang
            ),
            Some(AlasanTolak::KataKunci("reaction to".into()))
        );
        assert_eq!(
            uji("Lagu #Shorts", "Band", Some(90_000), ModeFilter::Seimbang),
            Some(AlasanTolak::Shorts)
        );
        // Kata lemah di posisi label TIDAK dipakai di Seimbang (tanpa data channel).
        assert_eq!(
            uji("Lagu (Teaser)", "Band", Some(200_000), ModeFilter::Seimbang),
            None
        );
        assert_eq!(
            uji(
                "Lesson Learned",
                "Band",
                Some(200_000),
                ModeFilter::Seimbang
            ),
            None
        );
        // VEVO tersimpan bebas dari frasa di mode Seimbang.
        assert_eq!(
            uji(
                "Behind The Scenes",
                "BandVEVO",
                Some(200_000),
                ModeFilter::Seimbang
            ),
            None
        );
        // Mode Mati tidak menandai apa pun.
        assert_eq!(uji("Podcast", "Band", Some(5_000), ModeFilter::Mati), None);
    }

    #[test]
    fn tersimpan_ketat_memakai_kata_lemah_dan_kompilasi() {
        let uji =
            |judul: &str, ms: u64| nilai_tersimpan(judul, "Band", Some(ms), ModeFilter::Ketat);
        assert_eq!(
            uji("Lagu (Teaser)", 200_000),
            Some(AlasanTolak::KataKunci("teaser".into()))
        );
        assert_eq!(uji("Reaction (Official Video)", 200_000), None);
        assert_eq!(
            uji("Chill Playlist", 200_000),
            Some(AlasanTolak::KataKunci("playlist".into()))
        );
        assert_eq!(uji("Lagu Biasa", 50_000), Some(AlasanTolak::TerlaluPendek));
        assert_eq!(
            uji("Lagu Biasa", 800_000),
            Some(AlasanTolak::TerlaluPanjang)
        );
    }

    #[test]
    fn nilai_track_membaca_field_track() {
        let t = Track {
            video_id: "x".into(),
            title: "Daily Vlog".into(),
            artist: "Orang".into(),
            album: None,
            duration_ms: Some(300_000),
            cover_key: Track::cover_key_for("x"),
        };
        assert_eq!(
            nilai_track(&t, ModeFilter::Seimbang),
            Some(AlasanTolak::KataKunci("vlog".into()))
        );
        assert_eq!(nilai_track(&t, ModeFilter::Mati), None);
    }

    #[test]
    fn alasan_label_dan_kode() {
        assert_eq!(AlasanTolak::Shorts.kode(), "shorts");
        assert_eq!(AlasanTolak::KataKunci("vlog".into()).kode(), "kata_kunci");
        assert_eq!(
            AlasanTolak::KataKunci("vlog".into()).to_string(),
            "Kata kunci: vlog"
        );
        assert_eq!(AlasanTolak::TerlaluPendek.label(), "Terlalu pendek");
    }

    #[test]
    fn helper_batas_kata_dan_kurung() {
        assert!(ada_frasa("a podcast b", "podcast"));
        assert!(!ada_frasa("podcasting", "podcast"));
        assert!(ada_frasa("(podcast)", "podcast"));
        assert!(ada_frasa("q&a session", "q&a"));
        assert_eq!(
            isi_kurung("lagu (live [acoustic]) {x}"),
            vec!["live [acoustic]".to_string(), "x".to_string()]
        );
        assert_eq!(judul_inti("reaction - official video"), "reaction");
        assert_eq!(judul_inti("lagu (teaser)"), "lagu");
        assert_eq!(normal("  Halo,  Dunia!! "), "Halo Dunia");
    }
}
