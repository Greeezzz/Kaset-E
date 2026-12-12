# POLISH-UIUX — Kaset (Desktop GPUI + Android Compose)

> Checklist polish UI/UX bertahap. Identitas visual **tetap**: Terminal Malam (gelap + kuning) dan Terminal Kertas (kertas + tinta), bahasa bentuk Endfield (chamfer, label mono, garis 1px).
> Sumber audit: `crates/kaset-desktop/src/` dan `android-native/app/src/main/java/app/kaset/mobile/ui/`.
> Panduan dipakai: skill `ui-ux-pro-max` (prioritas: aksesibilitas → sentuh → performa → gaya → tipografi), `design-qa`, `ui-design-system`.

---

## ✅ Batch 1 — Quick wins (selesai, menunggu verifikasi build)

- [x] **Kontras seek/volume di Terminal Kertas.** Desktop `player_bar.rs` (seek, thumb, scanner, volume) dan Android (`KasetSeekBar`, progres MiniPlayer) memakai `seg_fill` / `KasetSegFill`: kuning di tema gelap, tinta di tema terang. Sebelumnya kuning di atas kertas ±1.6–1.8:1 (minimum komponen UI 3:1).
- [x] **Android seek anti-spam.** `KasetSeekBar` & `LyricsTransportBar`: selama drag hanya pratinjau lokal (posisi + waktu), `onSeek` dipanggil sekali saat lepas/tap.
- [x] **Desktop hover baris lagu.** State `hover_track` + `cx.notify()` di `Root` dihapus; overlay play memakai `.group()` + `.group_hover(...).visible()`. Lihat catatan performa di bawah.
- [x] **Player bar desktop.** Tooltip taktis + hint shortcut (`ui::tip`), fav & simpan 32×32 jarak 4px, label `VOL xx% · ↑↓` saat hover/drag. Shortcut baru: `↑/↓` volume, `S` acak, `R` ulang, `L` lirik, `Q` antrean.
- [x] **Haptic Android.** Tick halus (`TextHandleMove`) saat play/pause MiniPlayer & panel lirik, snap seek, tiap baris antrean bertukar posisi; `LongPress` saat baris antrean mulai diseret.
- [x] **Glyph → ikon SVG.** Desktop: ♥ ♡ ● ↓ ▾ ↑ ⋯ ◐◓◑◒ ⏱ diganti `assets::icon` (+ ikon baru `offline`, `chevron-down`, `arrow-up`, `arrow-down`) / `tactical_scanner_bar` / titik kotak. Android: ▶ ❚❚ ▲▼ ✓ ● diganti `KasetIcons` (+ `ChevronUp`, `Check`) / titik kotak. `♪` (baris instrumental lirik) dan `→` di CTA sengaja dipertahankan.

