//! Modul parsing dan manipulasi berkas lirik LRC (FEATURES-V3 §4 L1).
//!
//! Spesifikasi:
//! - Format timestamp `[mm:ss.xx]` (perseratus detik) atau `[mm:ss.xxx]` (milidetik).
//! - Mendukung multi-timestamp per baris (mis. `[00:12.00][00:24.00] lirik sama`).
//! - Mendukung tag `[offset: +/-ms]`.
//! - Baris kosong tetap dijaga atau dibersihkan secara rapi.
//! - Mengabaikan tag metadata ID3/LRC (`[ti:]`, `[ar:]`, `[al:]`, `[by:]`, dll.).
//! - Urut berdasarkan waktu `time_ms` menaik.
//! - Deteksi lirik tanpa timestamp -> ditandai sebagai non-sinkron (`is_synced = false`).
//! - Pencarian baris aktif dengan algoritma binary search $O(\log n)$ dengan offset.

use serde::{Deserialize, Serialize};

/// Satu baris lirik yang telah diparsing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LyricLine {
    /// Waktu mulai baris dalam milidetik dari awal lagu.
    /// Bernilai 0 untuk lirik non-sinkron.
    pub time_ms: i64,
    /// Teks baris lirik asli.
    pub text: String,
    /// Romanisasi opsional (L6) jika teks mengandung aksara CJK.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub romanized: Option<String>,
}

/// Representasi struktur lirik yang telah diparsing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedLyrics {
    /// Apakah lirik memiliki timestamp sinkron atau sekadar teks biasa.
    pub is_synced: bool,
    /// Offset bawaan dari berkas LRC dalam milidetik (dari tag `[offset:...]`).
    pub file_offset_ms: i64,
    /// Daftar baris lirik, terurut berdasarkan waktu menaik jika tersinkron.
    pub lines: Vec<LyricLine>,
}

/// Pilihan baris untuk tampilan lirik ringkas dua baris (mini-player):
/// baris aktif + baris berikutnya.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CompactLines {
    /// Baris aktif yang punya teks; `None` bila belum mulai/teks kosong.
    pub active: Option<usize>,
    /// Baris berikutnya yang punya teks setelah posisi aktif.
    pub next: Option<usize>,
}

/// Teks satu baris setelah aturan tampilan AKSARA + LATIN diterapkan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarisTampil {
    /// Teks utama baris.
    pub utama: String,
    /// Romanisasi di bawah teks utama (hanya saat AKSARA aktif dan LATIN tersedia).
    pub latin: Option<String>,
}

/// Terapkan aturan global AKSARA + LATIN pada satu baris lirik.
///
/// Semantik sama dengan panel lirik lebar/layar penuh:
/// - `aksara = true`: teks asli jadi utama; romanisasi ditempel di bawah bila ada.
/// - `aksara = false`: romanisasi jadi utama (fallback teks asli), tanpa baris latin.
/// - `latin = false` atau roman kosong/sama dengan teks asli: tanpa baris latin.
pub fn susun_baris(teks_asli: &str, roman: Option<&str>, aksara: bool, latin: bool) -> BarisTampil {
    let roman = if latin {
        roman.filter(|r| !r.trim().is_empty() && *r != teks_asli)
    } else {
        None
    };
    if aksara {
        BarisTampil {
            utama: teks_asli.to_string(),
            latin: roman.map(str::to_string),
        }
    } else {
        BarisTampil {
            utama: roman.unwrap_or(teks_asli).to_string(),
            latin: None,
        }
    }
}

