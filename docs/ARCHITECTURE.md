# ARCHITECTURE — Kaset

Dokumen ini menggambarkan arsitektur **aktual** di `main`. Bagian Tauri/React lama
sudah dipindahkan ke catatan legacy di bagian akhir.

## 1. Stack

| Lapisan | Pilihan |
|---------|---------|
| Core domain | **Rust** (`crates/kaset-core`) |
| Desktop UI | **GPUI** (Rust native, tanpa webview) — `crates/kaset-desktop` |
| Jembatan Android | **UniFFI** (`crates/kaset-android-ffi`) → binding Kotlin + JNA |
| Android UI | **Kotlin + Jetpack Compose** (`android-native`, `app.kaset.mobile`) |
| Audio Android | **Media3 / ExoPlayer 1.5.1** + `MediaSession` di `KasetMediaService` |
| Database lokal | **SQLite** (`rusqlite`), migrasi bertingkat di `kaset-core/src/db` |
| Metadata & stream | Katalog `ytmapi-rs`; resolver InnerTube (Rust) dan `yt-dlp` (desktop) |
| Lirik | LRCLIB + cache `.lrc`, romanisasi, translate inline |
| Cloud (opsional) | **Supabase** Auth + Postgres + RLS (`supabase/migrations`) |
| CI/CD | GitHub Actions: `ci.yml`, `build-android-native.yml`, `release-desktop.yml` |

## 2. Diagram Tingkat Tinggi

```
                     ┌──────────────────────────────────────────┐
                     │            crates/kaset-core             │
                     │  Rust, tanpa dependensi UI               │
                     │  db(SQLite) · queue · catalog(ytmapi)    │
                     │  resolver(InnerTube/yt-dlp) · lyrics     │
                     │  audio_proxy · prefetch · auth · sync    │
                     └───────────┬──────────────────┬───────────┘
                                 │                  │
                 ┌───────────────▼──────┐   ┌───────▼───────────────────┐
                 │  crates/kaset-desktop│   │  crates/kaset-android-ffi │
                 │  Rust + GPUI         │   │  UniFFI (blocking API)    │
                 └──────────────────────┘   └───────┬───────────────────┘
                                                    │ JNA
                                        ┌───────────▼───────────────────┐
                                        │        android-native         │
                                        │  Compose UI + KasetAppModel   │
                                        │  KasetMediaService (Media3)   │
                                        │  MediaSession → lockscreen    │
                                        └───────────────────────────────┘
```

Aturan arah dependensi: **UI tidak pernah berisi logika domain**. Semua perilaku
(antrean, shuffle, resolve, lirik, sync) hidup di `kaset-core`; desktop dan Android
hanya memanggilnya. FFI bersifat *blocking* dari sisi Kotlin, jadi pemanggil wajib
menjalankannya di `Dispatchers.IO`.

## 3. Komponen Inti yang Aktif

### 3.1 Antrean (`kaset-core/src/queue`, `android/.../audio`)

- **Desktop**: `QueueManager` menyimpan `items` (urutan asli, tidak pernah diacak),
  `order` (permutasi pemutaran), dan `cursor`. Mematikan shuffle hanya mengembalikan
  `order` ke identitas, jadi urutan asli selalu utuh. `replace(tracks, start_index)`
  menaruh lagu yang diklik sebagai cursor dan mengacak sisanya bila shuffle aktif.
- **Android**: satu `queue` + `priorityCount` (bukan dua list), invariant
  `[riwayat] + [aktif] + [antrean spesial…N] + [biasa…]`. `queueAsli` menyimpan urutan
  sebelum diacak agar mode `off` benar-benar memulihkan urutan playlist.
- **Antrean Spesial (Android)**: `Putar Berikutnya` menyisip di depan, `Tambah ke
  Antrean` di belakang segmen spesial (FIFO); lagu keluar dari segmen saat diputar
  atau di-skip. Shuffle hanya mengacak segmen biasa.
- Memutar dari daftar yang sedang difilter (playlist/favorit/`Cari di playlist ini...`)
  **selalu** memakai daftar penuh yang sudah disortir, dengan indeks asli lagu yang
  diklik — filter hanya memengaruhi tampilan.

### 3.2 Audio & resolver

- Desktop: `yt-dlp` (diunduh otomatis) + fallback InnerTube; pemutaran di proses Rust
  lewat `rodio` + `symphonia` (`crates/kaset-desktop/src/audio.rs`), bukan webview.
- Android: resolver InnerTube murni Rust, proxy HTTP lokal (`audio_proxy.rs`) agar
  ExoPlayer bisa streaming dengan TLS yang konsisten; foreground service +
  `PARTIAL_WAKE_LOCK` agar audio tetap jalan saat layar mati.
- URL stream kedaluwarsa: resolve ulang saat `expires_at` lewat atau seek gagal,
  dibatasi percobaan + circuit breaker (`RESILIENCE.md`).

### 3.3 Artwork

- **Lockscreen / notifikasi (Android)**: `Artwork.kt` mengunduh 1024 px, memangkas
  letterbox thumbnail 4:3, lalu center-crop ke **512×512** JPEG (q90) dan memasangnya
  via `setArtworkData`. Tidak ada lagi `setArtworkUri` mentah, jadi cover tidak gepeng.
- **Dalam aplikasi**: `CoverArt`/`coilModel` menaikkan URL ke resolusi lebih tinggi
  dan fallback `maxresdefault` → `sddefault`; desktop memakai cache cover LRU
  (`THUMBNAILS.md`).

