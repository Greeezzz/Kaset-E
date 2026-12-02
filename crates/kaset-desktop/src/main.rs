//! Kaset Desktop — UI native GPUI (Tahap 0).
//!
//! ## Apa yang ada di Tahap 0
//!
//! Skeleton arsitektur + SATU bukti integrasi end-to-end: membaca daftar
//! playlist dari database SQLite yang sama dengan aplikasi Tauri dan
//! menampilkannya di sidebar. Pemutar audio native dan halaman-halaman lain
//! BELUM ada — itu tahap berikutnya.
//!
//! ## Kenapa baca database sebelum `Application::run`
//!
//! `kaset-core` async-nya di atas tokio, sedangkan GPUI punya executor sendiri.
//! Menyatukan keduanya (spawn query dari dalam view) adalah pekerjaan nyata yang
//! bisa salah. Untuk bukti integrasi Tahap 0, playlist dibaca sekali di `main`
//! SEBELUM GPUI mengambil alih thread, lalu hasilnya dioper sebagai data biasa ke
//! root view. Ini cukup untuk membuktikan `kaset-core` + SQLite jalan dari biner
//! non-Tauri, tanpa menambah lapisan async yang belum diperlukan.
//!
//! ## Read-only
//!
//! Koneksi dibuka lewat `Db::open_read_only` (lihat kaset-core): skeleton ini
//! tidak boleh bisa menulis ke database asli, jadi bug apa pun di sini tidak
//! bisa merusak data pengguna. Migrasi juga tidak dijalankan dari sini.
mod appdata;
mod theme;

use gpui::{
    div, prelude::*, px, size, App, Application, Bounds, Context, SharedString, Window,
    WindowBounds, WindowOptions,
};

use kaset_core::db::{self, Db};

/// Satu baris playlist, sudah dilepas dari lifetime/koneksi database.
///
/// Disalin jadi struct owned sederhana supaya root view tidak memegang `Db`
/// (yang berisi Mutex dan tidak `Send` lintas konteks GPUI).
#[derive(Clone)]
struct PlaylistRow {
    name: String,
    track_count: i64,
}

/// Ringkasan hasil muat database, termasuk pesan kalau gagal.
struct LoadResult {
    playlists: Vec<PlaylistRow>,
    db_path: String,
    /// `Some(pesan)` kalau database tidak bisa dibuka/dibaca. Ditampilkan apa
    /// adanya di UI supaya kegagalan tidak terlihat seperti "playlist kosong".
    error: Option<String>,
}

/// Baca playlist dari database yang sama dengan aplikasi Tauri.
fn muat_playlist() -> LoadResult {
    let Some(path) = appdata::db_path() else {
        return LoadResult {
            playlists: vec![],
            db_path: "<path konfigurasi tidak tersedia>".into(),
            error: Some(
                "Tidak bisa menentukan folder data aplikasi (APPDATA/HOME tidak ada).".into(),
            ),
        };
    };

    let path_str = path.display().to_string();

    if !path.exists() {
        return LoadResult {
            playlists: vec![],
            db_path: path_str.clone(),
            error: Some(format!(
                "Database belum ada di {path_str}. Jalankan aplikasi Kaset (Tauri) sekali lebih dulu."
            )),
        };
    }

    // Read-only: tidak menjalankan migrasi, tidak bisa menulis.
    let conn = match Db::open_read_only(&path) {
        Ok(c) => c,
        Err(e) => {
            return LoadResult {
                playlists: vec![],
                db_path: path_str,
                error: Some(format!("Gagal membuka database (read-only): {e}")),
            }
        }
    };

    match db::playlist::list(&conn) {
        Ok(items) => {
            let playlists = items
                .into_iter()
                .map(|p| PlaylistRow {
                    name: p.name,
                    track_count: p.track_count,
                })
                .collect();
            LoadResult {
                playlists,
                db_path: path_str,
                error: None,
            }
        }
        Err(e) => LoadResult {
            playlists: vec![],
            db_path: path_str,
            error: Some(format!("Gagal membaca daftar playlist: {e}")),
        },
    }
}

/// Root view: tata letak 3 kolom dasar (Sidebar | Main | Player Bar bawah).
struct Root {
    load: LoadResult,
}

