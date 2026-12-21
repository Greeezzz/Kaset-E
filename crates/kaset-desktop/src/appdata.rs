//! Lokasi data aplikasi untuk UI native.
//!
//! Sengaja TIDAK ditaruh di `kaset-core`: crate domain itu menerima `data_dir`
//! secara eksplisit dan tidak boleh menebak lokasi folder aplikasi. Setiap UI
//! menentukan foldernya sendiri — Tauri lewat `app.path().app_data_dir()`, GPUI
//! lewat modul ini.
//!
//! ## Harus cocok dengan Tauri
//!
//! Ini inti dari Tahap 0: UI native membaca database yang SAMA dengan aplikasi
//! Tauri, jadi foldernya harus identik, bukan "mirip".
//!
//! Tauri memakai `<config_dir>/<identifier>` dengan identifier `app.kaset.desktop`
//! (lihat `src-tauri/tauri.conf.json`). Di Windows `config_dir` = `%APPDATA%`
//! (`Roaming`), sehingga jalurnya:
//!
//! ```text
//! %APPDATA%\app.kaset.desktop\kaset.db
//! ```
//!
//! Nilai itu diverifikasi langsung di mesin pengembangan, bukan disimpulkan dari
//! dokumentasi.
use std::path::PathBuf;

/// Identifier aplikasi, harus sama dengan `identifier` di `tauri.conf.json`.
///
/// Kalau identifier Tauri berubah, konstanta ini ikut berubah — kalau tidak,
/// UI native akan membuat database kosong dan terlihat seperti "data hilang".
const IDENTIFIER: &str = "app.kaset.desktop";

/// Nama berkas database, sama dengan yang dipakai `AppState::new` di kaset-core.
const DB_FILE: &str = "kaset.db";

/// Folder konfigurasi platform, setara `dirs::config_dir()`.
///
/// Ditulis manual agar tidak menambah dependensi `dirs` hanya untuk satu path.
fn config_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        // `%APPDATA%` = folder Roaming. Inilah yang dipakai Tauri di Windows.
        std::env::var_os("APPDATA").map(PathBuf::from)
    }

    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|h| h.join("Library").join("Application Support"))
    }

    // Linux/BSD lain: XDG_CONFIG_HOME, fallback ~/.config.
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            let p = PathBuf::from(xdg);
            if p.is_absolute() {
                return Some(p);
            }
        }
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|h| h.join(".config"))
    }
}

/// Folder data aplikasi (`<config_dir>/<identifier>`).
pub fn data_dir() -> Option<PathBuf> {
    config_dir().map(|c| c.join(IDENTIFIER))
}

/// Path lengkap berkas SQLite.
pub fn db_path() -> Option<PathBuf> {
    data_dir().map(|d| d.join(DB_FILE))
}

/// Path lengkap berkas log crash persisten (`<data_dir>/crash.log`).
pub fn crash_log_path() -> Option<PathBuf> {
    data_dir().map(|d| d.join("crash.log"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn db_path_ada_di_bawah_data_dir() {
        let Some(dir) = data_dir() else {
            // Platform tanpa HOME/APPDATA di lingkungan tes: tidak ada yang bisa
            // dipastikan, jadi lewati alih-alih gagal semu.
            return;
        };
        let db = db_path().expect("db_path harus ada bila data_dir ada");
        assert_eq!(db.parent(), Some(dir.as_path()));
        assert_eq!(db.file_name().and_then(|f| f.to_str()), Some("kaset.db"));
    }

    /// Penjaga regresi: kalau identifier atau nama berkas berubah diam-diam,
    /// UI native akan membuka database kosong dan data pengguna "hilang".
    #[test]
    fn identifier_cocok_dengan_tauri() {
        assert_eq!(IDENTIFIER, "app.kaset.desktop");
        assert_eq!(DB_FILE, "kaset.db");
    }
}
