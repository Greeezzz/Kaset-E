//! Service gambar cover playlist kustom (DESIGN-LAYOUT §5).
//!
//! Semua pemrosesan gambar upload terjadi di sini, bukan di webview:
//! validasi tipe (magic bytes), batas ukuran file, crop tengah 1:1, resize ke
//! 512×512, lalu encode ulang sebagai JPEG. Hasilnya selalu file kecil yang
//! seragam — gambar mentah 20 MB dari kamera tidak pernah masuk folder data,
//! dan tidak ada base64 di SQLite.
//!
//! Modul ini murni (tanpa Tauri/DB) supaya validasi dan crop bisa diuji unit.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader, Limits};

use crate::error::{AppError, AppResult};

/// Batas ukuran file upload. Foto ponsel modern biasanya 2–8 MB.
pub const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024;
/// Sisi cover hasil akhir.
pub const COVER_SIZE: u32 = 512;
/// Batas dimensi decode, mencegah "decompression bomb" (PNG kecil yang
/// mengembang jadi gigabyte di memori).
const MAX_DIMENSION: u32 = 8192;
const JPEG_QUALITY: u8 = 82;

/// Bucket Supabase Storage untuk avatar akun dan cover playlist kustom.
pub const STORAGE_BUCKET: &str = "user-media";

/// Upload byte JPEG ke Supabase Storage (`user-media/{object_path}`) dengan
/// `x-upsert: true`, lalu mengembalikan public URL cache-busted `?v={ts_ms}`.
pub async fn upload_user_media(
    client: &reqwest::Client,
    supabase_url: &str,
    anon_key: &str,
    access_token: &str,
    object_path: &str,
    jpeg_bytes: Vec<u8>,
    ts_ms: i64,
) -> Result<String, String> {
    let base = supabase_url.trim_end_matches('/');
    let path = object_path.trim_start_matches('/');
    let url = format!("{base}/storage/v1/object/{STORAGE_BUCKET}/{path}");
    let resp = client
        .post(&url)
        .header("apikey", anon_key)
        .header("Authorization", format!("Bearer {access_token}"))
        .header("x-upsert", "true")
        .header("Content-Type", "image/jpeg")
        .body(jpeg_bytes)
        .send()
        .await
        .map_err(|e| format!("gagal upload media: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("upload media HTTP {}: {}", status.as_u16(), body));
    }
    Ok(format!(
        "{base}/storage/v1/object/public/{STORAGE_BUCKET}/{path}?v={ts_ms}"
    ))
}

/// Unduh byte gambar dari URL HTTPS (maks. 2 MB) untuk avatar / cover playlist.
pub async fn download_image_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://") {
        return Err("URL media harus https".into());
    }
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("gagal unduh media: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("unduh media HTTP {}", resp.status().as_u16()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("gagal baca body media: {e}"))?;
    if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
        return Err("ukuran media tidak valid".into());
    }
    Ok(bytes.to_vec())
}

/// Deteksi format dari magic bytes. Ekstensi nama file tidak dipercaya.
pub fn detect_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.len() >= 8 && bytes[..8] == [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A] {
        return Some(ImageFormat::Png);
    }
    if bytes.len() >= 3 && bytes[..3] == [0xFF, 0xD8, 0xFF] {
        return Some(ImageFormat::Jpeg);
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(ImageFormat::WebP);
    }
    None
}

/// Validasi input upload tanpa men-decode: ukuran dan tipe.
pub fn validate(bytes: &[u8]) -> AppResult<ImageFormat> {
    if bytes.is_empty() {
        return Err(AppError::invalid("file gambar kosong"));
    }
    if bytes.len() > MAX_UPLOAD_BYTES {
        return Err(AppError::invalid("gambar terlalu besar (maks 10 MB)"));
    }
    detect_format(bytes).ok_or_else(|| AppError::invalid("format gambar harus PNG, JPG, atau WebP"))
}

/// Crop tengah menjadi persegi, lalu resize ke `size`×`size`.
pub fn crop_square(img: &DynamicImage, size: u32) -> DynamicImage {
    let (w, h) = (img.width(), img.height());
    let side = w.min(h);
    let x = (w - side) / 2;
    let y = (h - side) / 2;
    img.crop_imm(x, y, side, side)
        .resize_exact(size, size, FilterType::Lanczos3)
}

