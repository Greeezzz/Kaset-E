# Kaset

Pemutar musik pribadi *local-first* untuk **Desktop** dan **Android**. Cari lagu dari YouTube Music, putar tanpa iklan, kelola antrean, lirik tersinkronisasi, statistik dengar, dan sinkronisasi cloud opsional.

Status: **aktif dikembangkan di `main`**. Desktop dan Android sama-sama UI native; jalur build Tauri Android sudah dihapus.

## Struktur Proyek

| Bagian | Isi | Status |
|--------|-----|--------|
| `crates/kaset-core` | Domain Rust: audio proxy, antrean (`QueueManager`), resolver InnerTube + `yt-dlp`, katalog YouTube Music (`ytmapi-rs`), lirik LRCLIB + romanisasi, SQLite (`rusqlite`), cover art, impor playlist, rekomendasi, prefetch, auth & sync Supabase | **Core bersama** |
| `crates/kaset-desktop` | UI native **Rust + GPUI** (tanpa webview) | **Desktop aktif** |
| `crates/kaset-android-ffi` | Jembatan **UniFFI** → binding Kotlin (`kasetcore/kaset_android_ffi.kt`) | **Android aktif** |
| `android-native` | App **Kotlin + Jetpack Compose + Media3/ExoPlayer** (`app.kaset.mobile`), `KasetMediaService` sebagai foreground service + MediaSession | **Android aktif** |
| `src/`, `src-tauri/` | **Legacy**: Desktop Tauri 2 lama (React 19 + Vite + Zustand, crate `kaset`). Masih member workspace agar tetap ter-compile, tapi **bukan target pengembangan** — jangan tambah fitur di sini | Deprecated |
| `website/` | Landing page Next.js (proyek Node terpisah, bukan crate Rust) | Terpisah |
| `supabase/migrations` | Migrasi Postgres + RLS untuk Cloud Sync | Opsional |

Alur dependensi:

```
kaset-core ──► kaset-desktop        (GPUI, langsung)
kaset-core ──► kaset-android-ffi ──► android-native (UniFFI + JNA → Compose/Media3)
```

## Menjalankan

Prasyarat Desktop: Rust stable + C toolchain (Windows: MSVC Build Tools; Linux: `build-essential` + dev libs X11/Wayland; macOS: Xcode CLT). `yt-dlp` diunduh otomatis saat pertama dipakai; untuk dev bisa menunjuk binary sendiri lewat `KASET_YTDLP_PATH`.

```bash
cargo run --release -p kaset-desktop    # aplikasi desktop (GPUI)
cargo check                             # seluruh workspace (core + desktop + ffi + legacy)
cargo check -p kaset-desktop            # desktop saja, lebih cepat
cargo test -p kaset-core                # unit test core (queue, lirik, impor, sync)
cargo fmt --all --check
```

Android dibangun di **GitHub Actions** (butuh NDK + JDK, tidak di mesin dev biasa):

```bash
gh workflow run "Build Android Native (arm64)"
gh run watch     # artifact: kaset-android-native-arm64 → APK arm64-v8a (~20 MB)
```

Workflow aktif: `.github/workflows/ci.yml` (fmt + clippy + test), `build-android-native.yml` (APK arm64), `release-desktop.yml` (rilis desktop).

Kalau memakai proyek Supabase sendiri, jalankan `supabase/migrations/*.sql` di SQL Editor lalu isi kredensial di Pengaturan aplikasi.

## Dokumen

- [ARCHITECTURE](docs/ARCHITECTURE.md) — arsitektur aktual (core → GPUI / UniFFI → Compose).
- [PROGRESS](docs/PROGRESS.md) — status terkini & rencana berikutnya.
- [DESIGN-ENDFIELD](docs/DESIGN-ENDFIELD.md) — arah visual (industrial tactical).
- [SETUP](docs/SETUP.md) — prasyarat dev dan jebakan build.
- [SYNC-CONTRACT](docs/SYNC-CONTRACT.md) — kontrak sinkronisasi Supabase.
- Arsip/riwayat: [PRD](docs/PRD.md), [MVP](docs/MVP.md), [FEATURES-V2](docs/FEATURES-V2.md), [REVIEW-V2](docs/REVIEW-V2.md), [RESILIENCE](docs/RESILIENCE.md), [THUMBNAILS](docs/THUMBNAILS.md), [PLAN-PERBAIKAN](docs/PLAN-PERBAIKAN.md).

## Struktur

```
crates/
  kaset-core/         domain Rust bersama (db, queue, resolver, lyrics, sync, …)
  kaset-desktop/      UI GPUI (main.rs + view per layar)
  kaset-android-ffi/  binding UniFFI untuk Android
android-native/       app Android (Kotlin, Compose, Media3)
supabase/migrations/  SQL Cloud Sync (Postgres + RLS)
scripts/              utilitas Python (antara lain gen_kanji_bacaan.py)
docs/                 dokumen proyek
src/, src-tauri/      LEGACY Tauri desktop — arsip, jangan dikembangkan
```

## Disclaimer

Proyek pribadi/edukasi. Tidak berafiliasi dengan Google, YouTube, atau YouTube Music. Aplikasi tidak menyertakan binary ekstraktor pihak ketiga dan tidak memakai merek/logo YouTube. Pengguna bertanggung jawab penuh atas pemakaiannya, termasuk kepatuhan terhadap ketentuan layanan pihak ketiga.

## Lisensi

MIT — lihat [LICENSE](LICENSE).
