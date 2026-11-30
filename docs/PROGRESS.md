# PROGRESS — Kaset

Ringkasan status proyek. Sumber kebenaran tetap `MVP.md` (checklist); dokumen ini untuk melihat gambaran besar tanpa membaca semuanya.

Terakhir diperbarui: commit `17790a2` + perbaikan audit Android, branch `main`, repo `github.com/Greeezzz/Kaset-E`.

## Angka

| Fase | Selesai |
|------|---------|
| Fase 0 — Fondasi | **6/6 (selesai)** |
| Fase 1 — Desktop MVP | **35/35 (100%, selesai)** |
| Fase 1.5 — Polish | **4/4 (selesai)** |
| Fase 1.6 — Penyempurnaan Desktop | **4/4 tahap (selesai)** |
| Fase 2 — Android | **2/6 (build APK + layout responsif; audio belum terverifikasi di perangkat)** |
| Fase 3 — Rilis | 0/4 |
| Fase 4 — Stats + Smart Shuffle | **8/8 (selesai)** |
| Fase 5 — Import Playlist | **5/5 (selesai)** |
| Fase 6 — Login + Sync | 0/3 |
| Fase 7 (V3) — Mode Kaset & Lirik Engine | **11/11 (K1-K4, L1-L6, I1 selesai, L7 dilewati)** |
| **Total** | **69/82 item (84%)** |

Ukuran kode: **10.716 baris Rust + 10.092 baris TypeScript/TSX**. **268 unit test Rust + 63 unit test frontend hijau**, `clippy --all-targets -- -D warnings` bersih, `cargo fmt --check` bersih, `tsc` + `eslint` + `prettier` bersih.

Ukuran terpasang: `kaset.exe` 9,8 MB. APK Android debug aarch64: 272 MB (belum di-strip, wajar untuk debug). Database di `%APPDATA%\app.kaset.desktop\kaset.db` di desktop dan `app_data_dir()` Tauri di Android, 13 tabel + `schema_migrations` (skema versi `0010`). Cache cover terpisah di `<app_data>/covers`.

## Yang sudah benar-benar jalan (terverifikasi di aplikasi, bukan mock)

- **Cari lagu nyata dari YouTube Music** — `ytmapi-rs`, tanpa akun. Diuji: pencarian "radiohead" mengembalikan 20 lagu nyata dengan judul, artis, album, durasi.
- **Putar audio nyata** — `yt-dlp` eksternal me-resolve URL googlevideo (135 kbps webm); `<audio>` di webview memutarnya. Diuji: `currentTime` maju, player bar "0:27 / 3:58", pause/resume bekerja.
- **Ketahanan resolver** — backoff eksponensial + jitter, throttle 1,5 detik antar resolve, circuit breaker 3 status. Error permanen tidak membuka breaker (satu video rusak tidak mematikan semua pemutaran).
- **Pencarian & pemutaran tidak saling mengunci** — katalog dan resolver di-upgrade di background, aplikasi buka instan; offline tetap jalan dengan mock.
- **yt-dlp diunduh otomatis** saat pertama dijalankan (23,6 MB, ke folder data aplikasi), jadi pengguna tidak perlu memasang apa pun. Diverifikasi dengan menghapus yt-dlp lebih dulu: log memuat "mengunduh yt-dlp", `resolver_status` berubah `false` → `true`, lalu lagu benar-benar diputar tanpa env var apa pun.
- **Metadata lagu tersimpan ke database** — 0 → 20 baris setelah satu pencarian, sehingga `favorites`/`history`/`queue_items`/`playlist_tracks`/`listen_events` semuanya bisa menulis (FK lolos).
- **Antrean persisten + auto-lanjut** — `QueueManager` di Rust memegang urutan asli dan permutasi shuffle; setiap mutasi disimpan ke SQLite lewat satu pintu (`with_queue`), jadi antrean pulih setelah aplikasi ditutup. Diverifikasi di aplikasi nyata: 3 lagu + cursor + `repeat` bertahan setelah restart, auto-lanjut 1→2, repeat all membungkus 2→0, repeat one mengulang di tempat.
- **Pemulihan stream otomatis** — URL di-cache di memori (lagu sama tidak resolve ulang), dicek umurnya dengan margin 60 detik, dan saat audio ditolak (MediaError 2/4) di-resolve ulang sekali lalu lanjut dari posisi terakhir. Diverifikasi di aplikasi nyata: main 11,2 s → URL dirusak → pulih sendiri dan lanjut di 29,5 s; tiga kerusakan berturut-turut = tepat 3 resolve, bukan loop. Tiga bug ketemu lewat uji ini: posisi pemulihan selalu 0 (elemen memicu `timeupdate` 0 saat gagal), pemulihan tidak pernah jalan (`play()` mengirim kode `null` sehingga MediaError tertutupi), dan tidak ada batas percobaan.
- **Cover art tersimpan offline** — diunduh lewat Rust (bukan `<img>` ke i.ytimg.com), tangga kualitas maxres → sd → hq → mq, divalidasi magic bytes JPEG/PNG, disimpan di `<app_data>/covers`, dicatat di tabel `covers`. UI menampilkan placeholder generatif selama belum ada lalu menukarnya sendiri lewat event `cover://ready`. Diverifikasi di aplikasi: 24 cover termuat 1280×720 dirender 40×40 crop tengah 1:1; setelah restart `cover_get` 4 ms dari cache dengan 23 gambar langsung tampil tanpa unduh ulang. Eviction LRU (250 MB / 3000 file) melindungi cover yang masih dirujuk favorit/playlist/antrean.
- **Library hidup** — favorit, riwayat, playlist semuanya tersambung dan tersimpan. Diverifikasi di aplikasi nyata: favorit bertahan setelah restart, playlist 3 lagu diputar (audio 11,4 s/299 s), hapus lagu di tengah merapatkan posisi tanpa bentrok, dialog playlist tidak menggandakan lagu, riwayat tercatat. Dua bug ketemu lewat uji ini dan sudah diperbaiki: tombol ▶ playlist menampilkan hitungan basi, dan tab History menampilkan 0 padahal database terisi.
- **Saran dan riwayat pencarian** — mengetik 2+ huruf memunculkan panel saran: riwayat lokal lebih dulu (tanpa menunggu jaringan), lalu saran YouTube Music dengan debounce 250 ms. Jawaban basi dibuang lewat nomor urut, jadi saran untuk "rad" tidak menimpa "radiohead". Keyboard: panah membuka & menyorot, Enter memilih, Escape menutup; klik di luar juga menutup. Riwayat disimpan di tabel `search_history` (migrasi `0003`) dengan kunci ternormalisasi sehingga "Radiohead"/"radiohead"/"radiohead  " jadi satu baris, dihitung `hits`, bisa dihapus per entri atau semua, dan dipangkas ke 100. Diverifikasi di aplikasi: 6 saran nyata muncul untuk "radio"; hapus satu entri dan hapus semua bekerja; setelah restart riwayat tetap ada dengan hits benar.
- **Seek dan volume di UI** — bar seek bisa diklik, di-drag, dan dioperasikan keyboard (panah 5 detik, Shift+panah 30 detik, Home/End); volume punya slider + tombol bisu yang mengembalikan angka sebelumnya. Volume tersimpan dan pulih lintas restart. Diverifikasi di aplikasi: klik 60%/20%/90% mendarat 181,6/62,3/271,8 detik dari durasi 299,3; volume 35% → bisu → bunyi lagi 35%; setelah restart tetap 35. Satu bug ketemu: klik pada bar tidak melompat karena handler membaca state drag dari render sebelumnya — sekarang disimpan di ref.
- **Lagu prioritas "hantu" saat antrean dipulihkan (bug diperbaiki)** — dulu "sudah diputar" hanya tersirat dari posisi di `order`, dan `order` sengaja tidak disimpan karena shuffle harus bisa dibatalkan ke urutan asli. Saat aplikasi dibuka ulang, `restore` membangun `order` dari nol: shuffle mati menaruh lagu prioritas di ujung `items` (setelah cursor), shuffle nyala menyelipkan SEMUA lagu prioritas tepat setelah lagu aktif. Hasilnya lagu yang sudah lewat muncul lagi di BERIKUTNYA. Sekarang penanda `sudah_diputar` ikut disimpan (migrasi `0007`), diperbarui setiap cursor bergerak, dan pemulihan menyusun `[riwayat] → [lagu aktif] → [sisa]`; tombol Previous tetap bisa kembali. Tes regresi ada di `queue::tests` dan `db::queue`.
- **Antrean bisa di-drag** — HTML5 drag tanpa dependensi tambahan, urutan tersimpan setelah diubah.
- **Desain Endfield hidup** — dua tema (Terminal Kertas / Terminal Malam), font self-host, grid halus, chamfer, kontras terverifikasi (aktif = blok kuning + teks hitam).

