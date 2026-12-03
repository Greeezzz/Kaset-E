# REVIEW — Dokumen V2 (FEATURES-V2 & DESIGN-ENDFIELD)

Catatan review atas `FEATURES-V2.md` dan `DESIGN-ENDFIELD.md`. Ditulis setelah memverifikasi langsung ke kode, database nyata, dan dokumentasi resmi Spotify. Ini **bukan** pengganti dua dokumen itu — ini yang perlu diputuskan sebelum Fase 4 dikerjakan.

## 1. Blocker: tabel `tracks` kosong (dampak ke Fase 1, 4, dan 5)

**Terverifikasi pada database nyata**, bukan dugaan:

```
tables: [..., 'tracks', ...]
baris tracks: 0
CREATE TABLE listen_events (... REFERENCES tracks(video_id) ...)
INSERT ke listen_events: GAGAL -> FOREIGN KEY constraint failed
```

Hasil pencarian hidup di memori saja; tidak ada satu pun jalur kode yang menulis ke `tracks` (`grep "INSERT INTO tracks"` → 0 hasil). Padahal FK ke `tracks` dipakai oleh:

| Tabel | Dipakai oleh |
|-------|--------------|
| `listen_events` (Fase 4) | Stats |
| `favorites` (Fase 1) | Library |
| `history` (Fase 1) | Library |
| `queue_items` (Fase 1) | Simpan/pulihkan queue |
| `playlist_tracks` (Fase 1) | Playlist |

Artinya `FEATURES-V2.md` §0 ("jangan mulai sebelum Fase 1 selesai") sudah benar sebagai aturan, tapi **Fase 1 sendiri tidak akan selesai** tanpa upsert `tracks`. Ini harus dikerjakan lebih dulu, bukan sebagai bagian dari Fase 4.

Rekomendasi: satu fungsi `ensure_track(&Track)` yang melakukan `INSERT ... ON CONFLICT(video_id) DO UPDATE`, dipanggil sebelum menulis baris apa pun yang mereferensikan lagu (play, favorit, tambah ke queue, tambah ke playlist).

## 2. Timezone — KEPUTUSAN: ikut zona waktu perangkat

**Diputuskan: pakai zona waktu perangkat (bawaan OS). Tidak ada pengaturan manual di UI.**

Alasannya: aplikasi ini dipakai satu orang di satu perangkat, jadi zona waktu perangkat hampir selalu benar. Dropdown zona waktu hanya menambah beban tanpa manfaat nyata.

Yang terpengaruh kalau ini diabaikan: **heatmap 24 jam** (jam harus jam lokal) dan **streak harian** (batas "hari" harus tengah malam lokal, bukan UTC). Di WIB (UTC+7), mendengar jam 06:00 akan dihitung sebagai hari sebelumnya kalau pakai UTC.

Cara teknis:

- `started_at` tetap **epoch ms (UTC)**; database tetap UTC murni. Jangan simpan zona waktu di dalam baris event.
- Saat query, zona waktu dibaca dari perangkat **saat itu juga** (`new Date().getTimezoneOffset()` dikirim frontend, atau dihitung Rust dari proses).
- Heatmap: `strftime('%H', started_at/1000, 'unixepoch')` lalu digeser dengan offset perangkat. Modifier `'localtime'` SQLite juga bisa dipakai, tapi ia membaca zona waktu proses — untuk hasil yang konsisten, hitung agregat di Rust dengan offset yang dibaca sekali per query.
- Batas hari untuk streak memakai tengah malam lokal.

**Batasan yang diterima:** kalau pengguna berpindah zona waktu, statistik "hari" untuk data lama bisa terasa bergeser. Untuk proyek pribadi ini tidak sepadan dikomplekskan dengan menyimpan zona per event.

## 3. Aturan "delta > 2 detik = seek" berisiko mengorupsi metrik utama

§1.3 benar bahwa seek tidak boleh dihitung, tapi ambang tetap 2 detik berbahaya di webview: saat jendela tidak fokus atau (nanti di Android) layar mati, `timeupdate` bisa jarang — delta **normal** bisa 3–5 detik dan akan dibuang. Akibatnya `listened_ms` terlalu kecil, dan justru metrik "total waktu mendengar" yang rusak.

Saran: bandingkan tick dengan jam dinding (`Instant`/`performance.now()`), bukan ambang tetap. Delta dianggap seek hanya jika **posisi audio melompat lebih jauh daripada waktu nyata yang lewat** (mis. lompat 30 detik padahal baru 2 detik berlalu). Itu definisi seek yang benar dan tahan terhadap tick jarang.

Catatan tambahan: webview Tauri hanya mengekspos `timeupdate` (event berbasis DOM), jadi pengukuran harus dilakukan di sisi frontend lalu dikirim ke Rust — atau Rust menghitung delta dari event posisi yang sudah ada. Jangan berasumsi ada callback frame-level dari sisi Rust.

