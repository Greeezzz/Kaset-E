# Parity Checklist — Desktop GPUI vs Android Compose

Status per akhir **A7 (Gelombang 3 tuntas)** — Desktop D1/D2/D3 + Android A5/A6/A7 selesai. Sisa: tema Terminal Kertas Android, crossfade eksplisit, signing rilis APK. Legenda: `[x]` selesai & terverifikasi,
`[-]` sebagian, `[ ]` belum ada. Kolom **Gel.** = gelombang target parity
(G1 = D1/A5, G2 = D2/A6, G3 = D3/A7).

Referensi kode:
- Desktop: `crates/kaset-desktop/` (GPUI), logika bersama `crates/kaset-core/`.
- Android : `android-native/` (Compose + Media3) lewat `crates/kaset-android-ffi`.

---

## 1. Beranda

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Sapaan + statistik ringkas hari ini | [x] `home_view.rs` | [x] `HomeScreen.kt` | — |
| Rekomendasi katalog (cache sesi) | [x] `home_recs_*` | [x] | — |
| Baris "terakhir diputar" (dedupe 6) | [x] | [x] `recents(24)` | — |
| Mosaik playlist + kartu | [x] | [x] `PlaylistArt.kt` | — |
| Shortcut buka Dek Kaset | [x] | [x] | — |

## 2. Pencarian

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Cari katalog YouTube Music | [x] | [x] | — |
| Saran katalog debounce (desktop ~280 ms, Android 250 ms) | [x] | [x] A5 | — |
| Riwayat pencarian (dropdown/sheet, hapus per item & semua) | [x] | **[x] A5** | — |
| Lagu terkait dari menu ⋮ | [x] | **[x] A5** | — |
| Putar langsung dari hasil | [x] | [x] | — |

## 3. Pustaka & Impor

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Playlist CRUD (buat/rename/hapus) | [x] | [x] | — |
| Tambah/hapus lagu playlist | [x] | [x] | — |
| Filter + sortir kolom | [x] (`TrackSort`, filter) | **[x] A6** (filter teks + sortir persisten per playlist via `KasetPrefs`) | — |
| Favorit (toggle ♥) | [x] | [x] | — |
| Riwayat putar + hapus riwayat | [x] | [x] `clearHistory` | — |
| Impor tautan playlist YouTube | [x] | **[x] A6** (InnerTube `browse`, tanpa yt-dlp) | — |
| Impor CSV 4 tahap (parse → cocok + BATAL → review → simpan) | [x] (`import_dialog`) | **[x] A6** (`ImportSheet`, ekspor baris gagal .CSV) | — |
| Mix playlist (gabung beberapa sumber) | [x] `mix_dialog.rs` | **[x] A6** (`MixPlaylistSheet`, 3 pola + batas) | — |
| Cover playlist 3 mode: auto mosaik / custom upload / **generatif deterministik** | **[x] D2** | **[x] A6** (Canvas dari `generative_spec`, upload byte → Rust) | — |
| Deskripsi playlist | [x] | **[x] A6** (edit bio + tampil di header detail) | — |

## 4. Player & Dek Kaset

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Putar/seek/volume (native PCM) | [x] rodio+symphonia | [x] ExoPlayer | — |
| Antrean: tambah, pindah, hapus, jump | [x] | [x] `QueueHandoff` (A4.5) | — |
| Antrean >400 lagu utuh | [x] | [x] token in-process (A4.5) | — |
| Shuffle acak rata | [x] | [x] | — |
| **Smart shuffle** (bobot riwayat, siklus OFF→ACAK→SMART) | [x] | **[x] A5** | — |
| Repeat Off / One / All | [x] | [x] | — |
| Play Next / prioritaskan pilihan | [x] | [x] | — |
| Sleep timer (15/30/45/60, akhir lagu, jam `hh:mm`) | [x] | [x] (jam: **A5**) | — |
| **Prefetch URL lagu berikut** (≥75% / sisa <20 dtk, cache 3, TTL) | **[x] D1** | [x] | — |
| Resolusi stream + fallback mirror | [x] | [x] | — |
| **Dek Kaset (reel, pita, LCD, kode KST)** | [x] | [x] | — |
| **Label `SIDE A` / `SIDE B`** | **[x] D1** | [x] | — |
| Bersihkan antrean (konfirmasi) | [x] | **[x] A5** | — |
| Crossfade / gapless eksplisit | [ ] | [-] (antrean bersambung) | G3 |