/// Pipeline lengkap: validasi → decode (dengan batas) → crop 1:1 → resize →
/// encode JPEG. Mengembalikan byte JPEG siap tulis.
pub fn process(bytes: &[u8]) -> AppResult<Vec<u8>> {
    let format = validate(bytes)?;

    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    reader.limits(limits);

    let img = reader
        .decode()
        .map_err(|e| AppError::invalid(format!("gambar rusak atau tidak didukung: {e}")))?;
    if img.width() == 0 || img.height() == 0 {
        return Err(AppError::invalid("dimensi gambar tidak valid"));
    }

    // JPEG tidak punya alpha; ratakan ke RGB supaya PNG transparan tidak gagal.
    let square = crop_square(&img, COVER_SIZE).to_rgb8();

    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY);
    enc.encode_image(&square)
        .map_err(|e| AppError::invalid(format!("gagal menyimpan gambar: {e}")))?;
    Ok(out)
}

/// Pipeline crop interaktif 1:1: validasi → decode (dengan batas) →
/// crop persegi dengan posisi pusat `(center_x, center_y)` (ternormalisasi `0.0..=1.0`)
/// dan `zoom` (`1.0..=4.0`) → resize `COVER_SIZE×COVER_SIZE` → encode JPEG.
pub fn crop_and_encode(
    bytes: &[u8],
    center_x: f32,
    center_y: f32,
    zoom: f32,
) -> AppResult<Vec<u8>> {
    let format = validate(bytes)?;

    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    reader.limits(limits);

    let img = reader
        .decode()
        .map_err(|e| AppError::invalid(format!("gambar rusak atau tidak didukung: {e}")))?;
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 {
        return Err(AppError::invalid("dimensi gambar tidak valid"));
    }

    let z = zoom.clamp(1.0, 4.0);
    let side = ((w.min(h) as f32) / z)
        .round()
        .max(1.0)
        .min(w.min(h) as f32) as u32;
    let cx = center_x.clamp(0.0, 1.0) * (w as f32);
    let cy = center_y.clamp(0.0, 1.0) * (h as f32);
    let max_x = w.saturating_sub(side) as f32;
    let max_y = h.saturating_sub(side) as f32;
    let x = (cx - side as f32 / 2.0).clamp(0.0, max_x).round() as u32;
    let y = (cy - side as f32 / 2.0).clamp(0.0, max_y).round() as u32;

    let square = img
        .crop_imm(x, y, side, side)
        .resize_exact(COVER_SIZE, COVER_SIZE, FilterType::Lanczos3)
        .to_rgb8();

    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY);
    enc.encode_image(&square)
        .map_err(|e| AppError::invalid(format!("gagal menyimpan gambar: {e}")))?;
    Ok(out)
}

/// Baca dimensi `(width, height)` gambar valid tanpa meng-encode ulang.
pub fn read_dimensions(bytes: &[u8]) -> AppResult<(u32, u32)> {
    let format = validate(bytes)?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    reader.limits(limits);
    reader
        .into_dimensions()
        .map_err(|e| AppError::invalid(format!("gagal membaca dimensi gambar: {e}")))
}

/// Pipeline wallpaper desktop: validasi → decode (dengan batas) → downscale
/// mempertahankan rasio hingga lebar/tinggi maksimal `max_dim` (mis. 1920 px)
/// → encode JPEG ringan supaya VRAM tetap hemat saat dipakai sambil bermain game.
pub fn process_wallpaper(bytes: &[u8], max_dim: u32) -> AppResult<Vec<u8>> {
    let format = validate(bytes)?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    reader.limits(limits);

    let img = reader
        .decode()
        .map_err(|e| AppError::invalid(format!("gambar rusak atau tidak didukung: {e}")))?;
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 {
        return Err(AppError::invalid("dimensi gambar tidak valid"));
    }

    let resized = if w > max_dim || h > max_dim {
        img.resize(max_dim, max_dim, FilterType::Lanczos3)
    } else {
        img
    };
    let rgb = resized.to_rgb8();
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88);
    enc.encode_image(&rgb)
        .map_err(|e| AppError::invalid(format!("gagal menyimpan wallpaper: {e}")))?;
    Ok(out)
}

/// Nama file unik untuk cover playlist. UUID di nama file juga berfungsi
/// sebagai cache-buster: ganti cover → URL baru → webview tidak menampilkan
/// gambar lama dari cache.
pub fn file_name_for(playlist_id: i64) -> String {
    format!("p{playlist_id}-{}.jpg", uuid::Uuid::new_v4().simple())
}

/// Nama file harus sederhana (tanpa separator / `..`) sebelum digabung dengan
/// folder. Mencegah DB yang rusak menghapus file di luar folder cover.
pub fn is_safe_file_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\', ':'])
        && !name.contains("..")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

/// Buang prefix verbatim Windows (`\\?\`) agar path tetap kompatibel dengan
/// `convertFileSrc` / asset protocol scope Tauri di Windows.
fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(s) = path.to_str() {
            if let Some(stripped) = s.strip_prefix(r"\\?\") {
                if !stripped.starts_with("UNC\\") {
                    return PathBuf::from(stripped);
                }
            }
        }
    }
    path
}