## Fase 5 — impor playlist

**Sudah bisa dipakai.** Ekspor CSV dari Spotify lewat Exportify, buka dialog
**Impor playlist dari berkas** di sidebar, pilih berkasnya. Tiga tahap dengan
progress dan tombol batal: baca (24 ms untuk 461 lagu) → cocokkan → review →
simpan ke playlist.

Hasil pada berkas nyata 461 lagu (`chelokebab10k.csv`): **183,6 detik
(~3 menit), 428 otomatis (93%), 16 perlu diperiksa (3%), 17 tidak ketemu (4%)**
setelah perbaikan Tahap B dan C.

> **Klaim lama yang dikoreksi.** Dokumen ini sempat menulis bahwa yang gagal
> "hampir semuanya lagu Jepang — batas katalog YouTube Music". Itu tidak
> terbukti. Katalog MENEMUKAN lagu-lagu itu; penskoran yang menolak, karena
> spasi artis ("PornoGraffitti" vs "Porno Graffitti" = skor 0) dan terjemahan
> romaji yang dihukum Jaccard. Sembilan lagu terselamatkan setelah diperbaiki.
>
> Yang tetap tidak ketemu terbagi dua: 8 memang tanpa kandidat, 6 kandidatnya
> lagu berbeda (`誰我為` -> "Tokio" 0,35). Keduanya sengaja TIDAK dipaksa lolos.

Dua bug yang hanya ketemu lewat pengujian di aplikasi: job kedua tidak bisa
membatalkan job pertama (tanda batal di-reset di awal), dan tidak ada timeout
per pencarian sehingga satu pencarian menggantung menahan seluruh job.

### Impor dari tautan playlist

Jalur kedua di dialog yang sama: tempel tautan playlist YouTube/YouTube Music,
tidak perlu berkas dan tidak ada tahap pencocokan — lagunya sudah dari YouTube.

- **Validasi sebelum proses anak.** `import/tautan.rs` hanya menerima `https://`,
  host `youtube.com`/`www`/`m`/`music.youtube.com`, jalur `playlist` atau
  `watch`, dan parameter `list` sepanjang 10–100 karakter `[A-Za-z0-9_-]`.
  Mix otomatis (`RD…`) ditolak karena isinya tidak tetap. Tanpa ini, satu
  tautan sembarang menghabiskan batas waktu 180 detik sebelum gagal.
- **Satu proses, metadata saja.** `import/ytplaylist.rs` menjalankan
  `yt-dlp --flat-playlist --dump-single-json --ignore-errors` sekali untuk
  seluruh playlist. Tidak ada unduhan, tidak ada pencarian per lagu, tidak ada
  cover baru — sama seperti impor CSV. Playlist 500 lagu selesai dalam puluhan
  detik, bukan jam.
- **Entri rusak dihitung, bukan disimpan.** Judul `[Deleted video]`,
  `[Private video]`, entri tanpa id/judul, dan `null` dari yt-dlp dilewati;
  `videoId` yang muncul dua kali di sumber dibuang. Ketiganya dilaporkan
  terpisah ke UI (ditambahkan / dobel / dilewati).
- **Satu transaksi.** `db::playlist::impor_lagu` memanggil `ensure_tracks` di
  luar lock (lock bersarang pernah jadi jalan buntu di proyek ini), lalu
  menulis playlist baru, seluruh `playlist_tracks`, dan `updated_at` dalam satu
  transaksi. Aplikasi yang ditutup di tengah jalan tidak meninggalkan playlist
  separuh terisi.
- **Error jelas.** yt-dlp tidak ada → pesan dari `ensure_available`; playlist
  privat/dihapus → `NotFound` dengan pesan yang bisa ditindaklanjuti; masalah
  jaringan → `Network` (layak dicoba lagi).

## Redesign layout — 10 dari 10 langkah — SELESAI

Mengikuti `DESIGN-LAYOUT.md` §10. Seluruh sepuluh langkah sudah selesai dikerjakan.

| Langkah | Isi | Commit | Status |
|---|---|---|---|
| 1 | Bersihkan bug layout yang diketahui, string ke `strings.ts` | `d3dea86` | selesai |
| 2 | Kerangka grid 3 kolom, 3 area scroll independen, player bar 3 zona | `97962f4` | selesai |
| 3 | Sidebar library: playlist + Lagu Disukai + `+ BARU` | `25e5545` | selesai |
| 4 | Halaman playlist: header, aksi, tabel bervirtualisasi | `8c475f5` | selesai |
| 5 | Panel kanan dua tab: `SEDANG DIPUTAR` + `ANTREAN` | `6b7338b` | selesai |
| 6 | Player bar control deck, progress bersegmen 10 bagian | `2cbc50a` | selesai |
| 7 | Dialog Nama & Detail + cover kustom | `2dd1ad7` | selesai |
| 8 | Set ikon garis 1.5px | `5c7d35a` | selesai |
| 9 | Responsif (§8) | `865bf6e` | selesai |
| 10 | Pembersihan string dan bahasa | `36af3de` | selesai |

**Langkah 7 selesai, termasuk pelajaran yang tertinggal di versi sebelumnya.**
Sempat berstatus "separuh" dengan alasan yang layak dicatat: migrasi `0004` dan
service gambar `playlist_cover.rs` sudah lengkap dengan 9 unit test, tapi modul
itu belum didaftarkan di `lib.rs` dan crate `image` belum ada di `Cargo.toml` —
jadi seluruh file itu tidak ikut dikompilasi dan 9 tesnya tidak pernah berjalan.
Kode yang tidak dikompilasi tidak boleh dihitung selesai.

Sekarang modul terdaftar, `image` 0.25 masuk dengan fitur terbatas
(jpeg/png/webp), dan 9 tesnya berjalan hijau. Command Tauri:
`playlist_update_details`, `playlist_cover_set`, `playlist_cover_clear`,
`playlist_cover_path`. Dialog punya tiga mode cover dengan pratinjau dan
penghitung karakter; `PlaylistArt` memilih sumber gambar sesuai mode.

Diverifikasi di aplikasi: PNG 800×600 diunggah lewat command → menghasilkan
**JPEG 512×512 seberat 10,7 KB** di `playlist_covers/`, tampil 512×512 di sidebar
(44px) dan header halaman (188px), bertahan setelah restart. Ganti nama,
deskripsi, dan mode generatif juga tersimpan.

## Bug antrean yang ditemukan lewat pemakaian

**Gejala:** memutar lagu baru saat antrean sudah berisi lagu lain membuat panel
antrean tetap menulis lagu lama sebagai "sedang diputar", sementara player bar
dan audio sudah memutar lagu baru.

**Sebab:** `QueueManager::add` hanya memindahkan `cursor` kalau antrean tadinya
kosong. Menambah lagu ke antrean yang sudah berisi tidak menyentuh cursor, jadi
Rust terus menunjuk lagu lama. UI membaca cursor itu — bukan menebak — sehingga
panel menampilkan keadaan yang benar menurut Rust tapi salah menurut kenyataan.

**Perbaikan:** method `add_and_play` di Rust yang menambah lagu lalu memindahkan
cursor ke posisinya, dan command `queue_play_now` yang dipakai `handlePlay`.
Posisi dicari lewat `order`, bukan diasumsikan "selalu terakhir", karena dengan
shuffle hidup lagu baru disisipkan acak. Tiga tes regresi mengunci perilaku ini.

Diverifikasi di aplikasi: cursor 0 "Original Me" → klik Let Down → cursor 3
"Let Down"; player bar dan panel `SEDANG DIPUTAR` sama-sama menampilkan
LET DOWN / Radiohead / OK COMPUTER.

Terverifikasi di aplikasi 1100×720: sidebar 268px, panel kanan 336px, main
496 ↔ 832 saat panel dibuka/ditutup, tombol play 52×52 `rgb(255,230,0)` dengan
ikon hitam, seek bar 10 segmen setinggi 4px, dan tidak ada scroll horizontal di
panel mana pun.

## Pencarian di dalam playlist

Playlist 400+ lagu tidak bisa disisir dengan mata. Kotak cari sekarang ada di
baris aksi halaman playlist dan Lagu Disukai.

