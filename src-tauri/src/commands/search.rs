use serde::Serialize;
use tauri::State;

use crate::db::{search_history, track_count, tracks};
use crate::error::{AppError, AppResult};
use crate::models::{Quality, ResolvedStream, SearchResults, Track};
use crate::state::AppState;

/// Batas panjang query: cegah UI mengirim string raksasa ke resolver/katalog.
const MAX_QUERY_LEN: usize = 256;

#[tauri::command]
pub async fn search(state: State<'_, AppState>, query: String) -> AppResult<SearchResults> {
    let q = query.trim();
    if q.is_empty() {
        return Err(AppError::invalid("kata kunci kosong"));
    }
    if q.chars().count() > MAX_QUERY_LEN {
        return Err(AppError::invalid("kata kunci terlalu panjang"));
    }
    let results = state.catalog().search(q).await?;

    // Simpan metadata hasil pencarian ke `tracks` sekarang juga.
    // Alasannya bukan sekadar cache: semua tabel lain (favorites, history,
    // queue_items, playlist_tracks, dan listen_events di Fase 4) punya FK ke
    // tracks(video_id). Kalau lagu belum ada di sana, insert-nya gagal.
    // Menulis di sini berarti user bisa memutar, memfavoritkan, atau
    // mengantrekan hasil pencarian tanpa langkah tambahan.
    if let Err(e) = tracks::ensure_tracks(&state.db, &results.tracks) {
        // Jangan gagalkan pencarian hanya karena penulisan cache gagal — user
        // tetap harus bisa melihat dan memutar hasilnya.
        tracing::warn!(error = %e, "gagal menyimpan metadata hasil pencarian");
    }

    // Catat ke riwayat. Hanya pencarian yang benar-benar dijalankan yang
    // dicatat — bukan tiap ketikan — supaya daftar "terakhir dicari" berisi
    // niat user, bukan setiap huruf yang lewat.
    if let Err(e) = search_history::catat(&state.db, q) {
        tracing::warn!(error = %e, "gagal mencatat riwayat pencarian");
    }
    if let Err(e) = search_history::pangkas(&state.db, 100) {
        tracing::warn!(error = %e, "gagal memangkas riwayat pencarian");
    }

    Ok(results)
}

#[tauri::command]
pub async fn search_suggestions(
    state: State<'_, AppState>,
    query: String,
) -> AppResult<Vec<String>> {
    state.catalog().suggestions(query.trim()).await
}

#[tauri::command]
pub async fn track(state: State<'_, AppState>, video_id: String) -> AppResult<Track> {
    state.catalog().track(&video_id).await
}

/// Parse durasi teks seperti "3:45" atau "1:02:10" menjadi milidetik.
fn parse_durasi_ms(teks: &str) -> Option<u64> {
    let parts: Vec<u64> = teks
        .trim()
        .split(':')
        .map(|p| p.trim().parse::<u64>().ok())
        .collect::<Option<Vec<_>>>()?;
    let secs = match parts.as_slice() {
        [m, s] => m * 60 + s,
        [h, m, s] => h * 3600 + m * 60 + s,
        _ => return None,
    };
    Some(secs * 1000)
}

/// Ambil teks dari objek InnerTube `{ runs: [{ text: "..." }] }` atau `{ simpleText: "..." }`.
fn ambil_teks_innertube(v: &serde_json::Value) -> String {
    if let Some(s) = v.get("simpleText").and_then(|x| x.as_str()) {
        return s.trim().to_string();
    }
    if let Some(runs) = v.get("runs").and_then(|x| x.as_array()) {
        let mut out = String::new();
        for r in runs {
            if let Some(t) = r.get("text").and_then(|x| x.as_str()) {
                out.push_str(t);
            }
        }
        return out.trim().to_string();
    }
    String::new()
}

/// Ekstrak seluruh `playlistPanelVideoRenderer` dari respons JSON InnerTube `/next`.
fn kumpulkan_radio_tracks(node: &serde_json::Value, out: &mut Vec<Track>) {
    match node {
        serde_json::Value::Object(map) => {
            if let Some(renderer) = map.get("playlistPanelVideoRenderer") {
                let vid = renderer
                    .get("videoId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let title = renderer
                    .get("title")
                    .map(ambil_teks_innertube)
                    .unwrap_or_default();
                let byline = renderer
                    .get("shortBylineText")
                    .or_else(|| renderer.get("longBylineText"))
                    .map(ambil_teks_innertube)
                    .unwrap_or_default();
                let artist = byline
                    .split('•')
                    .next()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Unknown")
                    .to_string();
                let duration_ms = renderer
                    .get("lengthText")
                    .map(ambil_teks_innertube)
                    .and_then(|s| parse_durasi_ms(&s));

                if !vid.is_empty() && !title.is_empty() {
                    out.push(Track {
                        video_id: vid.to_string(),
                        title,
                        artist,
                        album: None,
                        duration_ms,
                        cover_key: format!("v:{vid}"),
                    });
                }
            }
            for val in map.values() {
                kumpulkan_radio_tracks(val, out);
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                kumpulkan_radio_tracks(item, out);
            }
        }
        _ => {}
    }
}

async fn fetch_ytm_radio(video_id: &str, playlist_id: &str) -> Option<Vec<Track>> {
    let client = crate::http_client::new_client_builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .ok()?;
    let body = serde_json::json!({
        "videoId": video_id,
        "playlistId": playlist_id,
        "isAudioOnly": true,
        "context": {
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": "1.20241120.01.00",
                "hl": "en",
                "gl": "US"
            }
        }
    });
    let resp = client
        .post("https://music.youtube.com/youtubei/v1/next?prettyPrint=false")
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .json(&body)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: serde_json::Value = resp.json().await.ok()?;
    let mut tracks = Vec::new();
    kumpulkan_radio_tracks(&json, &mut tracks);
    Some(tracks)
}