## 5. Lirik

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Lirik sinkron LRC (lrclib) | [x] | [x] | — |
| Baris aktif + auto-scroll (user override) | [x] | [x] | — |
| Klik baris = seek | [x] | [x] | — |
| Romanisasi (JP/CN/KR) | [x] | [x] (dari Rust) | — |
| Terjemahan ID/EN (cache core) | [x] | **[x] A5** | — |
| Offset lirik manual ±100ms/±1s + badge | [x] | **[x] A5** | — |
| Mode aksara/latin | [x] | **[x] A5** | — |
| Cari lirik di lrclib (UI) + hapus/fetch ulang | [x] | **[x] A5** | — |
| Impor lirik kustom (`.lrc`) | [-] (via dialog desktop) | [x] `importCustomLyrics` | — |
| Layar penuh + 3 ukuran teks | [x] | **[x] A5** | — |
| Pintasan KasetLyric (browser) | **[x] D3** (tombol di panel lirik → `https://arimakaori.github.io/kasetlyric/`) | **[x] A5** | — |

## 6. Akun & Cloud Sync

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Login Google (Supabase PKCE) | [x] | [x] | — |
| **Login Email OTP 6 digit (kirim/verifikasi, sesi sama dengan Google)** | **[x] D2** | **[x] A6** (dialog 2 tahap + cooldown) | — |
| Refresh token otomatis | [x] | [x] | — |
| Sync manual (tombol) | [x] | [x] | — |
| **Auto-sync saat startup (non-blocking)** | **[x]** (sudah ada, D1 diverifikasi) | [x] `muatAwal` | — |
| **Auto-sync tertunda (debounce 4 dtk)** | **[x] D1** | **[x] A5** | — |
| **Guard anti tumpang-tindih + pending/dirty** | **[x] D1** | **[x] A5** | — |
| Tarik perubahan cloud → refresh pustaka | **[x] D1** | [x] `segarkan()` | — |
| Status + timestamp sync terakhir | [x] | [x] | — |
| Logout | [x] | [x] | — |
| **Profil & avatar lokal (nama, foto, hapus)** | [-] (nama akun) | **[x] A7** (`get_profile_info`, crop+JPEG 512 di Rust) | — |

## 7. Statistik

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Total waktu, putar, lagu/artis, streak | [x] `stats_view.rs` | **[x] A7** (`get_listening_stats`, 5 rentang, KPI + hari teraktif + rata harian) | — |
| Heatmap 12 minggu | [x] | **[x] A7** (Canvas 12x7 dari sel Rust) | — |
| Top lagu / artis | [x] | **[x] A7** (tap top lagu → putar) | — |
| Ekspor/impor event (JSON) | [x] | **[x] A7** (SAF `CreateDocument`/`OpenDocument`) | — |
| Reset statistik | [x] | **[x] A7** (konfirmasi AlertDialog) | — |

## 8. Tampilan & Diagnostik

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Tema Terminal Malam / Terminal Kertas | [x] | [ ] (satu tema "Terminal Malam") | G2 |
| **Bahasa UI Indonesia / English (live, persisten)** | **[x] D3** (`kaset-core::i18n`, toggle Setelan) | **[x] A7** (`getI18nStrings` → `I18n` global, toggle live) | — |
| **Latar grid Endfield (toggle persisten)** | **[x] D3** (`latar_grid`, aman 2 tema) | **[x] A7** (`ScreenFrame` Canvas + `KasetPrefs`) | — |
| Garis aksen visual | [x] | **[x] A7** (`Tampilan.aksen` persisten) | — |
| Animasi taktis (bisa dimatikan) | [x] | **[x] A7** (toggle animasi UI/dek persisten) | — |
| Garis sudut cover | [x] | **[x] A7** (`Tampilan.sudutCover` di `PlaylistArt`) | — |
| Preferensi tab Walkman + efek tilt 3D | [-] | **[x] A5** (SharedPreferences + SensorManager) | — |
| Diagnostik DB/resolver/cache | [x] | **[x] A7** (`getDiagnostics`: DB, ukuran, katalog, error terakhir) | — |
| Backup/restore JSON | [x] | **[x] A6** (EKSPOR/IMPOR via `CreateDocument`/`OpenDocument`) | — |
| Toast/notifikasi aksi | [x] | [x] | — |