## 4. Timezone — KEPUTUSAN: ikut zona waktu perangkat

**Diputuskan: pakai zona waktu perangkat (bawaan OS), tidak ada pengaturan manual di UI.**

Alasannya: aplikasi ini dipakai satu orang di satu perangkat, jadi zona waktu perangkat hampir selalu benar. Menambah dropdown zona waktu hanya menambah beban tanpa manfaat nyata.

Cara teknis:

- `started_at` tetap disimpan sebagai **epoch ms (UTC)** — aman, stabil, dan bisa dibandingkan lintas perangkat.
- **Zona waktu tidak disimpan di database.** Database tetap UTC murni.
- Saat menulis event, frontend mengirim juga `tz_offset_min` (dari `new Date().getTimezoneOffset()`).
- Zona waktu untuk query diambil dari perangkat **saat query dijalankan**, bukan dari event. Jadi kalau pengguna pindah zona waktu lalu membuka Stats, semua angka langsung masuk akal untuk lokasi saat itu.
- Heatmap 24 jam dan streak harian memakai batas tengah malam **lokal**, bukan UTC.

**Satu batasan yang perlu disadari:** kalau pengguna sering berpindah zona waktu (mis. perjalanan), statistik "hari" bisa terasa bergeser untuk hari-hari lama. Ini diterima — proyek pribadi, dan alternatifnya (menyimpan zona per event) menambah kompleksitas yang tidak sepadan.

Implementasi di SQLite: `strftime('%H', started_at/1000, 'unixepoch', 'localtime')` untuk heatmap, dan tanggal lokal lewat modifier `'localtime'` yang sama. **Penting:** modifier `'localtime'` SQLite memakai zona waktu proses; untuk konsistensi, hitung agregat di Rust dengan zona waktu yang dibaca sekali saat query.

## 4. Import: pakai pihak ketiga (KEPUTUSAN)

**Diputuskan: import lewat pihak ketiga, tapi tetap lewat file — bukan API langsung.**

Alasannya sudah diverifikasi ke dokumentasi resmi Spotify (lihat §5): API-nya tidak bisa dipakai untuk proyek seperti ini. Jadi bentuk "pihak ketiga" yang benar adalah:

1. Pengguna memakai layanan pihak ketiga (mis. **TuneMyMusic**, **Soundiiz**, atau ekspor CSV dari aplikasi lain) untuk mengubah playlist Spotify/Apple Music/Deezer menjadi **file CSV atau JSON**.
2. Kaset membaca file itu lewat importer generik (`FEATURES-V2.md` §3.3) — tidak perlu tahu asalnya dari mana.

Keuntungan pendekatan ini: nol API key, nol token tersimpan, nol risiko akun, dan satu kode importer bisa menerima ekspor dari sumber mana pun. Ini juga yang membuat `AGENTS.md` aman ("jangan menyimpan token pihak ketiga di repo").

Yang **tidak** dilakukan: integrasi API langsung ke layanan musik lain. Itu akan melanggar batasan di `AGENTS.md` dan bergantung pada kebijakan API yang terus berubah.

Konsekuensi UX yang harus diterima: pengguna perlu satu langkah di luar aplikasi (ekspor di browser). Untuk mengurangi gesekan, sediakan tautan bantuan + penjelasan singkat di layar Import.

Satu pengecualian yang tetap diizinkan: **import dari link playlist YouTube Music publik**, karena itu katalog yang memang kita pakai sendiri (bukan layanan pihak ketiga).

## 5. Verifikasi Spotify: dokumen sudah benar

Dicek ke dokumentasi resmi:

- Development mode: owner **wajib Premium**; maksimum **5 user** per app; 1 Client ID.
- Extended quota: **hanya organisasi**, minimum **250k MAU**, tersedia di pasar utama.
- Juli 2026: batas Client ID naik ke 25 (batas **user tetap 5**).

Kesimpulan §3.2 ("tidak praktis") valid dan bahkan lebih kuat sekarang. Yang bagus: dokumen sudah menulis "verifikasi lagi aturan terbaru" — angka-angka ini memang bergerak. Jalur CSV/JSON sebagai default adalah keputusan yang tepat.

## 6. DESIGN-ENDFIELD: catatan penerapan