### 3.4 Lirik

- Sumber utama LRCLIB (`kaset-core/src/lyrics`), cache `.lrc` di data app.
- Romanisasi Kanji/Kana/Hangul dan translate inline (ID/EN).
- Desktop: lirik inline + fullscreen, auto-follow baris aktif dengan target scroll
  yang dijaga finite, tombol "Kembali ke Baris Aktif" memakai `.occlude()` +
  `stop_propagation()` agar tidak menembus baris di belakangnya.
- Android: `LyricsPanel.kt` (panel player) dengan perilaku serupa.

### 3.5 Cloud Sync (opsional)

- Supabase Auth (Google OAuth / email OTP) + tabel playlist, favorit, riwayat,
  `listen_events`, profil/preferensi. Migrasi: `supabase/migrations/*.sql`.
- `sync_guard.rs` mencegah tulis balik ganda dan duplikasi playlist lintas perangkat;
  kontrak detail di `SYNC-CONTRACT.md`.

## 4. Struktur Folder

```
kaset/
├── Cargo.toml                 # workspace: core, desktop, android-ffi, src-tauri (legacy)
├── crates/
│   ├── kaset-core/            # domain Rust bersama
│   │   └── src/{db,catalog,resolver,queue,lyrics,models,import,sync_guard,…}
│   ├── kaset-desktop/         # UI GPUI
│   │   └── src/{main,lyrics,lyrics_view,lyrics_fullscreen,queue_panel,right_panel,
│   │            scrollbar,text_input,settings_view,stats_view,…}.rs
│   └── kaset-android-ffi/     # UniFFI (a6.rs, a7.rs, lib.rs) + binding generator
├── android-native/
│   └── app/src/main/java/app/kaset/mobile/
│       ├── MainActivity.kt
│       ├── audio/             # KasetMediaService, PlaybackController, Artwork, …
│       ├── kasetcore/         # binding UniFFI (generated)
│       ├── data/              # repository, prefs, OAuth
│       └── ui/                # Compose: screens/, player/, KasetAppModel.kt
├── supabase/migrations/       # SQL Cloud Sync
├── scripts/                   # utilitas Python
├── docs/
├── src/                       # LEGACY React UI (arsip)
└── src-tauri/                 # LEGACY Tauri 2 shell (arsip)
```

## 5. Alur Data Utama

**Memutar lagu dari pencarian/playlist**

1. UI (GPUI atau Compose) memanggil core: cari lagu → katalog `ytmapi-rs`.
2. Core menyiapkan antrean (daftar penuh + indeks lagu yang diklik; shuffle dihormati).
3. Resolver mengembalikan URL audio (yt-dlp / InnerTube, atau via proxy Android).
4. Player memutar: desktop `rodio`/`symphonia` di dalam proses Rust; Android ExoPlayer
   di `KasetMediaService`.
5. Posisi/status dipancarkan kembali ke UI (event GPUI / `PlaybackStateHolder`).
6. Saat lagu habis, core memilih item berikutnya sesuai shuffle/repeat dan siklus ulang.

**Prefetch**: lagu berikutnya di-resolve sebelum lagu aktif selesai (jeda prefetch
masih bisa ditingkatkan — lihat Next Plan di `PROGRESS.md`).

## 6. Kontrak Desktop ↔ Core

Desktop memanggil `kaset-core` langsung (Rust), tanpa lapisan IPC. `kaset-desktop`
hanya memegang state UI (`Root`), meneruskan aksi ke core, dan menyimpan preferensi
tampilan. Tidak ada kode domain di `crates/kaset-desktop`.

## 7. Kontrak Android ↔ Core

`crates/kaset-android-ffi` mengekspos fungsi blocking via UniFFI; binding Kotlin
di-generate ke `android-native/.../kasetcore/kaset_android_ffi.kt`. Wajib:

- panggilan dari `Dispatchers.IO` (FFI punya runtime tokio sendiri),
- tidak ada logika bisnis di sisi binding maupun di `KasetMediaService` selain
  pemetaan ke Media3.

## 8. Legacy: `src/` dan `src-tauri/` (JANGAN dikembangkan)

- `src/` — UI lama berbasis **React 19 + TypeScript + Vite + Zustand**, dijalankan di
  webview Tauri. Tidak ada lagi fitur baru di sini.
- `src-tauri/` — shell **Tauri 2** (crate `kaset`) berisi command, tray, media keys,
  dan `auth_server`. Masih member workspace agar `cargo check` tetap memvalidasinya,
  tetapi bukan target pengembangan. Jalur build Tauri Android (`build-android.yml`,
  `scripts/patch-android.py`, `src-tauri/gen/android`) sudah dihapus.
- Untuk kontributor/AI agent baru: **ubah perilaku di `crates/kaset-core`**, UI di
  `crates/kaset-desktop` atau `android-native`. Jangan menambah fitur di `src/` /
  `src-tauri/`.

## 9. Prinsip Desain

1. Satu sumber logika (`kaset-core`) untuk dua UI — hindari divergensi desktop/Android.
2. Abstraksi hanya di titik rapuh (resolver stream, katalog YouTube).
3. Offline-first: library, antrean, lirik, dan cover tetap jalan tanpa jaringan.
4. Tanpa telemetri; cloud sync murni opsional milik pengguna.
5. Guard, bukan `clamp` pintar: nilai UI (scroll, clamp, durasi) wajib divalidasi
   finite/sebelum dipakai (pelajaran dari crash `min > max` di scrollbar).
