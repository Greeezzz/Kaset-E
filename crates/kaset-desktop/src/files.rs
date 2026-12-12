//! Dialog file native (`rfd`) yang tidak membekukan event loop GPUI.
//!
//! Semua dialog dijalankan di thread OS sendiri (`std::thread::spawn`), hasilnya
//! didorong ke antrean bersama dan diambil loop poll 250 ms milik `Root`.
//! GPUI tidak punya API dialog native, jadi ini satu-satunya cara yang aman:
//! memanggil `rfd::FileDialog` langsung di thread UI akan memblokir render
//! selama Explorer terbuka.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Hasil dialog yang sudah siap dipakai UI.
pub enum PickResult {
    /// Berkas CSV/JSON untuk impor Spotify.
    Csv(Option<PathBuf>),
    /// Berkas lirik `.lrc`/`.txt` (belum dibaca; validasi ukuran di pemanggil).
    Lrc(Option<PathBuf>),
    /// Cover playlist: sudah diproses & ditulis ke `playlist_covers/`.
    Cover {
        playlist_id: i64,
        name: Option<String>,
        error: Option<String>,
    },
    /// Dialog simpan teks selesai (backup JSON / ekspor CSV).
    SavedText(Result<std::path::PathBuf, String>),
    /// Dialog buka teks untuk impor event statistik.
    StatsText { content: Result<String, String> },
    /// Dialog buka teks untuk impor backup.
    OpenedText {
        path: std::path::PathBuf,
        content: Result<String, String>,
    },
    /// Foto profil kustom: sudah di-crop 1:1, resize 512px, dan encode JPEG.
    Avatar(Result<Vec<u8>, String>),
}

pub type PickQueue = Arc<Mutex<Vec<PickResult>>>;

pub fn queue() -> PickQueue {
    Arc::new(Mutex::new(Vec::new()))
}

fn push(q: &PickQueue, item: PickResult) {
    if let Ok(mut g) = q.lock() {
        g.push(item);
    }
}

/// Dialog impor CSV/JSON.
pub fn pick_csv(q: PickQueue) {
    std::thread::spawn(move || {
        let path = rfd::FileDialog::new()
            .set_title("Pilih berkas impor Spotify")
            .add_filter("Playlist (CSV/JSON)", &["csv", "json"])
            .add_filter("Semua berkas", &["*"])
            .pick_file();
        push(&q, PickResult::Csv(path));
    });
}

/// Dialog pilih foto profil kustom (PNG/JPG/WebP → crop 1:1 + JPEG 512px).
pub fn pick_avatar(q: PickQueue) {
    std::thread::spawn(move || {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Pilih foto profil")
            .add_filter("Gambar (PNG/JPG/WebP)", &["png", "jpg", "jpeg", "webp"])
            .pick_file()
        else {
            return;
        };
        let res = std::fs::read(&path)
            .map_err(|e| format!("gagal membaca berkas: {e}"))
            .and_then(|raw| {
                kaset_core::playlist_cover::process(&raw).map_err(|e| e.to_string())
            });
        push(&q, PickResult::Avatar(res));
    });
}

/// Dialog impor lirik `.lrc`/`.txt`.
pub fn pick_lrc(q: PickQueue) {
    std::thread::spawn(move || {
        let path = rfd::FileDialog::new()
            .set_title("Pilih berkas lirik (.lrc)")
            .add_filter("Lirik", &["lrc", "txt"])
            .pick_file();
        push(&q, PickResult::Lrc(path));
    });
}

