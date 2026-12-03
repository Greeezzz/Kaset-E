//! Unduh dan verifikasi pembaruan desktop di sisi Rust.
//!
//! WebView tidak bisa mengambil `.sha256` dari GitHub: `connect-src` CSP hanya
//! mengizinkan `api.github.com`, dan redirect GitHub ke
//! `release-assets.githubusercontent.com` tidak mengirim
//! `Access-Control-Allow-Origin`. Karena itu checksum + aset diunduh di sini,
//! diverifikasi dengan `sha2`, lalu installer lokal dibuka lewat opener.
//!
//! Frontend hanya mengirim URL. URL dan nama berkas divalidasi ulang di sini —
//! jangan pernah percaya nilai yang datang dari WebView.

#![cfg(desktop)]

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

use crate::error::{AppError, AppResult};
use kaset_core::pembaruan::{nama_berkas_aman, unduh_terverifikasi, url_aset_sah, MAKS_UNDUHAN};

/// Satu unduhan pada satu waktu. Dua klik cepat akan menulis ke `.part` yang
/// sama dan saling menimpa; frontend sudah menjaga, ini lapisan keduanya.
static SEDANG_UNDUH: AtomicBool = AtomicBool::new(false);

/// Melepas status in-flight apa pun hasilnya (error, panic, atau sukses).
struct PenjagaUnduh;

impl Drop for PenjagaUnduh {
    fn drop(&mut self) {
        SEDANG_UNDUH.store(false, Ordering::SeqCst);
    }
}

/// Unduh pembaruan desktop, verifikasi SHA-256, lalu buka berkas lokalnya.
/// Hanya desktop: Android tetap memakai alur buka-URL di browser.
#[cfg(desktop)]
#[tauri::command]
pub async fn unduh_dan_buka_pembaruan(
    app: tauri::AppHandle,
    url: String,
    checksum_url: String,
) -> AppResult<String> {
    if SEDANG_UNDUH
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err(AppError::invalid("unduhan pembaruan sedang berjalan"));
    }
    let _penjaga = PenjagaUnduh;

    if !url_aset_sah(&url) {
        return Err(AppError::invalid("URL aset pembaruan tidak sah"));
    }
    if !url_aset_sah(&checksum_url) {
        return Err(AppError::invalid("URL checksum pembaruan tidak sah"));
    }
    let nama = nama_berkas_aman(&url)
        .ok_or_else(|| AppError::invalid("nama berkas pembaruan tidak aman"))?;

    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|e| AppError::invalid(format!("gagal menentukan direktori cache: {e}")))?
        .join("pembaruan");
    fs::create_dir_all(&dir)?;

    // Installer lama dan sisa `.part` dibuang supaya cache tidak menumpuk dan
    // rename ke nama yang sama tidak gagal di Windows.
    if let Ok(entri) = fs::read_dir(&dir) {
        for entri in entri.flatten() {
            if entri.file_type().map(|t| t.is_file()).unwrap_or(false) {
                let _ = fs::remove_file(entri.path());
            }
        }
    }

    let tujuan = dir.join(&nama);
    unduh_terverifikasi(&url, &checksum_url, &tujuan, MAKS_UNDUHAN).await?;

    app.opener()
        .open_path(tujuan.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| AppError::invalid(format!("gagal membuka installer: {e}")))?;

    Ok(tujuan.to_string_lossy().to_string())
}
