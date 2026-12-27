//! Modul terjemahan lirik otomatis menggunakan Google Translate (gtx endpoint)
//! dan cache SQLite lokal.
//!
//! ## Peringatan: endpoint tidak resmi
//!
//! `translate.googleapis.com/translate_a/single?client=gtx` adalah endpoint
//! internal yang dipakai halaman web Google Translate, **bukan API resmi**.
//! Konsekuensinya:
//!
//! - Google bisa mengubah, membatasi, atau mematikannya kapan saja tanpa
//!   pemberitahuan — kegagalan terjemahan belum tentu berarti internet pengguna
//!   bermasalah.
//! - Teks lirik (seluruh baris yang diterjemahkan) **dikirim ke Google**.
//!   Pengguna harus tahu itu; UI menampilkan catatan kecil di dekat tombol
//!   terjemahan.
//! - Tidak ada SLA, tidak ada kuota resmi. Jangan menambah panggilan ke endpoint
//!   ini tanpa cache — cache SQLite yang ada sudah menahan pengulangan.
//!
//! Migrasi ke API resmi (Cloud Translation) butuh kredensial dan biaya, jadi
//! keputusan produk saat ini: tetap gtx + transparansi ke pengguna.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::Duration;

use crate::db::{get_setting, now_ms, set_setting, Db};
use crate::error::{AppError, AppResult};

/// Kunci pengaturan SQLite untuk mode terjemahan lirik.
pub const SETTINGS_KEY_LYRICS_TRANSLATE_MODE: &str = "lyrics.translate_mode";

/// Mode terjemahan lirik:
/// - `Off`: tidak menampilkan terjemahan.
/// - `Auto`: deteksi otomatis (EN → ID, CJK/KR/CN & Latin asing → EN, ID → skip).
/// - `Id`: paksa terjemahkan ke Bahasa Indonesia.
/// - `En`: paksa terjemahkan ke Bahasa Inggris.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TranslationMode {
    #[default]
    Off,
    Auto,
    Id,
    En,
}

impl TranslationMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Auto => "auto",
            Self::Id => "id",
            Self::En => "en",
        }
    }

    /// Parse longgar agar tetap kompatibel dengan nilai setting lama (`true`/`false`/`id`/`en`).
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" | "true" | "1" => Self::Auto,
            "id" | "in" | "indonesian" => Self::Id,
            "en" | "english" => Self::En,
            _ => Self::Off,
        }
    }

    /// Siklus pilihan tombol: `Off -> Auto -> Id -> En -> Off`.
    pub fn cycle(self) -> Self {
        match self {
            Self::Off => Self::Auto,
            Self::Auto => Self::Id,
            Self::Id => Self::En,
            Self::En => Self::Off,
        }
    }

    pub fn is_enabled(self) -> bool {
        !matches!(self, Self::Off)
    }

    /// Tentukan kode bahasa target (`Some("id")`, `Some("en")`, atau `None` jika dimatikan / skip).
    pub fn resolve_target(self, lines: &[&str]) -> Option<&'static str> {
        match self {
            Self::Off => None,
            Self::Auto => detect_lyrics_auto_target(lines),
            Self::Id => Some("id"),
            Self::En => Some("en"),
        }
    }
}

/// Muat mode terjemahan lirik dari SQLite (backward-compatible dengan setting lama).
pub fn load_translation_mode(db: &Db) -> TranslationMode {
    if let Ok(Some(raw)) = get_setting(db, SETTINGS_KEY_LYRICS_TRANSLATE_MODE) {
        return TranslationMode::from_str_lossy(&raw);
    }
    // Kompatibilitas dengan kunci boolean/bahasa lama bila pernah tersimpan.
    if let Ok(Some(old_on)) = get_setting(db, "lyrics.translate") {
        let on = matches!(old_on.trim().to_ascii_lowercase().as_str(), "1" | "true");
        if on {
            if let Ok(Some(lang)) = get_setting(db, "lyrics.lang") {
                let parsed = TranslationMode::from_str_lossy(&lang);
                return if parsed.is_enabled() {
                    parsed
                } else {
                    TranslationMode::Auto
                };
            }
            return TranslationMode::Auto;
        }
    }
    TranslationMode::Off
}

