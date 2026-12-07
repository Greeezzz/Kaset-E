# PROGRESS — Kaset

Ringkasan status **aktual** proyek. Riwayat panjang era Tauri/React sengaja tidak
dipertahankan di sini — lihat `git log` dan dokumen arsip (`PRD.md`, `MVP.md`,
`REVIEW-V2.md`, `PLAN-PERBAIKAN.md`) bila butuh konteks lama.

Terakhir diperbarui: commit `6f32cdf` (`main`), repo `github.com/Greeezzz/Kaset-E`.

## Status Ringkas

| Bagian | Kondisi |
|--------|---------|
| Desktop native (`crates/kaset-desktop`, GPUI) | **Aktif** — `cargo check -p kaset-desktop`: 0 error, 0 warning; `cargo fmt --all --check` bersih |
| Core (`crates/kaset-core`) | **Aktif** — antrean, resolver, lirik, DB SQLite, impor, rekomendasi, prefetch, auth & sync |
| Android native (`android-native`, Compose + Media3) | **Aktif** — APK arm64-v8a **~20 MB** (21.244.202 byte, run CI `47672250983`) dari workflow `Build Android Native (arm64)` |
| Jembatan FFI (`crates/kaset-android-ffi`, UniFFI) | **Aktif** — binding Kotlin di `android-native/.../kasetcore/` |
| Cloud Sync Supabase | **Berjalan** — login OAuth/OTP, sync playlist/favorit/riwayat/`listen_events`, profil; migrasi `20261201_cloud_sync_fase4.sql`, `20261202_profile_and_stats_sync.sql` |
| `src/`, `src-tauri/` (Tauri desktop lama) | **Legacy/arsip** — masih member workspace, tidak dikembangkan |

Workflow aktif: `ci.yml` (fmt + clippy + test Rust), `build-android-native.yml`
(APK arm64), `release-desktop.yml` (rilis desktop). Jalur Tauri Android
(`build-android.yml`, `scripts/patch-android.py`) sudah dihapus.

## Yang Sudah Beres

### Desktop (GPUI)

- Pemutaran nyata: resolver `yt-dlp` otomatis + fallback InnerTube, engine native
  `rodio` + `symphonia`.
- Antrean penuh: drag-reorder, shuffle + smart shuffle (berbobot riwayat), repeat
  `OFF`/`ALL`/`ONE`, autoplay/radio dari halaman Search, antrean persisten.
- Lirik inline & fullscreen: auto-follow baris aktif, romanisasi, translate inline.
- **Bug taktis yang sudah diperbaiki (commit `16d4cd0` dkk.)**:
  - crash `min > max` di scrollbar (`clamp(40.0, 1.0)` saat track belum terukur) —
    sekaligus audit seluruh `.clamp(` lain agar finite & `max >= min`;
  - lirik inline kini benar-benar bisa di-scroll (wrapper flex + tinggi viewport);
  - tombol **Kembali ke Baris Aktif** tidak lagi menembus (click-through) ke baris
    lirik di belakangnya (`.occlude()` + `stop_propagation()`), dan tidak reset ke 0;
  - filter playlist (`Cari di playlist ini...`): memutar dari hasil filter mengisi
    antrean dengan **seluruh playlist** dan mulai dari lagu yang diklik;
  - fokus input: `Ctrl+A` case-insensitive, caret sebelum placeholder, `#track-filter`
    + Tab/klik-luar pada modal Edit Playlist, scrollbar track terukur akurat;
  - label jumlah antrean di tab `ANTREAN` dihapus (UI bersih).
- Koleksi: playlist (nama, bio, cover kolase/foto), favorit, riwayat, impor
  CSV/JSON/YouTube, layar Stats, update checker GitHub Releases, sinkronisasi Supabase.

### Android (Kotlin + Compose + Media3)

- Wave 2 tactical redesign (tema *Terminal Kertas* / *Terminal Malam*).
- `KasetMediaService`: foreground service + MediaSession, auto-next background,
  proxy HTTP lokal untuk stream.
- **Antrean 2 lapis**: `priorityCount` + `queueAsli` — `Putar Berikutnya` (FIFO di
  depan) dan `Tambah ke Antrean` terpisah dari antrean biasa; shuffle hanya mengacak
  segmen biasa dan lagu aktif/spesial tetap di posisinya; `BERSIHKAN` per segmen.
- **Queue penuh saat memutar dari hasil filter** (commit `8c683e0`): klik lagu hasil
  pencarian di playlist mengisi antrean seluruh playlist (indeks asli, aman duplikat);
  tombol Putar/Acak header memakai daftar penuh.
- **Shuffle dihormati saat mulai antrean** (commit `9ab81ea`): dengan shuffle ON/SMART,
  lagu yang diklik diputar duluan lalu sisa antrean langsung diacak.
- **Artwork**: cover lockscreen/notifikasi 1:1 (crop 512×512 JPEG via
  `setArtworkData`, tanpa bar hitam), cover in-app HD (upgrade URL + fallback).
- Label angka jumlah antrean dihapus (sheet antrean, Walkman, badge Home).
- Login & sync Supabase berjalan (OAuth + OTP, profil, statistik).

## Next Plan

1. **Jeda prefetch** — beri jeda/backoff antar prefetch agar tidak menumpuk resolve.
2. **Percepat download** — dukung **HTTP Range** agar unduhan/seek lebih cepat.
3. **Sync `cloud_listen_events` di Android** — samakan cakupan statistik dengan desktop.
4. **Refactor `Theme.kt` / `LyricsPanel.kt` + polish lirik** — rapikan token tema dan
   perilaku panel lirik Android.
5. **Discord RPC Desktop** — presence now-playing (belum ada kodenya sama sekali).
6. **Release keystore Android** — APK release bertanda tangan untuk distribusi.

## Catatan Teknis

- Database lokal: SQLite (`%APPDATA%\app.kaset.desktop\kaset.db` di desktop, app data
  Android), migrasi bertingkat; cache cover terpisah (<app_data>/covers, eviction LRU).
- Commit author proyek: `Greeezzz <ychel4508@gmail.com>`.
- Verifikasi wajib sebelum lapor: `cargo fmt --all --check`, `cargo check -p
  kaset-desktop`, dan parser Kotlin (`check-kotlin.py`) dengan baseline problem yang
  sama (hanya false-positive `copy`/`isNotBlank`/`toAndroidTrack`/`readBytes`/
  `recordListenDelta`).