impl ParsedLyrics {
    /// Mencari indeks baris lirik aktif untuk `current_pos_ms` tertentu
    /// dengan memperhitungkan `user_offset_ms` tambahan.
    ///
    /// Menggunakan binary search $O(\log n)$.
    /// Mengembalikan `None` jika belum mencapai baris pertama atau lirik kosong.
    pub fn active_index(&self, current_pos_ms: i64, user_offset_ms: i64) -> Option<usize> {
        if !self.is_synced || self.lines.is_empty() {
            return None;
        }

        // Posisi efektif lagu terhadap lirik:
        // Jika offset positif (+100ms), lirik ditampilkan lebih awal (efektif waktu bertambah).
        let effective_ms = current_pos_ms + self.file_offset_ms + user_offset_ms;

        // Jika waktu efektif masih sebelum baris pertama
        if effective_ms < self.lines[0].time_ms {
            return None;
        }

        // Binary search untuk menemukan baris terakhir dengan `time_ms <= effective_ms`
        // `partition_point` mencari elemen pertama di mana predikat bernilai false.
        let idx = self
            .lines
            .partition_point(|line| line.time_ms <= effective_ms);
        if idx > 0 {
            Some(idx - 1)
        } else {
            None
        }
    }

    /// Pilih baris aktif dan berikutnya untuk strip lirik ringkas.
    ///
    /// - Lirik tidak tersinkron/kosong: keduanya `None` (tidak memalsukan posisi).
    /// - Baris berteks kosong (mis. penanda instrumental) dilewati: `active`
    ///   mundur ke baris berteks terakhir, `next` maju ke baris berteks berikutnya.
    /// - Sebelum baris pertama: `active` `None`, `next` baris berteks pertama.
    pub fn compact_lines(&self, current_pos_ms: i64, user_offset_ms: i64) -> CompactLines {
        if !self.is_synced || self.lines.is_empty() {
            return CompactLines::default();
        }
        let isi = |i: usize| !self.lines[i].text.trim().is_empty();
        let pos = self.active_index(current_pos_ms, user_offset_ms);
        let active = match pos {
            Some(i) if isi(i) => Some(i),
            Some(i) => (0..i).rev().find(|&j| isi(j)),
            None => None,
        };
        let next = match pos {
            Some(i) => ((i + 1)..self.lines.len()).find(|&j| isi(j)),
            None => (0..self.lines.len()).find(|&j| isi(j)),
        };
        CompactLines { active, next }
    }

    /// Jendela lirik untuk mode mini diperluas: baris aktif di slot tengah,
    /// baris sebelum/sesudah mengisi slot di sekitarnya.
    ///
    /// - `jumlah` slot dipaksa ganjil dan dibatasi 1..=7.
    /// - Lirik tidak tersinkron/kosong: jendela kosong (tidak memalsukan posisi).
    /// - Baris bertimestamp kosong tetap mengisi slotnya (sama seperti layar
    ///   lirik besar); `aktif` memakai indeks `active_index` apa adanya.
    /// - Sebelum baris pertama: `aktif` `None`, slot mulai dari baris pertama.
    /// - Slot di luar batas lirik bernilai `None`.
    pub fn jendela_lirik(
        &self,
        current_pos_ms: i64,
        user_offset_ms: i64,
        jumlah: usize,
    ) -> JendelaLirik {
        if !self.is_synced || self.lines.is_empty() {
            return JendelaLirik::default();
        }
        let jumlah = jumlah_slot_valid(jumlah);
        let n = self.lines.len();
        let aktif = self.active_index(current_pos_ms, user_offset_ms);
        let slot = match aktif {
            Some(i) => {
                let half = (jumlah / 2) as i64;
                (-half..=half)
                    .map(|d| {
                        let j = i as i64 + d;
                        (j >= 0 && (j as usize) < n).then_some(j as usize)
                    })
                    .collect()
            }
            None => (0..jumlah.min(n)).map(Some).collect(),
        };
        JendelaLirik { aktif, slot }
    }
}

/// Jumlah baris yang muat di area lirik mini diperluas.
///
/// `tinggi_px / tinggi_baris_px` dibulatkan ke bawah, lalu dibatasi 1..=7 dan
/// dibuat ganjil supaya baris aktif selalu bisa berada tepat di tengah.
/// Nilai tidak valid (NaN/negatif/tinggi baris 0) menghasilkan 1 baris.
pub fn jumlah_baris_lirik(tinggi_px: f32, tinggi_baris_px: f32) -> usize {
    if !tinggi_px.is_finite() || !tinggi_baris_px.is_finite() || tinggi_baris_px <= 0.0 {
        return 1;
    }
    let muat = (tinggi_px / tinggi_baris_px).floor();
    let muat = if muat.is_finite() && muat > 0.0 {
        muat as usize
    } else {
        1
    };
    jumlah_slot_valid(muat)
}