/// Path absolut cover yang sudah ada di dalam `dir`, atau `None` kalau namanya
/// tidak aman, file belum ada, atau resolusi keluar dari folder `dir` (symlink traversal).
pub fn resolve(dir: &Path, name: &str) -> Option<PathBuf> {
    if !is_safe_file_name(name) {
        return None;
    }
    let dir_canon = std::fs::canonicalize(dir).ok()?;
    let candidate = dir_canon.join(name);
    let file_canon = std::fs::canonicalize(&candidate).ok()?;
    (file_canon != dir_canon && file_canon.starts_with(&dir_canon) && file_canon.is_file())
        .then(|| strip_verbatim_prefix(file_canon))
}

/// Tulis cover ke `dir/name` secara atomik (tulis `.part` lalu rename).
pub fn write(dir: &Path, name: &str, data: &[u8]) -> AppResult<PathBuf> {
    if !is_safe_file_name(name) {
        return Err(AppError::invalid("nama file cover tidak aman"));
    }
    std::fs::create_dir_all(dir)?;
    let dir_canon = std::fs::canonicalize(dir)?;
    let target = dir_canon.join(name);
    let tmp = dir_canon.join(format!("{name}.part"));

    // Tolak jika target atau file sementara adalah symlink yang sudah ditanam.
    for path in [&tmp, &target] {
        if let Ok(meta) = std::fs::symlink_metadata(path) {
            if meta.file_type().is_symlink() {
                return Err(AppError::invalid("nama file cover tidak aman"));
            }
        }
    }

    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, &target)?;
    Ok(strip_verbatim_prefix(target))
}

