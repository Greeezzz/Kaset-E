//! Kaset — lapisan Tauri.
//!
//! ## Pembagian tanggung jawab
//!
//! Semua logika domain ada di crate `kaset-core` (db, katalog, resolver, antrean,
//! lirik, impor, proxy audio, `AppState`). Crate ini HANYA berisi bagian yang
//! benar-benar butuh Tauri:
//!
//! - `commands/` — `#[tauri::command]` + `State<AppState>`, jembatan IPC ke webview
//! - `tray.rs` — menu tray (desktop)
//! - `media_keys.rs` — shortcut global (desktop)
//! - `auth_server.rs` — server loopback OAuth yang mengirim event ke webview lewat
//!   `AppHandle`/`Emitter`/`Manager`. Inilah alasan modul itu TIDAK ikut pindah ke
//!   `kaset-core`: ia terikat pada tipe Tauri, dan mengabstraksikannya butuh trait
//!   callback tersendiri.
//!
//! ## Kenapa ada `pub use kaset_core::...` di bawah
//!
//! Supaya path `crate::db`, `crate::models`, `crate::state`, dst. tetap valid di
//! `commands/`. Tanpa re-export ini, 100+ baris `use crate::…` harus ditulis ulang
//! menjadi `use kaset_core::…` — perubahan besar yang tidak menambah nilai dan
//! memperbesar risiko salah. Re-export membuat pemindahan crate jadi transparan
//! bagi kode pemakai.
//!
//! Aturan ke depan: modul BARU yang tidak butuh Tauri harus ditulis di
//! `kaset-core`, lalu di-re-export di sini bila `commands/` perlu memakainya.
pub use kaset_core::audio_proxy;
pub use kaset_core::catalog;
pub use kaset_core::db;
pub use kaset_core::error;
pub use kaset_core::http_client;
pub use kaset_core::import;
pub use kaset_core::lyrics;
pub use kaset_core::models;
pub use kaset_core::paths;
pub use kaset_core::playlist_cover;
pub use kaset_core::queue;
pub use kaset_core::resolver;
pub use kaset_core::state;

// Modul milik crate ini sendiri — semuanya menyentuh API Tauri.
#[cfg(desktop)]
pub mod auth_server;
pub mod commands;
#[cfg(desktop)]
pub mod media_keys;
pub mod oauth_types;
#[cfg(desktop)]
pub mod tray;

use tauri::Manager;

