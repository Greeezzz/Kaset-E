// Proxy audio lokal: dikompilasi di semua platform (supaya `cargo check` desktop
// ikut memeriksa tipenya), tapi HANYA dipakai di Android — lihat `audio_proxy.rs`.
pub mod audio_proxy;
#[cfg(desktop)]
pub mod auth_server;
pub mod catalog;
pub mod commands;
pub mod db;
pub mod error;
pub mod http_client;
pub mod import;
pub mod lyrics;
#[cfg(desktop)]
pub mod media_keys;
pub mod models;
pub mod paths;
pub mod playlist_cover;
pub mod queue;
pub mod resolver;
pub mod state;
#[cfg(desktop)]
pub mod tray;

use tauri::Manager;

/// Validasi deep link OAuth Android: hanya izinkan `kaset://auth/callback`
/// dengan parameter token/code/error yang sah.
#[cfg(any(mobile, test))]
fn is_valid_oauth_deep_link(raw: &str) -> bool {
    let Some(rest) = raw.strip_prefix("kaset://auth/callback") else {
        return false;
    };
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    if !rest.starts_with('?') && !rest.starts_with('#') {
        return false;
    }
    rest.contains("access_token=") || rest.contains("code=") || rest.contains("error=")
}

/// Titik masuk yang dipanggil `main.rs`. Dipisah dari main supaya bisa diuji
/// dan supaya Android dapat memakai entri yang sama (ARCHITECTURE.md §9).

#[cfg(mobile)]
static PENDING_OAUTH_URL: parking_lot::Mutex<Option<String>> = parking_lot::Mutex::new(None);
#[cfg(mobile)]
static LAST_OAUTH_URL: parking_lot::Mutex<Option<String>> = parking_lot::Mutex::new(None);

#[cfg(mobile)]
fn simpan_pending_oauth_url(url: String) {
    let mut last = LAST_OAUTH_URL.lock();
    if last.as_deref() == Some(url.as_str()) {
        return;
    }
    *last = Some(url.clone());
    *PENDING_OAUTH_URL.lock() = Some(url);
}

