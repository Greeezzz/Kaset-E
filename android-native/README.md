# Kaset Native Android (Tahap A1–A2)

UI native Android: Kotlin + Jetpack Compose + Media3 + `kaset-core` lewat UniFFI.
Fitur bisnis tetap di `crates/kaset-core`; tidak ada duplikasi logika.

## Struktur

- `app/` — modul Android, `applicationId = app.kaset.mobile`.
- `app/src/main/java/app/kaset/mobile/` — layar smoke test A1.
- `app/src/main/jniLibs/arm64-v8a/` — `libkaset_android_ffi.so` (dibuat CI, di-ignore).
- `app/src/main/java/app/kaset/mobile/kasetcore/` — binding Kotlin hasil generate
  UniFFI (dibuat CI, di-ignore).

## Prasyarat build

JDK 17, Android SDK 35, NDK 27.0.12077973, Rust target `aarch64-linux-android`,
dan `cargo-ndk`. Build lokal:

```bash
cargo ndk -t arm64-v8a -o android-native/app/src/main/jniLibs \
  build -p kaset-android-ffi --release

cargo run -p kaset-android-ffi --bin uniffi-bindgen -- \
  generate src:kaset-android-ffi --language kotlin \
  --out-dir android-native/app/src/main/java --no-format

gradle -p android-native assembleRelease
```

CI menjalankan hal yang sama di `.github/workflows/build-android-native.yml`
dan mengunggah `app-release.apk` (artifact `kaset-android-native-arm64`).
Release A1 memakai debug signing supaya bisa dipasang; keystore rilis menyusul.

## Catatan A1

- Hanya `arm64-v8a`; `minSdk 26`, `targetSdk`/`compileSdk 35`.
- `assembleRelease` memakai R8 (`isMinifyEnabled` + `isShrinkResources`) dengan
  aturan keep untuk UniFFI/JNA/Media3.
- Layar A2 memakai `KasetMediaService` (`MediaSessionService` + `ExoPlayer`):
  tap hasil pencarian = seluruh hasil jadi antrean, auto-next/retry/artwork/sleep
  timer berjalan native tanpa Activity.
- `resolveStream()`, playlist, lirik, `saveQueue`/`loadQueue`, dan `recordPlay`
  diekspos lewat UniFFI; antrean & riwayat memakai skema `kaset-core`.
- Sleep timer: Off / 15s (uji) / 15m / 30m; artwork di-downscale 256×256 JPEG.
