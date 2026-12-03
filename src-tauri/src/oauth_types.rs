//! Tipe bersama alur OAuth yang dipakai lintas platform.
//!
//! `auth_server` hanya ada di desktop (`#[cfg(desktop)]`), tapi command
//! `start_oauth_server` tetap terdaftar di Android dan mengembalikan `None`.
//! Karena itu tipe kembaliannya tidak boleh tinggal di modul yang di-gate
//! desktop: di Android module itu tidak ada dan build gagal dengan E0433.

/// Info sesi login loopback: port + nonce sekali pakai.
///
/// Frontend memakainya untuk membangun `redirectTo` secara eksplisit, bukan
/// menebak port/nonce.
#[derive(Debug, Clone, serde::Serialize)]
pub struct InfoOAuth {
    pub port: u16,
    pub nonce: String,
}