- **Di klien, bukan SQLite.** Data playlist sudah ada di memori sebagai
  `Track[]`; query per ketikan berarti satu perjalanan IPC untuk setiap huruf.
  Indeks (`src/lib/cari.ts`) dibangun sekali per perubahan daftar, bukan per
  ketikan, jadi mengetik tidak menormalisasi ulang ribuan string.
- **Normalisasi** memakai NFD + buang tanda diakritik + NFC lagi (NFD mengurai
  suku kata Hangul menjadi Jamo, NFC menyatukannya kembali), lalu peta kecil
  untuk huruf yang tidak terurai (`ø`, `ł`, `ß`, `æ`, …).
- **Semua kata harus cocok (AND)** dan boleh lintas kolom, jadi "radio bends"
  menemukan lagu Radiohead di album The Bends. Kolom digabung dengan NUL supaya
  kata tidak bisa terbentuk melintasi batas judul/album.
- **`useDeferredValue`, bukan timer debounce.** Kotak cari tetap responsif saat
  mengetik; daftar menyusul satu render kemudian.
- **Playback eksplisit:** saat filter aktif, tombol play dan klik baris
  membentuk antrean dari hasil filter — persis yang terlihat di tabel. Nomor
  baris juga mengikuti hasil filter.
- Pintasan `/` memfokuskan kotak cari (diabaikan saat sedang mengetik di kolom
  lain), `Esc` mengosongkan dan melepas fokus, ada tombol `×`, dan penghitung
  "N dari M lagu" diumumkan lewat `role="status"`.
- Kotak cari sengaja `type="text"` agar tidak merebut `Ctrl+K` yang sudah
  menjadi pintasan pencarian global.

## Fase 7 (V3) — Mode Kaset (Tape Mode) dan Lyrics Engine — SELESAI

Mengikuti `FEATURES-V3.md`. Fitur Mode Kaset dan Lirik telah selesai diimplementasikan 100%:

| Tahap | Fitur | Deskripsi | Status |
|---|---|---|---|
| K1 | Kerangka Mode Kaset | Mode switcher (Standar/Kaset), container Now Playing retro | Selesai |
| K2 | SVG Kaset & Label Generatif | Visual kaset Endfield, label unik deterministik FNV-1a | Selesai |
| K3 | Animasi Reel & Pita | Rotasi reel GPU sesuai playback, radius pita dinamis | Selesai |
| K4 | Dek Penuh & LCD Player | Dek hardware lengkap, counter waktu, LED VU, tombol chamfer | Selesai |
| I1 | Integrasi LCD + Lirik | Layar LCD kaset menampilkan baris lirik aktif realtime | Selesai |
| L1 | Model Data & Parser LRC | Migrasi SQLite `0008_lyrics.sql`, parser timestamp LRC di Rust | Selesai |
| L2 | Impor Berkas Manual | Dialog native file `.lrc`, drag-and-drop file lirik | Selesai |
| L3 | Tampilan Lirik Sinkron | Sorotan baris kuning Endfield, auto-scroll, seek-by-click, offset ±100ms | Selesai |
| L4 | Tampilan Penuh (Fullscreen) | Layar penuh lirik, scaling font (kecil/sedang/besar), dimmed mode, Esc | Selesai |
| L5 | Integrasi LRCLIB Opt-in | Auto-fetch lirik dari `lrclib.net`: sanitasi metadata, waterfall 3 tahap, skor kandidat, panel CARI LIRIK manual | Selesai |
| L6 | Romanisasi CJK Lokal | Transliterasi offline Rust: Korea Hangul (Revised Romanization), Jepang Kanji+Kana (JMdict + Unihan, Hepburn), Mandarin Pinyin | Selesai |
| L7 | Terjemahan Mesin BYOK | Opsional; dilewati/ditunda sesuai konfirmasi pemilik proyek | Dilewati |

### Perbaikan romanisasi (Tugas 1)

Versi pertama L6 hanya mengubah kana; kanji dan katakana setengah lebar lolos apa
adanya, jadi "romaji" masih mengandung CJK. Perbaikan ini menutup itu:

- **Rentang aksara** kini mencakup Hiragana, Katakana (termasuk U+FF66..U+FF9F),
  Han (Unicode, Extension A, Compatibility, ekstensi astral), dan Hangul
  (suku kata, Jamo, Jamo kompatibilitas). `is_cjk` dipakai sebagai gerbang akhir.
- **Jepang** bertingkat: kata utuh dari JMdict (`ib-romaji`), lalu kana dengan
  tabel Hepburn sendiri, lalu kanji lewat tabel bacaan on/kun Unihan
  (`kanji_bacaan.rs`, 6.345 kanji JIS X 0208). Kanji tunggal + okurigana memilih
  kun'yomi yang cocok; kanji tunggal tanpa okurigana menghindari bentuk kamus
  verba (`光` → hikari, bukan hikaru).
- **Mandarin** memakai crate `pinyin` (nada dipertahankan, sama seperti keluaran
  lama) dan **Korea** tetap algoritmik dengan rangkai Jamo + liaison dasar.
- **Fallback**: baris yang masih menyisakan CJK mengembalikan `None`, bukan
  romaji separuh. Tidak ada perubahan skema database — hasil dihitung saat LRC
  diurai.

Ukuran yang dibayar: `ib-romaji` menambah ~4,8 MiB di biner (kamus ditanam, jadi
tidak ada unduhan saat build/run). `rust-version` naik 1.77 → 1.85 karena crate
itu memakai edition 2024.

### Perbaikan akurasi romanisasi Jepang

Keluaran pertama bisa dibilang "tidak menyesatkan" tapi masih salah di banyak
kata umum. Tiga penyebab yang ditemukan lewat probe per kata:

1. `ib-romaji::romanize_vec` mengembalikan kandidat **urut alfabetis**, bukan urut
   frekuensi — `言葉` → `["ji", "ketoba", "kotoba", "shi"]`, jadi kandidat pertama
   bukan bacaan kata. Sekarang kandidat diskor: ditolak kalau jumlah vokalnya
   kurang dari jumlah kanji, diberi bonus kalau diawali bacaan kanji pertama.
2. Kamus memuat **ungkapan** yang menelan partikel (`今日は` = sapaan,
   `夜が明ける`). Kalau dipakai utuh, partikelnya hilang. Kandidat semacam itu
   ditolak supaya partikel tetap jadi partikel.
3. Kata majemuk yang tidak ada di kamus dibaca on per kanji, dan hasilnya sering
   keliru (`名前` → meizen, `世界` → seikai, `友達` → yuutatsu). Daftar tetap kecil
   (`KATA_TETAP`) menutup kata yang paling sering muncul di lirik; sisanya tetap
   mengandalkan kamus.

Selain itu partikel sekarang dibaca pelafalannya (は → wa, へ → e, を → o), bukan
ejaannya, dan spasi ditambahkan heuristik: okurigana menyambung bacaan kanji,
partikel berdiri sendiri, partikel ujung gelombang kana dipisah (明けるまで →
"akeru made"), dan tanda baca ASCII diikuti spasi (ありがとう、またね →
"arigatou, matane").

Batas yang masih ada dan sengaja dibiarkan (dicatat juga di FEATURES-V3 §4 L6):
kanji majemuk di luar daftar tetap dibaca on per karakter; beberapa kata hanya
punya bacaan kamus yang salah untuk lirik (全員 → "zeiin", 寂しい → "samishii");
baris yang seluruhnya kana masih bisa lengket; を tetap "o" (bukan "wo"). Target
100% identik dengan transkripsi manusia tidak realistis tanpa analisis morfologi
penuh (UniDic/Lindera), dan itu berarti kamus yang harus diunduh saat runtime —
pilihan yang sampai sekarang sengaja tidak diambil.

### Perbaikan resolver LRCLIB (Tugas 2)

Versi pertama L5 mengirim judul video dan nama channel apa adanya ke
`/api/get`. Untuk track yang bukan unggahan `- Topic` itu hampir selalu 404:
judulnya `【MV】Artis - Judul (Official Music Video)` dan channelnya re-uploader,
padahal nama artis asli justru ada di dalam judul. Sekarang:

- **Sanitasi metadata** (`lyrics/lrclib.rs`): kurung berisi kata noise dibuang
  (`official`, `mv`, `lyrics`, `tv size`, `4k`, …), akhiran channel dirapikan
  (`- Topic`, `VEVO`, `Official Channel`), dan judul diurai jadi
  `(artis, judul)` — baik pola `Artis - Judul` maupun `アーティスト「曲名」`.
