use tauri::State;

use crate::db::library;
use crate::error::{AppError, AppResult};
use crate::models::{HistoryEntry, Track};
use crate::state::AppState;

/// Favorit: tambah kalau belum ada, hapus kalau sudah ada.
///
/// Satu command untuk dua arah karena UI-nya satu tombol. Mengembalikan
/// keadaan akhir supaya UI tidak perlu menebak.
#[tauri::command]
pub async fn toggle_favorite(state: State<'_, AppState>, track: Track) -> AppResult<bool> {
    if library::is_favorite(&state.db, &track.video_id)? {
        library::remove_favorite(&state.db, &track.video_id)?;
        Ok(false)
    } else {
        library::add_favorite(&state.db, &track)?;
        Ok(true)
    }
}

#[tauri::command]
pub async fn list_favorites(state: State<'_, AppState>) -> AppResult<Vec<Track>> {
    library::list_favorites(&state.db)
}

#[tauri::command]
pub async fn is_favorite(state: State<'_, AppState>, video_id: String) -> AppResult<bool> {
    library::is_favorite(&state.db, &video_id)
}

/// Catat pemutaran. Dipanggil UI saat audio benar-benar mulai berbunyi.
#[tauri::command]
pub async fn record_play(state: State<'_, AppState>, track: Track) -> AppResult<()> {
    library::record_play(&state.db, &track)
}

/// Catat potongan waktu mendengar (Fase 4a).
///
/// UI mengirim delta yang sudah dihitung `Akumulator` di sisi frontend; di sini
/// tinggal menulis. `deltaMs` <= 0 diabaikan, dan pencatatan dihormati kalau
/// pengguna mematikannya.
#[tauri::command]
pub async fn listen_record(
    state: State<'_, AppState>,
    video_id: String,
    delta_ms: i64,
    started_at: i64,
) -> AppResult<()> {
    if !crate::db::listen::aktif(&state.db) {
        return Ok(());
    }
    // FK ke `tracks`: pastikan lagunya dikenal sebelum menulis, kalau tidak
    // insert akan gagal dan delta itu hilang diam-diam.
    if !crate::db::tracks::track_exists(&state.db, &video_id)? {
        return Ok(());
    }
    crate::db::listen::catat_delta(&state.db, &video_id, delta_ms, started_at)
}

/// Ringkasan statistik mendengar. Dipakai layar Stats (Fase 4b).
#[tauri::command]
pub async fn listen_summary(state: State<'_, AppState>) -> AppResult<crate::db::listen::Ringkasan> {
    crate::db::listen::ringkasan(&state.db)
}

/// Statistik mendengar lengkap untuk layar Stats (Fase 4b).
///
/// `tz_offset_min` = menit ke timur UTC (WIB = 420). Dikirim UI karena Rust
/// tidak punya akses ke zona waktu lokal tanpa dependensi tambahan, dan
/// "mendengar jam 21:00" hanya bermakna dalam waktu lokal pengguna.
#[tauri::command]
pub async fn listen_stats(
    state: State<'_, AppState>,
    rentang: crate::db::stats::Rentang,
    tz_offset_min: i32,
    limit: Option<usize>,
) -> AppResult<crate::db::stats::Statistik> {
    crate::db::stats::hitung(
        &state.db,
        rentang,
        tz_offset_min,
        crate::db::listen::sekarang_ms(),
        limit.unwrap_or(20),
    )
}

/// Hapus seluruh data statistik mendengar.
#[tauri::command]
pub async fn listen_clear(state: State<'_, AppState>) -> AppResult<usize> {
    crate::db::listen::hapus_semua(&state.db)
}