/// Dialog cover playlist: pilih → validasi → crop/resize → simpan sebagai JPEG.
///
/// Pemrosesan gambar (bisa puluhan MB) juga dilakukan di thread ini supaya
/// thread UI tidak tersendat.
pub fn pick_cover(q: PickQueue, playlist_id: i64) {
    std::thread::spawn(move || {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Pilih cover playlist")
            .add_filter("Gambar", &["png", "jpg", "jpeg", "webp"])
            .pick_file()
        else {
            push(
                &q,
                PickResult::Cover {
                    playlist_id,
                    name: None,
                    error: None,
                },
            );
            return;
        };

        let hasil = (|| -> Result<String, String> {
            let bytes = std::fs::read(&path).map_err(|e| format!("gagal membaca gambar: {e}"))?;
            let jpeg = kaset_core::playlist_cover::process(&bytes).map_err(|e| e.to_string())?;
            let dir = kaset_core::paths::playlist_covers_dir()
                .ok_or_else(|| "folder data tidak tersedia".to_string())?;
            let name = kaset_core::playlist_cover::file_name_for(playlist_id);
            kaset_core::playlist_cover::write(&dir, &name, &jpeg)
                .map_err(|e| format!("gagal menyimpan cover: {e}"))?;
            Ok(name)
        })();

        push(
            &q,
            PickResult::Cover {
                playlist_id,
                name: hasil.as_ref().ok().cloned(),
                error: hasil.err(),
            },
        );
    });
}

/// Dialog simpan teks (backup JSON / daftar CSV). Isi ditulis di thread ini
/// supaya dialog + I/O tidak menyentuh event loop GPUI.
pub fn save_text(q: PickQueue, judul: &str, nama_berkas: &str, teks: String) {
    let judul = judul.to_string();
    let nama_berkas = nama_berkas.to_string();
    std::thread::spawn(move || {
        let Some(path) = rfd::FileDialog::new()
            .set_title(judul)
            .set_file_name(&nama_berkas)
            .save_file()
        else {
            return;
        };
        let hasil = std::fs::write(&path, teks)
            .map(|_| path)
            .map_err(|e| format!("gagal menulis berkas: {e}"));
        push(&q, PickResult::SavedText(hasil));
    });
}

/// Dialog simpan gambar PNG (Kartu Arsip Pita) + render PNG di worker thread
/// ber-stack 8 MB agar tidak pernah membebani atau memblokir main thread GPUI.
pub fn save_recap_png(
    q: PickQueue,
    rekap: kaset_core::db::stats::RekapBulanan,
    nama_profil: Option<String>,
) {
    let nama_berkas = format!("kaset-arsip-{}.png", rekap.periode);
    let _ = std::thread::Builder::new()
        .name("recap-export".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let Some(path) = rfd::FileDialog::new()
                .set_title("Simpan Kartu Arsip Pita (PNG)")
                .add_filter("Gambar PNG", &["png"])
                .set_file_name(&nama_berkas)
                .save_file()
            else {
                return;
            };
            let hasil = kaset_core::recap_card::render_recap_card_png(
                &rekap,
                nama_profil.as_deref(),
            )
            .map_err(|e| format!("gagal merender kartu PNG: {e}"))
            .and_then(|bytes| {
                std::fs::write(&path, bytes)
                    .map(|_| path)
                    .map_err(|e| format!("gagal menulis berkas PNG: {e}"))
            });
            push(&q, PickResult::SavedText(hasil));
        });
}

/// Dialog buka berkas JSON event mendengar.
pub fn open_stats(q: PickQueue) {
    std::thread::spawn(move || {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Pilih berkas event Kaset (.json)")
            .add_filter("Event Kaset", &["json"])
            .pick_file()
        else {
            return;
        };
        let content =
            std::fs::read_to_string(&path).map_err(|e| format!("gagal membaca berkas: {e}"));
        push(&q, PickResult::StatsText { content });
    });
}

/// Dialog buka berkas JSON untuk impor backup.
pub fn open_backup(q: PickQueue) {
    std::thread::spawn(move || {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Pilih berkas backup Kaset (.json)")
            .add_filter("Backup Kaset", &["json"])
            .pick_file()
        else {
            return;
        };
        let content =
            std::fs::read_to_string(&path).map_err(|e| format!("gagal membaca berkas: {e}"));
        push(&q, PickResult::OpenedText { path, content });
    });
}