- **Kuning #FFE600 di elemen yang selalu terlihat melelahkan mata.** Aturan kontrasnya sudah benar (kuning hanya latar + teks hitam), tapi perhatikan: player bar dan item queue aktif *selalu* ada di layar. Saran: kuning penuh hanya untuk keadaan benar-benar aktif (lagu yang sedang diputar, tombol utama), dan aksen yang lebih redup untuk penanda pasif.
- **JANGAN memakai teks kuning di latar terang.** Ini bukan teori — sudah terjadi saat token Endfield pertama dipasang: Sidebar, BottomNav, dan Library memakai `color: var(--accent)` untuk item aktif, dan di tema terang "Terminal Kertas" teksnya nyaris tak terbaca (kuning di atas abu kertas). Pola yang benar sudah diterapkan: **item aktif = blok kuning + teks `--accent-ink` (hitam)**, dan item baris aktif di daftar ditandai garis kuning di tepi kiri (`box-shadow: inset 3px 0 0`), bukan warna teks.
- **Kontras tombol play**: di tema terang, tombol play di player bar sekarang blok kuning + teks hitam; di keadaan nonaktif pakai outline + `--ink-muted` (bukan `--accent` yang kontrasnya gagal).
- **`clip-path` memotong border di sudut chamfer** — dokumen sudah menangkap ini di §5.1. Tambahan praktis: untuk garis tegas di sudut potong, cara termurah adalah pseudo-element dengan `transform: skew()` atau SVG `polyline` kecil, bukan `clip-path` bersarang.
- **Font self-host, jangan CDN** — penting dan sudah ditulis. Barlow/Oswald/IBM Plex semuanya OFL, aman. Catatan: Barlow Condensed tidak punya varian italic lengkap, jadi jangan bergantung pada italic untuk `--font-display`.
- **Urutan penerapan §12 sudah benar.** Tambahan: kerjakan lewat `npm run dev` (mock) dulu — itu sebabnya `src/lib/tauri.ts` punya fallback mock.

## 6b. Status migrasi desain

Sudah dikerjakan:

- `src/styles/tokens.css` — token Endfield lengkap, dua tema via `data-theme`, plus **alias nama lama** (`--surface`, `--text`, `--border`, `--r-*`) supaya komponen yang belum dimigrasi tidak rusak. Hapus alias itu setelah semua komponen pindah.
- `src/styles/global.css` — latar grid halus, `.panel` (chamfer), `.bracketed` (corner brackets), `.hazard`, `.label` (mono teknis), `prefers-reduced-motion`.
- Font self-host lewat `@fontsource/barlow-condensed`, `@fontsource/ibm-plex-sans`, `@fontsource/ibm-plex-mono` (bukan CDN). Diimpor di `src/main.tsx`, hanya bobot yang dipakai.
- `src/lib/theme.ts` — toggle tema, tersimpan di `localStorage`, default ikut preferensi sistem; diterapkan sebelum render pertama supaya tidak kedip. Terverifikasi: light → `#e8e8e2`, dark → `#0f1011`, dua arah bekerja dan tersimpan.
- Kontras diperbaiki di Sidebar, BottomNav, Library, TrackRow, MiniPlayer, PlayerBar.

Belum dikerjakan: set ikon garis 1.5px (UI masih pakai glyph teks `▶ ❙❙ ✕ ⌄`), PlayerBar belum jadi "control deck" penuh dengan progress bersegmen, dan panel queue belum pakai kepala sistem (`02 / QUEUE — 12 ITEMS`).

## 7. Yang tidak bisa dikerjakan agent: `AGENTS.md`

Patch §4 menargetkan `docs/AGENTS.md`, dan file itu **dilindungi** oleh konfigurasi Hermes (agent tidak boleh menulis file instruksi agent). Tambahan untuk AGENTS.md harus kamu terapkan manual, atau dipindahkan ke dokumen lain. Isi yang disarankan:

```
## Batasan Penting (tambahan)
- Jangan mengerjakan fitur di FEATURES-V2.md sebelum item Fase 1 di MVP.md tercentang semua.
- Jangan memakai logo, nama, karakter, ikon, font berlisensi, atau aset apa pun dari
  game/produk yang menginspirasi DESIGN-ENDFIELD.md. Semua aset dibuat sendiri atau
  berlisensi terbuka.
- Jangan menyimpan token/kredensial pihak ketiga di repo atau di SQLite polos.
- Jangan menambahkan integrasi API langsung ke layanan musik lain tanpa persetujuan
  pemilik proyek; jalur default import adalah file CSV/JSON.

## Hal yang Perlu Ditanyakan ke Pemilik Proyek (tambahan)
- Tema default (terang atau gelap) dan apakah toggle tema dibutuhkan sejak awal
- Ambang pencocokan import (0.85 / 0.60) setelah uji dengan playlist nyata
- Apakah Smart Shuffle Tingkat B (sisipan rekomendasi) mau dikerjakan
```

## 8. Arah desain: Endfield menggantikan estetika Manga Mincho

**Diputuskan pemilik proyek: `DESIGN-ENDFIELD.md` sengaja menggantikan arah visual sebelumnya**, bukan digabung. Estetika Japanese Manga Mincho (Shippori Mincho, palet dusty blue/lavender) **tidak dipakai** untuk Kaset.