fn jumlah_slot_valid(jumlah: usize) -> usize {
    let n = jumlah.clamp(1, 7);
    if n % 2 == 0 {
        n - 1
    } else {
        n
    }
}

/// Hasil [`ParsedLyrics::jendela_lirik`]: baris aktif + isi tiap slot layar.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JendelaLirik {
    /// Indeks baris aktif (sama dengan `active_index`), atau `None` sebelum baris pertama.
    pub aktif: Option<usize>,
    /// Panjang ganjil (1..=7). Slot tengah = baris aktif bila ada; `None` = di luar batas.
    pub slot: Vec<Option<usize>>,
}

/// Parse string teks/LRC menjadi `ParsedLyrics`.
///
/// Mendukung BOM UTF-8 (\u{FEFF}), berbagai variasi line-break (\r\n, \n, \r),
/// tag metadata, baris kosong, dan multi-timestamp.
pub fn parse_lrc(input: &str) -> ParsedLyrics {
    // Bersihkan UTF-8 BOM jika ada
    let clean_input = input.strip_prefix('\u{feff}').unwrap_or(input);

    let mut file_offset_ms: i64 = 0;
    let mut timed_lines: Vec<LyricLine> = Vec::new();
    let mut raw_lines: Vec<String> = Vec::new();
    let mut has_any_timestamp = false;

    for raw_line in clean_input.lines() {
        let line = raw_line.trim_end();
        if line.is_empty() {
            continue;
        }

        // Cek tag offset: [offset:+/-1000]
        if let Some(offset_val) = try_parse_offset_tag(line) {
            file_offset_ms = offset_val;
            continue;
        }

        // Cek tag metadata umum seperti [ti:...], [ar:...], dll.
        if is_metadata_tag(line) {
            continue;
        }

        // Ekstrak semua timestamp di baris ini
        let (timestamps, text) = extract_timestamps_and_text(line);

        if !timestamps.is_empty() {
            has_any_timestamp = true;
            for time_ms in timestamps {
                timed_lines.push(LyricLine {
                    time_ms,
                    text: text.to_string(),
                    romanized: None,
                });
            }
        } else {
            raw_lines.push(line.trim().to_string());
        }
    }

    // Deteksi skrip CJK dan isi romanisasi otomatis jika ada aksara CJK (§4 L6)
    let sample_text = if !timed_lines.is_empty() {
        timed_lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        raw_lines.join(" ")
    };
    let script = super::romanize::detect_script(&sample_text);

    if has_any_timestamp {
        // Urutkan baris berdasarkan waktu menaik
        timed_lines.sort_by_key(|l| l.time_ms);
        if script != super::romanize::CjkScript::None {
            for line in &mut timed_lines {
                line.romanized = super::romanize::romanize_line(&line.text, script);
            }
        }
        ParsedLyrics {
            is_synced: true,
            file_offset_ms,
            lines: timed_lines,
        }
    } else {
        // Lirik polos / non-sinkron
        let lines = raw_lines
            .into_iter()
            .map(|text| {
                let romanized = if script != super::romanize::CjkScript::None {
                    super::romanize::romanize_line(&text, script)
                } else {
                    None
                };
                LyricLine {
                    time_ms: 0,
                    text,
                    romanized,
                }
            })
            .collect();
        ParsedLyrics {
            is_synced: false,
            file_offset_ms: 0,
            lines,
        }
    }
}