- **Waterfall tiga tahap**: `/api/get` (pencocokan persis, durasi bulat) →
  `/api/search` dengan `track_name` + `artist_name` untuk tiap pasangan kandidat
  → `q=` bebas termasuk judul saja. Berhenti di tahap pertama yang menghasilkan
  kandidat layak, dengan batas 10 permintaan dan anggaran 12 detik.
- **Skor kandidat**, bukan elemen pertama: synced > plain, kecocokan
  judul/artis, dan durasi sebagai penalti lunak (MV dengan intro 25 detik tetap
  layak, selisih > 60 detik ditolak). Instrumental diabaikan selama ada pilihan
  lain, dan kandidat tanpa teks lirik langsung dibuang.
- **Panel CARI LIRIK** untuk jalur manual: tombol di drawer SYNC TOOLS dan di
  empty state mengisi kolom dengan judul yang sudah dibersihkan, menampilkan
  tabel hasil (judul, artis, durasi, SYNCED/PLAIN), dan satu klik menerapkan
  lirik pilihan ke `videoId` itu. Offset kini punya tombol ±1s di samping ±100ms
  karena MV sering punya intro panjang.
- **Tanpa migrasi**: hasil tetap disimpan di tabel `lyrics` yang sudah keyed
  `video_id`, jadi cache per lagu (§5) otomatis berlaku untuk pilihan manual.

Jalur otomatis tetap digerbangi setting `lirik.lrclib`; pencarian manual tidak,
karena dipicu klik user dan user sendiri yang mengirim kata kuncinya.

### Tombol menuju KasetLyric

Tombol `UNDUH LRC ROMAJI` di drawer SYNC TOOLS — dan di keadaan kosong saat ada
lagu yang diputar — membuka <https://arimakaori.github.io/kasetlyric/> di browser
sistem lewat `plugin:opener|open_url`; di browser murni jatuh ke `window.open`
dengan `noopener,noreferrer`. Tidak ada judul, artis, atau isi lirik yang dikirim.

Residual: heuristik sanitasi bisa salah pada judul yang memang memakai tanda
kurung sebagai bagian nama lagu (`Song (feat. X)` dipertahankan, tapi varian
lain bisa terpotong), dan pencarian manual bergantung pada kata kunci yang
diketik user.

---

## Fase 1 Desktop Polish (3/3 Item) — SELESAI

Seluruh 3 item polish desktop telah selesai diimplementasikan dan terpasang:

1. **Tray icon + menu dasar** (`tray.rs`) — terpasang pada icon tray `"main"` dengan menu: `Buka Kaset`, `Putar / Jeda`, `Berikutnya`, `Sebelumnya`, `Keluar`. Klik kiri ikon tray memunculkan dan memfokuskan jendela.
2. **Media key global** (`media_keys.rs`) — terpasang lewat plugin `tauri-plugin-global-shortcut` (`MediaPlayPause`, `MediaTrackNext`, `MediaTrackPrevious`, `#[cfg(desktop)]`).
3. **Export/import JSON library** (`export.rs` & `Settings.tsx`) — command `export_library` dan `import_library` non-destruktif + UI tombol di halaman Pengaturan.

Dengan selesainya 3 item ini, Fase 1 Desktop MVP berstatus **35/35 (100% selesai)**.

## Catatan teknis yang perlu diingat

- **`tracks` untuk lagu yang dipulihkan** — antrean tersimpan merujuk `video_id`; kalau barisnya hilang dari `tracks`, pemulihan gagal diam-diam dan antrean mulai kosong. Sudah ditangani sebagai warning, belum diuji dengan sengaja menghapus baris.
- **CSP masih mengizinkan `https://*.ytimg.com`** di `img-src`. Cover sekarang selalu lewat Rust, jadi ini sisa yang bisa dihapus setelah dipastikan tidak ada jalur lain yang memakainya.
- **Ikon sudah SVG, bukan glyph** — set ikon garis 1.5px di `src/components/icons.tsx` (langkah 8). Tidak ada lagi glyph teks di JSX, jadi ukuran tombol tidak berubah saat state berubah dan warna ikon mengikuti `currentColor` di kedua tema.

## Yang sudah diputuskan (jangan ditanyakan lagi)

- Extractor: **yt-dlp eksternal**, bukan crate Rust. `rusty_ytdl` diuji dan sudah rusak (semua format `url_len=0`).
- Engine audio: **`<audio>` webview**, bukan `rodio`.
- Timezone: **ikut perangkat**, database tetap UTC.
- Import: **lewat file** dari layanan pihak ketiga (CSV/JSON), bukan API langsung.
- Desain: **Endfield menggantikan** estetika sebelumnya.
- Lisensi MIT; repo publik; commit author wajib `Greeezzz <ychel4508@gmail.com>`.

## Blocker / catatan yang perlu diingat

- `AGENTS.md` **tidak bisa ditulis agent** (file instruksi dilindungi). Patch tambahannya ada di `REVIEW-V2.md` §7 untuk ditempel manual.
- `yt-dlp` tidak dibundel (aturan `AGENTS.md`). Dev lokal menaruhnya di `.tools/` (di-gitignore) dan set `KASET_YTDLP_PATH`; untuk pengguna akhir diunduh otomatis ke folder data aplikasi.
- Jebakan build Windows dan cara verifikasi audio lewat CDP ada di `SETUP.md` §8–9. Yang paling sering kena: build gagal dengan `Access is denied` kalau `kaset.exe` masih berjalan.
- Dua aturan di `FEATURES-V2.md` sudah dikoreksi sebelum dikerjakan: timezone, dan ambang delta seek (lihat `REVIEW-V2.md` §2–3).

---

## Audit Android (Desember 2026)

Aplikasi Android terpasang dan UI tampil, tapi tidak ada fungsi yang merespons —
gejalanya sama dengan mode mock Phase 0. Audit lima titik kritis Tauri v2
dilakukan dengan **membongkar APK hasil CI** (run `46229978442`), bukan menebak.

### Yang diperiksa dan hasilnya

| Titik | Temuan |
|---|---|
| **Capabilities/ACL** | `capabilities/default.json` tidak membatasi `platforms`, jadi berlaku di Android. String `core:event:default` ditemukan ter-embed di `libkaset_lib.so` → ACL benar-benar termuat di build Android. |
| **DB & path** | `lib.rs` memakai `app.path().app_data_dir()` → `paths::set_data_dir()`. Tidak ada `dirs::` / `current_dir()`. `std::env::var` hanya di `ytdlp.rs` yang sudah di-gate `cfg(not(android))`. Kalau init DB gagal, `setup()` mengembalikan `Err` dan UI **tidak akan tampil** — karena UI tampil, init sukses. |
| **Manifest** | Di-parse langsung dari AXML biner APK: `INTERNET`, `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_MEDIA_PLAYBACK`, `WAKE_LOCK` semuanya ada; `usesCleartextTraffic=true`; MainActivity exported. **Bersih, tidak diubah.** |
| **TLS/reqwest** | `reqwest 0.13.5` + `features = ["rustls", "stream"]`. Di 0.13 fitur `webpki-roots`/`rustls-tls` **sudah tidak ada**; `rustls` menarik `rustls-platform-verifier`, dan `rustls-platform-verifier-android` ada di `Cargo.lock` (trust store Android via JNI). **Bersih, tidak diubah.** |
| **Overlay/touch** | `.dlg-overlay`, `.aksi-menu`, `.fs-layar` semuanya dirender bersyarat (`{pickTarget && ...}`, `{fullscreenOpen && ...}`), jadi tidak ada lapisan transparan permanen. `TacticalWalkmanSheet` `return null` saat tertutup. **Bersih.** |

### Penyebab yang diperbaiki

**1. Deteksi Tauri beku (penyebab utama dugaan).**
`src/lib/tauri.ts` dulu menghitung `const hasTauri` **sekali** saat modul
dievaluasi, lalu mengekspornya sebagai konstanta `runningInTauri` yang dipakai
**37 tempat di 10 file**. Kalau pada detik itu `__TAURI_INTERNALS__` belum
terpasang (urutan injeksi WebView Android bisa berbeda dari desktop), aplikasi
terkunci di mock selamanya — tanpa retry, tanpa error, tanpa log. Ditambah
top-level `await import(...)` yang membuat seluruh module graph menunggu chunk.

