# Plan Perbaikan Kaset-E

Dokumen kerja. Satu item = satu commit. Identifier dan komentar bahasa Indonesia.
Jangan menyentuh `src-tauri/gen/`. Jangan melonggarkan CSP `connect-src`.

**Baseline:** `main` @ `7bd5b36` (merge PR #29, 3 Des 2026 12:37 UTC)
**PR:** #29 `security: hardening 13 temuan audit + verifikasi unduhan di Rust` — `MERGED`
**Diperbarui:** 3 Desember 2026 (pasca-merge + audit workflow rilis)

---

## Status Ringkas

| Bagian | Isi | Status |
|--------|-----|--------|
| A | Tindak lanjut review PR #29 + bug baru pasca-merge | A1–A7 selesai; A0 sebagian; A9–A10 diperbaiki di branch |
| B | Perbaikan sync (6 bug, data loss) | siap: fitur owner (#28) sudah di `main`, tidak ada PR terbuka |

## Peringkat Keparahan (skala 1–5)

Dinilai dari dampak × kemungkinan terjadi.

| Nilai | Arti | Butir |
|-------|------|-------|
| 5 | data hilang / fitur mati total | Fase 2 (tombstone), Fase 1 (dedupe nama), A2 |
| 4 | user terhalang / data salah | A1, A9 |
| 3 | fungsi terganggu, ada workaround | Fase 3, Fase 4, Fase 5, A5, A3 |
| 2 | kosmetik / risiko regresi jangka panjang | A4, Fase 6, A6, A10 |
| 1 | dokumentasi | A7 |
| blocker | belum terbukti compile | A0 |

## Hasil Bagian A (PR #29)

| Item | Hasil | Commit |
|------|-------|--------|
| A1 fallback checksum | selesai | `05b8176` |
| A2 workflow rilis desktop | selesai, tapi lihat A9/A10 | `4bfd662` |
| A3 `SHA256SUMS` | selesai | `3f4fe78` |
| A4 clamp seek Android | selesai | `5db9ba2` |
| A5 accept loop OAuth | selesai (timeout baca 2 detik) | `ff563c6` |
| A6 test klien produksi | selesai | `7cb3a0b` |
| A7 nit dokumentasi | selesai | `e6599f7` |
| A0 build Android | **belum** dibuktikan compiler | — |


---

# BAGIAN A — Tindak Lanjut PR #29

## A0 — Verifikasi CI & build Android

**Prioritas:** blocker merge (sudah di-merge owner sebagai `7bd5b36`)
**Status:** selesai untuk CI; build Android belum diverifikasi — CI hijau, build Android belum diverifikasi

- [x] Run `47097050839` selesai: Frontend ✅, Rust ✅, Dependency audit ✅
- [ ] `cargo check -p kaset --target aarch64-linux-android` di mesin ber-NDK (bloker #1 review belum dibuktikan compiler)
- [ ] Pertimbangkan job Android `cargo check` di CI (review Grezzz menyarankan ini)

**DoD:** semua check PR hijau, termasuk bukti compile Android.

---

## A1 — Checksum fallback memilih berkas platform lain

**Prioritas:** MEDIUM (user terhalang update)
**Status:** terbuka
**Bukti:**
- `src/lib/updater.ts:103-113` — `berkasSha.length === 1` memilih `.sha256` apa pun
- `crates/kaset-core/src/pembaruan.rs:164` — gagal `"checksum tidak memuat hash untuk aset ini"`
- `src/stores/updateStore.ts:131` — error tampil, tidak ada tawaran halaman rilis

**Skenario:** rilis berisi `Kaset-android-*.apk.sha256` (satu-satunya yang diotomasi) + installer desktop tanpa `.sha256`. Desktop memilih checksum APK, verifikasi gagal, user buntu.

**Langkah:**
- [ ] Fallback satu berkas hanya jika `name.toLowerCase().startsWith(namaAset.toLowerCase())`
- [ ] Hapus fallback buta; kalau ragu, kembalikan `null`
- [ ] Di `updateStore`, kalau error berasal dari checksum yang tidak memuat entri, tawarkan `safeExternalUrl(releaseUrl)`
- [ ] Test: satu `.sha256` milik APK + aset desktop → `cariChecksumUrl` = `null`
- [ ] Test: error verifikasi menampilkan jalur "buka halaman rilis"

**Commit:** `fix(updater): jangan pakai checksum milik aset lain`

---

## A2 — Pipeline rilis desktop tidak ada; dokumentasi menunjuk berkas hantu

**Prioritas:** MEDIUM (blocker rilis pertama)
**Status:** terbuka
**Bukti:**
- `.github/workflows/` hanya `ci.yml` + `build-android.yml`
- `docs/RELEASE.md:54` mendokumentasikan `.github/workflows/release.yml` yang tidak ada
- `build-android.yml:201` satu-satunya pembuat `.sha256` (APK)
- `docs/REVIEW-V2.md:215` mewajibkan `<asset>.sha256` untuk desktop

**Langkah:**
- [ ] Buat `release.yml` (atau perluas pipeline yang dipakai) untuk build desktop di tag `v*`
- [ ] Hasilkan `<asset>.sha256` untuk `.exe`, `.msi`, `.AppImage`, `.deb`, `.dmg`
- [ ] Unggah `.sha256` bersama artefak di job release
- [ ] Perbarui `docs/RELEASE.md`: alur nyata, bukan contoh yang tidak ada

**DoD:** satu tag menghasilkan rilis yang punya installer desktop + checksum-nya.

**Commit:** `ci(release): hasilkan dan unggah checksum installer desktop`

---

## A3 — Klaim dukungan `SHA256SUMS` tidak benar

**Prioritas:** LOW
**Status:** terbuka
**Bukti:**
- `src/lib/updater.ts:103` hanya menerima nama berakhiran `.sha256`
- `src/lib/updater.ts:109` regex `^sha256sums?\.sha256$`
- `docs/REVIEW-V2.md:211` mengklaim "`SHA256SUMS` tunggal" didukung

**Langkah:**
- [ ] Tambah kandidat `SHA256SUMS`, `SHA256SUMS.txt`, `checksums.txt`
- [ ] Atau perbaiki dokumentasi + komentar `updater.ts:107` agar jujur
- [ ] Test: aset bernama `SHA256SUMS` terdeteksi (kalau opsi pertama)

**Commit:** `fix(updater): dukung berkas SHA256SUMS tunggal`

---

## A4 — Clamp seek Android berhenti tepat di durasi

**Prioritas:** LOW
**Status:** terbuka
**Bukti:** `scripts/patch-android.py:339-340`

```kotlin
val batas = if (dur > 0) dur else posMs.coerceAtLeast(0)
mp.seekTo(posMs.coerceIn(0, batas))
```

`seekTo(dur)` = lagu langsung selesai. `dur <= 0` = tidak ada batas atas.

**Langkah:**
- [ ] `val batas = if (dur > 0) (dur - 1).coerceAtLeast(0) else Int.MAX_VALUE`
- [ ] Perbarui `src/lib/nativeAudioEvent.test.ts` sesuai string baru

**Commit:** `fix(android): clamp seek ke durasi minus satu milidetik`

---

## A5 — Accept loop OAuth serial memperlebar jendela DoS lokal

**Prioritas:** LOW
**Status:** terbuka
**Bukti:**
- `src-tauri/src/auth_server.rs:23-26` — 20 koneksi / 300 detik
- `src-tauri/src/auth_server.rs:341` — tiap koneksi bisa menahan 5 detik

**Dampak:** 20 koneksi setengah jadi ≈ 100 detik listener tidak menerima callback; jendela 5 menit memperbesar exposure.

**Langkah (pilih satu):**
- [ ] Spawn task per koneksi + counter hidup terpisah, atau
- [ ] Turunkan timeout baca jadi 2 detik, atau
- [ ] Hitung kuota hanya untuk `POST /callback`

**Commit:** `fix(oauth): jangan biarkan koneksi menggantung memblokir accept loop`

---

## A6 — Test jaringan melewati klien produksi

**Prioritas:** LOW (coverage, permintaan review)
**Status:** terbuka
**Bukti:**
- `crates/kaset-core/src/pembaruan.rs:535,551` memakai `new_client()` polos
- `crates/kaset-core/src/pembaruan.rs:142-156` allowlist redirect tidak teruji
- `layani_sekali` hanya `read()` sekali (maks 1024 byte) → risiko flake

**Langkah:**
- [ ] Ekstrak pembuatan klien ke `fn klien_pembaruan(batas) -> AppResult<Client>` dan pakai di test
- [ ] Test redirect ke host terlarang → error
- [ ] `layani_sekali` baca sampai `\r\n\r\n`

**Commit:** `test(pembaruan): uji allowlist redirect dan timeout klien asli`

---

## A7 — Nit dokumentasi

**Prioritas:** LOW
**Status:** terbuka

- [ ] `docs/REVIEW-V2.md:235` — "138+ tes" → 141; "7 test pembaruan" → 9
- [ ] `docs/RELEASE.md` bagian 3 — samakan dengan `ci.yml` tiga job yang sekarang

**Commit:** `docs: samakan jumlah tes dan potongan CI`

---

## A8 — Item review yang sudah beres (catatan, tidak perlu aksi)

- **Blocker 1** Android E0433 → `src-tauri/src/oauth_types.rs`, `commands/settings.rs:29`
- **Blocker 2** clippy Linux dead_code → `ytdlp.rs:500` `#[cfg(windows)]`
- **High 3** CI test → `ci.yml` +`npm test`, `cargo test -p kaset-core -p kaset`
- **Medium 4** listener 10/120 → 20/300
- **Medium 5** error listener ditelan → `Settings.tsx:376-385`
- **Low** allowlist loopback → `patch-android.py:704-720`
- **Low** timeout unduhan → `pembaruan.rs:140-141`
- **Low** deep link token mentah → `lib.rs:81-88`
- **Low** `/releasesX` → `updater.ts:82`
- **Low** CSP test `unsafe-inline` → `csp.test.ts:69-92`
- **Low** in-flight guard → `updateStore.ts:94`, `updater.rs:26-36`
- **Info** `Cache-Control: no-store` → `auth_server.rs:404`

---

## A9 — Checksum rilis desktop memuat path, bukan nama berkas

**Prioritas:** 4 (setiap pembaruan desktop gagal verifikasi)
**Status:** diperbaiki di branch `ci/perbaikan-checksum-rilis`
**Ditemukan:** 3 Des 2026, saat audit pasca-merge `7bd5b36`

**Bukti (sebelum fix):**
- `.github/workflows/release-desktop.yml` menjalankan `find .` dari `bundle/`, lalu
  `sha256sum "$installer" > "$installer.sha256"` → isi berkas
  `<hash>  ./nsis/Kaset_...exe`
- `crates/kaset-core/src/pembaruan.rs:80` — `parse_sha256sum` mencocokkan nama
  **persis** (`eq_ignore_ascii_case`) dengan nama aset (`Kaset_...exe`)
- Akibat: `verifikasi_dan_tulis` gagal `"berkas checksum tidak memuat hash untuk aset ini"`;
  `updateStore` hanya menampilkan error, update desktop tidak pernah bisa jalan

**Langkah (sudah dikerjakan):**
- [x] Hitung checksum dari folder installer memakai `basename`:
      `(cd "$(dirname ...)" && sha256sum "$(basename ...)" > "$(basename ...).sha256")`
- [x] Test Rust: entri `./nsis/Kaset.apk` **tidak** cocok dengan `Kaset.apk`
- [x] Test workflow: `nama=$(basename "$installer")` wajib ada, `sha256sum "$installer"` dilarang

**Commit:** `ci(release): tulis checksum dengan nama berkas dasar`

---

## A10 — `workflow_dispatch` membangun branch, bukan tag input

**Prioritas:** 2 (hanya jalur uji manual; bisa salah unggah artefak)
**Status:** diperbaiki di branch `ci/perbaikan-checksum-rilis`

**Bukti:** `actions/checkout` tanpa `ref` → memakai commit branch yang dipilih
saat Run, sementara `RILIS_TAG` memakai input `tag` dan upload menulis ke rilis tag itu.

**Langkah (sudah dikerjakan):**
- [x] `with: ref: ${{ inputs.tag || github.ref }}` pada langkah checkout
- [x] Test kontrak teks di `src/lib/workflows.test.ts`

**Commit:** digabung dengan A9 (satu area: workflow rilis desktop).

---

# BAGIAN B — Perbaikan Sync

**Status:** siap dijalankan. `main` sudah memuat fitur owner (#28, merge `fc393bd`),
tidak ada PR terbuka. Baseline baru: `7bd5b36`.
**Branch rencana:** `security/sync-perbaikan`
**Sumber temuan:** `src/lib/supabase.ts` `performFullSync()` + `crates/kaset-core/src/db/*`

## Kontrak sync (sampaikan ke owner sebelum menambah entitas baru)

Setiap entitas yang disinkronkan wajib punya:

| Kolom | Fungsi |
|-------|--------|
| `client_uuid` | identitas satu-satunya, bukan nama |
| `updated_at` | penentu menang saat konflik |
| `deleted_at` | tombstone; hapus = isi kolom ini |

Aturan pull: jangan filter `deleted_at`; cocokkan lewat `client_uuid`; terapkan delete; terapkan update hanya jika `cloud.updated_at > local.updated_at`; jangan dedupe berbasis teks.

---

## Fase 1 — Identitas playlist: buang dedupe berbasis nama

**Bug:** dua playlist senama, salah satu hilang.
**Bukti:** `supabase.ts:293-300`, `:358-391`; `playlists.name` tidak unik (`0001_init.sql:14-19`).

- [ ] Hapus `seenLocalNames`
- [ ] Hapus pengelompokan `byName` + soft-delete massal
- [ ] Pembersihan duplikat warisan lama jadi fungsi sekali jalan (`sync_dedupe_v1`)
- [ ] Ekstrak helper murni ke `src/lib/syncPure.ts` + test

**Commit:** `fix(sync): identitas playlist hanya lewat uuid, bukan nama`

---

## Fase 2 — Tombstone: hapus harus tersinkron

**Bug:** hapus playlist/track/favorit muncul lagi setelah sync.
**Bukti:** `supabase.ts:289-495` (hanya upsert), `:355,419,476` (filter `deleted_at`), `playlist.rs:139,333`, `library.rs` `remove_favorite`, `0009_sync_metadata.sql` (kolom ada, tidak dipakai).

### 2a — Rust
- [ ] `delete` → `UPDATE ... SET deleted_at`
- [ ] `remove_track` → soft delete + rapatkan posisi
- [ ] `remove_favorite` → soft delete
- [ ] Semua query baca tambah `deleted_at IS NULL`
- [ ] Hidupkan kembali item = `deleted_at = NULL` saat upsert
- [ ] Test Rust: hapus → tak terlihat; tambah lagi → satu baris; hapus dua kali aman

### 2b — Push
- [ ] Payload playlist/track/favorit menyertakan `deleted_at`
- [ ] Sertakan tombstone ≤ 30 hari
- [ ] Tambah query daftar tombstone

### 2c — Pull
- [ ] Hapus filter `deleted_at`
- [ ] Baris bertombstone → purge lokal
- [ ] Urutan: pull dulu, push kemudian
- [ ] Job pembersih tombstone lokal > 30 hari

**Commit:** `fix(sync): tombstone untuk playlist, track, dan favorit` (3 commit)

---

## Fase 3 — Propagasi rename/deskripsi/cover

**Bug:** rename bolak-balik antar perangkat.
**Bukti:** `supabase.ts:393-411` tidak pernah `update_playlist`; `:310` selalu `nowIso`.

- [ ] Bandingkan `cp.updated_at` vs lokal
- [ ] Cloud lebih baru → `update_playlist`
- [ ] Push pakai timestamp lokal asli
- [ ] Test helper keputusan

**Commit:** `fix(sync): terapkan rename, deskripsi, dan cover dari cloud`

---

## Fase 4 — Preferences dua arah

**Bug:** komentar "last-write-wins", kenyataan push-only.
**Bukti:** `supabase.ts:600-627` tidak ada `.select()`.

- [ ] Pull `cloud_user_preferences` + bandingkan `updated_at`
- [ ] Terapkan `theme`, `accent`, `lang`, `quality` kalau cloud lebih baru
- [ ] Lacak `prefs_updated_at` lokal
- [ ] Test keputusan menang-kalah

**Commit:** `fix(sync): preferensi dua arah dengan last-write-wins sungguhan`

---

## Fase 5 — History: pertahankan waktu & multi-play

**Bug:** dedupe `videoId` saja; impor pakai waktu sekarang.
**Bukti:** `supabase.ts:528-544`; `played_at` dikirim di `:509` lalu dibuang.

- [ ] Command Rust `import_history` dengan `played_at` eksplisit
- [ ] Dedupe `${videoId}:${played_at}`
- [ ] Naikkan/paginasi limit pull
- [ ] Test Rust: dua baris `played_at` sama → idempoten

**Commit:** `fix(sync): pertahankan played_at dan multi-play pada riwayat`

---

## Fase 6 — Laporkan kegagalan sync

**Bug:** upsert gagal tetap dihitung sukses.
**Bukti:** `supabase.ts:344-347`, `:540`, `:492`.

- [ ] Periksa `error` tiap upsert
- [ ] `FullSyncResult.warnings: string[]`
- [ ] Pisahkan hitungan kirim vs terima
- [ ] Tampilkan warning di `syncStore.ts`

**Commit:** `fix(sync): laporkan kegagalan upsert dan pisahkan hitungan`

---

## Fase 7 — Dokumentasi & verifikasi akhir

- [ ] `docs/REVIEW-V2.md` bagian sync
- [ ] `docs/SYNC-CONTRACT.md` untuk owner
- [ ] Smoke test dua perangkat: hapus, rename, unfavorite, play, ganti tema

---

# Verifikasi (wajib lulus sebelum tutup item)

```bash
npm run lint
npm run typecheck
npm run format
npm test
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo fmt --manifest-path crates/kaset-core/Cargo.toml --check
cargo clippy -p kaset-core -p kaset --all-targets -- -D warnings
cargo test -p kaset-core -p kaset
npm audit --omit=dev
```

Tambahan:
- `grep -rn "fetch(" src/lib/updater.ts src/stores/updateStore.ts` → hanya `api.github.com`
- `git diff main -- src-tauri/tauri.conf.json` → `connect-src` tidak berubah

---

# Log Perubahan

- 3 Des 2026 — plan awal: 7 fase sync (#1–#6).
- 3 Des 2026 — tambah Bagian A (tindak lanjut review PR #29, temuan A1–A7), catat item review yang sudah beres (A8), dan status CI/Android yang belum terverifikasi.
- 3 Des 2026 — CI run `47097050839` hijau (frontend, rust, audit); build Android tetap belum diverifikasi compiler.