#[tauri::command]
fn take_pending_oauth_url(app: tauri::AppHandle) -> Option<String> {
    #[cfg(mobile)]
    {
        if let Some(url) = PENDING_OAUTH_URL.lock().take() {
            return Some(url);
        }
        use tauri_plugin_deep_link::DeepLinkExt;
        if let Ok(Some(urls)) = app.deep_link().get_current() {
            if let Some(found) = urls
                .into_iter()
                .find(|u| is_valid_oauth_deep_link(u.as_str()))
            {
                let raw = found.as_str().to_string();
                let mut last = LAST_OAUTH_URL.lock();
                if last.as_deref() != Some(raw.as_str()) {
                    *last = Some(raw.clone());
                    return Some(raw);
                }
            }
        }
        None
    }
    #[cfg(not(mobile))]
    {
        let _ = app;
        None
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "kaset_lib=debug,warn".into()),
        )
        .init();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init());
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_deep_link::init());

    builder
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("app_data_dir tidak tersedia: {e}"))?;
            // Dipasang lebih dulu supaya resolver bisa menemukan folder ini saat
            // mencari (dan mengunduh) yt-dlp.
            paths::set_data_dir(data_dir.clone());
            let state = state::AppState::new(data_dir)
                .map_err(|e| format!("gagal menyiapkan state: {e}"))?;
            tracing::info!(dir = %state.data_dir.display(), "Kaset mulai");
            let handle = app.handle().clone();
            app.manage(state);

            // Android: jalankan proxy audio lokal di 127.0.0.1:<port acak>.
            // WebView tidak bisa mengirim User-Agent googlevideo yang benar saat
            // mengambil URL langsung, jadi Rust yang mengalirkan byte-nya. Lihat
            // `audio_proxy.rs`. Gagal bind tidak fatal: pemutaran kembali ke URL
            // langsung (perilaku lama), jadi spawn ini dibungkus catch diam.
            #[cfg(target_os = "android")]
            {
                // Android/iOS: tangkap callback OAuth `kaset://auth/callback#...`
                // lalu teruskan ke frontend lewat event `oauth://token` (format sama
                // persis seperti auth_server desktop).
                #[cfg(mobile)]
                {
                    use tauri::Emitter;
                    use tauri_plugin_deep_link::DeepLinkExt;

                    let h_open = handle.clone();
                    app.deep_link().on_open_url(move |event| {
                        for url in event.urls() {
                            if is_valid_oauth_deep_link(url.as_str()) {
                                let raw = url.as_str().to_string();
                                tracing::info!("deep link auth diterima");
                                simpan_pending_oauth_url(raw.clone());
                                let payload = serde_json::json!({ "hash": raw }).to_string();
                                let _ = h_open.emit("oauth://token", payload);
                            }
                        }
                    });

                    if let Ok(Some(urls)) = app.deep_link().get_current() {
                        if let Some(url) = urls
                            .into_iter()
                            .find(|u| is_valid_oauth_deep_link(u.as_str()))
                        {
                            let raw = url.as_str().to_string();
                            simpan_pending_oauth_url(raw.clone());
                            let h_cold = handle.clone();
                            tauri::async_runtime::spawn(async move {
                                tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                                let payload = serde_json::json!({ "hash": raw }).to_string();
                                let _ = h_cold.emit("oauth://token", payload);
                            });
                        }
                    }
                }
            }

            #[cfg(desktop)]
            if let Err(e) = tray::setup(&handle) {
                tracing::warn!(error = %e, "gagal memasang menu tray");
            }
            #[cfg(desktop)]
            media_keys::setup(&handle);

            // Jalankan auth loopback server port 3000 standby sejak awal di desktop
            #[cfg(desktop)]
            {
                let h = handle.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = crate::auth_server::start_oauth_listener(h).await;
                });
            }

            // Upgrade katalog dan resolver di background secara independen:
            // jendela tidak menunggu jaringan, dan kegagalan salah satunya
            // tidak mematikan yang lain.
            let handle_catalog = handle.clone();
            tauri::async_runtime::spawn(async move {
                let state = handle_catalog.state::<state::AppState>();
                state.upgrade_catalog().await;
            });

            let handle_resolver = handle.clone();
            tauri::async_runtime::spawn(async move {
                let state = handle_resolver.state::<state::AppState>();
                state.upgrade_resolver().await;
                // Pembersihan cadangan tidak butuh jaringan; jalankan setelah
                // resolver siap supaya tidak berebut disk saat unduhan.
                #[cfg(windows)]
                crate::resolver::ytdlp::bersihkan_cadangan_lama();
            });

            // Bersihkan cache cover sekali saat start, setelah katalog siap.
            // Dijalankan di task terpisah supaya eviction tidak menunda apa pun;
            // kalau gagal, cache hanya tetap besar — bukan alasan gagal buka app.
            let handle_cover = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                let state = handle_cover.state::<state::AppState>();
                match commands::cover_evict(state.clone()).await {
                    Ok(r) if r.dihapus > 0 => {
                        tracing::info!(dihapus = r.dihapus, "cache cover dibersihkan saat start")
                    }
                    Ok(_) => {}
                    Err(e) => tracing::warn!(error = %e, "eviction cover gagal saat start"),
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::search,
            commands::fetch_related_tracks,
            commands::search_suggestions,
            commands::search_history_list,
            commands::search_history_remove,
            commands::search_history_clear,
            commands::track,
            commands::catalog_status,
            commands::catalog_last_error,
            commands::resolver_status,
            commands::resolver_last_error,
            commands::proxy_status,
            commands::resolver_preparing,
            commands::tracks_count,
            commands::resolve_stream,
            commands::cover_get,
            commands::cover_stats,
            commands::cover_download,
            commands::cover_evict,
            commands::setting_get,
            commands::setting_set,
            commands::start_oauth_server,
            commands::start_oauth_server,
            take_pending_oauth_url,
            commands::queue_get,
            commands::queue_add,
            commands::queue_play_now,
            commands::queue_play_next,
            commands::queue_remove,
            commands::queue_move,
            commands::queue_clear,
            commands::queue_replace,
            commands::queue_jump,
            commands::queue_next,
            commands::queue_previous,
            commands::set_shuffle,
            commands::set_repeat,
            commands::toggle_favorite,
            commands::list_favorites,
            commands::is_favorite,
            commands::import_parse,
            commands::import_ekspor_tidak_masuk,
            commands::import_cocokkan,
            commands::import_batal,
            commands::import_simpan,
            commands::import_tautan,
            commands::record_play,
            commands::listen_record,
            commands::listen_summary,
            commands::listen_clear,
            commands::listen_export_events,
            commands::listen_import_events,
            commands::listen_stats,
            commands::set_shuffle_pintar,
            commands::list_history,
            commands::clear_history,
            commands::history_count,
            commands::create_playlist,
            commands::create_playlist_with_uuid,
            commands::rename_playlist,
            commands::delete_playlist,
            commands::playlist_update_details,
            commands::playlist_cover_set,
            commands::playlist_cover_clear,
            commands::playlist_cover_path,
            commands::list_playlists,
            commands::playlist_tracks,
            commands::add_to_playlist,
            commands::remove_from_playlist,
            commands::play_playlist,
            commands::export_library,
            commands::import_library,
            commands::lyrics_get,
            commands::lyrics_set_from_text,
            commands::lyrics_set_offset,
            commands::lyrics_delete,
            commands::lyrics_import_file,
            commands::lyrics_fetch_lrclib,
            commands::lyrics_metadata_lirik,
            commands::lyrics_search_lrclib,
            commands::translate_lyrics,
        ])
        .run(tauri::generate_context!())
        .expect("gagal menjalankan Kaset");
}