Sekarang: `adaTauri()` dievaluasi **setiap panggilan**, `invoke` memuat chunk
`@tauri-apps/api/core` secara lazy saat pertama dibutuhkan, dan **tidak ada
top-level await** sama sekali. Dijaga 6 tes regresi di
`src/lib/tauriBridge.test.ts` yang membuktikan nilainya bisa berubah dari false
ke true tanpa memuat ulang modul.

**2. Autoplay `<audio>` ditolak setelah resolve lambat.**
Chromium hanya mengizinkan `play()` tanpa gesture bila elemen sudah pernah
diputar di bawah aktivasi pengguna. Di Kaset, tap memicu `resolve_stream` di
Rust yang makan 2,5-5 detik, dan `play()` baru dipanggil setelahnya — aktivasi
sudah kedaluwarsa, `play()` ditolak `NotAllowedError`, lagu tidak berbunyi.
Ditambah `audioEngine.unlock()`: memutar WAV senyap 44-byte **sinkron di dalam
handler tap**, sehingga elemen dianggap sudah diaktifkan pengguna. Dipanggil di
`togglePlay`, `handlePlay`, dan `playTrackList`.

**3. Panel debug untuk diagnosis tanpa ADB.**
`src/components/DebugPanel.tsx` — tombol melayang 40x40 di pojok, hanya mode
dev (`import.meta.env.DEV`, dibuang bundler saat produksi). Menampilkan
`runningInTauri`, keberadaan `__TAURI_INTERNALS__`, metadata, user agent, dan
12 error terakhir dari `console.error` / `unhandledrejection` / `window.onerror`
/ `invoke` gagal. Cukup di-screenshot untuk dilaporkan.

### 4. Playback Android: proxy audio lokal (`audio_proxy.rs`)

Setelah katalog & resolver hidup, tap Play masih gagal dengan pesan "URL audio
tidak bisa diputar (mungkin kedaluwarsa)" (MediaError kode 4) — padahal URL-nya
masih segar. Penyebabnya: WebView Android mengambil URL googlevideo dengan
User-Agent-nya sendiri, sedangkan googlevideo mengikat URL ke kombinasi
(IP + User-Agent) yang dipakai saat resolve. Request ditolak server, bukan
kadaluwarsa.

Solusi: server TCP kecil di `127.0.0.1:<port acak>` yang mengalirkan byte dari
googlevideo ke WebView. Rust yang request upstream dengan UA yang sama persis
seperti saat resolve (dibawa lewat field baru `ResolvedStream.user_agent`).

- Hanya `/stream/<id>` untuk id terdaftar yang dilayani; path lain 404. Tidak ada
  jalur meneruskan URL dari pemanggil, jadi bukan open proxy. Id divalidasi
  (hex/alnum/-, tanpa `.`, `/`, `?`, `#`).
- Registry dibatasi 32 entri terbaru (evict yang tertua), cukup untuk antrean +
  prefetch tanpa tumbuh tak terbatas.
- Mendukung `OPTIONS` (preflight CORS dengan `Access-Control-Allow-Headers:
  Range`), `HEAD`, dan `GET` dengan penerusan `Range` → status 206 +
  `Content-Range` diteruskan apa adanya supaya seek tetap jalan.
- Body dialirkan chunk demi chunk (`Connection: close`), tidak dibuffer ke RAM.
- Kegagalan upstream (HTTP ≥ 400 / error jaringan) dicatat ke
  `last_resolver_error` lewat sink `Arc` yang dibagi dengan `AppState`, jadi
  terlihat di panel DBG.
- Digate `#[cfg(target_os = "android")]` di `resolve_stream` dan `lib.rs` setup;
  modulnya sendiri dikompilasi di semua platform supaya `cargo check` desktop
  ikut memeriksa tipenya. Gagal bind tidak fatal: URL asli tetap dikembalikan.
- CSP `tauri.android.conf.json` ditambah `http://127.0.0.1:*` dan
  `http://localhost:*` di `media-src` + `connect-src` — tanpa ini WebView
  memblokir elemen `<audio>` yang menunjuk proxy.
- Fitur `net` diaktifkan pada tokio (satu-satunya perubahan dependensi; tidak ada
  crate baru).

Handler `error` di `audio.ts` sekarang menulis `console.error` terstruktur
(code, message, src terpotong 120 char — URL mengandung token sesi, mime,
networkState, readyState) sehingga kegagalan pemutaran tertangkap panel DBG
alih-alih diam.

8 tes unit baru di `audio_proxy.rs` (parse request line, header case-insensitive,
evict registry, id dobel, `ekstrak_id` menolak traversal, bind+daftar URL lokal,
404 untuk path tak dikenal).

### 5. Perbaikan lanjutan playback Android (temuan dari tes di HP)

Setelah proxy jalan, `<audio>` masih gagal dengan `code: 4`. Tiga penyebab
ditemukan dan diperbaiki:

**a. CSP memblokir `data:` di `media-src`.** `unlock()` memutar WAV senyap lewat
data URI untuk membuka autoplay; `media-src` tidak memuat `data:`, sehingga
request itu ditolak WebView dan pesan error-nya berakhiran "check" (pesan CSP,
bukan pesan media). `tauri.conf.json` juga belum punya `http://127.0.0.1:*`,
jadi proxy tidak akan pernah bisa dipakai — hanya `tauri.android.conf.json` yang
sudah. Kedua file sekarang memakai CSP yang sama: `media-src` memuat `data:`,
`blob:`, `http://127.0.0.1:*`, `http://localhost:*`, `https:`; `connect-src`
memuat origin lokal yang sama.

**b. Codec: WebView Android menolak `audio/webm; codecs="opus"`.** Byte sudah
terkirim utuh (proxy 200), tapi dekoder WebView tidak mendukung container itu di
Android 15. `pilih_audio` sekarang, khusus Android, menyaring hanya `audio/mp4`
(AAC/itag 140) bila tersedia — filter dilakukan SEBELUM pemilihan kualitas supaya
`Quality::Low` pun tidak jatuh ke opus. Kalau response tidak punya mp4 sama
sekali, resolver tetap jalan dengan container yang ada dan mencatat peringatan.

**c. Tidak ada cara membedakan "diblokir WebView" dari "ditolak YouTube".**
Ditambah `StatusProxy` (`audio_proxy.rs`): mencatat request terakhir yang MASUK
(`#1 GET /stream/…`), hasil upstream terakhir (`upstream 200 (audio/mp4, len=…)`
atau `upstream 403: …`), dan jumlah request. Diekspos lewat command
`proxy_status` dan ditampilkan di panel DBG sebagai baris `PROXY:`.

Kalau `PROXY:` menampilkan "belum dihubungi" padahal lagu sudah ditekan, berarti
WebView tidak pernah sampai ke proxy — pemblokirannya di CSP/mixed-content.
Kalau menampilkan `upstream 403`, berarti YouTube yang menolak.

Panel DBG juga diperbaiki: baris `PROXY:` dan `ERR:` di bawah `RESOLVER:`, nilai
disaring ulang otomatis setiap ada error `<audio>` (event `kaset:audio-error`,
bukan hanya saat panel dibuka), dan CSS panel memakai
`white-space: pre-wrap` + `word-break: break-all` + `overflow-wrap: anywhere`
supaya log panjang dan tombol header tidak terpotong di tepi kanan HP.

**Manifest Android diverifikasi bersih**: `android:usesCleartextTraffic="true"`
sudah terpasang di APK hasil CI (diparse langsung dari AXML biner), jadi cleartext
ke `127.0.0.1` diizinkan. Tidak ada perubahan manifest.

### Belum selesai / belum terverifikasi

- **Audio di perangkat nyata** belum diuji ulang setelah perbaikan unlock, proxy,
  CSP, dan prioritas mp4. Yang bisa dipastikan dari mesin ini: lolos `cargo check`, clippy, dan
  tes unit. Keberhasilan pemutaran sungguhan baru terbukti setelah APK baru
  dipasang di HP.
- **Login Google di Android tidak berfungsi dan sengaja ditunda.** Penyebabnya
  pasti: `supabase.ts` hardcode `redirectTo: "http://localhost:3000"`,
  sedangkan server loopback penangkap callback (`auth_server.rs`) hanya
  dikompilasi untuk desktop (`#[cfg(desktop)]` di `lib.rs`), dan command
  `start_oauth_server` isinya juga `#[cfg(desktop)]` sehingga no-op di Android.
  Diperlukan custom URL scheme atau deep link, bukan loopback.
