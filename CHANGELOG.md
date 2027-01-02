# Changelog

Seluruh perubahan penting pada **Kaset** (Desktop Windows GPUI & Android Native) dicatat di berkas ini.

## [2.1.2] - 2027-01-02

### Upgrade Antrean Debar & Sinkronisasi (Desktop & Android)
- **Kotak cari lagu langsung di dalam tab Antrean Debar** + **Quick-Pick 4 lagu terakhir** sehingga Host maupun Pendengar (saat izin `Bebas`) bisa langsung melempar lagu ke antrean bersama dengan sekali klik `+` tanpa mengganggu lagu yang sedang diputar.
- **Opsi `"Tambah ke Antrean Debar"` di menu titik tiga (`•••`)** pada seluruh daftar lagu (Beranda, Cari, Playlist, Disukai, Riwayat, Artis, & Walkman) yang otomatis muncul selama berada di ruang Debar.
- **Auto-next Antrean Debar (Host)**: ketika lagu aktif selesai, Host otomatis memutar lagu teratas dari Antrean Debar dan langsung menyinkronkannya ke seluruh pendengar.
- **Notifikasi & badge pesan baru**: muncul badge angka di tab `Debar` saat ada obrolan/stamp masuk ketika membuka tab lain, serta notifikasi singkat ke Host saat teman menambahkan lagu baru ke antrean.
- **Fix Android Debar tiba-tiba memulai stream ulang di tengah lagu**: penyesuaian ambang drift (`1.2 dtk` abaikan / `3.2 dtk` hard seek), pencegahan `seekTo()` pada soft drift maupun saat ExoPlayer sedang resolving/buffering, *grace period* ganti lagu 6 detik, dan cooldown auto-seek 12 detik.

### Tampilan Lirik & Mode Mini Desktop
- **Panel Lirik utama & Lirik Layar Penuh ikut Custom Wallpaper + Opacity panel UI**, dilengkapi *scrim backdrop* lembut di setiap baris lirik dan latar baris aktif lebih tegas agar teks lirik tetap kontras dan tidak menyatu dengan gambar latar ramai/terang (**Mode Redup** tetap gelap pekat).
- **Mode Mini & Floating Desktop Lyrics dipisah dari opacity/wallpaper** dan selalu dirender **100% solid** mengikuti tema aktif (Clean Dark / Kertas) agar teks dan tombol mini tetap tajam di atas jendela aplikasi lain.

---

## [2.1.1] - 2027-01-01

### Debar (Dengar Bareng Real-Time) di Android
- Fitur **Debar (Dengar Bareng)** kini hadir di **Kaset Android** (jembatan UniFFI `kaset-android-ffi` + sheet satu-tangan Compose) sehingga ruang dengar bareng **HP ↔ PC** langsung terhubung lewat kode `KST-XXX`.
- Akses langsung lewat tombol pill **Debar** / `● Debar N` di header tab **Sosial**, lengkap dengan Lobi Buat/Gabung ruang, sinkronisasi 3-zona (`SYNC` / `DRIFT` + tombol `Resync`), 3 sub-tab (**Obrolan** + 4 quick-stamp, **Antrean** bersama + kunci Host, dan **Peserta**).

### Algoritma Rekomendasi, Autoplay & Beranda v2 (Desktop & Android)
- Integrasi **Grafik Radio / Up-Next resmi YouTube Music** (`MusicCatalog::radio`) untuk menghasilkan rekomendasi **lintas artis yang se-vibe/se-genre**, bukan sekadar mencari ulang artis yang sama.
- **Profil Selera Berbobot** dari `listen_events` (rasio dengar & lagu selesai), lagu **Favorit**, *time decay* (lagu yang baru disukai lebih diprioritaskan), sinyal negatif untuk lagu/artis yang sering di-skip, dan cooldown 3 jam agar lagu yang barusan diputar tidak cepat diulang.
- **Filter Anti-Sampah & Dedup Judul Semantik**: membersihkan duplikat beda `video_id` (`(Official Video)` / `[Lyrics]`) serta menurunkan versi `sped up`, `slowed`, `nightcore`, `karaoke`, `instrumental`, `1 hour`, `cover`, dan durasi di luar rentang lagu normal.
- **Diversity Re-ranking + Discovery Bonus**: Autoplay & Beranda kini membatasi maksimal 1 lagu artis benih di Autoplay, maksimal 2 lagu per artis, mencegah artis sama berturut-turut, dan menghubungkan Beranda Desktop langsung ke `kaset_core::rekomendasi::saran_home` dengan rotasi harian.

### Opacity Panel UI Desktop
- Tambahan kontrol **Opacity panel UI** (`25%–100%`) + 4 preset cepat (`40%`, `65%`, `85%`, `100%`) di **Setelan → Tampilan** Kaset Desktop untuk mengatur transparansi panel, sidebar, dan kartu UI secara real-time.
- Batas maksimal **Kecerahan latar (wallpaper)** dinaikkan dari `75%` menjadi **`100%`**.

