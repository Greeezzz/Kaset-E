//! Command Tauri untuk lirik (FEATURES-V3 §4 L1).

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::db::lyrics;
use crate::error::AppResult;
use crate::lyrics::lrc::{parse_lrc, ParsedLyrics};
use crate::lyrics::lrclib::{
    cari_lrclib, fetch_lrclib, metadata_lagu, KandidatLirik, MetadataLagu,
};
use crate::state::AppState;

/// Hasil pengembalian saat UI meminta lirik:
/// teks asli, metadata sumber, offset, dan struktur lirik yang siap dirender.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsResponse {
    pub video_id: String,
    pub lrc: String,
    pub sumber: String,
    pub offset_ms: i64,
    pub diambil_pada: i64,
    pub parsed: ParsedLyrics,
}

#[tauri::command]
pub async fn lyrics_get(
    state: State<'_, AppState>,
    video_id: String,
) -> AppResult<Option<LyricsResponse>> {
    let raw = lyrics::get_lyrics(&state.db, &video_id)?;
    if let Some(item) = raw {
        let parsed = parse_lrc(&item.lrc);
        Ok(Some(LyricsResponse {
            video_id: item.video_id,
            lrc: item.lrc,
            sumber: item.sumber,
            offset_ms: item.offset_ms,
            diambil_pada: item.diambil_pada,
            parsed,
        }))
    } else {
        Ok(None)
    }
}

#[tauri::command]
pub async fn lyrics_set_from_text(
    state: State<'_, AppState>,
    video_id: String,
    text: String,
    sumber: Option<String>,
    offset_ms: Option<i64>,
) -> AppResult<LyricsResponse> {
    let sumber_str = sumber.unwrap_or_else(|| "impor".to_string());
    lyrics::set_lyrics_text(&state.db, &video_id, &text, &sumber_str, offset_ms)?;

    let raw = lyrics::get_lyrics(&state.db, &video_id)?.ok_or_else(|| {
        crate::error::AppError::NotFound("Lirik tidak ditemukan setelah disimpan".into())
    })?;

    let parsed = parse_lrc(&raw.lrc);
    Ok(LyricsResponse {
        video_id: raw.video_id,
        lrc: raw.lrc,
        sumber: raw.sumber,
        offset_ms: raw.offset_ms,
        diambil_pada: raw.diambil_pada,
        parsed,
    })
}

#[tauri::command]
pub async fn lyrics_set_offset(
    state: State<'_, AppState>,
    video_id: String,
    offset_ms: i64,
) -> AppResult<bool> {
    lyrics::set_lyrics_offset(&state.db, &video_id, offset_ms)
}

#[tauri::command]
pub async fn lyrics_delete(state: State<'_, AppState>, video_id: String) -> AppResult<bool> {
    lyrics::delete_lyrics(&state.db, &video_id)
}

/// Mengambil lirik otomatis dari LRCLIB saat lagu belum punya lirik lokal.
/// Jika berhasil ditemukan, otomatis disimpan ke database SQLite sebagai sumber "lrclib".
#[tauri::command]
pub async fn lyrics_fetch_lrclib(
    state: State<'_, AppState>,
    video_id: String,
    title: String,
    artist: String,
    duration_secs: Option<f64>,
) -> AppResult<Option<LyricsResponse>> {
    // 1. Cek apakah di database sudah ada lirik (hindari network request ganda)
    if let Some(existing) = lyrics::get_lyrics(&state.db, &video_id)? {
        let parsed = parse_lrc(&existing.lrc);
        return Ok(Some(LyricsResponse {
            video_id: existing.video_id,
            lrc: existing.lrc,
            sumber: existing.sumber,
            offset_ms: existing.offset_ms,
            diambil_pada: existing.diambil_pada,
            parsed,
        }));
    }

    // 2. Panggil API LRCLIB
    match fetch_lrclib(&title, &artist, duration_secs).await {
        Ok(Some(text)) => {
            let parsed = parse_lrc(&text);
            if parsed.lines.is_empty() {
                return Ok(None);
            }

            // Simpan otomatis ke DB
            lyrics::set_lyrics_text(&state.db, &video_id, &text, "lrclib", None)?;

            let raw = lyrics::get_lyrics(&state.db, &video_id)?.ok_or_else(|| {
                crate::error::AppError::NotFound("Lirik tidak ditemukan setelah disimpan".into())
            })?;

            Ok(Some(LyricsResponse {
                video_id: raw.video_id,
                lrc: raw.lrc,
                sumber: raw.sumber,
                offset_ms: raw.offset_ms,
                diambil_pada: raw.diambil_pada,
                parsed,
            }))
        }
        Ok(None) => Ok(None),
        Err(e) => {
            tracing::warn!(error = %e, "LRCLIB fetch error");
            Ok(None)
        }
    }
}