/// Simpan mode terjemahan lirik ke SQLite.
pub fn save_translation_mode(db: &Db, mode: TranslationMode) -> AppResult<()> {
    set_setting(db, SETTINGS_KEY_LYRICS_TRANSLATE_MODE, mode.as_str())
}

fn is_cjk_or_hangul(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x309F // Hiragana
        | 0x30A0..=0x30FF // Katakana
        | 0x31F0..=0x31FF // Katakana Phonetic Extensions
        | 0xFF65..=0xFF9F // Halfwidth Katakana
        | 0x3400..=0x4DBF // CJK Unified Ideographs Ext A
        | 0x4E00..=0x9FFF // CJK Unified Ideographs
        | 0xAC00..=0xD7AF // Hangul Syllables
        | 0x1100..=0x11FF // Hangul Jamo
        | 0x3130..=0x318F // Hangul Compatibility Jamo
    )
}

const STOPWORDS_ID: &[&str] = &[
    "aku",
    "kamu",
    "kau",
    "engkau",
    "kita",
    "kami",
    "mereka",
    "dia",
    "yang",
    "dan",
    "di",
    "ke",
    "dari",
    "untuk",
    "dengan",
    "pada",
    "dalam",
    "tidak",
    "tak",
    "bukan",
    "jangan",
    "akan",
    "sudah",
    "telah",
    "sedang",
    "masih",
    "belum",
    "bisa",
    "dapat",
    "ingin",
    "mau",
    "harus",
    "pernah",
    "selalu",
    "hanya",
    "cuma",
    "saja",
    "lagi",
    "juga",
    "tapi",
    "tetapi",
    "namun",
    "karena",
    "kalau",
    "jika",
    "bila",
    "ketika",
    "saat",
    "waktu",
    "hari",
    "malam",
    "pagi",
    "hati",
    "cinta",
    "rindu",
    "kasih",
    "sayang",
    "jiwa",
    "rasa",
    "luka",
    "air",
    "mata",
    "senyum",
    "tangan",
    "langkah",
    "jalan",
    "dunia",
    "hidup",
    "mati",
    "semua",
    "segala",
    "satu",
    "dua",
    "tiada",
    "tanpa",
    "bersama",
    "sendiri",
    "ini",
    "itu",
    "sini",
    "sana",
    "apa",
    "siapa",
    "mengapa",
    "kenapa",
    "bagaimana",
    "dimana",
    "pergi",
    "datang",
    "pulang",
    "tinggal",
    "hilang",
    "kembali",
    "tetap",
    "sampai",
    "hingga",
    "selamanya",
    "ku",
    "mu",
    "kini",
    "nanti",
    "dulu",
    "esok",
    "biar",
    "biarkan",
    "ingat",
    "lupa",
    "percaya",
    "tahu",
    "lihat",
    "dengar",
    "bilang",
    "kata",
    "cerita",
    "mimpi",
    "bahagia",
    "sedih",
    "menangis",
    "tertawa",
    "jatuh",
    "bangkit",
    "peluk",
    "genggam",
    "lepaskan",
    "maaf",
    "terima",
    "seperti",
    "bagai",
    "lebih",
    "paling",
    "sangat",
    "terlalu",
    "sungguh",
    "memang",
    "mungkin",
    "pasti",
    "walau",
    "walaupun",
    "meski",
    "meskipun",
    "agar",
    "supaya",
    "demi",
    "oleh",
    "tentang",
    "antara",
    "sebelum",
    "sesudah",
    "setelah",
    "sejak",
    "selama",
    "takkan",
    "kan",
    "tuk",
    "gak",
    "nggak",
    "udah",
    "aja",
    "banget",
    "sama",
    "buat",
    "punya",
    "jadi",
    "ada",
    "untukmu",
    "bersamamu",
    "dirimu",
    "diriku",
    "hatiku",
    "hatimu",
    "cintaku",
    "cintamu",
];