- `cargo check --target aarch64-linux-android` belum dijalankan lokal: NDK tidak
  terpasang di mesin ini. Verifikasi Android bergantung pada CI.
- Fase 2 item tersisa: plugin Kotlin ExoPlayer/Media3 + foreground service,
  MediaSession native, audio focus, signing keystore.


## Redesain Industrial HUD ?" Fase 1 Fondasi (SELESAI)

Sumber visual: 
edesignKaset/kaset_7_screen_industrial_hud_redesign.html (7 layar).
Prototipe hanya referensi; token, font, dan primitif tetap memakai sistem repo.

Yang dikerjakan:

1. **Token** (src/styles/tokens.css): --seg-fill, --seg-empty, --lcd-bg,
   --lcd-ink, --lcd-accent untuk kedua tema. Di tema terang isi segmen memakai
   tinta, bukan kuning (kontras).
2. **Font** (src/main.tsx): tambah IBM Plex Mono 600/700 dari paket
   `@fontsource` yang sudah terpasang. Tanpa dependensi baru, tetap offline.
3. **Primitif** (src/styles/global.css): `chamfer-wrap`/`chamfer-inner`/
   `chamfer-sm`, `bracketed-mini`, `grid-bg`, `sys-head`, `badge-synced`,
   `ind-toggle`, `scan-line`, `k-btn-xs`, `icon-btn`, scrollbar 6px.
4. **Cangkang**: sidebar (navigasi bernomor, aksi mono, baris library berkelas),
   panel kanan (kepala sistem, kartu sedang diputar), antrean (tombol alat 36px,
   baris `q-row`), playerbar (cover bracket, tombol putar chamfer, ikon
   `icon-btn`), toast strip.

Penyimpangan dari prototipe beserta alasan:

- Tanpa titlebar 34px: jendela memakai dekorasi native. Quick-jump 7 layar dan
  tombol jendela tiruan tidak diimplementasikan.
- Lebar kolom tetap 268/336/88 (bukan 236/310/78) supaya target sentuh 44px dan
  layout yang sudah diuji tidak berubah.
- Kepala sidebar tidak menulis `01 / LIBRARY` karena tombol navigasi di bawahnya
  sudah memakai nomor 01-03.
- Chamfer tidak dipakai pada baris daftar (playlist/antrean): `clip-path` per
  baris memaksa raster ulang saat scroll (DESIGN-ENDFIELD §9).

Verifikasi fase 1: `tsc --noEmit` bersih, `vitest` 44/44 lulus, `eslint`
0 error (2 warning lama), `prettier --check` bersih pada berkas yang disentuh,
`vite build` sukses. `cargo test` tidak dijalankan ulang (tidak ada kode Rust
yang berubah); kegagalan lama `versi_skema_terakhir_tercatat` masih ada.

---

## Redesain Industrial HUD — Fase 2 Layar (CARI + STATISTIK)

Lanjutan Fase 1 di branch yang sama (`feat/redesain-industrial-hud`). Hanya
tampilan; tidak ada logika, IPC, atau query yang berubah.

Yang dikerjakan:

1. **Primitif layar** (`src/styles/global.css`): `.page-head` (nomor mono,
   judul display 26px, garis, meta), `.hud-section` + `.sys-head`,
   `.kpi-grid`/`.kpi-cell`/`.kpi-label`/`.kpi-value`, `.bar-24*` (grafik 24
   kolom), `.streak-grid`/`.streak-cell`, `.stat-row`/`.stat-bar`,
   `.seg-tabs`/`.seg-tab`, `.search-row`, `.search-standby`, `.chip-row`,
   `.link-quiet`, `.suggest-panel`/`.suggest-item`/`.suggest-text`.
2. **CARI** (`Search.tsx`): form pakai `.search-row`; banner STANDBY
   menggantikan `EmptyState` kosong; kepala hasil `HASIL PENCARIAN` + jumlah
   item; riwayat memakai `.chip-row` dan tombol `.link-quiet`.
3. **Panel saran** (`SuggestionPanel.tsx`): seluruh inline style pindah ke
   kelas; tombol hapus riwayat memakai `.icon-btn` 24px.
4. **STATISTIK** (`Stats.tsx`): tab rentang `.seg-tab` (`aria-pressed`), KPI
   `.kpi-grid`, matriks aktivitas 14 hari, grafik jam `.bar-24`, daftar teratas
   `.stat-row` + bar bersegmen yang diskalakan per daftar.

Keputusan teknis:

- `per_hari` dari Rust hanya memuat hari yang ADA aktivitasnya (`BTreeMap`),
  jadi `slice(-14)` akan menampilkan 14 hari aktif terakhir, bukan 14 hari
  kalender terakhir. Matriks dibangun ulang di frontend: 14 tanggal lokal
  terakhir, lalu diisi dari peta. Hari kosong tampil sebagai kotak redup, dan
  hari ini diberi garis tegas.
- Bar peringkat diskalakan terhadap nilai tertinggi di daftarnya sendiri, bukan
  skala global — dua daftar dengan satuan berbeda tidak bisa dibandingkan.
- `.search-row` sengaja tanpa chamfer: `clip-path` pada pembungkus akan
  memotong panel saran yang keluar dari batas input.

Verifikasi fase 2: `tsc --noEmit` bersih, `vitest` 44/44 lulus, `eslint`
0 error pada berkas yang disentuh, `prettier --check` bersih, `vite build`
sukses.

---

## Redesain Industrial HUD — Fase 3 Layar (PLAYLIST + PENGATURAN)

Lanjutan Fase 2 di branch yang sama. Hanya tampilan; logika playlist, sort,
rename, hapus, ekspor/impor, dan sinkron tidak berubah.

Yang dikerjakan:

1. **Primitif layar** (`src/styles/global.css`): `.plp-*` (hero, cover, judul,
   aksi, tombol, kotak cari, sort), `.pt-*` (kepala tabel, baris, sel, tombol
   aksi), `.settings-grid`, `.set-card(-head/-title)`, `.set-row`,
   `.set-label`, `.set-hint`, `.set-control`, `.tele-grid`/`.tele-cell`/
   `.tele-label`/`.tele-value`, `.theme-grid`/`.theme-card`/`.theme-mini*`.
2. **PLAYLIST** (`PlaylistPage.tsx`, `PlaylistTable.tsx`): seluruh inline style
   pindah ke kelas; tombol putar utama jadi `.plp-play` (chamfer 52px, versi
   nonaktif kembali jadi kotak bergaris); baris tabel jadi `.pt-row` dengan
   penanda hover/aktif lewat inset `box-shadow` 3px (bukan `border-left`) supaya
   kolom tidak bergeser 3px dibanding kepala tabel; tombol hati & menu jadi
   `.pt-act-btn` 36px (sebelumnya 44px, yang memaksa baris 56px naik).
3. **PENGATURAN** (`Settings.tsx`): disusun ulang jadi grid kartu ber-chamfer
   mengikuti prototipe — `01 TAMPILAN & TEMA`, `02 LIRIK`, `03 STATISTIK`,
   `04 CADANGAN & DIAGNOSTIK`, `05 AKUN & SINKRON` (lebar penuh). Tema memakai
   kartu pratinjau (bukan tombol radio teks), semua saklar memakai
   `role="switch"` + `aria-checked`, status sistem jadi grid `.tele-cell`.
4. **Toggle grid latar** (`src/lib/grid.ts` baru, `main.tsx`): preferensi
   `kaset.grid` di localStorage, kelas `no-grid` di `<body>`, diterapkan sebelum
   render pertama seperti tema.

Keputusan teknis:

- **Grid latar** dimatikan lewat kelas di `<body>`, bukan state React, supaya
  satu saklar mengatur seluruh permukaan (termasuk `.grid-bg` yang mungkin
  dipakai nanti) tanpa prop-drilling.
- **Kartu tema** memakai warna tetap di CSS untuk pratinjau: kartu "Terminal
  Kertas" harus tetap terlihat terang saat tema gelap aktif, dan sebaliknya.
  Ini satu-satunya tempat warna hardcoded di luar token, dan hanya untuk
  pratinjau.
- **Baris tabel** memakai inset `box-shadow`, bukan `border-left`, supaya
  lebar kolom identik dengan kepala tabel dan tidak ada pergeseran 3px.
- **Kartu AKUN & SINKRON dipindah ke bawah** (dari paling atas): setelan lokal
  lebih sering dibuka daripada sinkronisasi opsional.
- `dataLokal` dan hint diagnostik dipindah ke dalam kartu 04 sebagai teks
  bantuan, bukan baris `dl` terpisah.