/// Ambil daftar lagu terkait (Autoplay / Radio Queue) untuk sebuah lagu.
/// Memprioritaskan radio YouTube Music (`RDAMVM{video_id}` → `RD{video_id}`),
/// lalu fallback ke pencarian katalog berdasarkan `{artist}`.
#[tauri::command]
pub async fn fetch_related_tracks(
    state: State<'_, AppState>,
    video_id: String,
    title: String,
    artist: String,
) -> Result<Vec<Track>, String> {
    let vid = video_id.trim();
    if vid.is_empty() {
        return Ok(Vec::new());
    }

    let mut raw: Vec<Track> = Vec::new();
    for prefix in ["RDAMVM", "RD"] {
        let pl_id = format!("{prefix}{vid}");
        if let Some(found) = fetch_ytm_radio(vid, &pl_id).await {
            if found.iter().any(|t| t.video_id != vid) {
                raw = found;
                break;
            }
        }
    }

    // Fallback ke pencarian berdasarkan artist (atau title jika artist kosong)
    if raw.iter().all(|t| t.video_id == vid) {
        let q = if !artist.trim().is_empty() {
            artist.trim().to_string()
        } else {
            title.trim().to_string()
        };
        if !q.is_empty() {
            if let Ok(res) = state.catalog().search(&q).await {
                raw = res.tracks;
            }
        }
    }

    // Filter lagu yang sedang diputar, hapus duplikat, batasi maksimal 15 lagu.
    let mut seen = std::collections::HashSet::new();
    seen.insert(vid.to_string());
    let mut out = Vec::with_capacity(15);
    for t in raw {
        if seen.insert(t.video_id.clone()) {
            out.push(t);
            if out.len() >= 15 {
                break;
            }
        }
    }

    // Simpan ke tabel `tracks` agar FK `queue_items` tidak gagal saat diantrekan.
    if !out.is_empty() {
        let _ = tracks::ensure_tracks(&state.db, &out);
    }

    Ok(out)
}

/// Status katalog: apakah sudah memakai YouTube Music atau masih mock.
/// Dipakai UI supaya user tahu kalau pencarian belum nyata.
#[tauri::command]
pub async fn catalog_status(state: State<'_, AppState>) -> AppResult<bool> {
    Ok(state.catalog_is_live())
}

/// Status error terakhir katalog (jika ada).
#[tauri::command]
pub async fn catalog_last_error(state: State<'_, AppState>) -> AppResult<Option<String>> {
    Ok(state.last_catalog_error.read().clone())
}

/// Status pemutaran: apakah resolver nyata (yt-dlp) sudah aktif.
///
/// Penting untuk UI: kalau false, pemutaran memang belum tersedia (mis. yt-dlp
/// gagal diunduh saat offline). Menampilkan ini mencegah user mengira aplikasi
/// rusak padahal hanya perlu koneksi untuk mengunduh sekali.
#[tauri::command]
pub async fn resolver_status(state: State<'_, AppState>) -> AppResult<bool> {
    Ok(state.resolver_is_live())
}

/// Status error terakhir resolver (jika ada).
/// Status proxy audio terakhir, untuk panel DBG.
///
/// Mengembalikan (request terakhir, hasil upstream terakhir, jumlah request).
/// Di desktop ketiganya kosong/0 karena proxy hanya dipakai di Android — itu
/// memang jawaban yang benar, bukan error.
#[tauri::command]
pub async fn proxy_status(state: State<'_, AppState>) -> AppResult<(String, String, u64)> {
    let s = state.status_proxy.read();
    Ok((
        s.request_terakhir.clone(),
        s.upstream_terakhir.clone(),
        s.jumlah_request,
    ))
}

#[tauri::command]
pub async fn resolver_last_error(state: State<'_, AppState>) -> AppResult<Option<String>> {
    Ok(state.last_resolver_error.read().clone())
}