const STOPWORDS_EN: &[&str] = &[
    "the",
    "and",
    "you",
    "your",
    "yours",
    "you're",
    "you've",
    "you'll",
    "i'm",
    "i've",
    "i'll",
    "i'd",
    "don't",
    "can't",
    "won't",
    "didn't",
    "doesn't",
    "isn't",
    "aren't",
    "wasn't",
    "weren't",
    "ain't",
    "it's",
    "that's",
    "there's",
    "we're",
    "they're",
    "he's",
    "she's",
    "with",
    "that",
    "this",
    "these",
    "those",
    "for",
    "from",
    "have",
    "has",
    "had",
    "was",
    "were",
    "are",
    "been",
    "being",
    "will",
    "would",
    "could",
    "should",
    "shall",
    "might",
    "must",
    "not",
    "but",
    "what",
    "when",
    "where",
    "which",
    "who",
    "whom",
    "why",
    "how",
    "all",
    "every",
    "each",
    "some",
    "any",
    "none",
    "nothing",
    "everything",
    "something",
    "anything",
    "never",
    "ever",
    "always",
    "still",
    "just",
    "only",
    "even",
    "now",
    "then",
    "here",
    "there",
    "out",
    "into",
    "onto",
    "over",
    "under",
    "through",
    "around",
    "about",
    "after",
    "before",
    "between",
    "without",
    "within",
    "because",
    "while",
    "until",
    "though",
    "although",
    "if",
    "unless",
    "like",
    "love",
    "heart",
    "night",
    "day",
    "time",
    "life",
    "world",
    "eyes",
    "hand",
    "hands",
    "mind",
    "soul",
    "dream",
    "dreams",
    "away",
    "back",
    "down",
    "again",
    "more",
    "much",
    "many",
    "very",
    "too",
    "know",
    "think",
    "feel",
    "want",
    "need",
    "make",
    "take",
    "give",
    "come",
    "going",
    "gone",
    "keep",
    "hold",
    "let",
    "tell",
    "said",
    "say",
    "see",
    "look",
    "hear",
    "find",
    "found",
    "lost",
    "stay",
    "leave",
    "wait",
    "waiting",
    "fall",
    "falling",
    "my",
    "our",
    "their",
    "his",
    "her",
    "its",
    "she",
    "they",
    "them",
    "him",
    "us",
    "we",
];