Konsekuensinya, yang harus diganti:

- `src/styles/tokens.css` — token warna dan font lama masih memakai palet manga. Ganti dengan token di `DESIGN-ENDFIELD.md` §3, termasuk dua tema (`light` default "Terminal Kertas", `dark` "Terminal Malam").
- `--font-display`, `--font-body`, `--font-mono` harus berpindah ke Barlow Condensed / IBM Plex Sans / IBM Plex Mono, dan font-nya **self-host** (jangan CDN).
- Ikon: perlu set ikon garis 1.5px bersudut tegas (belum ada — sekarang UI masih memakai glyph teks seperti `▶`, `❙❙`, `✕`, `⌄`). Ganti bertahap, mulai dari transport control di PlayerBar.
- `radius` lama (`--r-sm/md/lg`) diganti pendekatan **chamfer** (`--cut-sm/md/lg` + `clip-path`).
- Komponen dasar dulu (`Panel`, `Button`, `TrackRow`, `CoverArt`), lalu `PlayerBar` + progress bersegmen, terakhir Sidebar/BottomNav dan layar Stats/Import — sesuai urutan §12 dokumen itu.

Catatan yang sudah ditulis di §6: kuning `#FFE600` di elemen yang selalu terlihat (player bar, item aktif) cepat melelahkan mata. Pakai kuning penuh hanya untuk keadaan benar-benar aktif; turunkan ke aksen redup untuk penanda pasif.

## Security Hardening

Bagian ini mencatat hasil audit keamanan dan hal-hal yang **harus dilakukan manual** oleh pemilik repo di luar kode.

### #1 Deep link OAuth

- Intent-filter Android kini hanya menerima `kaset://auth/callback` (`android:host="auth"`, `android:pathPrefix="/callback"`). Url lain diabaikan sebelum masuk WebView.
- Callback dari deep link/event native **hanya** menerima `?code=` lalu menukarnya lewat `exchangeCodeForSession`. Token mentah (`#access_token=`) dari jalur ini ditolak; jalur token mentah hanya tersisa untuk input manual user.
- Validasi di Rust (`is_valid_oauth_deep_link`) menolak `access_token`, `refresh_token`, dan `provider_token` **walaupun** ada `code` di tautan yang sama. Frontend memang sudah menolak, tapi URL ini masuk lewat intent Android, jadi validasi Rust adalah lapisan yang tidak bisa dilewati WebView.
- **Manual di dashboard Supabase:** Redirect URL harus `kaset://auth/callback` (bukan `kaset://` saja). Kalau entri lama `kaset://` masih ada, hapus supaya tidak jadi jalur longgar.
- **Manual di Android:** perubahan manifest & MainActivity ada di `scripts/patch-android.py`, jadi APK harus dibangun ulang. APK lama tetap membawa intent-filter lebar.

### #2 File picker berbasis token

- `lyrics_import_file` dan `import_ekspor_tidak_masuk` tidak lagi menerima `path: String`; keduanya menerima `token` dari command baru `pilih_berkas_lirik` / `pilih_tujuan_ekspor` yang membuka dialog di Rust (`src-tauri/src/commands/picker.rs`).
- Token sekali pakai, kedaluwarsa 5 menit, dan path tidak pernah dikirim ke WebView.
- Efek samping yang terlihat user: pesan sukses ekspor tidak lagi menyebut path lengkap (frontend memang tidak menerimanya).

### #3 OAuth loopback + PKCE

- Semua platform memakai `flowType: "pkce"`. Tidak ada lagi jalur implicit yang memproses `access_token` dari URL fragment; `detectSessionInUrl` hanya aktif di mobile.
- Listener loopback tidak lagi standby sejak aplikasi dibuka. Ia dinyalakan oleh `start_oauth_server` saat user menekan login, mengembalikan `{ port, nonce }`, lalu mati setelah callback sukses, 20 koneksi, atau 5 menit. Batas lama (10 koneksi / 120 detik) terlalu pendek: pemilih akun + 2FA Google bisa lebih dari dua menit, dan listener mati sebelum callback datang.
- `InfoOAuth` tinggal di `src-tauri/src/oauth_types.rs`, bukan di `auth_server` yang di-gate `#[cfg(desktop)]`. Sebelumnya return type command menyebut module desktop itu dan build Android gagal E0433.
- Kalau listener gagal menyala (mis. port 3000 dipakai proses lain), frontend **menampilkan** pesannya dan tidak membuka browser. Sebelumnya error ditelan `.catch(() => null)` sehingga browser tetap terbuka tanpa callback.
- `POST /callback` sekarang **wajib** membawa `Host`, `Origin`, dan `Sec-Fetch-Site: same-origin`, dan `nonce` tidak boleh dipakai dua kali. Request tanpa header tersebut (mis. `curl`) ditolak 403.
- **Soal port:** tetap `3000`, bukan port acak. Supabase hanya menerima redirect URL yang terdaftar dan tidak mendukung wildcard port, jadi port acak akan memaksa pendaftaran ulang tiap kali port berubah. Risiko port tetap ditutup dengan masa hidup listener yang pendek + validasi Host.
- **Manual di dashboard Supabase:** Redirect URL desktop harus `http://127.0.0.1:3000` dan mobile `kaset://auth/callback`. Tambahkan keduanya di daftar Redirect URLs. Tanpa ini login desktop ditolak Supabase.
- **Manual saat upgrade:** sesi lama dari flow implicit tetap valid, tapi refresh berikutnya memakai PKCE. Kalau ada user yang login-nya berhenti bekerja setelah update, minta logout lalu login ulang.

