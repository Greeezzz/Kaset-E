//! Generator binding Kotlin untuk CI.
//!
//! Dipanggil sebagai:
//! `cargo run -p kaset-android-ffi --bin uniffi-bindgen -- generate --library ...`
fn main() {
    uniffi::uniffi_bindgen_main()
}
