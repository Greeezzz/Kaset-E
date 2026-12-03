# RELEASE — Kaset

Distribusi **hanya lewat GitHub Releases**. Tidak ke Play Store.

## 1. Alur Rilis

1. Update versi di `package.json`, `src-tauri/Cargo.toml`, dan `src-tauri/tauri.conf.json`.
2. Commit, lalu buat tag: `git tag v0.1.0 && git push origin v0.1.0`.
3. GitHub Actions membangun semua platform dan membuat **draft release**.
4. Cek artefak, tulis catatan rilis, lalu publish.

## 2. Artefak

| Platform | Format |
|----------|--------|
| Windows | `.msi` / `.exe` |
| Linux | `.AppImage`, `.deb` |
| macOS | `.dmg` (belum signed; pengguna perlu klik kanan → Open) |
| Android | `.apk` (signed) |

## 3. Workflow CI (`.github/workflows/ci.yml`)

Tiga job, semuanya `permissions: contents: read`:

| Job | Isi |
|-----|-----|
| `Frontend (lint, typecheck, build)` | `npm ci --ignore-scripts`, `npm run lint`, `npm run typecheck`, `npm run format`, `npm test`, `npm run build` |
| `Rust (fmt, clippy, test)` | `cargo fmt --check` untuk `src-tauri` dan `crates/kaset-core`, `cargo clippy -p kaset-core -p kaset --all-targets -- -D warnings`, `cargo test -p kaset-core -p kaset` |
| `Dependency audit` | `npm audit --omit=dev` (wajib lulus), `npm audit` dan `cargo audit` (informasional) |

`--workspace` sengaja tidak dipakai karena `kaset-desktop` (GPUI) belum dibangun di Linux.

## 4. Workflow Rilis Desktop (`.github/workflows/release-desktop.yml`)

- Trigger: push tag `v*`, plus `workflow_dispatch` (isi `tag` dengan tag yang rilisnya sudah ada).
- Matrix: `ubuntu-22.04`, `windows-latest`, `macos-latest`; `fail-fast: false`.
- Langkah: checkout → Node 22 (cache npm) → Rust stable → cache → dependensi Linux (khusus Ubuntu) → `npm ci --ignore-scripts` → `tauri-apps/tauri-action` dengan `releaseDraft: true`.
- Setelah build, workflow membuat `<installer>.sha256` untuk setiap `.msi`, `.exe`, `.dmg`, `.AppImage`, dan `.deb` di `src-tauri/target/release/bundle`, lalu mengunggahnya ke rilis draft dengan `gh release upload`.

**Kewajiban:** setiap installer desktop yang diunggah harus punya pasangan `<nama-aset>.sha256`. Updater di aplikasi hanya memakai checksum yang namanya berawalan nama aset (atau berkas daftar `SHA256SUMS`), jadi checksum milik platform lain tidak akan dipakai.

> Versi action dipin ke commit SHA, bukan tag. Perbarui SHA dan komentarnya saat memperbarui action.

APK Android dibangun oleh workflow terpisah, `.github/workflows/build-android.yml`, dan diunggah ke rilis yang sama (lihat bagian 5).

## 5. Build Android

Tambahkan job terpisah yang:

1. Setup JDK 17, Android SDK + NDK.
2. Tambah target Rust Android (`aarch64-linux-android`, dst.).
3. Jalankan `npm run tauri android build`.
4. Tanda tangani APK dengan keystore dari secrets.
5. Upload APK ke release yang sama (`gh release upload`).

**Secrets yang dibutuhkan:**

| Secret | Isi |
|--------|-----|
| `ANDROID_KEYSTORE_BASE64` | keystore yang di-encode base64 |
| `ANDROID_KEYSTORE_PASSWORD` | password keystore |
| `ANDROID_KEY_ALIAS` | alias key |
| `ANDROID_KEY_PASSWORD` | password key |

Membuat keystore (sekali saja, simpan baik-baik):

```bash
keytool -genkey -v -keystore kaset.jks -keyalg RSA -keysize 2048 \
  -validity 10000 -alias kaset
```

> **Jangan hilangkan keystore.** Tanpa keystore yang sama, update APK tidak bisa dipasang di atas versi lama. Simpan salinan di tempat aman di luar repo. **Jangan pernah commit keystore ke Git.**

## 6. Update Aplikasi

- **Desktop:** pakai plugin updater Tauri (butuh pasangan kunci untuk menandatangani update; simpan private key di secrets).
- **Android:** cek versi terbaru via GitHub Releases API, tampilkan tombol "Unduh pembaruan" yang membuka halaman rilis. Alternatif: pengguna memakai **Obtainium** yang otomatis memantau GitHub Releases.

## 7. README Wajib Memuat

- Deskripsi singkat + screenshot
- Cara instal per platform
- **Disclaimer:** proyek pribadi/edukasi, tidak berafiliasi dengan Google/YouTube, pengguna bertanggung jawab atas pemakaiannya
- Cara build dari source
- Cara kontribusi
- Lisensi

## 8. Pertimbangan Hukum dan Risiko Repo

- Jangan menyertakan binary ekstraktor pihak ketiga di repo.
- Jangan pakai logo atau nama YouTube/YouTube Music sebagai nama atau ikon aplikasi.
- Jangan sertakan fitur yang bertujuan menghindari pembayaran atau DRM secara eksplisit di materi promosi.
- Jika ada surat takedown, repo mungkin perlu diturunkan; simpan salinan lokal.