/// Apakah pemutar sedang disiapkan (unduh + ekstrak yt-dlp pertama kali).
///
/// UI memakainya untuk menampilkan "MENYIAPKAN PEMUTAR…" — proses ini butuh
/// unduhan 22,8 MB dan ekstraksi ±3,5 detik, dan tanpa status yang jelas
/// pengguna akan mengira aplikasinya rusak.
#[tauri::command]
pub async fn resolver_preparing() -> AppResult<bool> {
    #[cfg(not(target_os = "android"))]
    {
        Ok(crate::resolver::ytdlp::sedang_menyiapkan())
    }
    #[cfg(target_os = "android")]
    {
        Ok(false)
    }
}

#[tauri::command]
pub async fn resolve_stream(
    state: State<'_, AppState>,
    video_id: String,
    quality: Option<Quality>,
) -> AppResult<ResolvedStream> {
    if video_id.trim().is_empty() {
        return Err(AppError::invalid("video_id kosong"));
    }
    // Catatan: Fase 1 akan membungkus ini dengan backoff + circuit breaker
    // (docs/RESILIENCE.md). Command tetap tipis: validasi → service → hasil.
    // Sekalian jamin lagunya ada di `tracks`: resolve bisa dipanggil tanpa
    // lewat pencarian (mis. queue dipulihkan saat app dibuka), dan penulisan
    // metadata YouTube yang berubah saat resolve adalah perilaku yang benar.
    let mulai = std::time::Instant::now();
    if let Ok(t) = state.catalog().track(&video_id).await {
        if let Err(e) = crate::db::ensure_track(&state.db, &t) {
            tracing::warn!(error = %e, video_id, "gagal menyimpan metadata lagu");
        }
    }
    let catalog_ms = mulai.elapsed().as_millis();

    let mulai_resolve = std::time::Instant::now();
    let res = state
        .resolver()
        .resolve(&video_id, quality.unwrap_or(Quality::High))
        .await;
    let resolve_ms = mulai_resolve.elapsed().as_millis();
    let total_ms = mulai.elapsed().as_millis();

    // Ukur delay (MVP.md Fase 1.5): catat durasi tanpa pernah mencatat URL stream
    // penuh (RESILIENCE.md §6).
    tracing::info!(
        video_id,
        catalog_ms,
        resolve_ms,
        total_ms,
        ok = res.is_ok(),
        "resolve_stream selesai"
    );

    // Android: daftar URL googlevideo ke proxy audio lokal, lalu kembalikan URL
    // lokal `http://127.0.0.1:<port>/stream/<id>` ke WebView. WebView tidak bisa
    // mengirim User-Agent googlevideo yang benar saat mengambil URL langsung
    // (gejala: MediaError 4 / "URL kedaluwarsa" walau URL masih segar), jadi
    // Rust yang mengalirkan byte-nya. `user_agent` hasil resolve diteruskan agar
    // proxy memakai UA yang sama persis. Kalau proxy tidak jalan (gagal bind),
    // URL asli tetap dikembalikan — pemutaran jatuh ke perilaku lama.
    #[cfg(target_os = "android")]
    let res = res.map(|mut stream| {
        if let Some(lokasi) = crate::audio_proxy::daftar(
            &stream.url,
            stream.user_agent.as_deref().unwrap_or(""),
            &stream.mime,
            stream.client.as_deref(),
        ) {
            stream.url = lokasi;
            // URL googlevideo + UA sudah disimpan proxy; frontend cukup menerima
            // URL lokal. Bersihkan UA asli dan client supaya tidak ikut terkirim ke WebView.
            stream.user_agent = None;
            stream.client = None;
        }
        stream
    });

    res
}

/// Satu entri riwayat pencarian untuk UI.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHistoryRow {
    pub query: String,
    pub hits: i64,
    pub last_used_at: i64,
}

/// Riwayat pencarian terbaru, terbaru dulu.
#[tauri::command]
pub async fn search_history_list(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> AppResult<Vec<SearchHistoryRow>> {
    Ok(search_history::daftar(&state.db, limit.unwrap_or(10))?
        .into_iter()
        .map(|i| SearchHistoryRow {
            query: i.query,
            hits: i.hits,
            last_used_at: i.last_used_at,
        })
        .collect())
}

/// Hapus satu entri riwayat. `true` = ada yang terhapus.
#[tauri::command]
pub async fn search_history_remove(state: State<'_, AppState>, query: String) -> AppResult<bool> {
    search_history::hapus(&state.db, &query)
}

/// Kosongkan seluruh riwayat pencarian. Mengembalikan jumlah yang dihapus.
#[tauri::command]
pub async fn search_history_clear(state: State<'_, AppState>) -> AppResult<i64> {
    search_history::kosongkan(&state.db)
}

/// Berapa lagu yang sudah dikenal database. Dipakai Settings dan test manual
/// untuk memastikan jalur pencarian benar-benar menulis ke `tracks`.
#[tauri::command]
pub async fn tracks_count(state: State<'_, AppState>) -> AppResult<i64> {
    track_count(&state.db)
}