/// Mengekstrak semua tag timestamp seperti `[mm:ss.xx]` atau `[mm:ss.xxx]`
/// di awal atau di dalam baris, dan mengembalikan `(Vec<time_ms>, sisa_teks)`.
fn extract_timestamps_and_text(line: &str) -> (Vec<i64>, String) {
    let mut timestamps = Vec::new();
    let mut remainder = line;

    // Banyak lirik menaruh tag timestamp di awal secara bertumpuk: [00:10.00][00:20.00]Halo
    while let Some(start_bracket) = remainder.find('[') {
        if start_bracket != 0
            && remainder[..start_bracket]
                .chars()
                .any(|c| !c.is_whitespace())
        {
            // Jika ada teks non-spasi sebelum tanda '[', maka ini bukan tag header baris murni,
            // tapi kita tetap bisa cek apakah itu timestamp inline atau lirik biasa.
            // Sesuai standar LRC umum baris, kita hanya ambil timestamp di awal.
            break;
        }

        if let Some(end_bracket) = remainder[start_bracket..].find(']') {
            let actual_end = start_bracket + end_bracket;
            let tag_content = &remainder[start_bracket + 1..actual_end];

            if let Some(ms) = parse_timestamp_tag(tag_content) {
                timestamps.push(ms);
                remainder = &remainder[actual_end + 1..];
            } else {
                // Bukan timestamp yang valid (mis. [ti:judul] atau [custom])
                break;
            }
        } else {
            break;
        }
    }

    (timestamps, remainder.trim().to_string())
}

/// Parse isi tag `mm:ss.xx` atau `mm:ss.xxx` menjadi milidetik.
fn parse_timestamp_tag(tag: &str) -> Option<i64> {
    let trimmed = tag.trim();
    let (minutes_str, rest) = trimmed.split_once(':')?;

    let minutes: i64 = minutes_str.parse().ok()?;
    if minutes < 0 {
        return None;
    }

    // `rest` bisa berupa `ss.xx`, `ss.xxx`, atau sekadar `ss`
    let (seconds, ms) = if let Some((sec_str, frac_str)) = rest.split_once('.') {
        let sec: i64 = sec_str.parse().ok()?;
        let frac_len = frac_str.len();
        let frac_val: i64 = frac_str.parse().ok()?;

        let millis = match frac_len {
            1 => frac_val * 100,
            2 => frac_val * 10, // format standar [mm:ss.xx] (centiseconds)
            3 => frac_val,      // format milidetik [mm:ss.xxx]
            _ => {
                // Jika lebih dari 3 digit, ambil 3 digit pertama
                let first_three = &frac_str[..3];
                first_three.parse::<i64>().unwrap_or(0)
            }
        };
        (sec, millis)
    } else {
        let sec: i64 = rest.parse().ok()?;
        (sec, 0)
    };

    if !(0..60).contains(&seconds) || !(0..1000).contains(&ms) {
        return None;
    }

    Some((minutes * 60 + seconds) * 1000 + ms)
}

/// Cek dan ekstrak tag `[offset:+/-1000]`
fn try_parse_offset_tag(line: &str) -> Option<i64> {
    let trimmed = line.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return None;
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    let (key, val) = inner.split_once(':')?;
    if key.trim().eq_ignore_ascii_case("offset") {
        val.trim().parse::<i64>().ok()
    } else {
        None
    }
}

