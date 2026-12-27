# Panduan Setup Android App Links (`assetlinks.json`)

Agar tautan QR & share `https://kaset.cheloarchive.my.id/u/<handle>` langsung membuka aplikasi Android **Kaset** tanpa muncul pilihan browser (verified App Links), pasang berkas `web/profile/.well-known/assetlinks.json` yang berisi **SHA-256 certificate fingerprint asli** milik keystore APK yang kamu distribusikan.

> **Penting:** Jangan mengisi fingerprint palsu/dummy. Ambil fingerprint asli dari keystore release atau langsung dari APK hasil build GitHub Actions CI.

## 1. Informasi Package Android Kaset
- **`package_name`:** `app.kaset.mobile` (dari `android-native/app/build.gradle.kts`)
- **Domain:** `https://kaset.cheloarchive.my.id`
- **Path Prefix:** `/u/` (`android:autoVerify="true"` sudah terpasang di `AndroidManifest.xml`)
- **Fallback Custom Scheme:** `kaset://u/<handle>` (dipakai tombol **Buka di Kaset** di `web/profile/index.html`)

## 2. Cara Mengambil SHA-256 Fingerprint Asli

### Opsi A — Dari berkas Keystore Release (`.jks` / `.keystore`)
```bash
keytool -list -v -keystore /path/ke/release.keystore -alias <ANDROID_KEY_ALIAS>
```
Salin baris **`SHA256:`** (format `AA:BB:CC:...`, 32 pasang hex dipisah titik dua).

### Opsi B — Langsung dari APK hasil build GitHub Actions CI (Debug maupun Release)
```bash
keytool -printcert -jarfile Kaset-android-release.apk
```
atau memakai `apksigner` (Android Build Tools):
```bash
apksigner verify --print-certs Kaset-android-release.apk
```
(Jika ingin App Links juga terverifikasi di **APK Debug CI**, kamu boleh memasukkan **kedua** fingerprint — release dan debug — ke dalam array `sha256_cert_fingerprints`.)

## 3. Isi `web/profile/.well-known/assetlinks.json`
Ganti `<TEMPEL_SHA256_RELEASE_DI_SINI>` dengan hasil perintah di atas lalu deploy folder `web/profile/` ke `kaset.cheloarchive.my.id`:

```json
[
  {
    "relation": ["delegate_permission/common.handle_all_urls"],
    "target": {
      "namespace": "android_app",
      "package_name": "app.kaset.mobile",
      "sha256_cert_fingerprints": [
        "<TEMPEL_SHA256_RELEASE_DI_SINI>"
      ]
    }
  }
]
```

## 4. Verifikasi Setelah Deploy
1. Pastikan URL dapat diakses dengan `Content-Type: application/json` dan status HTTP `200` (tanpa redirect):
   `https://kaset.cheloarchive.my.id/.well-known/assetlinks.json`
2. Cek verifikasi Google Digital Asset Links:
   `https://digitalassetlinks.googleapis.com/v1/statements:list?source.web.site=https://kaset.cheloarchive.my.id&relation=delegate_permission/common.handle_all_urls`
3. Uji di ponsel Android lewat ADB:
   ```bash
   adb shell pm get-app-links app.kaset.mobile
   adb shell am start -a android.intent.action.VIEW -d "https://kaset.cheloarchive.my.id/u/chelo"
   ```