impl Render for Root {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::bg())
            .text_color(theme::ink())
            // ===== Baris atas: sidebar + main =====
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_row()
                    .min_h(px(0.0))
                    // --- Kolom 1: Sidebar ---
                    .child(self.render_sidebar())
                    // --- Kolom 2: Main Area ---
                    .child(self.render_main()),
            )
            // ===== Baris bawah: Player Bar =====
            .child(self.render_player_bar())
    }
}

impl Root {
    /// Kolom kiri: daftar playlist dari SQLite.
    fn render_sidebar(&self) -> impl IntoElement {
        let mut panel = div()
            .w(px(260.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::panel())
            .border_r_1()
            .border_color(theme::line())
            .p_3()
            .gap_2();

        // Judul seksi.
        panel = panel.child(
            div()
                .text_color(theme::muted())
                .text_xs()
                .child("PLAYLIST // SQL"),
        );

        // Garis pemisah tipis.
        panel = panel.child(div().h(px(1.0)).bg(theme::line()));

        match &self.load.error {
            // Ada masalah: tampilkan pesannya, bukan daftar kosong yang menyesatkan.
            Some(err) => panel.child(
                div()
                    .text_xs()
                    .text_color(theme::accent())
                    .child(SharedString::from(err.clone())),
            ),
            None => {
                if self.load.playlists.is_empty() {
                    panel.child(
                        div()
                            .text_xs()
                            .text_color(theme::muted())
                            .child("Belum ada playlist."),
                    )
                } else {
                    // Daftar playlist, bisa di-scroll kalau panjang.
                    let mut list = div()
                        .id("playlist-list")
                        .flex_1()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap_1();

                    for pl in &self.load.playlists {
                        list = list.child(
                            div()
                                .id(SharedString::from(format!("pl-{}", pl.name)))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px_2()
                                .py_1()
                                .text_sm()
                                .text_color(theme::ink())
                                .hover(|s| s.bg(theme::panel_2()))
                                .child(SharedString::from(pl.name.clone()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme::accent())
                                        .child(SharedString::from(format!("{}", pl.track_count))),
                                ),
                        );
                    }
                    panel.child(list)
                }
            }
        }
    }

    /// Kolom tengah: placeholder Tahap 0. Konten nyata menyusul di tahap berikut.
    fn render_main(&self) -> impl IntoElement {
        div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .p_6()
            .child(
                div()
                    .text_xl()
                    .text_color(theme::ink())
                    .child("KASET // NATIVE DESKTOP"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme::muted())
                    .child("Tahap 0 — skeleton GPUI + integrasi SQLite kaset-core."),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme::muted())
                    .child(SharedString::from(format!("DB: {}", self.load.db_path))),
            )
            // Bukti koneksi: jumlah playlist yang terbaca.
            .child(
                div()
                    .text_xs()
                    .text_color(theme::accent())
                    .child(SharedString::from(format!(
                        "{} playlist terbaca dari database",
                        self.load.playlists.len()
                    ))),
            )
    }

    /// Baris bawah: placeholder player bar (belum ada audio di Tahap 0).
    fn render_player_bar(&self) -> impl IntoElement {
        div()
            .h(px(72.0))
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px_4()
            .bg(theme::panel())
            .border_t_1()
            .border_color(theme::line())
            .child(
                div()
                    .text_sm()
                    .text_color(theme::muted())
                    .child("PLAYER // belum aktif di Tahap 0"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme::accent())
                    .child("00:00 / 00:00"),
            )
    }
}

fn main() {
    // Logging ke stderr supaya kegagalan baca DB terlihat di terminal.
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "kaset_desktop=debug,kaset_core=warn,warn".into()),
        )
        .with_writer(std::io::stderr)
        .init();

    // Baca database SEBELUM GPUI mengambil alih thread utama.
    let load = muat_playlist();
    match &load.error {
        Some(e) => tracing::warn!(error = %e, "playlist tidak bisa dimuat"),
        None => {
            tracing::info!(count = load.playlists.len(), path = %load.db_path, "playlist dimuat")
        }
    }

    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1100.0), px(720.0)), cx);
        // `load` sudah dihitung di `main` dan dipindah (move) ke closure ini;
        // diteruskan apa adanya ke root view. Jangan dibuat ulang di dalam —
        // nilai kosong akan menutupi data yang benar-benar terbaca.
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Root { load }),
        )
        .unwrap();
        cx.activate(true);
    });
}
