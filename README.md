# Kaset

Pemutar musik pribadi *local-first* untuk **Desktop (Windows/macOS/Linux)** dan **Android**. Cari lagu, putar tanpa iklan, kelola antrean, lirik tersinkronisasi, statistik dengar, serta sinkronisasi cloud opsional.

> **Status: Fase 1–4 Selesai (Desktop & Android) — Tahap Bug Hunting, Hardening & Stabilization.**  
> Seluruh fitur inti sudah aktif; saat ini fokus pada pengujian lintas perangkat, perbaikan bug lapangan, dan stabilisasi sebelum rilis publik.

## Fitur Utama

- **Pemutaran Audio Lintas Platform:**
  - **Desktop:** Resolver `yt-dlp` otomatis + `InnerTube` fallback.
  - **Android:** Resolver `InnerTube` murni Rust (WebPKI TLS, IPv4-consistent) + local HTTP `StreamBuffer` proxy + `KasetPlaybackService` (Foreground Service, `PARTIAL_WAKE_LOCK`, MediaSession notifikasi, & auto-next background).
- **Antrean & Autoplay / Radio Queue:**
  - Antrean penuh (drag-reorder, shuffle, smart shuffle berbasis riwayat dengar, repeat `OFF`/`ALL`/`ONE`).
  - **Autoplay / Radio Queue** otomatis mengisi lagu terkait dari YouTube Music saat memutar dari halaman Search (dengan toggle `AUTOPLAY` di panel antrean).
- **Lirik & Terjemahan:**
  - Auto-fetch lirik tersinkronisasi (`.lrc`) dari LRCLIB, romanisasi aksara (Kanji/Kana/Hangul), **inline translate** (`ID`/`EN`), serta mode **Fullscreen Lyrics** tanpa reflow.
- **Koleksi, Impor & Statistik:**
  - Playlist kustom (nama, bio, cover kolase atau foto lokal), Lagu Disukai, Riwayat Putar, impor CSV/JSON/URL YouTube, dan layar **Stats** (total waktu dengar, streak harian, heatmap 24 jam, top lagu/artis).
- **Cloud Sync Opsional (Supabase + RLS):**
  - Login Google OAuth / Email OTP, **Auto-Sync** dua arah (playlist, favorit, riwayat putar, `listen_events` statistik, preferensi), **Custom Profile** (foto & nama tampilan), serta proteksi anti-duplikasi playlist lintas perangkat.
- **In-App Update Checker:**
  - Cek rilis terbaru dari GitHub Releases untuk Desktop & Android lengkap dengan banner notifikasi di aplikasi.

## Stack

| Lapisan | Pilihan |
|---------|---------|
| Shell | Tauri 2 |
| Logika | Rust |
| UI | React 19 + TypeScript + Vite |
| Database Lokal | SQLite (bundled `rusqlite`) |
| Cloud Sync (Opsional) | Supabase (Auth + Postgres + RLS) |
| State UI | Zustand |

## Menjalankan

Prasyarat: Node 20+, Rust stable, dan **C toolchain** (Windows: MSVC Build Tools; Linux: `build-essential` + `libwebkit2gtk-4.1-dev`; macOS: Xcode CLT).

Untuk memutar lagu di desktop, Kaset **mengunduh `yt-dlp` otomatis** saat pertama dijalankan (ke folder data aplikasi). Untuk dev, kamu bisa menunjuk binary sendiri lewat `KASET_YTDLP_PATH`.

```bash
npm install         # dependensi frontend
npm run dev         # UI saja di browser (pakai mock, tanpa Rust)
npm run tauri dev   # aplikasi desktop lengkap
```

Jika menggunakan Supabase proyek sendiri untuk Cloud Sync, salin konfigurasi environment (`VITE_SUPABASE_URL` & `VITE_SUPABASE_ANON_KEY`) dan jalankan migrasi SQL di folder `supabase/migrations/` pada Supabase SQL Editor.

## Perintah

```bash
npm run lint          # ESLint
npm run typecheck     # tsc --noEmit
npm run test          # Vitest unit tests
npm run build         # typecheck + bundle produksi
npm run tauri build   # build executable & installer desktop
cargo test  --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

## Dokumen

Baca berurutan: [PRD](docs/PRD.md) → [MVP](docs/MVP.md) → [ARCHITECTURE](docs/ARCHITECTURE.md) → [DESIGN](docs/DESIGN.md) → [RELEASE](docs/RELEASE.md) → [AGENTS](docs/AGENTS.md).

Dokumen tambahan:

- [PROGRESS](docs/PROGRESS.md) — ringkasan status per fase.
- [DESIGN-ENDFIELD](docs/DESIGN-ENDFIELD.md) — arah visual terkini (Endfield industrial tactical).
- [FEATURES-V2](docs/FEATURES-V2.md) — listen stats, smart shuffle, import playlist, login opsional.
- [REVIEW-V2](docs/REVIEW-V2.md) — keputusan dan koreksi V2.
- [THUMBNAILS](docs/THUMBNAILS.md) — cache cover art & eviction LRU.
- [RESILIENCE](docs/RESILIENCE.md) — backoff, klasifikasi error, dan circuit breaker.
- [SETUP](docs/SETUP.md) — prasyarat dev dan jebakan build.

## Struktur

```
src/                  React UI (app/, features/, components/, hooks/, lib/, stores/)
src-tauri/            Rust core + konfigurasi Tauri
  migrations/         SQLite versioned migrations
supabase/migrations/  Postgres + RLS migrations untuk Cloud Sync
scripts/              Script patch Android (Manifest, MainActivity, KasetPlaybackService)
docs/                 Dokumen proyek
```

## Disclaimer

Proyek pribadi/edukasi. Tidak berafiliasi dengan Google, YouTube, atau YouTube Music. Aplikasi tidak menyertakan binary ekstraktor pihak ketiga dan tidak memakai merek/logo YouTube. Pengguna bertanggung jawab penuh atas pemakaiannya, termasuk kepatuhan terhadap ketentuan layanan pihak ketiga.

## Lisensi

MIT — lihat [LICENSE](LICENSE).