#[tauri::command]
pub async fn listen_export_events(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> AppResult<Vec<crate::db::listen::ListenEventSync>> {
    crate::db::listen::ekspor_event(&state.db, limit.unwrap_or(500))
}

#[tauri::command]
pub async fn listen_import_events(
    state: State<'_, AppState>,
    events: Vec<crate::db::listen::ListenEventSync>,
) -> AppResult<usize> {
    crate::db::listen::impor_event(&state.db, &events)
}

#[tauri::command]
pub async fn list_history(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> AppResult<Vec<Track>> {
    library::list_history(&state.db, limit.unwrap_or(100))
}

/// Setiap pemutaran (tidak digabung) dengan `played_at` asli, untuk push sync.
#[tauri::command]
pub async fn history_entries(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> AppResult<Vec<HistoryEntry>> {
    library::history_entries(&state.db, limit.unwrap_or(1000))
}

/// Impor satu pemutaran dari cloud tanpa mengubah `played_at`.
#[tauri::command]
pub async fn import_history(state: State<'_, AppState>, entry: HistoryEntry) -> AppResult<bool> {
    library::import_history(&state.db, &entry)
}

#[tauri::command]
pub async fn clear_history(state: State<'_, AppState>) -> AppResult<usize> {
    // Riwayat dan statistik mendengar satu paket privasi.
    let (riwayat, _) = library::clear_history_dan_stats(&state.db)?;
    Ok(riwayat)
}

/// Hapus riwayat putar + statistik mendengar di cloud untuk sesi aktif.
///
/// Dipisah dari `clear_history` karena butuh jaringan dan token; kalau lokal
/// sudah bersih tapi cloud gagal, frontend menampilkan error tanpa mengulang
/// penghapusan lokal.
#[tauri::command]
pub async fn hapus_riwayat_cloud(access_token: String, user_id: String) -> AppResult<()> {
    kaset_core::auth::hapus_riwayat_cloud(&access_token, &user_id)
        .await
        .map_err(|e| AppError::Network(e.to_string()))
}

#[tauri::command]
pub async fn history_count(state: State<'_, AppState>) -> AppResult<i64> {
    library::history_count(&state.db)
}

/// Validasi nama playlist: tidak kosong, tidak kepanjangan.
fn validate_name(name: &str) -> AppResult<&str> {
    let n = name.trim();
    if n.is_empty() {
        return Err(AppError::invalid("nama playlist kosong"));
    }
    if n.chars().count() > 120 {
        return Err(AppError::invalid("nama playlist terlalu panjang"));
    }
    Ok(n)
}

#[tauri::command]
pub async fn create_playlist(
    state: State<'_, AppState>,
    name: String,
) -> AppResult<crate::db::playlist::Playlist> {
    crate::db::playlist::create(&state.db, validate_name(&name)?)
}

#[tauri::command]
pub async fn create_playlist_with_uuid(
    state: State<'_, AppState>,
    name: String,
    uuid: String,
    description: Option<String>,
) -> AppResult<crate::db::playlist::Playlist> {
    crate::db::playlist::create_with_uuid(
        &state.db,
        validate_name(&name)?,
        &uuid,
        description.as_deref(),
    )
}

#[tauri::command]
pub async fn rename_playlist(
    state: State<'_, AppState>,
    id: i64,
    name: String,
) -> AppResult<crate::db::playlist::Playlist> {
    crate::db::playlist::rename(&state.db, id, validate_name(&name)?)
}

#[tauri::command]
pub async fn delete_playlist(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    // Hapus berkas cover lebih dulu, sebelum baris DB hilang — kalau urutannya
    // dibalik, nama file di DB sudah tidak ada dan berkasnya jadi yatim.
    if let Ok(pl) = crate::db::playlist::get(&state.db, id) {
        if let Some(name) = pl.cover_path {
            if let Some(dir) = crate::paths::playlist_covers_dir() {
                crate::playlist_cover::remove(&dir, &name);
            }
        }
    }
    crate::db::playlist::delete(&state.db, id)
}

/// Simpan detail playlist (nama, deskripsi, mode cover) tanpa menyentuh berkas.
///
/// `coverPath` sengaja tidak diekspos di sini — nama file cover hanya boleh
/// ditulis oleh `playlist_cover_set` / `playlist_cover_clear`, supaya DB tidak
/// bisa menunjuk berkas yang tidak pernah dibuat service gambar.
#[tauri::command]
pub async fn playlist_update_details(
    state: State<'_, AppState>,
    id: i64,
    name: Option<String>,
    description: Option<String>,
    cover_mode: Option<String>,
) -> AppResult<crate::db::playlist::Playlist> {
    let nama = name.as_deref().map(validate_name).transpose()?;

    if let Some(d) = description.as_deref() {
        if d.chars().count() > 200 {
            return Err(AppError::invalid("deskripsi maksimal 200 karakter"));
        }
    }
    if let Some(m) = cover_mode.as_deref() {
        if !matches!(m, "auto" | "custom" | "generative") {
            return Err(AppError::invalid("mode cover tidak dikenal"));
        }
    }

    crate::db::playlist::update_details(
        &state.db,
        id,
        nama,
        description.as_deref().map(Some),
        cover_mode.as_deref(),
        None,
    )?;
    crate::db::playlist::get(&state.db, id)
}

/// Unggah cover playlist dari byte gambar.
///
/// Pemrosesan seluruhnya di Rust: validasi magic bytes, batas ukuran, decode
/// dengan batas dimensi, crop tengah 1:1, resize 512, encode JPEG. UI hanya
/// mengirim byte mentah; tidak ada gambar yang ditulis apa adanya ke disk dan
/// tidak ada base64 di SQLite.
///
/// Kalau playlist sudah punya cover kustom, berkas lama dihapus setelah berkas
/// baru berhasil ditulis — urutan ini mencegah playlist kehilangan cover kalau
/// penulisan baru gagal.
#[tauri::command]
pub async fn playlist_cover_set(
    state: State<'_, AppState>,
    id: i64,
    bytes: Vec<u8>,
) -> AppResult<crate::db::playlist::Playlist> {
    let pl = crate::db::playlist::get(&state.db, id)?;
    let dir = crate::paths::playlist_covers_dir()
        .ok_or_else(|| AppError::invalid("folder data tidak ada"))?;

    let jpeg = crate::playlist_cover::process(&bytes)?;
    let name = crate::playlist_cover::file_name_for(id);
    crate::playlist_cover::write(&dir, &name, &jpeg)?;

    // Berkas lama baru dihapus setelah berkas baru benar-benar ada di disk.
    if let Some(lama) = pl.cover_path.as_deref() {
        if lama != name {
            crate::playlist_cover::remove(&dir, lama);
        }
    }

    crate::db::playlist::update_details(
        &state.db,
        id,
        None,
        None,
        Some("custom"),
        Some(Some(&name)),
    )?;
    crate::db::playlist::get(&state.db, id)
}

/// Hapus cover kustom dan kembalikan playlist ke mode otomatis (mosaik).
#[tauri::command]
pub async fn playlist_cover_clear(
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<crate::db::playlist::Playlist> {
    let pl = crate::db::playlist::get(&state.db, id)?;
    if let Some(name) = pl.cover_path.as_deref() {
        if let Some(dir) = crate::paths::playlist_covers_dir() {
            crate::playlist_cover::remove(&dir, name);
        }
    }
    crate::db::playlist::update_details(&state.db, id, None, None, Some("auto"), Some(None))?;
    crate::db::playlist::get(&state.db, id)
}

/// Path absolut cover playlist untuk `convertFileSrc` di UI.
///
/// UI tidak pernah menyusun path sendiri dari nama file: hanya Rust yang tahu
/// folder data, dan hanya nama file yang aman yang boleh digabung.
#[tauri::command]
pub async fn playlist_cover_path(state: State<'_, AppState>, id: i64) -> AppResult<Option<String>> {
    let pl = crate::db::playlist::get(&state.db, id)?;
    let Some(name) = pl.cover_path else {
        return Ok(None);
    };
    let dir = crate::paths::playlist_covers_dir()
        .ok_or_else(|| AppError::invalid("folder data tidak ada"))?;
    Ok(crate::playlist_cover::resolve(&dir, &name).map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn list_playlists(
    state: State<'_, AppState>,
) -> AppResult<Vec<crate::db::playlist::Playlist>> {
    crate::db::playlist::list(&state.db)
}

#[tauri::command]
pub async fn playlist_tracks(state: State<'_, AppState>, id: i64) -> AppResult<Vec<Track>> {
    crate::db::playlist::tracks(&state.db, id)
}

#[tauri::command]
pub async fn add_to_playlist(state: State<'_, AppState>, id: i64, track: Track) -> AppResult<()> {
    crate::db::playlist::add_track(&state.db, id, &track)
}

#[tauri::command]
pub async fn remove_from_playlist(
    state: State<'_, AppState>,
    id: i64,
    video_id: String,
) -> AppResult<bool> {
    crate::db::playlist::remove_track(&state.db, id, &video_id)
}

#[tauri::command]
pub async fn play_playlist(
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<crate::commands::QueueView> {
    let tracks = crate::db::playlist::tracks(&state.db, id)?;
    if tracks.is_empty() {
        return Err(AppError::invalid("playlist kosong"));
    }
    // Ganti antrean dengan isi playlist, lalu mulai dari lagu pertama.
    crate::db::ensure_tracks(&state.db, &tracks)?;
    Ok(state.with_queue(|q| {
        q.replace(tracks, 0);
        crate::commands::queue::view(q)
    }))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncTombstones {
    pub playlists: Vec<crate::db::playlist::PlaylistTombstone>,
    pub playlist_tracks: Vec<crate::db::playlist::PlaylistTrackTombstone>,
    pub favorites: Vec<crate::db::library::FavoriteTombstone>,
}

/// Tombstone lokal untuk dikirim ke cloud. Bukan tombol UI.
#[tauri::command]
pub async fn sync_tombstones(state: State<'_, AppState>) -> AppResult<SyncTombstones> {
    Ok(SyncTombstones {
        playlists: crate::db::playlist::list_tombstones(&state.db)?,
        playlist_tracks: crate::db::playlist::list_track_tombstones(&state.db)?,
        favorites: crate::db::library::list_tombstones(&state.db)?,
    })
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistTrackRef {
    pub playlist_uuid: String,
    pub video_id: String,
}

/// Terapkan tombstone dari cloud ke lokal. Baris yang masih hidup
/// di-soft-delete dulu, lalu hard-delete; baris tanpa tombstone tidak disentuh.
#[tauri::command]
pub async fn sync_favorites(
    state: State<'_, AppState>,
) -> AppResult<Vec<crate::db::sync::SyncFavoriteRow>> {
    crate::db::sync::favorites(&state.db)
}

#[tauri::command]
pub async fn sync_apply_tombstones(
    state: State<'_, AppState>,
    playlist_uuids: Vec<String>,
    playlist_tracks: Vec<PlaylistTrackRef>,
    favorite_video_ids: Vec<String>,
) -> AppResult<()> {
    for uuid in playlist_uuids {
        crate::db::playlist::soft_delete_by_uuid(&state.db, &uuid)?;
        crate::db::playlist::hard_delete_by_uuid(&state.db, &uuid)?;
    }
    for item in playlist_tracks {
        if let Some(id) = crate::db::playlist::id_by_uuid(&state.db, &item.playlist_uuid)? {
            crate::db::playlist::remove_track(&state.db, id, &item.video_id)?;
            crate::db::playlist::hard_delete_track(&state.db, id, &item.video_id)?;
        }
    }
    for video_id in favorite_video_ids {
        crate::db::library::remove_favorite(&state.db, &video_id)?;
        crate::db::library::hard_delete_favorite(&state.db, &video_id)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn export_library(state: State<'_, AppState>) -> AppResult<String> {
    crate::db::export::export_json(&state.db)
}

#[tauri::command]
pub async fn import_library(
    state: State<'_, AppState>,
    json: String,
) -> AppResult<crate::db::export::ImportReport> {
    crate::db::export::import_json(&state.db, &json)
}