**Catatan performa hover (jujur):** di gpui 0.2.2, perubahan `group_hover` tetap memanggil `cx.notify(current_view)`, dan karena seluruh UI dirender oleh satu view `Root`, satu frame render ulang tetap terjadi tiap kursor pindah baris. Batch 1 menghapus state & listener khususnya; pengurangan biaya render yang sebenarnya ada di Batch 2 (#B9).

---

## ⏳ Batch 2 — Sistem & aksesibilitas

### B1. Skala tipografi minimal 11
- [x] Desktop: ganti ±20 ukuran acak (`text_size(px(8.5 / 9 / 9.5 / 10 / 10.5 …))` — 9.5px dipakai 30×, 10px 22×, 9px 20×) dengan skala tetap **11 / 12 / 13 / 15 / 20 / 28**. Tambah helper di `theme.rs`/`ui.rs` (mis. `ui::t_label()`, `t_meta()`, `t_body()`), jangan `text_size(px(..))` inline.
- [x] Android: hapus `fontSize = 8.sp / 9.sp / 9.5.sp / 10.sp` inline; `labelSmall`, `Mono10`, `LyricRoman` naik ke 11sp. Semua gaya lewat `Type.kt` / `KasetUi.kt`.
- [x] Label mono teknis tetap UPPERCASE + letter-spacing, cuma ukurannya naik.

### B2. `ink_dim` → `muted` untuk teks
- [x] `ink_dim` ±3:1 (gagal 4.5:1 untuk teks kecil). Desktop: 42 pemakaian `theme::dim()` → `theme::muted()` bila isinya teks (nomor urut, metadata, placeholder); `dim` hanya untuk dekorasi (garis, tick, ikon non-esensial).
- [x] Android: `KasetInkDim` → `KasetInkMuted` untuk teks; termasuk tint tombol ✕ hapus antrean (`QueueSheet.kt`).
- [x] Teks kuning di tema terang: `MiniPlayerBar` "MENYIAPKAN STREAM…" (`KasetAccent`) dan tint ikon aktif (shuffle/repeat) memakai `KasetAccent` → tambahkan token `KasetAccentText` (kuning gelap / tinta di terang), setara `theme::accent_text()` desktop.

### B3. Konsistensi sudut (`ChamferShape`)
- [x] Android: `RoundedCornerShape(12/14/16.dp)` & `CircleShape` → `ChamferShape` (kartu, tombol sekunder `KasetButton`, MiniPlayer, sheet). Lingkaran hanya untuk titik indikator/thumb.
- [x] Desktop (tanpa clip-path): `rounded_full()` (52×) / `rounded(px(14))` kartu → radius 0–3px + corner bracket (`ui::bracketed()` baru) untuk "kesan chamfer". Pill/badge → siku atau 2px.
- [x] Dokumentasikan aturan di `docs/DESIGN-ENDFIELD.md` §5.

**Catatan Batch 2A (B1–B3, selesai — menunggu verifikasi build Windows/gradle):**
- B1 desktop: helper `theme::ts_label/ts_meta/ts_body/ts_title/ts_head/ts_display()` (11/12/13/15/20/28). 122 `text_size(px(..))` ≤15 px dipetakan ke skala; ukuran display ≥16 px (angka KPI, judul hero, sampul) sengaja dibiarkan. Strip label pita di kartu Arsip Pita dinaikkan 10→14 px supaya label 11 px tidak terpotong.
- B1 Android: `Mono10` (nama historis) kini 11sp / letter-spacing 0.8sp; `labelSmall` & `LyricRoman` 11sp; semua `fontSize` inline < 11sp dihapus; 12.5/13.5→13, 14/14.5→15; label tab nav 11sp (spacing 0.2sp, ellipsis tetap).
- B2 desktop: 38 teks `dim()` → `muted()` (termasuk placeholder input); `dim()` tersisa untuk thumb scrollbar, ikon kaca pembesar, handle drag `⋮⋮`. Tombol hapus antrean `×` → ikon `close` warna `muted`.
- B2 Android: token baru `KasetAccentText` (kuning di gelap / tinta di terang). 59 teks/ikon kuning di permukaan netral → `KasetAccentText`; 7 progress indicator & batang grafik `drawRect` → `KasetSegFill`; 36 `KasetInkDim` teks/ikon aksi → `KasetInkMuted`. Dibiarkan: `CassetteDeck` (permukaan selalu gelap), switch Settings (kuning = latar), handle drag, chevron `›` dekoratif.
- B3 desktop: `theme::r_micro()` (2 px) menggantikan `rounded_full/md` & `rounded(px(4–16))` (103 titik); lingkaran tersisa = titik ≤8 px, thumb seek, gulungan pita (`anim.rs`, `kaset_mode.rs`). `ui::surface_card()` kini memakai `ui::bracketed()` (siku 10 px kiri-atas & kanan-bawah) → semua kartu panel utama selaras kartu Arsip Pita.
- B3 Android: `RoundedCornerShape` > 3dp → `ChamferShape` (≥14→12dp, 10–12→10dp, 6–9 & pill→6dp, 4–5→4dp); `CoverArt` chamfer proporsional (`radius × 0.6`); bar tipis (indikator nav, track progres lirik) → `RectangleShape`; `CircleShape` hanya titik ≤6dp & thumb switch. Touch-blocker overlay dan `BoxWithConstraints` Walkman tidak disentuh.
- ~~Opsi lanjutan: `accent_text` tema terang → amber gelap `#6B5300`~~ → diterapkan di Batch 2B (lihat catatan di bawah).

### B4. Undo (Toast / Snackbar)
- [x] Desktop: `Toast` menerima aksi opsional (`ToastKind` + `aksi: Option<(&'static str, fn(&mut Root, &mut Context<Root>))>`); hapus dari antrean, kosongkan antrean, hapus dari playlist → `DIHAPUS · [URUNGKAN]` alih-alih konfirmasi.
- [x] Android: tambah `SnackbarHost` di shell; pola sama. Konfirmasi tetap hanya untuk yang permanen (hapus playlist, hapus unduhan).

### B5. TalkBack semantics (Android)
- [x] `KasetSeekBar` & seek lirik: `Modifier.semantics { progressBarRangeInfo = ...; setProgress { ... } }` + `stateDescription` waktu.
- [x] Toggle (shuffle, repeat, switch, SegTab): `role = Role.Switch/Tab`, `stateDescription`; `.clickable` yang berperan tombol → `role = Role.Button`.
- [x] Antrean: `customActions` "Naikkan / Turunkan / Hapus" sebagai alternatif drag.
- [x] **Touch-blocker overlay** (`KasetApp.kt`, `WalkmanSheet.kt`, `LyricsPanel.kt`, `KasetUi.kt`) **JANGAN** diganti `pointerInput { }` kosong (bug klik-tembus). Kalau mau bersihkan pengumuman TalkBack-nya, konsumsi pointer di `PointerEventPass.Final` + `clearAndSetSemantics {}` / `semantics { invisibleToUser() }`, uji klik-tembus di perangkat.

### B6. Tab focus & focus ring (Desktop)
- [x] gpui 0.2.2 sudah punya `tab_index`, `tab_stop`, `tab_group`, `track_focus`. Mulai dari player bar + dialog (overlay, import, mix, OTP): Tab berpindah antar tombol, Enter/Spasi = klik.
- [x] Focus ring: `border_2()` saat fokus keyboard, jelas di kedua tema — warna `theme::focus_ring()` (lihat catatan 2C: `line_strong` hanya ±1.5:1).
- [x] Sisa B6 (Ronde 1): modal Edit Playlist dan menu klik kanan (playlist & lagu) ikut `Tab`/`Shift+Tab` + cincin fokus (lihat catatan Ronde 1).

### B7. Target sentuh Android ≥ 48dp
- [x] `IconBtn(size = 40.dp)` (10×) dan `KasetButton(kecil)` 34dp → area sentuh 48dp via `minimumInteractiveComponentSize()`; ikon boleh tetap kecil.

### B8. Animasi ikut setting sistem
- [x] Android: default `Tampilan.animasi` = `Settings.Global.ANIMATOR_DURATION_SCALE != 0f`.
- [x] Desktop: nilai awal `animations_enabled` dari `SPI_GETCLIENTAREAANIMATION` (Windows).

### B9. Performa render daftar lagu (Desktop)
- [x] Ekstrak daftar lagu (`uniform_list` di `main.rs`) menjadi `Entity<TrackList>` tersendiri supaya hover/scroll hanya me-notify view itu, bukan `Root` (render `main.rs` ±7.700 baris). Setelah itu pertimbangkan `AnyView::cached()`.

**Catatan Batch 2B (B4, B7, B8, B9 + amber, selesai — menunggu verifikasi build Windows/gradle):**
- B4 desktop: `Toast` punya `urungkan: Option<Urungkan>` (`Antrean { snapshot }` / `Playlist { pid, track, posisi }`), tampil 6 dtk (biasa 3 dtk) dengan tombol `[URUNGKAN]` (tooltip `CTRL+Z`; `Ctrl+Z` juga jalan selama toast tampil & fokus bukan di input). Hapus dari antrean / kosongkan antrean / kosongkan Antrean Spesial / hapus dari playlist langsung jalan. URUNGKAN antrean ditolak (toast merah) bila lagu yang diputar sudah berganti. Lagu playlist dikembalikan ke **posisi semula** lewat fungsi core baru `db::playlist::restore_track_at` (+ unit test) lalu auto-sync. Konfirmasi tetap untuk hapus playlist & hapus unduhan.
- B4 Android: `KasetSnackbarHost` (Shell.kt) — panel chamfer 10dp, strip aksen 3dp, pesan mono, aksi `URUNGKAN` area sentuh 48dp; dipasang sebagai lapisan teratas di `KasetApp` (di atas sheet antrean), overlay touch-blocker tidak diubah. Snapshot dipegang `KasetMediaService` (perintah baru `CMD_UNDO_QUEUE` / `PlaybackController.urungkanAntrean()`), satu tingkat: hapus lagu (kecuali lagu yang sedang diputar — langsung diganti lagu lain, jadi tanpa URUNGKAN), kosongkan antrean (lagu aktif dimuat ulang di posisi semula; yang tadinya dijeda tetap dijeda), kosongkan Antrean Spesial. URUNGKAN diabaikan bila lagu aktif sudah berganti / antrean sudah diisi lagi. Dialog "BERSIHKAN ANTREAN?" dihapus karena aksinya kini bisa diurungkan.
- B7 Android: `IconBtn` < 48dp → slot 48dp (ikon tetap ukurannya; tombol tanpa latar jadi visual tak berubah). `KasetButton` bodi chamfer tetap 34/44dp, slot sentuh ≥ 48dp lewat layout modifier (lebar tetap ikut `fillMaxWidth`/`weight` pemanggil), ripple tetap terpotong chamfer via `indication`. Header Walkman: padding vertikal 6→2dp supaya tinggi bar tetap 52dp; baris transport tetap 60dp tinggi (lebar 244→252dp, `SpaceBetween`) dan `BoxWithConstraints` tidak disentuh — sisa tinggi diserap panggung kaset (min 112dp).
- B8: Android `KasetPrefs.animationsEnabled` → bila kunci `animasi_ui` belum pernah ditulis (toggle Setelan belum disentuh), ikut `Settings.Global.ANIMATOR_DURATION_SCALE != 0f`. Desktop `anim::os_animasi_aktif()` → `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)` di `#[cfg(target_os = "windows")]` (gagal → anggap aktif), non-Windows `true`; preferensi tersimpan tetap menang.
- B9: `track_list.rs` → `Entity<TrackList>` berisi `uniform_list`, dirender lewat `AnyView::cached(..)`. Root menghitung `sig_daftar()` (hash data yang mempengaruhi baris: lagu, filter/sort, lagu aktif, fav/offline/unduhan, versi cover, tema, offset scroll, fase animasi hanya bila baris aktif terlihat); TrackList hanya `notify` bila sig berubah. Perilaku klik, menu konteks, fav/simpan, hover identik. **Catatan jujur:** di gpui 0.2.2 `notify` menandai view + semua leluhurnya kotor, jadi hover baris masih me-render `Root` sekali; yang hemat adalah tick Root (±30 fps saat memutar, poll 250 ms) tidak lagi membangun ulang daftar kecuali sig berubah.
- Amber: `accent_text` desktop & `KasetAccentText` Android di Terminal Kertas → `#6B5300` (7.3:1 di panel putih, 6.5:1 di bg kertas, 5.4:1 di `panel_3`). Tidak ada teks `accent_text` di atas latar kuning solid.

**Catatan Batch 2C (B5, B6, selesai — menunggu verifikasi build Windows/gradle + uji TalkBack di perangkat):**
- B5 seek: `Modifier.semantikSeek()` (KasetUi.kt) dipakai `KasetSeekBar` & `LyricsTransportBar` — satu node `clearAndSetSemantics`: label "Posisi lagu", `stateDescription` "1 menit 5 detik dari 3 menit 40 detik" (`formatWaktuBaca`, ID/EN), `progressBarRangeInfo` 0..1 + `setProgress` (usap atas/bawah TalkBack = ±5%), aksi khusus "Mundur/Maju 10 detik". Teks waktu di bawah slider tidak dibacakan ulang. Tombol putar panel lirik (`detectTapGestures`) dapat `role = Button` + `onClick` semantik.
- B5 toggle: `SegTab` default `selectable(role = Tab)` (tema, bahasa, sleep timer, label kaset); toggle bersiklus `peran = Role.Switch` + `keadaan` (acak/ulang di antrean, TILT). `IconBtn` default `role = Button`, parameter baru `peran`/`keadaan` (acak/ulang Walkman: label tetap "Acak"/"Ulangi", status Mati/Nyala/Pintar · Mati/Semua/Satu lagu). `ToggleBaris` Setelan → `toggleable(role = Switch)` (judul + status satu node). Tab nav bawah & tab WALKMAN/KASET → `selectable(role = Tab)`. Tombol `.clickable` lain (KasetButton, KasetChip, MiniPlayer, sleep, COBA LAGI, ×, BERSIHKAN, chip/laci kalibrasi lirik, "kembali ke baris aktif", aksi snackbar) → `Role.Button`; laci kalibrasi & panel Diagnostik membacakan Terbuka/Tertutup.
- B5 antrean: baris Antrean Spesial & SELANJUTNYA punya `customActions` Naikkan / Turunkan / Hapus (hanya yang mungkin; Hapus tetap menawarkan URUNGKAN). Ikon pegangan drag tidak lagi dibacakan per baris. Baris & kartu Sedang Diputar punya `onClickLabel`.
- B5 touch-blocker (7 titik: KasetApp ×4, WalkmanSheet, LyricsPanel, SheetPanel): `.clickable(interactionSource, indication = null, onClick = {})` **tetap** (tidak diganti `pointerInput`). Perisai dipindah jadi lapisan **saudara** di bawah konten (`Box(matchParentSize)` pertama di dalam `Box`) dengan `.clearAndSetSemantics {}` **sebelum** `.clickable` — semantics klik perisai dibuang, isi sheet tetap terbaca. Kalau dipasang di pembungkus, `clearAndSetSemantics` ikut menyembunyikan seluruh sheet dari TalkBack. Penyerapan klik: hit-test Compose berhenti di sibling teratas yang kena; area tanpa handler di konten jatuh ke perisai (dikonsumsi), layar di belakang tidak pernah kena. `BoxWithConstraints` Walkman utuh (hanya bertambah indentasi). `invisibleToUser()` sengaja tidak dipakai (masih `@ExperimentalComposeUiApi` di BOM 2024.12.01). **Wajib uji klik-tembus di perangkat** (ketuk area kosong Walkman/antrean/lirik → layar belakang tidak bereaksi).
- B6 desktop: helper `ui::tombol_kb(el, root, Lapisan, Ukur, cx, aksi)` = `tab_index(0)` + `on_click` + `Enter`/`Spasi` + cincin fokus. `Tab`/`Shift+Tab` di handler root → `window.focus_next/prev()` (gpui 0.2.2 tidak memindah fokus otomatis). Dipasang di player bar (fav, simpan, acak, sebelumnya, putar, berikutnya, ulang, timer, lirik, antrean, bisu) dan dialog: hapus playlist, bersihkan riwayat, picker playlist (baris + BUAT/BATAL/TUTUP + input nama ikut urutan Tab), mix (baris sumber, ACAK URUTAN, ×, BATAL, BUAT), OTP (KIRIM/VERIFIKASI/KIRIM ULANG/GANTI EMAIL/×), import (×, BATAL, MULAI, filter, PILIH SEMUA REVIEW, EKSPOR, SIMPAN, TUTUP; input nama ikut Tab).
- B6 kurungan fokus: selama modal terbuka (`Root::modal_aktif()`), tombol player bar tetap focusable tapi `tab_stop(false)` dan tidak bereaksi ke Enter/Spasi → Tab hanya berputar di dalam dialog. Saat modal ditutup (atau handle fokus dilepas) fokus dikembalikan ke `root_focus`, karena di gpui fokus pada elemen yang hilang membuat event keyboard jatuh ke node akar jendela dan semua shortcut mati.
- B6 bentrok shortcut: `Enter`/`Spasi` hanya mengaktifkan tombol bila fokus datang dari keyboard (`Root::fokus_kb`, nyala saat Tab, mati saat klik mouse). Klik mouse memang ikut memindah fokus ke tombol, tapi `Spasi` sesudahnya tetap play/pause. `S/R/L/Q/M/↑/↓/Ctrl+Z` tetap global walau tombol sedang fokus. Input teks tetap menghentikan propagasi tombolnya sendiri; Tab di input pencarian/filter tidak berpindah (perilaku lama).
- B6 cincin fokus: border 2 px `theme::focus_ring()` (= `ink`, ≥16:1 di panel gelap & kertas) hanya saat `fokus_kb`. **Menyimpang dari `line_strong`**: token itu cuma 1.5:1 (dark) / 1.4:1 (light) terhadap `panel`, gagal syarat 3:1 indikator fokus. Ukuran tombol tidak bergeser: tombol ukuran tetap cukup ganti border; tombol berpadding mengurangi padding sebesar selisih border (`ui::Ukur`).
- Belum dicakup: baris hasil impor (bisa ratusan; tetap klik), sidebar/daftar lagu utama. (Menu klik kanan & modal Edit Playlist selesai di Ronde 1.)

**Catatan Ronde 1 (fondasi Rust sebelum v1.2.0, selesai — menunggu `cargo check`/`clippy` di Windows; tidak ada perubahan perilaku di luar B6 di bawah):**
- Pecah `crates/kaset-desktop/src/main.rs` (7.870 → ±980 baris): `main.rs` tinggal atribut crate, deklarasi modul, `struct Root`, `impl Render for Root` (orkestrasi render) dan `main()`. Metode `impl Root` dipindah apa adanya per tema (satu blok `impl Root` per modul). Modul baru: `model` (tipe data & helper murni + tes preferensi), `init` (`Root::new`, loop animasi), `toasts`, `preferences`, `updater`, `panel_actions` (lirik/antrean/layar penuh), `navigation`, `library_view` (daftar lagu, sort, `sig_daftar`), `sidebar`, `search_view`, `file_picks`, `playlist_ops`, `dialogs` (overlay/picker/edit/konfirmasi), `keybindings` (`modal_aktif`, `fokus_tab`, `pulihkan_fokus`, `tangani_tombol`), `pointer` (`tangani_mouse_*`), `offline_ops`, `playback`, `sleep_timer`, `streaming` (+ tes mirror/stream-url), `platform` (khusus Windows, `#[cfg(target_os = "windows")] mod platform;`).
- Handler tombol & mouse di `render` dipindah **apa adanya** jadi metode (`this` → `self`, urutan cabang sama): `tangani_tombol`, `tangani_mouse_down`, `tangani_mouse_move`, `lepas_mouse` (dipakai mouse_up dan mouse_up_out karena badannya identik); `pulihkan_fokus` untuk blok B6 di awal `render`.
- Visibilitas: item hanya `pub(crate)` bila namanya dipakai di berkas lain; sisanya privat di modulnya. Field `Root` tetap privat (terlihat oleh semua modul anak). Tipe yang pindah ke `model` dipanggil sebagai `crate::model::X` di berkas lama.
- `discord_rpc.rs` (`#[cfg(unix)] buka_satu`): `dir` (`String`) dipindahkan oleh `PathBuf::from(dir)` lalu dipakai lagi (E0382 → build Linux/macOS gagal). Sekarang `let dir = PathBuf::from(dir);` sekali, lalu `dir.join(..)`. Diverifikasi dengan mengompilasi fungsi yang sama terpisah (asli: E0382, perbaikan: bersih).
- B6 menu klik kanan: baris menu (`menu_item`) dibungkus `ui::tombol_kb(.., Lapisan::Modal, Ukur::MENU, ..)`. Ukuran tidak bergeser (`Ukur::MENU` = `px_2 py(7)` tanpa border).
- B6 Edit Playlist: input Nama & Bio jadi `tab_stop(true)`; Tab di input (yang menghentikan propagasi tombolnya sendiri) kini memanggil `fokus_tab` → urutan Nama → Bio → AUTO/CUSTOM/GENERATIF → PILIH/HAPUS COVER → SIMPAN → BATAL → balik ke Nama (`Shift+Tab` sebaliknya). Sebelumnya Tab hanya bolak-balik Nama↔Bio, jadi tombol tak terjangkau keyboard. Chip & tombol memakai `tombol_kb` (`Ukur::GHOST/PRIMARY/CTA`).
- Perilaku mouse dipertahankan: klik chip/tombol cover tidak mencuri fokus dari input (`Root::edit_kembalikan_fokus`, hanya saat bukan mode keyboard), jadi mengetik nama tetap bisa dilanjutkan. Sorotan input mengikuti fokus sebenarnya saat mode keyboard (tombol fokus → input tidak ikut tersorot); `Root.field` disinkronkan di `fokus_tab`.
- Pemulihan fokus & bentrok: tidak ada mekanisme baru — `pulihkan_fokus` sudah mengembalikan fokus ke `root_focus` begitu `modal_aktif()` jadi `false` (kecuali fokus ada di input pencarian/filter) dan bila handle fokus dilepas (mis. menu → dialog konfirmasi). Selama overlay terbuka cabang overlay di `tangani_tombol` mengembalikan lebih dulu, jadi `Spasi`/`S`/`R`/`Ctrl+Z` dsb. tidak aktif; `Esc` tetap menutup.
- Yang belum bisa dicek di sini: `cargo check`/`clippy` (tidak ada toolchain Windows + gpui). Pengecekan pengganti: resolusi nama/visibilitas/impor dengan stub gpui (hasil identik dengan sebelum pemecahan), kesamaan multiset baris kode, rustfmt hanya pada baris baru, LF/CRLF per berkas (`stats_view.rs` tetap CRLF).

---

## Verifikasi tiap batch
1. `cargo check -p kaset-desktop` + `cargo clippy` (Windows) — dan `./gradlew :app:compileDebugKotlin` (Android).
2. Cek manual dua tema: seek/volume terlihat di Terminal Kertas, tooltip muncul, shortcut jalan saat fokus bukan di input.
3. Android: seek drag tidak membuat audio tersendat; haptic terasa halus (bukan getar panjang).
4. Jangan commit/push sebelum build lokal lolos.