/// Validasi deep link OAuth Android: hanya izinkan `kaset://auth/callback`
/// dengan parameter kode otorisasi atau galat.
///
/// Token mentah (`#access_token=...`) sengaja DITOLAK. Kalau diteruskan,
/// aplikasi lain cukup membuka `kaset://auth/callback#access_token=...` untuk
/// memaksa sesi masuk ke akun penyerang. Login mobile memakai PKCE, jadi yang
/// dibutuhkan hanya `?code=`.
#[cfg(any(mobile, test))]
fn is_valid_oauth_deep_link(raw: &str) -> bool {
    let Some(rest) = raw.strip_prefix("kaset://auth/callback") else {
        return false;
    };
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    if !rest.starts_with('?') && !rest.starts_with('#') {
        return false;
    }
    let parameter = rest.trim_start_matches(['?', '#']);
    let mut ada_kode = false;
    let mut ada_galat = false;
    let mut ada_token_mentah = false;
    for pasangan in parameter.split(['&', '#']) {
        let (kunci, nilai) = pasangan.split_once('=').unwrap_or((pasangan, ""));
        if nilai.trim().is_empty() {
            continue;
        }
        match kunci {
            "code" => ada_kode = true,
            "error" | "error_description" => ada_galat = true,
            // Token mentah ditolak MESKI ada `code` di tautan yang sama.
            // Frontend sudah menolak, tapi URL ini juga masuk lewat intent
            // Android; validasi di Rust adalah lapisan yang tidak bisa
            // dilewati.
            "access_token" | "refresh_token" | "provider_token" => ada_token_mentah = true,
            _ => {}
        }
    }
    !ada_token_mentah && (ada_kode || ada_galat)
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
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                // `kaset_core` HARUS ikut difilter secara eksplisit. Domain kini
                // hidup di crate itu, jadi `kaset_lib=debug` saja akan menyaring
                // habis log resolver/katalog/db yang justru paling berguna saat
                // mendiagnosis pemutaran.
                "kaset_lib=debug,kaset_core=debug,warn".into()
            }),
        )
        .init();

    // Single-instance HARUS plugin pertama: ia menangani argumen proses kedua
    // sebelum plugin lain sempat membaca state. Tujuan: mencegah dua proses
    // berebut `kaset.db` dan `bin/yt-dlp-*`.
    #[cfg(desktop)]
    let builder =
        tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }));

    #[cfg(not(desktop))]
    let builder = tauri::Builder::default();

    let builder = builder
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

            // Ambil sink SEBELUM `app.manage(state)` memindahkan kepemilikan
            // state; keduanya Arc murah yang juga dipakai task proxy di bawah.
            // Di-gate `target_os = "android"`: satu-satunya pemakaian ada di blok
            // proxy Android di bawah, jadi di desktop keduanya hanya jadi
            // variabel mati yang memicu warning.
            #[cfg(target_os = "android")]
            let (resolver_error_sink, status_proxy_sink) =
                (state.resolver_error_sink(), state.status_proxy_sink());

            app.manage(state);

            // Android: jalankan proxy audio lokal di 127.0.0.1:<port acak>.
            // WebView tidak bisa mengirim User-Agent googlevideo yang benar saat
            // mengambil URL langsung, jadi Rust yang mengalirkan byte-nya. Lihat
            // `kaset_core::audio_proxy`. Gagal bind tidak fatal: pemutaran kembali
            // ke URL langsung, jadi spawn ini tidak perlu penanganan error khusus.
            //
            // PENTING: pemanggilan ini pernah hilang tanpa sengaja saat fitur
            // deep-link OAuth ditambahkan, yang membuat `daftar()` selalu
            // mengembalikan None dan Android kembali memutar URL langsung (gagal).
            // Kalau playback Android rusak lagi, periksa blok ini lebih dulu.
            #[cfg(target_os = "android")]
            {
                tauri::async_runtime::spawn(async move {
                    let port = audio_proxy::mulai(resolver_error_sink, status_proxy_sink).await;
                    tracing::info!(?port, "proxy audio Android siap");
                });
            }

            // Mobile: tangkap callback OAuth `kaset://auth/callback#...` lalu
            // teruskan ke frontend lewat event `oauth://token` (format sama
            // persis seperti auth_server desktop).
            //
            // Di-gate `mobile`, bukan `target_os = "android"`: plugin deep-link
            // dideklarasikan untuk `cfg(any(android, ios))` di Cargo.toml, jadi
            // menyempitkannya ke android saja akan mematikan login OAuth di iOS
            // tanpa error kompilasi apa pun.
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

            #[cfg(desktop)]
            if let Err(e) = tray::setup(&handle) {
                tracing::warn!(error = %e, "gagal memasang menu tray");
            }
            #[cfg(desktop)]
            media_keys::setup(&handle);

            // Loopback OAuth TIDAK dinyalakan saat start. Listener hanya hidup
            // selama satu sesi login lewat `start_oauth_server`, lalu mati
            // setelah callback sukses / 10 koneksi / 120 detik.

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
                resolver::ytdlp::bersihkan_cadangan_lama();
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
            commands::history_entries,
            commands::import_history,
            commands::clear_history,
            commands::hapus_riwayat_cloud,
            commands::history_count,
            commands::sync_tombstones,
            commands::sync_favorites,
            commands::sync_apply_tombstones,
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
            commands::pilih_berkas_lirik,
            commands::pilih_tujuan_ekspor,
            commands::lyrics_fetch_lrclib,
            commands::lyrics_metadata_lirik,
            commands::lyrics_search_lrclib,
            commands::translate_lyrics,
            #[cfg(desktop)]
            commands::unduh_dan_buka_pembaruan,
        ])
        .run(tauri::generate_context!())
        .expect("gagal menjalankan Kaset");
}

#[cfg(test)]
mod tests {
    // Tes domain (migrasi, settings roundtrip, foreign key) ikut pindah ke
    // `crates/kaset-core/src/lib.rs` bersama modulnya. Yang tersisa di sini
    // hanya tes untuk kode yang memang milik crate Tauri ini.

    #[test]
    fn validasi_deep_link_oauth_hanya_izinkan_callback_sah() {
        assert!(super::is_valid_oauth_deep_link(
            "kaset://auth/callback?code=xyz123"
        ));
        assert!(super::is_valid_oauth_deep_link(
            "kaset://auth/callback#error=access_denied"
        ));
        // Token mentah tidak lagi diterima dari deep link: aplikasi lain bisa
        // memakai ini untuk menyuntikkan sesi ke akun penyerang.
        assert!(!super::is_valid_oauth_deep_link(
            "kaset://auth/callback#access_token=abc&refresh_token=def"
        ));
        // Token mentah ditolak walaupun ada `code` di tautan yang sama:
        // frontend bisa saja hanya membaca `code`, tapi intent Android
        // meneruskan URL mentah ke WebView.
        assert!(!super::is_valid_oauth_deep_link(
            "kaset://auth/callback?code=xyz&access_token=abc"
        ));
        assert!(!super::is_valid_oauth_deep_link(
            "kaset://auth/callback?code=xyz#refresh_token=def"
        ));
        assert!(!super::is_valid_oauth_deep_link(
            "kaset://other/path#access_token=abc"
        ));
        assert!(!super::is_valid_oauth_deep_link(
            "kaset://auth/callback.evil.com#access_token=abc"
        ));
        assert!(!super::is_valid_oauth_deep_link("kaset://auth/callback"));
        assert!(!super::is_valid_oauth_deep_link(
            "kaset://auth/callback?code="
        ));
        assert!(!super::is_valid_oauth_deep_link(
            "https://evil.example/#access_token=abc"
        ));
    }
}