### #4 CSP & prototipe beku

- `https:` dicabut dari `media-src` dan `connect-src` di `tauri.conf.json` dan `tauri.android.conf.json`. Sebelumnya satu entri `https:` membuat CSP praktis tidak membatasi apa pun.
- `freezePrototype: true` ditambahkan di kedua konfigurasi.
- `index.html` tidak punya meta CSP, jadi tidak ada salinan aturan yang bisa menyimpang dari konfigurasi Tauri.
- Daftar host final (sumber kebenaran ada di `src-tauri/tauri.conf.json`; JSON tidak mendukung komentar, jadi dicatat di sini — `src/lib/csp.test.ts` yang menjaga isinya):
  - `img-src`: `self`, `asset:`, `http://asset.localhost`, `data:`, `blob:`, `https://*.ytimg.com`, `https://yt3.googleusercontent.com`
  - `media-src`: `self`, `blob:`, `data:`, `http://127.0.0.1:*`, `http://localhost:*`, `https://*.googlevideo.com`
  - `connect-src`: `self`, `ipc:`, `http://ipc.localhost`, `http://127.0.0.1:*`, `http://localhost:*`, `https://*.supabase.co`, `wss://*.supabase.co`, `https://api.github.com`, `https://lrclib.net`, `https://translate.googleapis.com`
- Kalau ada host baru yang terblokir saat smoke test, **tambahkan host spesifik itu**; jangan pernah mengembalikan `https:`.

### #5 Jembatan JS Android

- `onWebViewCreate` mematikan `allowFileAccess`, `allowContentAccess`, popup, dan multi-window.
- `AndroidMediaBridge.loadUrl` menolak URL yang bukan stream sah (`isAllowedMediaUrl`), `seek` men-clamp posisi ke rentang `[0, durasi]`, `startMs` di-clamp `>= 0`.
- **Catatan deviasi dari spesifikasi audit:** proxy audio Kaset berjalan di loopback **http** (`http://127.0.0.1:<port>/stream/<id>`), jadi aturan "wajib https" akan mematikan pemutaran Android. Port proxy acak (tidak bisa dipatok di Kotlin), jadi yang dipatok adalah skema `http` + path `/stream/<id>` dengan id alfanumerik maksimal 64 karakter; host lain wajib `https` + berakhiran `.googlevideo.com`. Ini menolak loopback ke endpoint lokal lain (devtools, API aplikasi lain). Panjang URL dibatasi 4096 karakter.
- `dispatchAudioEvent` sekarang meng-quote payload (`JSONObject.quote`) lalu JS mem-parse-nya (`JSON.parse`), bukan menempelkan JSON mentah ke source JavaScript. Frontend (`src/lib/nativeAudioEvent.ts`) menerima objek maupun string JSON, dan menolak string yang bukan JSON.

### #6 Integritas unduhan updater

