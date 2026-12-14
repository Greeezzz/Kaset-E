pub mod export;
pub mod library;
pub mod listen;
pub mod loudness;
pub mod lyrics;
pub(crate) mod migrations;
pub mod offline;
pub mod playlist;
pub mod posisi;
pub mod queue;
pub mod search_history;
pub mod stats;
pub mod sync;
pub mod tracks;

use parking_lot::Mutex;
use rusqlite::Connection;
use std::path::Path;

use crate::error::{AppError, AppResult};

pub use tracks::{ensure_track, ensure_tracks, track_count, track_exists};

/// Pembungkus koneksi SQLite. Satu koneksi di belakang Mutex cukup untuk beban
/// aplikasi desktop; operasi DB tidak pernah menahan lock saat menunggu jaringan.
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// Buka (atau buat) database di path yang diberikan, lalu terapkan migrasi.
    pub fn open<P: AsRef<Path>>(path: P) -> AppResult<Self> {
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::prepare(conn)
    }

    /// Database in-memory — dipakai unit test.
    pub fn open_in_memory() -> AppResult<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    /// Buka database yang SUDAH ADA dalam mode hanya-baca.
    ///
    /// Dipakai `kaset-desktop` (UI native) selama Tahap 0 migrasi, di mana ia
    /// membaca database yang sama dengan aplikasi Tauri yang masih berjalan.
    ///
    /// Tiga perbedaan penting dari [`Db::open`]:
    ///
    /// 1. `SQLITE_OPEN_READ_ONLY` — tidak mungkin menulis. Kalau skeleton ini
    ///    punya bug, data pengguna tidak bisa rusak karenanya.
    /// 2. Migrasi TIDAK dijalankan. Database dianggap sudah dimigrasi oleh
    ///    aplikasi utama; menjalankan migrasi dari dua proses sekaligus bisa
    ///    berebut lock dan, lebih buruk, mengubah skema di bawah kaki aplikasi
    ///    yang sedang hidup.
    /// 3. File harus sudah ada — kalau tidak, SQLite read-only menolak, dan itu
    ///    memang jawaban yang benar (UI native tidak bertugas membuat database).
    ///
    /// Catatan WAL: aplikasi utama memakai `journal_mode = WAL`, jadi pembaca
    /// read-only tetap melihat data terbaru selama `-wal`/`-shm` dapat dibaca.
    /// Ini sebabnya mode ini aman dipakai saat aplikasi Tauri sedang terbuka.
    pub fn open_read_only<P: AsRef<Path>>(path: P) -> AppResult<Self> {
        use rusqlite::OpenFlags;

        // Flag sengaja menyamai default rusqlite (`READ_WRITE | CREATE | URI |
        // NO_MUTEX`) dengan dua perubahan: `READ_WRITE|CREATE` diganti
        // `READ_ONLY`. `NO_MUTEX` dipertahankan karena `Db` sudah menyerialisasi
        // akses lewat `Mutex`-nya sendiri, sama seperti koneksi utama.
        //
        // `PRAGMA foreign_keys` sengaja TIDAK disetel: enforcement FK hanya
        // berlaku pada penulisan, dan koneksi ini tidak bisa menulis. Menyetelnya
        // di sini hanya menambah satu titik gagal tanpa efek.
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_URI
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn prepare(conn: Connection) -> AppResult<Self> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        migrations::run(&db)?;
        Ok(db)
    }

    /// Jalankan closure dengan koneksi terkunci.
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
        let conn = self.conn.lock();
        f(&conn)
    }

    /// Versi skema tertinggi yang sudah diterapkan.
    pub fn schema_version(&self) -> AppResult<Option<String>> {
        self.with(|c| {
            let mut stmt =
                c.prepare("SELECT version FROM schema_migrations ORDER BY version DESC LIMIT 1")?;
            let mut rows = stmt.query([])?;
            Ok(rows.next()?.map(|r| r.get::<_, String>(0)).transpose()?)
        })
    }
}

/// Timestamp unix ms sekarang.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Helper: baca satu nilai settings.
pub fn get_setting(db: &Db, key: &str) -> AppResult<Option<String>> {
    db.with(|c| {
        let mut stmt = c.prepare("SELECT value FROM settings WHERE key = ?1")?;
        let mut rows = stmt.query([key])?;
        Ok(rows.next()?.map(|r| r.get::<_, String>(0)).transpose()?)
    })
}

/// Helper: tulis satu nilai settings.
pub fn set_setting(db: &Db, key: &str, value: &str) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    })
}

/// Jumlah tabel aplikasi — dipakai test smoke migrasi.
pub fn table_names(db: &Db) -> AppResult<Vec<String>> {
    db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

/// Validasi nama tabel sederhana (menghindari SQL dinamis mentah).
pub fn require_table(db: &Db, name: &str) -> AppResult<()> {
    if table_names(db)?.iter().any(|t| t == name) {
        Ok(())
    } else {
        Err(AppError::NotFound(format!("tabel {name} tidak ada")))
    }
}