#[cfg(test)]
mod tests {
    use super::db::{get_setting, set_setting, table_names, Db};

    #[test]
    fn migrasi_membuat_semua_tabel_inti() {
        let db = Db::open_in_memory().expect("buka db in-memory");
        let tables = table_names(&db).expect("daftar tabel");
        for expected in [
            "tracks",
            "playlists",
            "playlist_tracks",
            "favorites",
            "history",
            "queue_items",
            "settings",
            "covers",
            "search_history",
            "lyrics",
        ] {
            assert!(
                tables.iter().any(|t| t == expected),
                "tabel {expected} hilang; yang ada: {tables:?}"
            );
        }
    }

    #[test]
    fn migrasi_idempoten() {
        let db = Db::open_in_memory().expect("buka db in-memory");
        // Menjalankan ulang migrasi tidak boleh error dan tidak menggandakan baris.
        super::db::migrations::run(&db).expect("migrasi kedua harus no-op");
        let count: i64 = db
            .with(|c| Ok(c.query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))?))
            .expect("hitung migrasi");
        assert_eq!(count as usize, super::db::migrations::versions().len());
    }

    #[test]
    fn versi_skema_terakhir_tercatat() {
        let db = Db::open_in_memory().expect("buka db in-memory");
        let v = db.schema_version().expect("versi");

        // Jangan hardcode nomor migrasi: menambah migrasi baru akan mematahkan
        // tes ini padahal tidak ada yang rusak. Yang penting adalah versi
        // tercatat SAMA dengan migrasi terakhir yang benar-benar terpasang.
        let daftar = super::db::migrations::versions();
        let terakhir = daftar.last().expect("daftar migrasi tidak boleh kosong");
        assert_eq!(v.as_deref(), Some(*terakhir));
    }

    #[test]
    fn settings_roundtrip() {
        let db = Db::open_in_memory().expect("buka db in-memory");
        assert_eq!(get_setting(&db, "tema").expect("get"), None);
        set_setting(&db, "tema", "gelap").expect("set");
        assert_eq!(
            get_setting(&db, "tema").expect("get"),
            Some("gelap".to_string())
        );
        set_setting(&db, "tema", "terang").expect("update");
        assert_eq!(
            get_setting(&db, "tema").expect("get"),
            Some("terang".to_string())
        );
    }

    #[test]
    fn foreign_key_aktif() {
        let db = Db::open_in_memory().expect("buka db in-memory");
        // playlist_tracks.video_id mereferensikan tracks — harus ditolak.
        let res = db.with(|c| {
            c.execute(
                "INSERT INTO playlist_tracks (playlist_id, video_id, position, added_at)
                 VALUES (1, 'tidak-ada', 0, 1)",
                [],
            )?;
            Ok(())
        });
        assert!(
            res.is_err(),
            "FK seharusnya menolak video_id yang tidak ada"
        );
    }

    #[test]
    fn validasi_deep_link_oauth_hanya_izinkan_callback_sah() {
        assert!(super::is_valid_oauth_deep_link(
            "kaset://auth/callback#access_token=abc&refresh_token=def"
        ));
        assert!(super::is_valid_oauth_deep_link(
            "kaset://auth/callback?code=xyz123"
        ));
        assert!(!super::is_valid_oauth_deep_link(
            "kaset://other/path#access_token=abc"
        ));
        assert!(!super::is_valid_oauth_deep_link(
            "kaset://auth/callback.evil.com#access_token=abc"
        ));
        assert!(!super::is_valid_oauth_deep_link("kaset://auth/callback"));
        assert!(!super::is_valid_oauth_deep_link(
            "https://evil.example/#access_token=abc"
        ));
    }
}