- `browser_download_url` divalidasi: harus `https:`, host persis `github.com`, path di `releases/download/` repo ini, tanpa query/fragment. Kalau aset yang dipilih gagal validasi, hasilnya error — bukan fallback diam-diam ke `html_url`.
- `html_url` juga lewat `safeReleaseUrl()`.
- **Verifikasi dipindah ke Rust.** Fetch `.sha256` dari WebView tidak pernah bisa jalan: `connect-src` CSP hanya mengizinkan `api.github.com`, dan kalaupun host ditambahkan, GitHub membalas `302` ke `release-assets.githubusercontent.com` yang tidak mengirim `Access-Control-Allow-Origin`. Karena itu `connect-src` **sengaja tidak dilonggarkan**; checksum dan aset diunduh oleh `kaset_core::pembaruan::unduh_terverifikasi` lewat `reqwest`, di-hash dengan `sha2`, lalu installer lokal dibuka lewat opener plugin.
- URL aset/checksum divalidasi ulang di command (`url_aset_sah`), nama berkas diekstrak dengan `nama_berkas_aman` (menolak `..`, `%2F`, backslash, `:`), redirect dibatasi ke `github.com` + dua host CDN GitHub, dan unduhan dibatasi `MAKS_UNDUHAN` sambil menulis ke `.part` lalu `rename`.
- Klien unduhan punya `connect_timeout` 15 detik dan `read_timeout` 60 detik (jeda antar-byte, bukan total) supaya server yang berhenti mengirim byte tidak menggantung unduhan 300 MB selamanya.
- Unduhan dijaga in-flight di dua lapis: `downloading` di `updateStore` dan `AtomicBool` di command Rust. Klik ganda tidak boleh menulis dua kali ke `.part` yang sama.
- `safeReleaseUrl()` memakai awalan `/releases/`, bukan `/releases`, supaya `/releasesX` tidak lolos.
- `UpdateInfo.checksumUrl` hanya membawa URL asset `<nama-aset>.sha256` atau berkas daftar `SHA256SUMS` / `SHA256SUMS.txt` / `SHA256SUMS.sha256` / `checksums.txt` yang sudah lolos `safeAssetUrl`; WebView tidak membaca isinya.
- `openUpdateDownload()` di desktop memanggil `unduh_dan_buka_pembaruan`. Kalau rilis tidak menyertakan checksum, installer **tidak** diunduh dan tidak ada fallback `open_url`; UI membuka halaman rilis untuk unduh manual.
- Android tetap membuka URL (memasang APK dari cache butuh FileProvider, di luar cakupan patch ini).
- `build-android.yml` menghasilkan `Kaset-android-<target>-<type>.apk.sha256` dan mengunggahnya bersama APK.
- **Konsekuensi rilis desktop:** rilis wajib mengunggah `<asset>.sha256` (format `sha256sum`) untuk setiap installer. Tanpa itu, desktop hanya menawarkan halaman rilis.
  ```bash
  sha256sum Kaset_0.2.0_x64-setup.exe > Kaset_0.2.0_x64-setup.exe.sha256
  ```
- **Residual risk:** selama belum ada tanda tangan rilis (minisign / Authenticode), hash hanya membuktikan integritas transfer, bukan keaslian sumber. Penyerang yang bisa mengubah rilis juga bisa mengubah `.sha256`-nya. Migrasi yang disarankan tetap `tauri-plugin-updater` dengan minisign, plus Authenticode untuk `.exe`/`.msi`.

### #7 Permukaan yt-dlp

- `KASET_YTDLP_PATH` hanya dibaca di build debug. Di rilis nilainya selalu diabaikan, jadi proses lain yang bisa menyetel lingkungan tidak bisa menunjuk biner yt-dlp sembarangan.
- `VERSI_DIHARAPKAN` dan `HASH_ZIP_DIHARAPKAN` (`crates/kaset-core/src/resolver/biner.rs`) disiapkan sebagai jalur pinning. Keduanya masih `None`; selama `None`, verifikasi tetap memakai `SHA2-256SUMS`.
- Kalau `HASH_ZIP_DIHARAPKAN` diisi, hash itu **menggantikan** daftar hash — bukan tambahan. Artinya penyerang yang bisa mengubah `SHA2-256SUMS` di rilis yt-dlp tidak lagi cukup.
- **Residual risk:** selama pin belum diisi dan upstream yt-dlp belum memakai signing yang bisa diverifikasi terpisah, supply chain yt-dlp tetap di luar kendali aplikasi.

### #8 Izin CI & pin aksi

- `permissions` di level workflow turun ke `contents: read`.
- `build-android.yml` dipecah: `build-apk` (read-only) dan `release` (`needs: build-apk`, hanya job ini yang memegang `contents: write`, dan hanya mengunggah artifact).
- `npm ci --ignore-scripts` di kedua workflow.
- Semua `uses:` dipin ke commit SHA (komentar menyebut tag mayor; SHA diambil 2026-12-03). Tag mayor seperti `@v4` bisa dipindahkan pemilik action, SHA tidak.
- Job `audit` di `ci.yml`: `npm audit --omit=dev` (wajib bersih), `npm audit` penuh dan `cargo audit` masih `continue-on-error` untuk commit pertama.
- Job `frontend` kini menjalankan `npm test` (150 tes), dan job `rust` menjalankan `cargo test -p kaset-core -p kaset` serta clippy kedua crate. Sebelumnya hanya 27 tes `kaset` yang jalan; 300 tes `kaset-core` (termasuk 10 tes `pembaruan`) tidak pernah dieksekusi di CI.
- `cargo fmt --check` mencakup `src-tauri` dan `crates/kaset-core`. `kaset-desktop` (GPUI) belum dibangun di Linux, jadi `--workspace` sengaja tidak dipakai.
- `cargo audit` hanya memeriksa `Cargo.lock` di root. `src-tauri/Cargo.lock` lama dihapus: `src-tauri` adalah member workspace, jadi Cargo memakai lock root dan berkas itu hanya data basi yang menghasilkan temuan palsu.
- **Manual:** kalau nanti menambah action baru, pin SHA-nya, jangan pakai tag.