Verifikasi fase 3: `tsc --noEmit` bersih, `vitest` 44/44 lulus, `eslint`
0 error (2 warning lama), `prettier --check` bersih, `vite build` sukses.

---

## Redesain Industrial HUD — Fase 4a Dialog

Masih di branch yang sama. Hanya tampilan; alur impor, pencocokan, racikan
playlist, dan penyimpanan tidak berubah.

Yang dikerjakan:

1. **Primitif dialog** (`src/styles/global.css`): `.dlg-overlay`, `.dlg-shadow`
   (varian `.is-kecil` 420px, `.is-lebar` 720px), `.dlg` (kolom flex),
   `.dlg-head`/`.dlg-title`/`.dlg-line`/`.dlg-sub`, `.dlg-body` (satu-satunya
   area yang menggulir), `.dlg-foot`/`.dlg-foot-field`, `.dlg-list`/`.dlg-item`,
   `.dlg-field`/`.dlg-label`/`.dlg-input`/`.dlg-count`, `.dlg-opsi*`,
   `.dlg-preview`, `.dlg-alert`, `.dlg-progress*`, `.dlg-stats`, `.dlg-sep`.
2. **Menu aksi** (`AksiMenu.tsx`): `.aksi-menu` + `.aksi-item`. Inline
   `onMouseEnter`/`onMouseLeave` yang menulis `style.background` langsung
   dihapus; hover sekarang murni CSS, termasuk garis kiri kuning 2px yang
   selalu ada (transparan saat diam) supaya label tidak bergeser.
3. **Empty state** (`EmptyState.tsx`): `.empty`, `.empty-kode`, `.empty-title`,
   `.empty-hint`. Judul memakai font display kapital; bingkai tetap garis putus
   dengan kurung sudut.
4. **Dialog playlist** (`PlaylistPicker.tsx`, `PlaylistDetailDialog.tsx`):
   struktur overlay → bayangan → chamfer → isi. Kepala memakai `.dlg-title` +
   garis + tombol tutup `.icon-btn` 36px (sebelumnya 32px tanpa hover).
   Pratinjau cover, opsi cover, penghitung karakter, dan pesan galat pindah ke
   kelas.
5. **Impor** (`ImportDialog.tsx`): empat tahap (pilih → cocok → review → hasil)
   memakai `.dlg-stack`; bilah kemajuan jadi `.dlg-progress`; saringan
   `SEMUA / PERLU DIPERIKSA / TIDAK KETEMU` memakai `.seg-tab` yang sudah ada;
   daftar hasil jadi `.impor-list`/`.impor-row` dengan skor berkode warna.
   Tombol tutup `✕` teks diganti ikon yang sama dengan dialog lain.
6. **Racikan playlist** (`MixPlaylistDialog.tsx`): `.mix-item` (aktif =
   `accent-dim` + garis kuning), `.mix-mode` dengan `aria-pressed`,
   `.mix-foot`. Latar `var(--muted)` yang tidak ada di token diganti.

Keputusan teknis:

- **Bayangan memakai `drop-shadow`, bukan `box-shadow`.** Dialog dipotong
  `clip-path` chamfer; `box-shadow` akan ikut terpotong. `drop-shadow`
  mengikuti siluet hasil potongan sehingga bayangan tetap utuh di sudut miring.
- **Hanya `.dlg-body` yang menggulir**, kepala dan kaki tetap terlihat. Ini yang
  membuat dialog impor setinggi 720px masih bisa dipakai di jendela pendek.
- `.k-btn:disabled` ditambahkan (opacity 0.45 + `not-allowed`). Sebelumnya
  tombol nonaktif tidak punya penanda visual selain warnanya.
- Teks `imporFilter` ditambahkan ke `strings.ts` untuk `aria-label` grup
  saringan; sebelumnya tidak ada label sama sekali.

Verifikasi fase 4a: `tsc --noEmit` bersih, `vitest` 44/44 lulus, `eslint`
0 error (2 warning lama), `prettier --check` bersih untuk semua berkas yang
disentuh, `vite build` sukses.

---

## Redesain Industrial HUD — Fase 4b Lirik

Masih branch yang sama. Hanya tampilan; logika sinkronisasi, offset, LRCLIB,
terjemahan, dan impor tidak berubah.

Yang dikerjakan:

1. **Panel lirik** (`LyricsView.tsx`): `.lirik-panel` (varian `.is-drop` saat
   seret berkas, `.is-kosong` saat belum ada lirik), `.lirik-isi`, kepala
   `.lirik-head` + `.lirik-judul` + `.lirik-badge` (`.is-sync`, `.is-offset`).
2. **Alat lirik**: `.lirik-tombol` 32px (lebih kecil dari 36px karena lima-enam
   tombol berderet), `.lirik-tombol.is-aktif` untuk ROMAJI/TERJEMAH/SYNC TOOLS
   yang menyala, menu luapan `.lirik-menu` + `.lirik-menu-item.is-bahaya`.
3. **Laci SYNC TOOLS**: `.lirik-alat-baris`, `.lirik-alat-grup`, tombol offset
   `.lirik-offset` yang bisa diklik untuk reset.
4. **Area lirik**: `.lirik-scroll` dengan masker gradasi atas-bawah (kelas lama
   `lyrics-scroll-mask` dipakai di JSX tapi tidak pernah ada di CSS — kini
   benar-benar ada), `data-sync="synced"` untuk meredupkan baris non-aktif.
   Baris `.lirik-baris` (aktif = garis kiri kuning + latar `panel-2` + padding
   kiri 20px), `.lirik-ts`, `.lirik-teks`, `.lirik-romaji`, `.lirik-terjemahan`.
5. **Panel LRCLIB**: `.lrclib-panel`, `.lrclib-cari`, `.lrclib-tabel` dengan
   kepala bergrid `.lrclib-kepala` dan baris `.lrclib-baris`; status
   SYNCED/PLAIN jadi lencana `.lrclib-status.is-sync`.
6. **Layar penuh lirik** (`FullscreenLyrics.tsx`): `.fs-layar` (varian
   `.is-redup`), `.fs-ambient` (cover blur 80px), `.fs-grid-layar`, `.fs-atas`,
   `.fs-info`/`.fs-cover`/`.fs-judul`/`.fs-artis`, `.fs-kontrol`/`.fs-tombol`,
   pemilih ukuran `.fs-ukuran` + `.fs-ukuran-btn[aria-pressed]`, isi `.fs-isi`
   (masker, `data-sync`), `.fs-daftar` dengan jarak antar baris dari
   `--fs-gap`, `.fs-baris`/`.fs-kolom`/`.fs-teks`/`.fs-romaji`/`.fs-terjemahan`,
   `.fs-kembali`, dan kaki `.fs-bawah`/`.fs-transport`/`.fs-transport-baris`.

Keputusan teknis:

- **Ukuran huruf lewat CSS variable, bukan inline per baris.** `--fs-main`,
  `--fs-romaji`, dan `--fs-gap` dipasang sekali di `.fs-isi`/`.fs-daftar`;
  setiap baris hanya membaca var. Sebelumnya setiap baris lirik membawa
  `fontSize` inline sendiri — untuk lirik ratusan baris itu ratusan style
  objek yang dihitung ulang setiap render.
- **Baris lirik layar penuh kini bisa diakses keyboard.** Sebelumnya hanya
  `role="button"` + `tabIndex` tanpa penanganan `Enter`/`Spasi`, jadi fokus
  bisa masuk tapi tidak bisa dipakai. Sekarang seek lewat keyboard sama dengan
  klik, dan `aria-current` menandai baris aktif.
- **Mode redup selalu gelap.** `.fs-layar.is-redup` memakai warna tetap, tidak
  mengikuti tema, karena tujuannya menurunkan cahaya ruangan.
- **Grid latar layar penuh ikut saklar.** `body.no-grid` sekarang juga
  mematikan `.fs-grid-layar`, supaya preferensi grid berlaku konsisten.
- `.k-btn:disabled` (dari fase 4a) otomatis menutup tombol transport yang tidak
  tersedia; sebelumnya hanya `disabled` tanpa penanda visual.
- `src/lib/mixPlaylist.ts` dirapikan Prettier (hanya pemenggalan parameter,
  tanpa perubahan perilaku) supaya `prettier --check src` bersih.

Verifikasi fase 4b: `tsc --noEmit` bersih, `vitest` 44/44 lulus, `eslint` 0
error untuk berkas lirik, `prettier --check src` bersih, `vite build` sukses,
dev server status 200.