/// Hapus file cover lama. Gagal hapus hanya dicatat — berkas yatim lebih baik
/// daripada operasi pengguna yang gagal.
pub fn remove(dir: &Path, name: &str) {
    if let Some(p) = resolve(dir, name) {
        if let Err(e) = std::fs::remove_file(&p) {
            if e.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(path = %p.display(), error = %e, "gagal menghapus cover playlist lama");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb, Rgba};

    fn encode(img: &DynamicImage, fmt: ImageFormat) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        img.write_to(&mut buf, fmt).expect("encode");
        buf.into_inner()
    }

    /// Gambar lebar: kiri merah, tengah hijau, kanan biru (masing-masing 1/3).
    fn gambar_tiga_warna(w: u32, h: u32) -> DynamicImage {
        let buf = ImageBuffer::from_fn(w, h, |x, _| {
            if x < w / 3 {
                Rgb([255u8, 0, 0])
            } else if x < 2 * w / 3 {
                Rgb([0, 255, 0])
            } else {
                Rgb([0, 0, 255])
            }
        });
        DynamicImage::ImageRgb8(buf)
    }

    #[test]
    fn deteksi_format_dari_magic_bytes() {
        let png = encode(&gambar_tiga_warna(4, 4), ImageFormat::Png);
        let jpg = encode(&gambar_tiga_warna(4, 4), ImageFormat::Jpeg);
        assert_eq!(detect_format(&png), Some(ImageFormat::Png));
        assert_eq!(detect_format(&jpg), Some(ImageFormat::Jpeg));
        assert_eq!(
            detect_format(b"RIFF\0\0\0\0WEBPVP8 "),
            Some(ImageFormat::WebP)
        );
        assert_eq!(detect_format(b"GIF89a......"), None);
        assert_eq!(detect_format(b"<html>"), None);
    }

    #[test]
    fn validasi_menolak_kosong_besar_dan_bukan_gambar() {
        assert!(matches!(validate(&[]), Err(AppError::Invalid(_))));
        assert!(matches!(
            validate(b"bukan gambar sama sekali"),
            Err(AppError::Invalid(_))
        ));
        let mut besar = vec![0xFF, 0xD8, 0xFF];
        besar.resize(MAX_UPLOAD_BYTES + 1, 0);
        assert!(matches!(validate(&besar), Err(AppError::Invalid(_))));
    }

    #[test]
    fn crop_tengah_mengambil_bagian_tengah() {
        // 300x100 → crop 100x100 di tengah = seluruhnya hijau.
        let img = gambar_tiga_warna(300, 100);
        let out = crop_square(&img, 50).to_rgb8();
        assert_eq!(out.dimensions(), (50, 50));
        let px = out.get_pixel(25, 25);
        assert!(
            px[1] > 200 && px[0] < 50 && px[2] < 50,
            "tengah harus hijau: {px:?}"
        );
    }

    #[test]
    fn crop_gambar_tinggi_juga_persegi() {
        let img = DynamicImage::ImageRgb8(ImageBuffer::from_pixel(120, 400, Rgb([10u8, 20, 30])));
        let c = crop_square(&img, 64);
        assert_eq!((c.width(), c.height()), (64, 64));
    }

    #[test]
    fn process_menghasilkan_jpeg_512_persegi() {
        let png = encode(&gambar_tiga_warna(900, 300), ImageFormat::Png);
        let out = process(&png).expect("proses");
        assert_eq!(detect_format(&out), Some(ImageFormat::Jpeg));
        let decoded = image::load_from_memory(&out).expect("decode hasil");
        assert_eq!(
            (decoded.width(), decoded.height()),
            (COVER_SIZE, COVER_SIZE)
        );
    }

    #[test]
    fn process_png_transparan_tidak_gagal() {
        let img = DynamicImage::ImageRgba8(ImageBuffer::from_pixel(64, 64, Rgba([0u8, 0, 0, 0])));
        let png = encode(&img, ImageFormat::Png);
        assert!(process(&png).is_ok());
    }

    #[test]
    fn process_menolak_gambar_rusak() {
        // Header PNG valid, isi sampah.
        let mut rusak = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        rusak.extend_from_slice(&[0u8; 64]);
        assert!(matches!(process(&rusak), Err(AppError::Invalid(_))));
    }

    #[test]
    fn nama_file_aman() {
        assert!(is_safe_file_name(&file_name_for(7)));
        assert!(!is_safe_file_name("../kaset.db"));
        assert!(!is_safe_file_name("a/b.jpg"));
        assert!(!is_safe_file_name("C:\\x.jpg"));
        assert!(!is_safe_file_name("."));
        assert!(!is_safe_file_name(".hidden"));
        assert!(!is_safe_file_name(""));
    }

    #[cfg(unix)]
    #[test]
    fn resolve_mencegah_symlink_traversal() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().expect("tempdir");
        let target_dir = tempfile::tempdir().expect("target_dir");

        // Buat symlink di folder cover yang menembak ke luar
        let symlink_path = dir.path().join("evil.jpg");
        symlink(target_dir.path(), &symlink_path).expect("symlink");

        // resolve harus menolak karena canonicalize keluar dari dir
        let result = resolve(dir.path(), "evil.jpg");
        assert!(result.is_none(), "resolve harus menolak symlink traversal");
    }

    #[test]
    fn resolve_dan_write_menolak_path_tidak_aman() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(resolve(dir.path(), "../rahasia.jpg").is_none());
        assert!(resolve(dir.path(), "belum-ada.jpg").is_none());
        assert!(write(dir.path(), "../rahasia.jpg", b"x").is_err());
        assert!(write(dir.path(), ".hidden.jpg", b"x").is_err());

        // Direktori di dalam dir bukan file cover valid.
        std::fs::create_dir_all(dir.path().join("subdir")).expect("mkdir");
        assert!(resolve(dir.path(), "subdir").is_none());
    }

    #[test]
    fn tulis_dan_hapus_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let name = file_name_for(1);
        let p = write(dir.path(), &name, b"isi").expect("tulis");
        assert!(p.exists());
        assert!(!dir.path().join(format!("{name}.part")).exists());
        remove(dir.path(), &name);
        assert!(!p.exists());
        // Hapus file yang tidak ada tidak boleh panik.
        remove(dir.path(), &name);
    }

    #[test]
    fn crop_and_encode_menghasilkan_512_persegi_di_berbagai_zoom_dan_pan() {
        let img = image::RgbaImage::from_fn(400, 200, |x, _| {
            if x < 200 {
                image::Rgba([255, 0, 0, 255])
            } else {
                image::Rgba([0, 0, 255, 255])
            }
        });
        let mut png = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .expect("encode png");

        let (w, h) = read_dimensions(&png).expect("dims");
        assert_eq!((w, h), (400, 200));

        for (cx, cy, zoom) in [(0.0, 0.5, 1.0), (1.0, 0.5, 2.5), (0.5, 0.2, 4.0)] {
            let out = crop_and_encode(&png, cx, cy, zoom).expect("crop_and_encode");
            let decoded = image::load_from_memory(&out).expect("decode jpeg");
            assert_eq!(
                (decoded.width(), decoded.height()),
                (COVER_SIZE, COVER_SIZE)
            );
        }

        // Pan ke sisi kiri harus dominan merah, sisi kanan dominan biru.
        let kiri = image::load_from_memory(&crop_and_encode(&png, 0.1, 0.5, 2.0).unwrap())
            .unwrap()
            .to_rgb8();
        let pk = kiri.get_pixel(256, 256);
        assert!(pk[0] > pk[2], "sisi kiri harus merah: {pk:?}");

        let kanan = image::load_from_memory(&crop_and_encode(&png, 0.9, 0.5, 2.0).unwrap())
            .unwrap()
            .to_rgb8();
        let pr = kanan.get_pixel(256, 256);
        assert!(pr[2] > pr[0], "sisi kanan harus biru: {pr:?}");
    }
}