### #9 Validasi URL sebelum `open_url`

- `safeExternalUrl()` hanya meloloskan `https:` ke `github.com` / `*.github.com`, dan menolak string yang memuat `\` (path UNC, trik `https://github.com/a\b`).
- `openUpdateDownload()` memakai helper ini untuk `downloadUrl` dan `releaseUrl`. Kalau keduanya tidak valid, unduhan dibatalkan dengan pesan galat — tidak ada fallback ke `window.open` mentah.
- `file:`, `smb:`, `javascript:`, `data:` tertolak karena skemanya bukan `https:`.

### #10 Dependency

- `npm audit fix` dinaikkan menjadi `typescript-eslint@8.74.0` (dev). `cross-spawn` kini 7.1.2 (>= 7.1.0) lewat `eslint` 10.
- Hasil akhir: `npm audit` → **0 vulnerabilities** (production dan dev).
- Tidak ada `--force` dan tidak ada penurunan versi mayor.
- `npm audit --omit=dev` di CI wajib bersih; audit penuh masih `continue-on-error` sampai kebijakan dev-deps diputuskan.
- `ib-romaji` dipakai tanpa fitur default `compress-words`. Fitur itu menarik `include-bytes-zstd` → `zstd-safe 6` + `ruzstd 0.3`, yang punya RUSTSEC terbuka tanpa perbaikan di rantai tersebut. Dampaknya hanya ukuran data kamus yang ditanam; hasil romanisasi tidak berubah (19 tes romanisasi lulus). Dengan ini `cargo audit` di root bersih dari **vulnerability** (sisa hanya warning unmaintained/unsound dari dependensi transitif Tauri).

### #11 Anon key & dashboard Supabase

- Anon key di `src/lib/supabase.ts` **memang publik** (by design, dikirim ke setiap klien). Menghapusnya tidak menambah keamanan; yang melindungi data adalah **RLS** di Postgres. Pastikan setiap tabel yang diekspos lewat PostgREST punya `ENABLE ROW LEVEL SECURITY` + policy yang membatasi `auth.uid()`.
- Komentar peringatan ditambahkan di atas konstanta: jangan pernah menaruh `service_role` key di file ini — key itu melewati RLS sepenuhnya.
- **Checklist dashboard (manual, tidak bisa dilakukan dari kode):**
  - Authentication → URL Configuration: `Site URL` eksplisit (`https://kaset.app` atau URL yang benar), bukan wildcard.
  - Redirect URLs: daftar eksplisit (`kaset://auth/callback`, `http://127.0.0.1:3000`). Jangan pakai `https://*` / `**`.
  - Rate limit auth aktif (default Supabase sudah membatasi; jangan dimatikan).
  - Email confirmation sesuai kebijakan; kalau dimatikan, pendaftaran anonim lebih mudah.
  - Rotasi anon key berkala: buat key baru, pasang sebagai `VITE_SUPABASE_ANON_KEY` di build, lalu cabut yang lama. Anon key lama yang beredar di APK tidak bisa ditarik kembali, jadi rotasi hanya membantu setelah build baru tersebar.
  - Periksa `exp` pada JWT anon key. Token dengan masa berlaku sangat panjang memperbesar jendela penyalahgunaan kalau nanti ada regresi RLS; rotasi lebih sering.
- **Residual risk:** token sesi Supabase tersimpan di `localStorage` WebView. XSS di WebView = pencurian sesi. Mitigasinya ada di #4 (CSP ketat, `freezePrototype`) dan #5 (bridge Android), tapi bukan jaminan penuh.

### #12 Transparansi terjemahan

- Blok komentar di `crates/kaset-core/src/lyrics/translate.rs` menyatakan `translate.googleapis.com/translate_a/single?client=gtx` **tidak resmi**, bisa berubah sewaktu-waktu, dan mengirim teks lirik ke Google.
- String baru `lirikTerjemahCatatan` (id + en) ditampilkan sebagai baris kecil di toolbar terjemahan lirik (`LyricsView`), tepat di sebelah tombol TERJEMAH.
- **Deviasi kecil dari spesifikasi audit:** tidak ada "kartu terjemahan" di halaman Settings — pengaturan bahasa terjemahan tinggal di toolbar lirik, jadi catatan itu ditempatkan di sana (dekat kontrol yang dimaksud), bukan membuat kartu baru.
- Pesan gagal (`lirikTerjemahGagal` dan `pesan_endpoint_gagal()` di Rust) tidak lagi menyalahkan koneksi pengguna; keduanya menyebut layanan tidak resmi yang bisa berubah.