## 9. Integrasi OS / Rilis

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Tray + menu | [x] (Windows) | n/a | — |
| SMTC / kontrol media sistem | [x] (Windows) | [x] MediaSession + notifikasi | — |
| Media key / headset | [x] | [x] `ForwardingPlayer` | — |
| Ikon titlebar/taskbar | [x] | [x] launcher icon | — |
| Auto-update yt-dlp | [x] | [x] (resolver bersama core) | — |
| **Cek rilis GitHub + pilih aset + banner pembaruan** | **[x] D3** (`kaset-core::pembaruan_rilis`, cek startup silent + tombol manual) | [ ] | G3/A7 |
| **Unduh + verifikasi SHA-256 sebelum menjalankan installer** | **[x] D3** (`pembaruan::unduh_terverifikasi`, checksum wajib, host allowlist) | [ ] | G3/A7 |
| Distribusi | installer `.exe` | APK arm64 (CI, <20 MB) | G3 (signing rilis) |
| **Cek rilis GitHub + banner update Android** | **[x] D3** | **[x] A7** (`check_android_update`, APK non-unsigned, banner Beranda, tanpa `REQUEST_INSTALL_PACKAGES`) | — |
| **Indikator checksum SHA-256 rilis** | **[x] D3** (unduh + verifikasi) | **[x] A7** (status checksum; unduhan lewat halaman GitHub) | — |

---

## Catatan status

- **D1 selesai** (Gelombang 1): prefetch URL audio (cache 3 entri + TTL di
  `kaset-core::prefetch`, `QueueManager::peek_next` menghormati shuffle/SMART/
  repeat), auto-sync debounce 4 dtk + guard pending di
  `kaset-core::sync_guard`, refresh pustaka setelah tarik cloud, dan label
  `SIDE A/B` di Dek Kaset desktop.
- **A7 selesai** (Android, Gelombang 3 — penutup parity): statistik mendengar
  5 rentang (KPI, streak, hari teraktif, rata harian, heatmap, per jam, top
  lagu/artis, ekspor/impor/reset) lewat `get_listening_stats`; kamus ID/EN satu
  sumber `kaset-core::i18n` (`get_i18n_strings` → `I18n` global + toggle live);
  cek rilis APK lewat `pembaruan_rilis` (`check_android_update`, host/repo
  divalidasi, status SHA-256, banner Beranda); profil/avatar lokal (crop +
  JPEG 512 di Rust); diagnostik `get_diagnostics`; serta toggle Endfield
  persisten (grid, aksen, animasi, sudut cover).
- **D3 selesai** (Desktop, Gelombang 3): bahasa UI ID/EN lewat
  `kaset-core::i18n` (kunci `&'static str`, fallback `Id`, persist di tabel
  settings `bahasa`) dengan toggle live di Setelan; cek rilis GitHub lewat
  `kaset-core::pembaruan_rilis` (semver + validasi host/repo + pemilihan aset
  Windows `.exe`/`.msi` & Android `.apk`) yang memakai
  `pembaruan::unduh_terverifikasi` (SHA-256 wajib, file dihapus bila tidak
  cocok) dengan cek silent saat startup + tombol manual; latar grid Endfield
  (toggle persisten `latar_grid`); dan tombol pintas KasetLyric di panel lirik.
- **D2 selesai** (Desktop, Gelombang 2): login Email OTP 6 digit lewat
  `kaset-core::auth` (validasi, `/auth/v1/otp`, `/auth/v1/verify`, parsing sesi
  identik `auth.json`, auto-sync setelah verifikasi) dan cover playlist
  generatif deterministik (`kaset-core::cover_gen`, FNV-1a) dengan pilihan mode
  auto/custom/generative di dialog edit + render di sidebar, beranda, header.
- **A6 selesai** (Android, Gelombang 2): login Email OTP 6 digit lewat
  `kaset-core::auth` (sesi `auth.json` sama), bio + cover 3 mode
  (`Canvas` dari `AndroidGenerativeCover`, upload byte → JPEG 512 di Rust),
  sortir persisten per playlist, mix playlist 3 pola, impor tautan YouTube
  via InnerTube `browse` + impor berkas 4 tahap dengan progres/BATAL/ekspor
  CSV gagal, serta backup/restore JSON.
- **A5 selesai** (Android, Gelombang 1): lirik lengkap (offset persisten,
  hapus/fetch ulang, cari LRCLIB manual, terjemahan ID/EN, aksara/latin,
  layar penuh + 3 ukuran teks, pintasan KasetLyric), pencarian pintar
  (riwayat lokal, saran 250 ms, lagu terkait), Smart shuffle lewat
  `kaset-core`, bersihkan antrean, sleep timer `hh:mm`, preferensi tab
  Walkman + tilt giroskop, auto-sync debounce 4 dtk dengan guard pending.
- **A4.5 selesai** (Android): antrean besar lewat `QueueHandoff`, mosaik cover
  playlist dari Rust, hapus riwayat, prefetch 3 entri, SIDE A/B, safe-area.
- Gap tersisa: tema Terminal Kertas Android (G2), crossfade eksplisit (G3),
  dan signing rilis APK (G3).