---

## Redesain Industrial HUD — Fase 4c Mode Kaset

Masih branch yang sama, fase terakhir dari redesign. Hanya tampilan; animasi
reel, progres pita, marquee LCD, dan saklar label tidak berubah.

Yang dikerjakan (`KasetMode.tsx` 578 → 396 baris):

1. **Panel terminal**: `.kaset-panel` (panggung penuh) → `.kaset-box`
   ber-chamfer kuat, lalu `.hazard` sebagai bibir atas. Panel lama memakai
   `box-shadow` kotak lurus tanpa chamfer.
2. **Kepala**: `.kaset-kepala` + `.kaset-kepala-judul` + garis `sys-head-line`
   + `.kaset-kepala-status` (`[HEAD ENGAGED]` / `[SLOT ENGAGED]`). Tombol
   tilt/slot jadi `k-btn k-btn-quiet .kaset-tombol-kecil` dengan `aria-pressed`
   — sebelumnya hanya teks `⇅ TILT [STANDBY]` tanpa status aksesibel.
3. **Grid dua kolom** `.kaset-grid` (1.08fr / 0.92fr) menggantikan
   `.kaset-layout` (420px / 1fr). Slot pita `.kaset-slot` pindah ke sisi kaset,
   bukan lagi menempel di atas LCD — sebelumnya strip slot berada di kolom
   kanan, jadi terlihat seperti bagian dari dek, bukan tempat kaset duduk.
4. **LCD**: `.kaset-lcd-kepala`, `.kaset-lcd-nyala` (LED kecil, menyala saat
   memutar), `.kaset-lcd-jendela`, `.kaset-lcd-lirik` / `-judul` / `-artis`,
   dan `.kaset-lcd-vu` (24 kolom). Padding, jarak, dan tinggi minimum pindah
   dari inline ke kelas.
5. **Counter**: `.kaset-counter` + `-nilai` / `-label` / `-durasi`.
6. **VU 20 kolom**: `.kaset-vu`, `.kaset-vu-kepala`, `.kaset-vu-bar`,
   `.kaset-vu-seg` (+`.is-puncak`). Redup saat diam sekarang lewat
   `.is-aktif` di induk, bukan `opacity` inline per batang.
7. **Telemetri**: `.kaset-led-baris` + `.kaset-led-item` untuk status
   pemutaran dan indikator shuffle. LED shuffle ikut berdenyut
   (`kaset-led-aktif`) saat aktif, sama seperti LED status.
8. **Saklar label**: `.kaset-saklar` + `.kaset-saklar-btn[aria-pressed]`.
   Ukuran 32px → 28px supaya satu baris dengan label, dan hover-nya kini ada.

Keputusan teknis:

- **Tidak ada sel telemetri baru.** Prototipe menampilkan POSISI / OFFSET /
  SOURCE; `KasetMode` tidak menerima offset maupun sumber lirik, jadi sel itu
  akan jadi angka palsu. Yang ada tetap: status, posisi/durasi (counter), dan
  indikator sinkron lirik di kepala VU.
- **Chamfer hanya di panel terluar.** Kaset SVG dan baris VU tidak dipotong:
  `clip-path` di banyak elemen kecil memaksa raster ulang tiap frame animasi.
- **Responsif 600px**: `.kaset-grid` jadi satu kolom, kepala boleh membungkus,
  kaset tetap `max-width: 420px` di kolom penuh.
- `.kaset-layout` dihapus karena tidak dipakai lagi; `.kaset-tombol*` dan
  `.kaset-dek-kontrol` memang sudah tidak dipakai sebelum fase ini dan
  dibiarkan apa adanya (di luar lingkup).

Verifikasi fase 4c: `tsc --noEmit` bersih, `vitest` 44/44 lulus, `eslint` 0
error, `prettier --check` bersih, `vite build` sukses (CSS 71,2 kB), dev server
status 200. Build Tauri rilis dari commit 4b juga sudah jadi:
`src-tauri/target/release/kaset.exe`, `bundle/msi/Kaset_0.0.0_x64_en-US.msi`,
`bundle/nsis/Kaset_0.0.0_x64-setup.exe`.

---

## Perbaikan setelah redesain

1. **Nama playlist baru ditanya dua kali.** Tombol `+ BARU` di sidebar dulu
   membuka form nama kecil; nama yang diketik di sana tidak pernah dipakai
   karena `handleCreatePlaylist` membuat playlist dengan nama sementara lalu
   dialog Nama & Detail menanyakannya lagi. Form sidebar dihapus: `+ BARU`
   sekarang langsung membuat playlist kosong dan membuka dialog, jadi nama
   diketik sekali di tempat yang punya pratinjau cover.
2. **Batal di dialog membuang playlist kosongnya.** Selama dialog belum
   disimpan, `onClose` menghapus playlist sementara itu (lewat
   `handleDeletePlaylist` yang sama, jadi pemilihan tab dan sumber pemutaran
   ikut dibersihkan). Penanda `detailTersimpanRef` membedakan "ditutup setelah
   simpan" dari "dibatalkan", karena keduanya memanggil `onClose` yang sama.
3. **Tombol `UNDUH LRC ROMAJI` seragam.** Dulu 28px inline, sementara
   `IMPOR .LRC` dan `CARI LIRIK` memakai `.lirik-tombol` 32px. Sekarang ketiganya
   memakai kelas yang sama; test `TombolKasetLyric` diperbarui agar memeriksa
   kelas, bukan angka inline.
4. **Keadaan kosong lirik diberi keterangan.** Jalur unduh `.lrc` romaji
   dipindah ke kotak bergaris putus dengan kalimat penjelas, bukan tombol
   kuning kedua yang bersaing dengan `IMPOR .LRC`.

Verifikasi: `tsc` bersih, `vitest` 44/44, `eslint` 0 error (1 warning lama),
`prettier --check src` bersih, `vite build` sukses.

---

## Tombol bentuk teks lirik: AKSARA / LATIN

Tombol `ROMAJI` diganti `LATIN`, dan di kirinya ditambah `AKSARA` untuk
mematikan teks aksara asli (Jepang / China / Korea / Kirilik). Keduanya
berpasangan: LATIN mengatur baris romanisasi, AKSARA mengatur teks aslinya.

- Logika bentuk teks dipusatkan di `src/lib/aksara.ts` (`punyaAksara`,
  `adaRomanisasi`, `teksBaris`) supaya panel lirik dan layar penuh tidak
  punya salinan regex sendiri-sendiri.
- `teksBaris` tidak pernah mengosongkan baris: teks asli hanya disembunyikan
  bila baris latin benar-benar tampil. Baris tanpa romanisasi tetap
  menampilkan aksara aslinya walau AKSARA dimatikan.
- Saat AKSARA dimatikan, baris latin naik jadi teks utama (ukuran dan warna
  mengikuti teks asli), bukan tetap terbaca sebagai catatan kecil di bawah.
- Nama `AKSARA` dipilih, bukan `ASLI`, karena pasangan LATIN / AKSARA langsung
  terbaca sebagai dua bentuk tulisan yang sama; `ASLI` bisa disalahpahami
  sebagai lirik yang lebih akurat.

Verifikasi: `tsc` bersih, `vitest` 55/55 (11 test baru untuk `aksara.ts`),
`eslint` 0 error (2 warning lama), `prettier --check src` bersih,
`vite build` sukses.

## Keadaan kosong lirik: satu aksi per baris

Tiga jalur mendapat lirik dulu berdesakan dalam satu baris (tombol kuning
`IMPOR`, kotak unduh, lalu `CARI LIRIK`), sehingga tidak jelas mana yang harus
ditekan lebih dulu. Sekarang tersusun dari yang paling ringan:

1. `CARI LIRIK` — sendiri di baris atas, dilebarkan (240 px), panel LRCLIB
   terbuka tepat di bawahnya.
2. Kotak bergaris putus berisi kalimat penjelas + `UNDUH FILE .LRC LATIN`
   (tombol gaya quiet, bukan kuning, supaya tidak ada dua ajakan utama).
3. `IMPOR FILE .LRC` — aksen kuning, satu-satunya tombol utama di layar ini.

Label ikut disamakan: `UNDUH LRC ROMAJI` menjadi `UNDUH FILE .LRC LATIN`,
`IMPOR .LRC` menjadi `IMPOR FILE .LRC`, dan teks bantuan memakai kata "latin"
alih-alih "romaji" agar cocok dengan tombol LATIN di toolbar.