/// Deteksi apakah baris merupakan tag metadata yang diabaikan (ti, ar, al, by, length, dll.).
fn is_metadata_tag(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return false;
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    if let Some((key, _)) = inner.split_once(':') {
        let k = key.trim().to_ascii_lowercase();
        matches!(
            k.as_str(),
            "ti" | "ar" | "al" | "by" | "re" | "ve" | "length" | "creator" | "tool"
        )
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_lrc() {
        let lrc = r#"
[ti:Sample Title]
[ar:Sample Artist]
[00:01.50]Line 1
[00:04.200]Line 2
[00:07.00]Line 3
"#;
        let parsed = parse_lrc(lrc);
        assert!(parsed.is_synced);
        assert_eq!(parsed.file_offset_ms, 0);
        assert_eq!(parsed.lines.len(), 3);
        assert_eq!(parsed.lines[0].time_ms, 1500);
        assert_eq!(parsed.lines[0].text, "Line 1");
        assert_eq!(parsed.lines[1].time_ms, 4200);
        assert_eq!(parsed.lines[1].text, "Line 2");
        assert_eq!(parsed.lines[2].time_ms, 7000);
        assert_eq!(parsed.lines[2].text, "Line 3");
    }

    #[test]
    fn test_parse_multi_timestamp() {
        let lrc = "[00:02.00][00:05.00]Repeated chorus";
        let parsed = parse_lrc(lrc);
        assert!(parsed.is_synced);
        assert_eq!(parsed.lines.len(), 2);
        assert_eq!(parsed.lines[0].time_ms, 2000);
        assert_eq!(parsed.lines[0].text, "Repeated chorus");
        assert_eq!(parsed.lines[1].time_ms, 5000);
        assert_eq!(parsed.lines[1].text, "Repeated chorus");
    }

    #[test]
    fn test_parse_offset_and_bom() {
        let lrc = "\u{feff}[offset:+500]\n[00:03.00]Intro";
        let parsed = parse_lrc(lrc);
        assert!(parsed.is_synced);
        assert_eq!(parsed.file_offset_ms, 500);
        assert_eq!(parsed.lines.len(), 1);
        assert_eq!(parsed.lines[0].time_ms, 3000);
    }

    #[test]
    fn test_parse_unsynced_plain_text() {
        let lrc = "Baris pertama tanpa waktu\nBaris kedua juga teks polos";
        let parsed = parse_lrc(lrc);
        assert!(!parsed.is_synced);
        assert_eq!(parsed.lines.len(), 2);
        assert_eq!(parsed.lines[0].time_ms, 0);
        assert_eq!(parsed.lines[0].text, "Baris pertama tanpa waktu");
    }

    #[test]
    fn test_active_index_binary_search() {
        let lrc = r#"
[00:02.00]Line 1 (2s)
[00:05.00]Line 2 (5s)
[00:09.00]Line 3 (9s)
"#;
        let parsed = parse_lrc(lrc);
        assert_eq!(parsed.active_index(1000, 0), None);
        assert_eq!(parsed.active_index(2000, 0), Some(0));
        assert_eq!(parsed.active_index(3500, 0), Some(0));
        assert_eq!(parsed.active_index(5000, 0), Some(1));
        assert_eq!(parsed.active_index(8999, 0), Some(1));
        assert_eq!(parsed.active_index(9000, 0), Some(2));
        assert_eq!(parsed.active_index(15000, 0), Some(2));

        // Dengan offset pengguna +1000ms (+1 detik lebih maju)
        assert_eq!(parsed.active_index(1000, 1000), Some(0)); // 1000 + 1000 = 2000ms
    }

    #[test]
    fn test_compact_lines_bounds_and_offset() {
        let lrc = "[00:02.00]Line 1\n[00:05.00]Line 2\n[00:09.00]Line 3";
        let parsed = parse_lrc(lrc);

        // Sebelum baris pertama: belum ada aktif, berikutnya baris pertama.
        assert_eq!(
            parsed.compact_lines(1000, 0),
            CompactLines {
                active: None,
                next: Some(0)
            }
        );
        // Tepat di batas baris.
        assert_eq!(
            parsed.compact_lines(2000, 0),
            CompactLines {
                active: Some(0),
                next: Some(1)
            }
        );
        assert_eq!(
            parsed.compact_lines(5000, 0),
            CompactLines {
                active: Some(1),
                next: Some(2)
            }
        );
        // Baris terakhir: tidak ada berikutnya.
        assert_eq!(
            parsed.compact_lines(9000, 0),
            CompactLines {
                active: Some(2),
                next: None
            }
        );
        // Offset pengguna +1000ms memajukan lirik 1 detik.
        assert_eq!(
            parsed.compact_lines(1000, 1000),
            CompactLines {
                active: Some(0),
                next: Some(1)
            }
        );
        // Offset negatif menahan lirik.
        assert_eq!(
            parsed.compact_lines(2500, -1000),
            CompactLines {
                active: None,
                next: Some(0)
            }
        );
    }

    #[test]
    fn test_compact_lines_skips_blank_text() {
        // Baris bertimestamp tetapi teksnya kosong = jeda instrumental.
        let lrc = "[00:01.00]Intro\n[00:03.00]\n[00:05.00]   \n[00:07.00]Verse";
        let parsed = parse_lrc(lrc);
        assert!(parsed.is_synced);
        assert_eq!(parsed.lines.len(), 4);

        // Di baris kosong: aktif tetap baris berisi terakhir, berikutnya lewati kosong.
        assert_eq!(
            parsed.compact_lines(4000, 0),
            CompactLines {
                active: Some(0),
                next: Some(3)
            }
        );
        // Sebelum baris berisi pertama (baris pertama kosong).
        let leading_blank = parse_lrc("[00:01.00]\n[00:03.00]First");
        assert_eq!(
            leading_blank.compact_lines(2000, 0),
            CompactLines {
                active: None,
                next: Some(1)
            }
        );
        // Semua baris kosong: tidak ada yang ditampilkan.
        let all_blank = parse_lrc("[00:01.00]\n[00:03.00]   ");
        assert_eq!(all_blank.compact_lines(5000, 0), CompactLines::default());
    }

    #[test]
    fn test_susun_baris_aksara_latin() {
        // AKSARA + LATIN: utama teks asli, roman di bawah.
        assert_eq!(
            susun_baris("夜空", Some("yozora"), true, true),
            BarisTampil {
                utama: "夜空".into(),
                latin: Some("yozora".into())
            }
        );
        // AKSARA tanpa LATIN: roman tidak ikut.
        assert_eq!(
            susun_baris("夜空", Some("yozora"), true, false),
            BarisTampil {
                utama: "夜空".into(),
                latin: None
            }
        );
        // LATIN saja: roman menggantikan teks utama, tanpa baris latin kedua.
        assert_eq!(
            susun_baris("夜空", Some("yozora"), false, true),
            BarisTampil {
                utama: "yozora".into(),
                latin: None
            }
        );
        // LATIN tanpa roman tersedia: fallback ke teks asli.
        assert_eq!(
            susun_baris("Hello", None, false, true),
            BarisTampil {
                utama: "Hello".into(),
                latin: None
            }
        );
        // Roman kosong atau identik dengan teks asli dianggap tidak ada.
        assert_eq!(
            susun_baris("Hello", Some("   "), true, true),
            BarisTampil {
                utama: "Hello".into(),
                latin: None
            }
        );
        assert_eq!(
            susun_baris("Hello", Some("Hello"), true, true),
            BarisTampil {
                utama: "Hello".into(),
                latin: None
            }
        );
        // LATIN mati dengan AKSARA mati: tetap teks asli (bukan teks kosong).
        assert_eq!(
            susun_baris("夜空", Some("yozora"), false, false),
            BarisTampil {
                utama: "夜空".into(),
                latin: None
            }
        );
    }

    #[test]
    fn test_jumlah_baris_lirik_batas() {
        // Tinggi sangat kecil / tidak valid -> minimal 1 baris (ganjil).
        assert_eq!(jumlah_baris_lirik(0.0, 34.0), 1);
        assert_eq!(jumlah_baris_lirik(-10.0, 34.0), 1);
        assert_eq!(jumlah_baris_lirik(f32::NAN, 34.0), 1);
        assert_eq!(jumlah_baris_lirik(100.0, 0.0), 1);
        assert_eq!(jumlah_baris_lirik(10.0, 34.0), 1);
        // Genap dibulatkan turun ke ganjil terdekat.
        assert_eq!(jumlah_baris_lirik(68.0, 34.0), 1); // 2 -> 1
        assert_eq!(jumlah_baris_lirik(136.0, 34.0), 3); // 4 -> 3
        assert_eq!(jumlah_baris_lirik(204.0, 34.0), 5); // 6 -> 5
                                                        // Tinggi sangat besar dipatok 7 baris.
        assert_eq!(jumlah_baris_lirik(250.0, 34.0), 7);
        assert_eq!(jumlah_baris_lirik(5000.0, 34.0), 7);
    }

    #[test]
    fn test_jendela_lirik_batas_awal_akhir_dan_pendek() {
        let lrc = "[00:02.00]Satu\n[00:05.00]Dua\n[00:09.00]Tiga";
        let parsed = parse_lrc(lrc);

        // Sebelum baris pertama: tanpa sorotan, slot mulai dari awal.
        let awal = parsed.jendela_lirik(1000, 0, 7);
        assert_eq!(
            awal,
            JendelaLirik {
                aktif: None,
                slot: vec![Some(0), Some(1), Some(2)],
            }
        );

        // Baris pertama (awal lagu) + lirik pendek: slot kiri/kanan di luar batas.
        assert_eq!(
            parsed.jendela_lirik(2000, 0, 7),
            JendelaLirik {
                aktif: Some(0),
                slot: vec![None, None, None, Some(0), Some(1), Some(2), None],
            }
        );

        // Baris terakhir (akhir lagu).
        assert_eq!(
            parsed.jendela_lirik(9000, 0, 7),
            JendelaLirik {
                aktif: Some(2),
                slot: vec![None, Some(0), Some(1), Some(2), None, None, None],
            }
        );

        // Jumlah genap / kebesaran tetap menghasilkan slot ganjil maks 7.
        let j = parsed.jendela_lirik(5000, 0, 99);
        assert_eq!(j.slot.len(), 7);
        assert_eq!(j.aktif, Some(1));
        let j_ganjil = parsed.jendela_lirik(5000, 0, 4);
        assert_eq!(j_ganjil.slot.len(), 3);
        assert_eq!(j_ganjil.slot[1], Some(1));
    }

    #[test]
    fn test_jendela_lirik_offset_negatif_positif() {
        let lrc = "[00:02.00]A\n[00:05.00]B\n[00:09.00]C";
        let parsed = parse_lrc(lrc);
        // Offset positif memajukan lirik: 1000 + 1000 = 2000 -> A aktif.
        assert_eq!(parsed.jendela_lirik(1000, 1000, 5).aktif, Some(0));
        // Offset negatif menahan lirik: 2500 - 1000 = 1500 -> belum mulai.
        let tahan = parsed.jendela_lirik(2500, -1000, 5);
        assert_eq!(tahan.aktif, None);
        assert_eq!(tahan.slot, vec![Some(0), Some(1), Some(2)]);
        // Offset positif melompat ke baris terakhir.
        assert_eq!(parsed.jendela_lirik(5000, 5000, 5).aktif, Some(2));
    }

    #[test]
    fn test_jendela_lirik_baris_kosong_dan_tidak_sinkron() {
        // Baris kosong tetap mengisi slot (seperti layar lirik besar).
        let lrc = "[00:01.00]Intro\n[00:03.00]\n[00:05.00]   \n[00:07.00]Verse";
        let parsed = parse_lrc(lrc);
        let j = parsed.jendela_lirik(5000, 0, 5);
        assert_eq!(j.aktif, Some(2));
        assert_eq!(j.slot, vec![Some(0), Some(1), Some(2), Some(3), None]);

        // Lirik tanpa timestamp tidak punya jendela aktif (tanpa gulir palsu).
        let plain = parse_lrc("Baris satu\nBaris dua");
        assert_eq!(plain.jendela_lirik(10_000, 0, 7), JendelaLirik::default());
        let kosong = parse_lrc("");
        assert_eq!(kosong.jendela_lirik(0, 0, 7), JendelaLirik::default());
    }

    #[test]
    fn test_compact_lines_unsynced_and_offset_tag() {
        // Lirik polos non-sinkron tidak boleh dianggap punya baris aktif.
        let plain = parse_lrc("Baris satu\nBaris dua");
        assert_eq!(plain.compact_lines(10_000, 0), CompactLines::default());

        // Tag offset bawaan file ikut dihitung.
        let with_tag = parse_lrc("[offset:+1000]\n[00:05.00]A\n[00:07.00]B");
        // 4000 + 1000 = 5000 -> baris A aktif.
        assert_eq!(
            with_tag.compact_lines(4000, 0),
            CompactLines {
                active: Some(0),
                next: Some(1)
            }
        );
    }
}