### Perbaikan Stabilitas & Sinkronisasi
- **Fix Desktop stuck `00:00` saat bermain game**: deteksi otomatis WASAPI `OutputStream` yang macet/putus halus lalu *auto-reopen* transparan (hingga 2 percobaan), ditambah `15s` *read timeout* buffer jaringan + HTTP timeout `15s` dan indikator buffering bar agar pemutaran tidak pernah menggantung diam.
- **Fix Sinkronisasi Profil Android setelah Logout → Login Lagi**: menarik & memulihkan profil cloud terlebih dahulu sebelum push `public_profiles` (mencegah profil lama tertimpa kosong), membersihkan kunci profil lokal saat logout, serta me-refresh cache avatar dan data sosial otomatis setelah `sinkron()`.

---

## [2.1.0] - 2026-12-31

### Debar (Dengar Bareng Real-Time)
- Ruang dengar bareng real-time (`debar_rooms`, `debar_members`, `debar_messages` + RPC `debar_enqueue_track`) di tab ke-3 panel kanan Desktop (`Diputar` | `Antrean` | `Debar`).
- Kode ruang 6 karakter tanpa karakter ambigu (`KST-XXX`), sinkronisasi posisi 3-zona memakai `TrustedClock` (`≤350ms` abaikan, `350..1800ms` soft seek, `>1800ms` hard seek + tombol `Resync`), kontrol izin antrean bersama Host (`Bebas` / `Kunci`), daftar peserta aktif, obrolan ephemeral (maks 100 pesan) + 4 quick stamps (`[FIRE]`, `[REPLAY]`, `[VIBE]`, `[SYNC OK]`), serta integrasi badge `Debar KST-XXX · N pendengar` ke Discord Rich Presence.

### Kirim Kaset (Shareable C-60 Mixtape) & Tampilan Web Interaktif
- Bagikan playlist (hingga 12 lagu Side A/B) jadi kode mandiri `k1_...` / link `https://kaset.cheloarchive.my.id/m/...` dari tombol **Kirim Kaset** di header playlist Desktop, lalu impor instan tanpa login lewat **Impor → Tautan** di sidebar.
- Halaman web `/m/[code]` interaktif lengkap dengan casing fisik Kaset C-60, **reel pita berputar**, balik **Side A ↔ Side B**, **pemutar pratinjau langsung di web**, halaman penerima kode `/m`, tombol **Buka Kaset / Bagikan** di kartu Playlist Pilihan `/u/[handle]`, dan **Dynamic OG Card** otomatis saat dibagikan ke Discord/WhatsApp.

### Live Stereo VU Meter & Floating Desktop Lyrics
- Pengukur level stereo real-time (**lock-free RMS + Peak-Hold** langsung dari output PCM DSP) pada **LCD Dek Kaset** (24-segmen `L`/`R` + skala `-40..0 dB`) dan **Lirik Layar Penuh** (spektrum 16-bar audio-reaktif).
- Mode **Floating Desktop Lyrics** ultra-ringkas (`540×88px`, Always-on-Top `HWND_TOPMOST`) dengan 3-bar VU mikro, lirik tersinkron + baris berikut/latin, kontrol putar/lanjut/pin, dan progress seek.

### Taste Match, Mix Berdua & Profil Publik
- Kartu **Kecocokan Selera (Taste Match `%`)**, daftar artis yang sama, dan tombol **Putar Mix Berdua (Blend)** di halaman Profil Publik (Desktop & Android).
- **Dynamic OG Stat Card** (`/u/[handle]/opengraph-image`) saat membagikan link profil publik ke Discord, serta upgrade **Discord Rich Presence** dengan tombol langsung ke `Profil @handle` + ringkasan jam dengar & streak.

### Kustomisasi Tampilan & Keandalan Streaming
- **Tema Warna Aksen Dinamis** (Desktop & Android): pilihan `Bawaan`, `Ikuti Event` musiman otomatis, dan `Custom` (Color Picker HSV + input kode Hex `#RRGGBB`).
- **Latar Belakang Kustom (Wallpaper)** + slider transparansi di Kaset Desktop, serta header identitas playlist yang otomatis ciut saat daftar lagu digulir ke bawah.
- **Autoplay Rekomendasi** otomatis saat playlist/antrean selesai (`Repeat Off`) di Desktop & Android.
- **Pemulihan Stream Otomatis** saat sinyal terganggu di latar belakang (lanjut dari posisi terakhir dengan backoff + notifikasi ramah) serta penandaan & **auto-skip lagu YouTube tidak tersedia** (dihapus/privat) lengkap dengan tombol **Cari pengganti** dan **Bersihkan yang rusak**.

---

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
