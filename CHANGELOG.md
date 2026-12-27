# Changelog

Seluruh perubahan penting pada **Kaset** (Desktop Windows GPUI & Android Native) dicatat di berkas ini.

## [2.0.0] - 2026-12-27

### Clean Modern UI (Desktop & Android)
- Redesain antarmuka penuh ke bahasa desain **Clean Modern**: kartu tonal *borderless* dengan sudut membulat lembut, tanpa *corner brackets* atau garis grid taktis.
- Tipografi terpadu **`Plus Jakarta Sans`** (judul/display) dan **`Inter`** (body/UI) pada Desktop dan Android, dengan monospace tabular hanya untuk durasi/timestamp.
- Dual tema kontras WCAG AA di seluruh layar: **Clean Dark** (`#0C0D12` / `#14161C` + aksen `#F2C900`) dan **Kertas Light** (`#E9E7E0` / `#FFFFFF` + aksen kuning hangat `#7A5C00`).
- **Floating Mini-Player** membulat, **Lirik layar penuh & tersemat** tanpa terpotong dengan garis aksen kiri kuning, serta **Dek Kaset** fisik yang tetap utuh lengkap dengan durasi.
- Navigasi bawah Android 5 tab minimalis (`Beranda`, `Cari`, `Pustaka`, `Statistik`, `Sosial`) dengan akses `Setelan` melalui tombol gerigi `48dp` di Beranda & Profil.

### Statistik, Profil & Terjemahan Lirik `Auto`
- Normalisasi artis kolaborasi (`artis_utama`) agar statistik artis tidak terpecah oleh kolaborasi, tetap menjaga nama artis Katakana dan band tertentu.
- Dashboard **Statistik** baru di Desktop & Android: 4 KPI card, grafik batang harian/bulanan, **Heatmap 7×24**, **Kartu Insight Kuning** berbasis data lokal nyata, Artis Teratas, Lagu Teratas, dan ekspor statistik sebagai PNG.
- Backfill poin Event Musiman lintas perangkat agar sinkronisasi poin event konsisten antara Desktop dan Android.
- Halaman **Profil** penuh: Avatar + live Profile Border, `@handle`, Bio, **Title Event**, Listening Snapshot, **Playlist Pilihan** (maks 4), galeri Border & Stempel Pita (email disembunyikan dari kartu utama Profil).
- Paritas **100% Bahasa Indonesia (ID) & English (EN)** di seluruh Desktop dan Android.
- Mode **Terjemahan Lirik `Auto`** pintar di `kaset-core`, Desktop, & Android: `JP / KR / CN → EN`, `EN → ID`, `ID → lewati otomatis`, dan bahasa Latin asing lain → `EN`, dengan cache terpisah per `(video_id, target_lang)`.

### Kaset Sosial, Kartu QR & Android App Links
- Fondasi sosial di Supabase (`public_profiles`, `user_follows`, `social_posts`, `post_likes`) dengan kebijakan RLS ketat tanpa mengekspos email/token privat.
- Dukungan `@handle` unik *case-insensitive* (cek ketersediaan real-time), **Follow / Unfollow** optimistic dengan rollback, pencarian pengguna (terintegrasi di `Sosial` & tab `Pengguna` di `Cari`), dan halaman **Profil Publik** dengan Playlist Pilihan yang lagunya bisa langsung diputar.
- Feed **`Mengikuti` | `Jelajah`** dengan composer catatan singkat (maks 280 karakter), lampiran lagu sedang diputar + kutipan lirik opsional, tombol Suka, dan hapus postingan sendiri.
- **Kartu QR Profil** (`1080px` PNG, tema `Gelap` / `Kertas`, *quiet zone* putih ≥ 4 modul) mengarah ke `https://kaset.cheloarchive.my.id/u/<handle>`, dilengkapi halaman web statis ringan (`web/profile/`) serta dukungan **Android App Links** (`https://kaset.cheloarchive.my.id/u/` & `kaset://u/`).

### Perbaikan Visual Android & Sinkronisasi
- Auto-refresh JWT Supabase + fallback `SUPABASE_ANON_KEY` untuk baca publik (`Jelajah`, pencarian pengguna, profil publik) agar pengguna tamu tidak terkena error `401`.
- Perbaikan rendering avatar di dalam Profile Border (fallback avatar lokal untuk akun sendiri + inisial kontras tinggi saat memuat/gagal) dan cover lagu terlampir.
- Perbaikan tombol `Posting` terpotong di layar sempit, penghilangan blok hitam IME di atas keyboard (`adjustResize` + sembunyikan bar bawah saat mengetik), dan pembaruan ikon `Settings` menjadi gerigi tegas.

### Roadmap Berikutnya
- **Debar (Dengar Bareng):** sesi mendengarkan bersama secara real-time direncanakan untuk rilis berikutnya (belum termasuk di `v2.0.0`).

---

## [1.5.0] - 2026-12-23
- Dek Kaset full-bleed cover, Stiker Kutipan C-60, dan polish lirik Desktop & Android.