### #13 Proxy audio & single-instance

- **Validasi `Host` di `crates/kaset-core/src/audio_proxy.rs`.** Proxy hanya mendengarkan `127.0.0.1` dengan port acak, tapi itu tidak cukup: DNS rebinding memungkinkan situs jahat membuat nama host yang menunjuk ke loopback, lalu browser mengirim request ke proxy. `host_diizinkan()` mensyaratkan `Host` = `127.0.0.1:<port>` atau `localhost:<port>` (port harus port proxy itu sendiri); selain itu dibalas `403` sebelum request dicatat atau diteruskan.
- **Deviasi dari spesifikasi audit — CORP:** header `Cross-Origin-Resource-Policy` disetel `cross-origin`, bukan `same-site`. `same-site` akan memblokir pemutaran karena origin WebView Tauri adalah `http://tauri.localhost`, yang bukan same-site dengan `127.0.0.1`. Perlindungan terhadap situs lain bertumpu pada validasi `Host` di atas, ditambah id stream berupa UUID yang tidak bisa ditebak. Header dipasang konsisten di semua respons proxy (OPTIONS, 403/404/405, 206, 416).
- **Single-instance (`tauri-plugin-single-instance`).** Didaftarkan sebagai plugin **pertama** di `src-tauri/src/lib.rs` (khusus desktop). Proses kedua tidak dijalankan; callback memfokuskan kembali window utama. Tanpa ini dua instance berebut `kaset.db` (SQLite lock) dan berkas `bin/yt-dlp-*` saat update, yang bisa berujung pada database rusak atau binary setengah tertulis.
- **TOCTOU pemilih berkas** sudah ditutup di #2: UI tidak lagi mengirim path bebas, melainkan token sekali pakai berumur 5 menit, dan sisi Rust memilih path dari store internal.
- **Residual risk yang tersisa setelah #1–#13:**
  - Terjemahan tetap memakai endpoint `gtx` tidak resmi (lihat #12); tidak ada jaminan ketersediaan.
  - Token sesi Supabase di `localStorage` masih bisa dicuri lewat XSS yang lolos dari CSP dan `freezePrototype`.
  - Anon key tidak bisa dirahasiakan; keselamatan data sepenuhnya bergantung pada RLS di dashboard (lihat #11).
  - `yt-dlp` adalah binary pihak ketiga; pinning versi + hash (#7) membatasi, tapi kerentanan di upstream tetap mungkin ada sampai versi baru dipin.
  - Updater bergantung pada hash `.sha256` yang disediakan server rilis (#6); kalau server itu disusupi, hash dan artefak bisa diganti bersamaan. Tanda tangan rilis belum ada.




## 5. Catatan perbaikan sync (branch `security/sync-perbaikan`)

Kontrak lengkap ada di `docs/SYNC-CONTRACT.md`. Ringkasan temuan lama dan
perbaikannya:

- **Playlist tadinya dicocokkan lewat nama** (`seenLocalNames`/`byName`), lalu
  duplikat senama dihapus massal. Dua playlist berbeda dengan judul sama bisa
  saling menghapus. Sekarang identitas hanya `client_uuid`; nama untuk tampilan.
- **Penghapusan tadinya hard-delete**, sehingga perangkat lain menghidupkannya
  kembali saat sync. Sekarang playlist, track playlist, dan favorit memakai
  `deleted_at` (tombstone). Tombstone dikirim ≤30 hari dan diterapkan ke lokal
  sebelum push.
- **Metadata playlist (nama/deskripsi/cover) tidak pernah turun dari cloud.**
  Sekarang dibandingkan `updated_at`; cloud hanya menang bila lebih baru. Push
  memakai timestamp lokal asli.
- **Preferensi hanya di-push, tidak pernah di-pull.** Sekarang dua arah dengan
  `prefs_updated_at` + `prefs_snapshot`, cloud menang bila `updated_at` lebih
  baru.
- **Riwayat memakai `record_play` saat pull**, sehingga `played_at` asli hilang
  dan multi-play lagu yang sama tidak terbawa. Sekarang `history_entries` +
  `import_history` dengan kunci `(video_id, played_at)`.
- **Kegagalan upsert ditelan.** Sekarang `FullSyncResult.warnings` mencatat
  setiap kegagalan yang tidak fatal, ditambah hitungan terkirim vs diterima.

Tidak ada migrasi cloud baru: kolom yang dibutuhkan sudah ada di
`supabase/migrations/20261201_cloud_sync_fase4.sql`. Migrasi itu tetap harus
dijalankan manual di dashboard bila belum.