/// Deteksi otomatis target bahasa terjemahan untuk mode `Auto`:
/// - CJK / Hangul (JP, KR, CN) — termasuk campuran JP + sedikit EN → `Some("en")`.
/// - Latin dominan Bahasa Indonesia → `None` (skip otomatis).
/// - Latin dominan Bahasa Inggris → `Some("id")`.
/// - Bahasa Latin asing lain (ES/FR/DE/dll.) → `Some("en")`.
/// - Kosong / simbol musik saja (`♪`) → `None`.
pub fn detect_lyrics_auto_target(lines: &[&str]) -> Option<&'static str> {
    let mut cjk_chars: usize = 0;
    let mut non_latin_other: usize = 0;
    let mut latin_chars: usize = 0;

    for line in lines {
        for ch in line.chars() {
            if is_cjk_or_hangul(ch) {
                cjk_chars += 1;
            } else if ch.is_alphabetic() {
                if ch.is_ascii_alphabetic() || ('\u{00C0}'..='\u{024F}').contains(&ch) {
                    latin_chars += 1;
                } else {
                    non_latin_other += 1;
                }
            }
        }
    }

    let total_alpha = cjk_chars + non_latin_other + latin_chars;
    if total_alpha == 0 {
        return None;
    }

    // CJK/Hangul (JP/KR/CN), termasuk lagu anime/J-Pop campur lirik Inggris.
    if cjk_chars >= 6 || (cjk_chars >= 3 && cjk_chars * 10 >= total_alpha) {
        return Some("en");
    }
    if cjk_chars > 0 && latin_chars == 0 {
        return Some("en");
    }
    // Aksara non-Latin lain (Cyrillic, Arab, Thai, dll.) → EN.
    if non_latin_other >= 4 && non_latin_other * 4 >= total_alpha {
        return Some("en");
    }

    // Analisis kata fungsi untuk teks Latin.
    let mut id_score: usize = 0;
    let mut en_score: usize = 0;
    let mut total_words: usize = 0;

    for line in lines {
        let mut cur = String::new();
        for ch in line.chars().chain(std::iter::once(' ')) {
            let norm_ap = if ch == '’' || ch == '‘' { '\'' } else { ch };
            if norm_ap.is_alphabetic() || norm_ap == '\'' {
                for lc in norm_ap.to_lowercase() {
                    cur.push(lc);
                }
            } else if !cur.is_empty() {
                let tok = cur.trim_matches('\'');
                if !tok.is_empty() {
                    total_words += 1;
                    if STOPWORDS_ID.contains(&tok) {
                        id_score += 1;
                    }
                    if STOPWORDS_EN.contains(&tok) {
                        en_score += 1;
                    }
                }
                cur.clear();
            }
        }
    }

    if total_words == 0 {
        return None;
    }

    if id_score > en_score && (id_score >= 2 || (id_score >= 1 && total_words <= 6)) {
        None
    } else if (en_score > id_score && (en_score >= 2 || (en_score >= 1 && total_words <= 6)))
        || (id_score > 0 && id_score == en_score)
    {
        Some("id")
    } else {
        Some("en")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationResult {
    pub source_lang: String,
    pub target_lang: String,
    pub same_language: bool,
    pub lines: Vec<Option<String>>,
}

/// Menghitung SHA-256 hash dari gabungan seluruh baris lirik input.
pub fn calculate_lyrics_hash(lines: &[String]) -> String {
    let mut hasher = Sha256::new();
    for line in lines {
        hasher.update(line.as_bytes());
        hasher.update(b"\n");
    }
    let hash = hasher.finalize();
    hash.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Mengambil terjemahan dari cache SQLite jika tersedia.
pub fn get_cached_translation(
    db: &Db,
    track_id: &str,
    target_lang: &str,
    lyrics_hash: &str,
) -> AppResult<Option<TranslationResult>> {
    db.with(|conn| {
        let mut stmt = conn.prepare(
            "SELECT source_lang, same_language, lines_json
             FROM lyrics_translations
             WHERE track_id = ?1 AND target_lang = ?2 AND lyrics_hash = ?3",
        )?;

        let mut rows = stmt.query(rusqlite::params![track_id, target_lang, lyrics_hash])?;
        if let Some(row) = rows.next()? {
            let source_lang: String = row.get(0)?;
            let same_language_int: i64 = row.get(1)?;
            let lines_json: String = row.get(2)?;

            let lines: Vec<Option<String>> = serde_json::from_str(&lines_json)
                .map_err(|e| AppError::invalid(format!("Gagal parse lines_json: {e}")))?;

            Ok(Some(TranslationResult {
                source_lang,
                target_lang: target_lang.to_string(),
                same_language: same_language_int != 0,
                lines,
            }))
        } else {
            Ok(None)
        }
    })
}

/// Menyimpan terjemahan ke cache SQLite.
pub fn save_cached_translation(
    db: &Db,
    track_id: &str,
    target_lang: &str,
    lyrics_hash: &str,
    result: &TranslationResult,
) -> AppResult<()> {
    let lines_json = serde_json::to_string(&result.lines)
        .map_err(|e| AppError::invalid(format!("Gagal serialize lines: {e}")))?;
    let now = now_ms();
    let same_lang_int = if result.same_language { 1 } else { 0 };

    db.with(|conn| {
        conn.execute(
            "INSERT INTO lyrics_translations
             (track_id, target_lang, lyrics_hash, source_lang, same_language, lines_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(track_id, target_lang, lyrics_hash) DO UPDATE SET
                source_lang = excluded.source_lang,
                same_language = excluded.same_language,
                lines_json = excluded.lines_json,
                created_at = excluded.created_at",
            rusqlite::params![
                track_id,
                target_lang,
                lyrics_hash,
                result.source_lang,
                same_lang_int,
                lines_json,
                now
            ],
        )?;
        Ok(())
    })
}

/// URL-encode string untuk x-www-form-urlencoded
fn url_encode(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len() * 3);
    for b in input.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(b as char);
            }
            b' ' => encoded.push('+'),
            _ => {
                encoded.push_str(&format!("%{:02X}", b));
            }
        }
    }
    encoded
}

