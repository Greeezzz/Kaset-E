# Parity Checklist — Desktop GPUI vs Android Compose

Status per akhir **D1 (Gelombang 1)**. Legenda: `[x]` selesai & terverifikasi,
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
| Saran katalog debounce ~280 ms | [x] | [x] | — |
| Riwayat pencarian (dropdown) | [x] | [ ] | G2 |
| Putar langsung dari hasil | [x] | [x] | — |

## 3. Pustaka & Impor

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Playlist CRUD (buat/rename/hapus) | [x] | [x] | — |
| Tambah/hapus lagu playlist | [x] | [x] | — |
| Filter + sortir kolom | [x] (`TrackSort`, filter) | [-] (sort di layar, tanpa filter teks) | G2 |
| Favorit (toggle ♥) | [x] | [x] | — |
| Riwayat putar + hapus riwayat | [x] | [x] `clearHistory` | — |
| Impor tautan playlist YouTube | [x] | [ ] | G2 |
| Impor CSV | [x] (`import_dialog`) | [x] `importCsvPlaylist` | — |
| Mix playlist (gabung beberapa sumber) | [x] `mix_dialog.rs` | [ ] | G3 |
| Cover playlist kustom (upload/crop) | [x] | [ ] (mosaik 4 cover dari Rust) | G2 |
| Deskripsi playlist | [x] | [-] (field ada di core, UI baca) | G2 |

## 4. Player & Dek Kaset

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Putar/seek/volume (native PCM) | [x] rodio+symphonia | [x] ExoPlayer | — |
| Antrean: tambah, pindah, hapus, jump | [x] | [x] `QueueHandoff` (A4.5) | — |
| Antrean >400 lagu utuh | [x] | [x] token in-process (A4.5) | — |
| Shuffle acak rata | [x] | [x] | — |
| **Smart shuffle** (bobot riwayat) | [x] | [ ] | G2 |
| Repeat Off / One / All | [x] | [x] | — |
| Play Next / prioritaskan pilihan | [x] | [x] | — |
| Sleep timer (15/30/60/akhir lagu) | [x] | [x] | — |
| **Prefetch URL lagu berikut** (≥75% / sisa <20 dtk, cache 3, TTL) | **[x] D1** | [x] | — |
| Resolusi stream + fallback mirror | [x] | [x] | — |
| **Dek Kaset (reel, pita, LCD, kode KST)** | [x] | [x] | — |
| **Label `SIDE A` / `SIDE B`** | **[x] D1** | [x] | — |
| Crossfade / gapless eksplisit | [ ] | [-] (antrean bersambung) | G3 |

## 5. Lirik

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Lirik sinkron LRC (lrclib) | [x] | [x] | — |
| Baris aktif + auto-scroll (user override) | [x] | [x] | — |
| Klik baris = seek | [x] | [x] | — |
| Romanisasi (JP/CN/KR) | [x] | [x] (dari Rust) | — |
| Terjemahan ID/EN | [x] | [ ] | G2 |
| Offset lirik manual | [x] | [ ] | G2 |
| Mode aksara/latin | [x] | [ ] | G3 |
| Cari lirik di lrclib (UI) | [x] | [ ] | G2 |
| Impor lirik kustom (`.lrc`) | [-] (via dialog desktop) | [x] `importCustomLyrics` | — |
| Layar penuh + ukuran teks + redup | [x] | [-] (panel sheet) | G2 |

## 6. Akun & Cloud Sync

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Login Google (Supabase PKCE) | [x] | [x] | — |
| Refresh token otomatis | [x] | [x] | — |
| Sync manual (tombol) | [x] | [x] | — |
| **Auto-sync saat startup (non-blocking)** | **[x]** (sudah ada, D1 diverifikasi) | [x] `muatAwal` | — |
| **Auto-sync tertunda (debounce 4 dtk)** | **[x] D1** | [ ] | G2 |
| **Guard anti tumpang-tindih + pending/dirty** | **[x] D1** | [-] (`sibukSync` saja) | G2 |
| Tarik perubahan cloud → refresh pustaka | **[x] D1** | [x] `segarkan()` | — |
| Status + timestamp sync terakhir | [x] | [x] | — |
| Logout | [x] | [x] | — |

## 7. Statistik

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Total waktu, putar, lagu/artis, streak | [x] `stats_view.rs` | [ ] | G3 |
| Heatmap 12 minggu | [x] | [ ] | G3 |
| Top lagu / artis | [x] | [ ] | G3 |
| Ekspor/impor event (JSON) | [x] | [ ] | G3 |
| Reset statistik | [x] | [ ] | G3 |

## 8. Tampilan & Diagnostik

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Tema Terminal Malam / Terminal Kertas | [x] | [ ] (satu tema "Terminal Malam") | G2 |
| Garis aksen visual | [x] | [-] | G3 |
| Animasi taktis (bisa dimatikan) | [x] | [x] | — |
| Diagnostik DB/resolver/cache | [x] | [-] (status core + versi) | G2 |
| Backup/restore JSON | [x] | [ ] | G3 |
| Toast/notifikasi aksi | [x] | [x] | — |

## 9. Integrasi OS / Rilis

| Fitur | Desktop | Android | Gel. |
|---|---|---|---|
| Tray + menu | [x] (Windows) | n/a | — |
| SMTC / kontrol media sistem | [x] (Windows) | [x] MediaSession + notifikasi | — |
| Media key / headset | [x] | [x] `ForwardingPlayer` | — |
| Ikon titlebar/taskbar | [x] | [x] launcher icon | — |
| Auto-update yt-dlp | [x] | [x] (resolver bersama core) | — |
| Distribusi | installer `.exe` | APK arm64 (CI, <20 MB) | G3 (signing rilis) |

---

## Catatan status

- **D1 selesai** (Gelombang 1): prefetch URL audio (cache 3 entri + TTL di
  `kaset-core::prefetch`, `QueueManager::peek_next` menghormati shuffle/SMART/
  repeat), auto-sync debounce 4 dtk + guard pending di
  `kaset-core::sync_guard`, refresh pustaka setelah tarik cloud, dan label
  `SIDE A/B` di Dek Kaset desktop.
- **A4.5 selesai** (Android): antrean besar lewat `QueueHandoff`, mosaik cover
  playlist dari Rust, hapus riwayat, prefetch 3 entri, SIDE A/B, safe-area.
- Gap terbesar berikutnya: Statistik (Android belum ada), Smart shuffle &
  Mix (Android), Terjemahan/offset lirik (Android), tema kedua + cover kustom
  (Android), auto-sync debounce di Android (G2).
