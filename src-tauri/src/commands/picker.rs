//! Token pemilih berkas (file picker) untuk IPC.
//!
//! Sebelumnya `lyrics_import_file` dan `import_ekspor_tidak_masuk` menerima
//! `path: String` langsung dari WebView. Pemeriksaan `..` tidak cukup: path
//! absolut lolos, jadi siapa pun yang bisa mengeksekusi JS di WebView dapat
//! membaca `C:\Users\<user>\.ssh\id_rsa` atau menulis ke folder Startup.
//!
//! Sekarang dialog dibuka **di Rust**. Frontend hanya menerima token acak
//! berumur pendek, lalu menukarnya kembali lewat command yang sama. Token:
//!
//! - hanya bisa dipakai sekali (`ambil` menghapusnya),
//! - kedaluwarsa setelah 5 menit,
//! - tidak pernah menyebut path ke frontend.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::Manager;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

struct Entri {
    path: PathBuf,
    dibuat: Instant,
}

/// Umur token. Cukup lama untuk user memilih berkas lalu menekan impor,
/// cukup pendek supaya token yang terlanjur bocor tidak berguna lama.
pub const UMUR_TOKEN: Duration = Duration::from_secs(300);

/// Batas jumlah token hidup. Tanpa batas, memanggil dialog berulang kali
/// meninggalkan entri yang tidak pernah dipakai.
const MAKS_ENTRI: usize = 64;

static PILIHAN: Mutex<Option<HashMap<String, Entri>>> = Mutex::new(None);

/// Daftarkan path hasil dialog dan kembalikan tokennya.
pub fn daftarkan(path: PathBuf) -> String {
    daftarkan_pada(path, Instant::now())
}

/// Varian yang bisa diberi waktu pembuatan sendiri — dipakai unit test.
fn daftarkan_pada(path: PathBuf, dibuat: Instant) -> String {
    let token = Uuid::new_v4().simple().to_string();
    let mut lock = PILIHAN.lock().unwrap_or_else(|e| e.into_inner());
    let peta = lock.get_or_insert_with(HashMap::new);
    if peta.len() >= MAKS_ENTRI {
        // Buang yang paling tua; token kedaluwarsa tidak perlu ditahan.
        if let Some(token_lama) = peta
            .iter()
            .min_by_key(|(_, e)| e.dibuat)
            .map(|(t, _)| t.clone())
        {
            peta.remove(&token_lama);
        }
    }
    peta.insert(
        token.clone(),
        Entri {
            path,
            dibuat,
        },
    );
    token
}

/// Ambil path untuk token dan hapus tokennya (sekali pakai).
pub fn ambil(token: &str) -> Option<PathBuf> {
    let token = token.trim();
    if token.is_empty() {
        return None;
    }
    let mut lock = PILIHAN.lock().unwrap_or_else(|e| e.into_inner());
    let peta = lock.as_mut()?;
    let entri = peta.remove(token)?;
    if peta.is_empty() {
        *lock = None;
    }
    if entri.dibuat.elapsed() > UMUR_TOKEN {
        return None;
    }
    Some(entri.path)
}

/// Seperti [`ambil`], tapi mengembalikan galat yang layak ditampilkan.
pub fn ambil_wajib(token: &str) -> AppResult<PathBuf> {
    ambil(token).ok_or_else(|| {
        AppError::invalid("token berkas tidak valid atau kedaluwarsa; pilih berkas lewat dialog")
    })
}

/// Buka dialog pilih berkas lirik dan kembalikan token (bukan path).
#[tauri::command]
pub async fn pilih_berkas_lirik(app: tauri::AppHandle) -> AppResult<Option<String>> {
    let hasil = tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        app.dialog()
            .file()
            .add_filter("Lyrics", &["lrc", "txt"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| AppError::invalid(format!("dialog pilih berkas gagal: {e}")))?;

    Ok(hasil
        .and_then(|berkas| berkas.into_path().ok())
        .map(daftarkan))
}

/// Buka dialog simpan CSV dan kembalikan token (bukan path).
#[tauri::command]
pub async fn pilih_tujuan_ekspor(app: tauri::AppHandle) -> AppResult<Option<String>> {
    let hasil = tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        app.dialog()
            .file()
            .add_filter("CSV", &["csv"])
            .set_file_name("kaset-tidak-masuk.csv")
            .blocking_save_file()
    })
    .await
    .map_err(|e| AppError::invalid(format!("dialog simpan berkas gagal: {e}")))?;

    Ok(hasil
        .and_then(|berkas| berkas.into_path().ok())
        .map(daftarkan))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_baru_bisa_dipakai_sekali() {
        let token = daftarkan(PathBuf::from("C:/contoh/lirik.lrc"));
        assert_eq!(
            ambil(&token),
            Some(PathBuf::from("C:/contoh/lirik.lrc"))
        );
        assert_eq!(ambil(&token), None, "token hanya boleh dipakai sekali");
    }

    #[test]
    fn token_tak_dikenal_ditolak() {
        assert!(ambil("bukan-token").is_none());
        assert!(ambil_wajib("bukan-token").is_err());
        assert!(ambil("").is_none());
    }

    #[test]
    fn token_kedaluwarsa_ditolak() {
        let token = daftarkan_pada(
            PathBuf::from("C:/contoh/lirik.lrc"),
            Instant::now() - UMUR_TOKEN - Duration::from_secs(1),
        );
        assert!(ambil(&token).is_none(), "token > 5 menit harus ditolak");
    }

    #[test]
    fn token_masih_segar_diterima() {
        let token = daftarkan_pada(
            PathBuf::from("C:/contoh/lirik.lrc"),
            Instant::now() - Duration::from_secs(30),
        );
        assert!(ambil(&token).is_some());
    }
}