/// Validasi kode bahasa target agar tidak bisa menyuntikkan query parameter ke URL.
fn validasi_target_lang(lang: &str) -> AppResult<()> {
    if !(2..=16).contains(&lang.len())
        || !lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(AppError::invalid("kode bahasa target tidak valid"));
    }
    Ok(())
}

/// Memanggil API Google Translate gtx dengan POST application/x-www-form-urlencoded
/// Pesan galat terjemahan.
///
/// Menyebut endpoint tidak resmi supaya pengguna tidak mengira koneksinya
/// rusak saat Google mengubah perilaku `gtx`.
pub fn pesan_endpoint_gagal(detail: &str) -> String {
    format!(
        "Terjemahan gagal ({detail}). Endpoint Google Translate yang dipakai tidak resmi dan bisa berubah sewaktu-waktu; ini bukan berarti internetmu rusak."
    )
}

async fn call_gtx_translate(
    client: &reqwest::Client,
    text: &str,
    target_lang: &str,
) -> Result<(String, String), AppError> {
    validasi_target_lang(target_lang)?;
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={}&dt=t",
        target_lang
    );

    let body = format!("q={}", url_encode(text));

    let res = client
        .post(&url)
        .header(
            reqwest::header::USER_AGENT,
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
        )
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(body)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Koneksi Google Translate gagal: {e}")))?;

    if !res.status().is_success() {
        return Err(AppError::Network(pesan_endpoint_gagal(&format!(
            "HTTP {}",
            res.status()
        ))));
    }

    let json: serde_json::Value = res.json().await.map_err(|e| {
        AppError::invalid(pesan_endpoint_gagal(&format!("respons tidak terbaca: {e}")))
    })?;

    // json[0] adalah array segmen hasil terjemahan: [[translated_text, original_text, ...], ...]
    let mut translated_full = String::new();
    if let Some(segments) = json.get(0).and_then(|v| v.as_array()) {
        for seg in segments {
            if let Some(t) = seg.get(0).and_then(|v| v.as_str()) {
                translated_full.push_str(t);
            }
        }
    }

    // json[2] adalah detected source language, mis. "en", "ja", "ko", "id"
    let source_lang = json
        .get(2)
        .and_then(|v| v.as_str())
        .unwrap_or("auto")
        .to_string();

    Ok((translated_full, source_lang))
}

/// Menangani terjemahan sub-chunk (misal 5 baris) saat batch besar kehilangan keselarasan baris.
async fn translate_sub_chunk(
    client: &reqwest::Client,
    sub_lines: &[String],
    target_lang: &str,
) -> Vec<String> {
    let delimiter = "\n---\n";
    let combined = sub_lines.join(delimiter);

    if let Ok((res, _)) = call_gtx_translate(client, &combined, target_lang).await {
        let parts: Vec<&str> = res.split("---").map(|s| s.trim()).collect();
        if parts.len() == sub_lines.len() {
            return parts.into_iter().map(|s| s.to_string()).collect();
        }
    }

    // Fallback ekstrem per baris jika delimiter rusak
    let mut out = Vec::with_capacity(sub_lines.len());
    for line in sub_lines {
        if line.trim().is_empty() {
            out.push(String::new());
            continue;
        }
        match call_gtx_translate(client, line, target_lang).await {
            Ok((t, _)) => out.push(t.trim().to_string()),
            Err(_) => out.push(String::new()),
        }
    }
    out
}

