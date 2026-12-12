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
- [ ] Desktop: ganti ±20 ukuran acak (`text_size(px(8.5 / 9 / 9.5 / 10 / 10.5 …))` — 9.5px dipakai 30×, 10px 22×, 9px 20×) dengan skala tetap **11 / 12 / 13 / 15 / 20 / 28**. Tambah helper di `theme.rs`/`ui.rs` (mis. `ui::t_label()`, `t_meta()`, `t_body()`), jangan `text_size(px(..))` inline.
- [ ] Android: hapus `fontSize = 8.sp / 9.sp / 9.5.sp / 10.sp` inline; `labelSmall`, `Mono10`, `LyricRoman` naik ke 11sp. Semua gaya lewat `Type.kt` / `KasetUi.kt`.
- [ ] Label mono teknis tetap UPPERCASE + letter-spacing, cuma ukurannya naik.

### B2. `ink_dim` → `muted` untuk teks
- [ ] `ink_dim` ±3:1 (gagal 4.5:1 untuk teks kecil). Desktop: 42 pemakaian `theme::dim()` → `theme::muted()` bila isinya teks (nomor urut, metadata, placeholder); `dim` hanya untuk dekorasi (garis, tick, ikon non-esensial).
- [ ] Android: `KasetInkDim` → `KasetInkMuted` untuk teks; termasuk tint tombol ✕ hapus antrean (`QueueSheet.kt`).
- [ ] Teks kuning di tema terang: `MiniPlayerBar` "MENYIAPKAN STREAM…" (`KasetAccent`) dan tint ikon aktif (shuffle/repeat) memakai `KasetAccent` → tambahkan token `KasetAccentText` (kuning gelap / tinta di terang), setara `theme::accent_text()` desktop.

### B3. Konsistensi sudut (`ChamferShape`)
- [ ] Android: `RoundedCornerShape(12/14/16.dp)` & `CircleShape` → `ChamferShape` (kartu, tombol sekunder `KasetButton`, MiniPlayer, sheet). Lingkaran hanya untuk titik indikator/thumb.
- [ ] Desktop (tanpa clip-path): `rounded_full()` (52×) / `rounded(px(14))` kartu → radius 0–3px + corner bracket (`ui::bracketed()` baru) untuk "kesan chamfer". Pill/badge → siku atau 2px.
- [ ] Dokumentasikan aturan di `docs/DESIGN-ENDFIELD.md` §5.

### B4. Undo (Toast / Snackbar)
- [ ] Desktop: `Toast` menerima aksi opsional (`ToastKind` + `aksi: Option<(&'static str, fn(&mut Root, &mut Context<Root>))>`); hapus dari antrean, kosongkan antrean, hapus dari playlist → `DIHAPUS · [URUNGKAN]` alih-alih konfirmasi.
- [ ] Android: tambah `SnackbarHost` di shell; pola sama. Konfirmasi tetap hanya untuk yang permanen (hapus playlist, hapus unduhan).

### B5. TalkBack semantics (Android)
- [ ] `KasetSeekBar` & seek lirik: `Modifier.semantics { progressBarRangeInfo = ...; setProgress { ... } }` + `stateDescription` waktu.
- [ ] Toggle (shuffle, repeat, switch, SegTab): `role = Role.Switch/Tab`, `stateDescription`; `.clickable` yang berperan tombol → `role = Role.Button`.
- [ ] Antrean: `customActions` "Naikkan / Turunkan / Hapus" sebagai alternatif drag.
- [ ] **Touch-blocker overlay** (`KasetApp.kt`, `WalkmanSheet.kt`, `LyricsPanel.kt`, `KasetUi.kt`) **JANGAN** diganti `pointerInput { }` kosong (bug klik-tembus). Kalau mau bersihkan pengumuman TalkBack-nya, konsumsi pointer di `PointerEventPass.Final` + `clearAndSetSemantics {}` / `semantics { invisibleToUser() }`, uji klik-tembus di perangkat.

### B6. Tab focus & focus ring (Desktop)
- [ ] gpui 0.2.2 sudah punya `tab_index`, `tab_stop`, `tab_group`, `track_focus`. Mulai dari player bar + dialog (overlay, import, mix, OTP): Tab berpindah antar tombol, Enter/Spasi = klik.
- [ ] Focus ring: `border_2().border_color(theme::line_strong())` saat fokus (jelas di kedua tema).

### B7. Target sentuh Android ≥ 48dp
- [ ] `IconBtn(size = 40.dp)` (10×) dan `KasetButton(kecil)` 34dp → area sentuh 48dp via `minimumInteractiveComponentSize()`; ikon boleh tetap kecil.

### B8. Animasi ikut setting sistem
- [ ] Android: default `Tampilan.animasi` = `Settings.Global.ANIMATOR_DURATION_SCALE != 0f`.
- [ ] Desktop: nilai awal `animations_enabled` dari `SPI_GETCLIENTAREAANIMATION` (Windows).

### B9. Performa render daftar lagu (Desktop)
- [ ] Ekstrak daftar lagu (`uniform_list` di `main.rs`) menjadi `Entity<TrackList>` tersendiri supaya hover/scroll hanya me-notify view itu, bukan `Root` (render `main.rs` ±7.700 baris). Setelah itu pertimbangkan `AnyView::cached()`.

---

## Verifikasi tiap batch
1. `cargo check -p kaset-desktop` + `cargo clippy` (Windows) — dan `./gradlew :app:compileDebugKotlin` (Android).
2. Cek manual dua tema: seek/volume terlihat di Terminal Kertas, tooltip muncul, shortcut jalan saat fokus bukan di input.
3. Android: seek drag tidak membuat audio tersendat; haptic terasa halus (bukan getar panjang).
4. Jangan commit/push sebelum build lokal lolos.