/// Metadata yang sudah dibersihkan (judul, artis, hasil parser `Artis - Judul`).
/// Dipakai UI untuk mengisi kolom pencarian manual dengan judul yang layak.
#[tauri::command]
pub fn lyrics_metadata_lirik(title: String, artist: String) -> MetadataLagu {
    metadata_lagu(&title, &artist)
}

/// Pencarian manual di LRCLIB untuk panel `CARI LIRIK`.
///
/// Berbeda dari `lyrics_fetch_lrclib`, jalur ini dipicu klik user sehingga tidak
/// bergantung pada setting opt-in; user sendiri yang meminta pencarian.
#[tauri::command]
pub async fn lyrics_search_lrclib(
    query: String,
    duration_secs: Option<f64>,
) -> AppResult<Vec<KandidatLirik>> {
    cari_lrclib(&query, duration_secs)
        .await
        .map_err(crate::error::AppError::Network)
}

/// Impor berkas lirik yang dipilih lewat dialog native.
///
/// `token` berasal dari `pilih_berkas_lirik`, bukan path dari frontend. Ini
/// mencegah IPC dipakai membaca berkas sembarang di disk.
/// Membaca berkas (maks 1MB), memvalidasi teks UTF-8 / decode, menyimpan ke DB, dan mengembalikan parsed lirik.
#[tauri::command]
pub async fn lyrics_import_file(
    state: State<'_, AppState>,
    video_id: String,
    token: String,
) -> AppResult<LyricsResponse> {
    let p = crate::commands::picker::ambil_wajib(&token)?;

    // TOCTOU: buka dulu, lalu ambil metadata dari handle yang sama. Memakai
    // `fs::metadata(path)` lalu `fs::read(path)` memberi celah untuk menukar
    // berkas di antara kedua panggilan.
    let mut berkas = std::fs::File::open(&p)?;
    let metadata = berkas.metadata()?;
    if !metadata.is_file() {
        return Err(crate::error::AppError::invalid("Path bukan berkas reguler"));
    }
    if metadata.len() > 1_048_576 {
        return Err(crate::error::AppError::invalid(
            "Ukuran berkas lirik melebihi batas 1 MB",
        ));
    }

    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    std::io::Read::read_to_end(&mut berkas, &mut bytes)?;
    if bytes.len() > 1_048_576 {
        return Err(crate::error::AppError::invalid(
            "Ukuran berkas lirik melebihi batas 1 MB",
        ));
    }
    // Coba konversi UTF-8; jika bukan UTF-8 murni, gunakan lossy decode
    let text = match String::from_utf8(bytes.clone()) {
        Ok(s) => s,
        Err(_) => String::from_utf8_lossy(&bytes).to_string(),
    };

    let parsed = parse_lrc(&text);
    if parsed.lines.is_empty() {
        return Err(crate::error::AppError::invalid(
            "Berkas lirik tidak memiliki baris teks yang dapat dibaca",
        ));
    }

    lyrics::set_lyrics_text(&state.db, &video_id, &text, "impor", None)?;

    let raw = lyrics::get_lyrics(&state.db, &video_id)?.ok_or_else(|| {
        crate::error::AppError::NotFound("Lirik tidak ditemukan setelah disimpan".into())
    })?;

    Ok(LyricsResponse {
        video_id: raw.video_id,
        lrc: raw.lrc,
        sumber: raw.sumber,
        offset_ms: raw.offset_ms,
        diambil_pada: raw.diambil_pada,
        parsed,
    })
}

/// Menerjemahkan baris lirik menggunakan Google Translate gtx dengan cache SQLite lokal.
#[tauri::command]
pub async fn translate_lyrics(
    state: State<'_, AppState>,
    track_id: String,
    target_lang: String,
    lines: Vec<String>,
) -> AppResult<crate::lyrics::translate::TranslationResult> {
    use crate::lyrics::translate::{
        calculate_lyrics_hash, get_cached_translation, save_cached_translation,
        translate_lyrics_lines,
    };

    let target = target_lang.trim().to_lowercase();
    let lyrics_hash = calculate_lyrics_hash(&lines);

    // 1. Cek cache SQLite
    if let Ok(Some(cached)) = get_cached_translation(&state.db, &track_id, &target, &lyrics_hash) {
        return Ok(cached);
    }

    // 2. Jika tidak ada di cache, lakukan translate via Google Translate gtx
    let res = translate_lyrics_lines(lines, &target).await?;

    // 3. Simpan ke cache jika sukses
    let _ = save_cached_translation(&state.db, &track_id, &target, &lyrics_hash, &res);

    Ok(res)
}