/// Menerjemahkan seluruh daftar baris lirik dengan line-alignment safeguard & batching.
pub async fn translate_lyrics_lines(
    lines: Vec<String>,
    target_lang: &str,
) -> Result<TranslationResult, AppError> {
    validasi_target_lang(target_lang)?;
    if lines.is_empty() {
        return Ok(TranslationResult {
            source_lang: "auto".into(),
            target_lang: target_lang.into(),
            same_language: false,
            lines: Vec::new(),
        });
    }

    let client = crate::http_client::new_client_builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| AppError::Network(format!("Gagal membuat HTTP client: {e}")))?;

    // 1. Filter baris kosong / instrumental, catat indeks asli
    let mut meaningful_indices = Vec::new();
    let mut meaningful_texts = Vec::new();

    for (idx, text) in lines.iter().enumerate() {
        let trimmed = text.trim();
        // Lewati baris kosong atau sekadar simbol musik instrumental
        if !trimmed.is_empty() && trimmed != "♪" && trimmed != "♬" {
            meaningful_indices.push(idx);
            meaningful_texts.push(trimmed.to_string());
        }
    }

    if meaningful_texts.is_empty() {
        return Ok(TranslationResult {
            source_lang: "auto".into(),
            target_lang: target_lang.into(),
            same_language: false,
            lines: vec![None; lines.len()],
        });
    }

    // 2. Chunking ~3.000 karakter untuk batching utama
    let mut all_translated_meaningful = Vec::with_capacity(meaningful_texts.len());
    let mut detected_source_lang = "auto".to_string();

    let mut current_chunk = Vec::new();
    let mut current_char_len = 0;

    for text in meaningful_texts {
        if current_char_len + text.len() > 3000 && !current_chunk.is_empty() {
            let chunk_combined = current_chunk.join("\n");
            let (translated_full, src) =
                call_gtx_translate(&client, &chunk_combined, target_lang).await?;
            detected_source_lang = src;

            let split_lines: Vec<&str> = translated_full.lines().map(|s| s.trim()).collect();
            if split_lines.len() == current_chunk.len() {
                for s in split_lines {
                    all_translated_meaningful.push(s.to_string());
                }
            } else {
                // Line count mismatch: Fallback per 5 baris
                for sub in current_chunk.chunks(5) {
                    let sub_res = translate_sub_chunk(&client, sub, target_lang).await;
                    all_translated_meaningful.extend(sub_res);
                }
            }

            current_chunk = Vec::new();
            current_char_len = 0;
        }

        current_char_len += text.len() + 1;
        current_chunk.push(text);
    }

    if !current_chunk.is_empty() {
        let chunk_combined = current_chunk.join("\n");
        let (translated_full, src) =
            call_gtx_translate(&client, &chunk_combined, target_lang).await?;
        detected_source_lang = src;

        let split_lines: Vec<&str> = translated_full.lines().map(|s| s.trim()).collect();
        if split_lines.len() == current_chunk.len() {
            for s in split_lines {
                all_translated_meaningful.push(s.to_string());
            }
        } else {
            // Line count mismatch: Fallback per 5 baris
            for sub in current_chunk.chunks(5) {
                let sub_res = translate_sub_chunk(&client, sub, target_lang).await;
                all_translated_meaningful.extend(sub_res);
            }
        }
    }

    // 3. Deteksi bahasa sama (same-language short circuit)
    let same_language = detected_source_lang.to_lowercase() == target_lang.to_lowercase();

    // 4. Petakan kembali ke array hasil dengan panjang tepat sama dengan input `lines`
    let mut final_lines: Vec<Option<String>> = vec![None; lines.len()];
    for (i, &orig_idx) in meaningful_indices.iter().enumerate() {
        if let Some(trans_str) = all_translated_meaningful.get(i) {
            let t = trans_str.trim();
            if !t.is_empty() {
                final_lines[orig_idx] = Some(t.to_string());
            }
        }
    }

    Ok(TranslationResult {
        source_lang: detected_source_lang,
        target_lang: target_lang.to_string(),
        same_language,
        lines: final_lines,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        calculate_lyrics_hash, detect_lyrics_auto_target, get_cached_translation,
        load_translation_mode, pesan_endpoint_gagal, save_cached_translation,
        save_translation_mode, validasi_target_lang, TranslationMode, TranslationResult,
    };
    use crate::db::Db;

    #[test]
    fn validasi_kode_bahasa_target() {
        assert!(validasi_target_lang("id").is_ok());
        assert!(validasi_target_lang("en").is_ok());
        assert!(validasi_target_lang("zh-cn").is_ok());
        assert!(validasi_target_lang("").is_err());
        assert!(validasi_target_lang("id&admin=1").is_err());
        assert!(validasi_target_lang("../en").is_err());
    }

    #[test]
    fn pesan_galat_menyebut_endpoint_tidak_resmi() {
        let pesan = pesan_endpoint_gagal("HTTP 429");
        assert!(pesan.contains("HTTP 429"));
        assert!(pesan.contains("tidak resmi"));
        assert!(pesan.contains("bukan berarti internetmu rusak"));
    }

    #[test]
    fn detect_lyrics_auto_target_jp_kr_cn_en_id_dan_campuran() {
        // JP -> en
        assert_eq!(
            detect_lyrics_auto_target(&["隠された真実は 衝撃の嚆矢だ", "夜に駆ける"]),
            Some("en")
        );
        // KR -> en
        assert_eq!(
            detect_lyrics_auto_target(&["사랑해 너를 기억해", "우리 함께 걸어가자"]),
            Some("en")
        );
        // CN -> en
        assert_eq!(
            detect_lyrics_auto_target(&["月亮代表我的心", "你问我爱你有多深"]),
            Some("en")
        );
        // EN -> id
        assert_eq!(
            detect_lyrics_auto_target(&[
                "Pink like dawn, soft like you",
                "Did I catch a twinkle in your eyes?",
                "I don't want to let you go tonight"
            ]),
            Some("id")
        );
        // ID -> None (skip)
        assert_eq!(
            detect_lyrics_auto_target(&[
                "Aku hanya ingin bersama denganmu",
                "Jangan pernah pergi dari hatiku yang selalu rindu"
            ]),
            None
        );
        // Campur JP + sedikit EN (anime / J-Pop) -> tetap en
        assert_eq!(
            detect_lyrics_auto_target(&[
                "Don't stop believing in the light tonight",
                "其れでも尚「自由」へ進め",
                "We will never fall down again",
                "崩れ然る固定観念 迷いを抱きながら"
            ]),
            Some("en")
        );
        // Latin asing lain (Spanyol / Jerman) -> en
        assert_eq!(
            detect_lyrics_auto_target(&[
                "Linker Weg? Rechter Weg?",
                "Der Freund? Der Feind?",
                "Wir sind die Jäger"
            ]),
            Some("en")
        );
        // Pendek / simbol musik saja -> aman tanpa panic
        assert_eq!(detect_lyrics_auto_target(&[]), None);
        assert_eq!(detect_lyrics_auto_target(&["♪", "  ", "♬"]), None);
        assert_eq!(detect_lyrics_auto_target(&["♪ ♪ ♪"]), None);
    }

    #[test]
    fn mode_terjemahan_persist_dan_cache_terpisah_per_bahasa() {
        let db = Db::open_in_memory().expect("db in-memory");
        assert_eq!(load_translation_mode(&db), TranslationMode::Off);
        save_translation_mode(&db, TranslationMode::Auto).expect("save auto");
        assert_eq!(load_translation_mode(&db), TranslationMode::Auto);
        assert_eq!(TranslationMode::Off.cycle(), TranslationMode::Auto);
        assert_eq!(TranslationMode::Auto.cycle(), TranslationMode::Id);
        assert_eq!(TranslationMode::Id.cycle(), TranslationMode::En);
        assert_eq!(TranslationMode::En.cycle(), TranslationMode::Off);

        // Cache id dan en untuk video_id & hash sama tidak saling menimpa.
        let lines = vec!["Hello world".to_string()];
        let hash = calculate_lyrics_hash(&lines);
        let res_id = TranslationResult {
            source_lang: "en".into(),
            target_lang: "id".into(),
            same_language: false,
            lines: vec![Some("Halo dunia".into())],
        };
        let res_en = TranslationResult {
            source_lang: "ja".into(),
            target_lang: "en".into(),
            same_language: false,
            lines: vec![Some("Hello world EN".into())],
        };
        save_cached_translation(&db, "vid1", "id", &hash, &res_id).expect("save id");
        save_cached_translation(&db, "vid1", "en", &hash, &res_en).expect("save en");

        let got_id = get_cached_translation(&db, "vid1", "id", &hash)
            .expect("get id")
            .expect("id cached");
        let got_en = get_cached_translation(&db, "vid1", "en", &hash)
            .expect("get en")
            .expect("en cached");
        assert_eq!(got_id.lines, vec![Some("Halo dunia".into())]);
        assert_eq!(got_en.lines, vec![Some("Hello world EN".into())]);
    }
}
