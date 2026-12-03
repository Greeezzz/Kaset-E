//! Unduh dan verifikasi berkas pembaruan **di luar WebView**.
//!
//! Kenapa tidak di frontend: `connect-src` CSP sengaja tidak memuat
//! `github.com`, dan GitHub membalas `302` ke
//! `release-assets.githubusercontent.com` yang tidak mengirim
//! `Access-Control-Allow-Origin`. Fetch `.sha256` dari WebView karena itu selalu
//! gagal. Daripada melonggarkan CSP (#4), checksum dan aset diunduh di Rust,
//! di-hash dengan `sha2`, lalu installer lokal dibuka lewat opener.
//!
//! Batas ukuran eksplisit dipakai supaya server yang disusupi tidak bisa
//! memaksa aplikasi mengunduh tanpa henti. Redirect dibatasi ke tiga host
//! GitHub/CDN yang memang dipakai alur rilis.

use std::path::{Path, PathBuf};

use reqwest::redirect::Policy;
use reqwest::Url;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::error::{AppError, AppResult};
use crate::http_client::new_client_builder;

/// Batas ukuran aset pembaruan (APK/MSI/DMG). Cukup longgar untuk build normal,
/// cukup ketat untuk menolak unduhan tak terbatas.
pub const MAKS_UNDUHAN: u64 = 300 * 1024 * 1024;

/// Batas ukuran berkas checksum. `.sha256` hanya berisi baris teks pendek.
pub const MAKS_CHECKSUM: u64 = 64 * 1024;

const AWALAN_ASET: &str = "/Greeezzz/Kaset-E/releases/download/";

/// Apakah URL aset rilis sah: https, host persis `github.com`, path di
/// `/Greeezzz/Kaset-E/releases/download/`, tanpa query/fragment.
pub fn url_aset_sah(url: &str) -> bool {
    let Ok(u) = Url::parse(url) else {
        return false;
    };
    if u.scheme() != "https" || u.host_str() != Some("github.com") {
        return false;
    }
    // Port/garis miring terbalik/query hanya menambah permukaan trik redirect.
    if u.port().is_some() || !u.username().is_empty() || u.password().is_some() {
        return false;
    }
    if u.query().is_some() || u.fragment().is_some() {
        return false;
    }
    let sisa = match u.path().strip_prefix(AWALAN_ASET) {
        Some(s) => s,
        None => return false,
    };
    !sisa.is_empty() && !sisa.ends_with('/')
}

/// Ambil hash untuk `nama_berkas` dari isi berkas `sha256sum`.
///
/// Format baris: `<64 hex><spasi><spasi><nama berkas>`. Nama berkas dicocokkan
/// persis (case-insensitive) supaya `SHA256SUMS` berisi banyak entri tidak bisa
/// diakali dengan entri berkas lain.
pub fn parse_sha256sum(isi: &str, nama_berkas: &str) -> Option<String> {
    let target = nama_berkas.trim();
    if target.is_empty() {
        return None;
    }

    for baris in isi.lines() {
        let baris = baris.trim();
        if baris.is_empty() || baris.starts_with('#') {
            continue;
        }
        let Some((hex, sisa)) = baris.split_once(char::is_whitespace) else {
            continue;
        };
        if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        // `sha256sum -b` menandai mode biner dengan `*` di depan nama.
        let nama = sisa.trim_start().trim_start_matches('*').trim();
        if nama.eq_ignore_ascii_case(target) {
            return Some(hex.to_ascii_lowercase());
        }
    }
    None
}

/// Nama berkas dari URL aset, atau `None` kalau berbahaya.
///
/// Pemanggil menyusun path cache, tapi nama dari URL tetap harus dibatasi:
/// path bersarang (`/a/b`), `..`, garis miring terbalik, atau `%2F` bisa
/// membuat berkas ditulis di luar direktori yang dimaksud.
pub fn nama_berkas_aman(url: &str) -> Option<String> {
    if !url_aset_sah(url) {
        return None;
    }
    // Backslash dinormalkan `url` menjadi `/`; tolak dari string mentahnya
    // supaya nama yang diekstrak tidak mengejutkan.
    if url.contains('\\') {
        return None;
    }
    let u = Url::parse(url).ok()?;
    // Struktur path: `.../download/<tag>/<nama berkas>`. Tag boleh bersarang,
    // tapi nama berkas selalu komponen terakhir.
    let nama = u.path_segments()?.next_back()?;
    if nama.is_empty() || nama == "." || nama == ".." || nama.contains("..") {
        return None;
    }
    if nama.contains('/') || nama.contains('\\') || nama.contains('%') || nama.contains(':') {
        return None;
    }
    if nama.contains('\0') {
        return None;
    }
    Some(nama.to_string())
}

/// Klien HTTP untuk unduhan pembaruan: batas waktu, allowlist redirect.
///
/// Dipakai jalur produksi dan test, supaya test redirect benar-benar menguji
/// kebijakan yang sama dengan yang berjalan saat unduhan.
fn klien_pembaruan() -> AppResult<reqwest::Client> {
    new_client_builder()
        // Tanpa batas ini, server yang berhenti mengirim byte di tengah aset
        // menggantung unduhan selamanya. `read_timeout` adalah jeda antar-byte,
        // bukan total unduhan, jadi 300 MB di koneksi lambat tetap boleh.
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(60))
        .redirect(Policy::custom(|attempt| {
            // Redirect GitHub menuju CDN aset. Hanya tiga host ini yang sah.
            const HOST_SAH: [&str; 3] = [
                "github.com",
                "release-assets.githubusercontent.com",
                "objects.githubusercontent.com",
            ];
            if attempt.previous().len() >= 10 {
                return attempt.error("terlalu banyak redirect");
            }
            match attempt.url().host_str() {
                Some(h) if HOST_SAH.contains(&h) => attempt.follow(),
                _ => attempt.error("redirect ke host tidak diizinkan"),
            }
        }))
        .build()
        .map_err(|e| AppError::Network(format!("gagal membuat HTTP client pembaruan: {e}")))
}

/// Unduh checksum lalu aset, verifikasi SHA-256, tulis atomik ke `tujuan`.
///
/// `batas` bisa diinjeksi dari test (mis. 1 KB) supaya batas ukuran teruji
/// tanpa mengunduh ratusan MB.
pub async fn unduh_terverifikasi(
    url_aset: &str,
    url_checksum: &str,
    tujuan: &Path,
    batas: u64,
) -> AppResult<()> {
    if !url_aset_sah(url_aset) {
        return Err(AppError::invalid("URL aset pembaruan tidak sah"));
    }
    if !url_aset_sah(url_checksum) {
        return Err(AppError::invalid("URL checksum pembaruan tidak sah"));
    }
    let nama = nama_berkas_aman(url_aset)
        .ok_or_else(|| AppError::invalid("nama berkas pembaruan tidak aman"))?;

    let client = klien_pembaruan()?;

    let checksum = ambil_terbatas(&client, url_checksum, MAKS_CHECKSUM).await?;
    let isi = String::from_utf8(checksum)
        .map_err(|_| AppError::invalid("berkas checksum pembaruan bukan teks UTF-8"))?;
    let harap = parse_sha256sum(&isi, &nama)
        .ok_or_else(|| AppError::invalid("berkas checksum tidak memuat hash untuk aset ini"))?;

    let part = path_part(tujuan);
    let nyata = match unduh_ke_part(&client, url_aset, batas, &part).await {
        Ok(hex) => hex,
        Err(e) => {
            buang_part(&part).await;
            return Err(e);
        }
    };
    if let Err(e) = cocokkan_hash(&nyata, &harap) {
        buang_part(&part).await;
        return Err(e);
    }

    // Rename di Windows gagal kalau tujuan sudah ada; pemanggil sudah
    // membersihkan direktori cache, tapi API ini tetap aman dipakai sendiri.
    let _ = tokio::fs::remove_file(tujuan).await;
    if let Err(e) = tokio::fs::rename(&part, tujuan).await {
        buang_part(&part).await;
        return Err(e.into());
    }
    Ok(())
}

/// Verifikasi byte yang sudah diunduh lalu tulis atomik ke `tujuan`.
///
/// Versi ini tidak menyentuh jaringan supaya perilaku batas ukuran, mismatch,
/// dan penulisan bisa diuji deterministik. Dipakai test; jalur produksi memakai
/// [`unduh_terverifikasi`] yang men-stream aset ke `.part`.
pub fn verifikasi_dan_tulis(
    bytes_aset: &[u8],
    isi_checksum: &str,
    nama_berkas: &str,
    tujuan: &Path,
    batas: u64,
) -> AppResult<()> {
    if bytes_aset.len() as u64 > batas {
        return Err(AppError::invalid(format!(
            "aset pembaruan melebihi batas {batas} byte"
        )));
    }
    let harap = parse_sha256sum(isi_checksum, nama_berkas)
        .ok_or_else(|| AppError::invalid("berkas checksum tidak memuat hash untuk aset ini"))?;
    let nyata = hex_dari(bytes_aset);
    cocokkan_hash(&nyata, &harap)?;

    let part = path_part(tujuan);
    std::fs::write(&part, bytes_aset)?;
    let _ = std::fs::remove_file(tujuan);
    if let Err(e) = std::fs::rename(&part, tujuan) {
        let _ = std::fs::remove_file(&part);
        return Err(e.into());
    }
    Ok(())
}

fn path_part(tujuan: &Path) -> PathBuf {
    let mut os = tujuan.as_os_str().to_os_string();
    os.push(".part");
    PathBuf::from(os)
}

async fn buang_part(part: &Path) {
    let _ = tokio::fs::remove_file(part).await;
}

fn hex_dari(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn cocokkan_hash(nyata: &str, harap: &str) -> AppResult<()> {
    if nyata.eq_ignore_ascii_case(harap) {
        return Ok(());
    }
    let awalan = |s: &str| s.chars().take(8).collect::<String>();
    Err(AppError::invalid(format!(
        "hash pembaruan tidak cocok; unduhan dibatalkan (diharapkan {}…, didapat {}…)",
        awalan(harap),
        awalan(nyata)
    )))
}

async fn ambil_terbatas(client: &reqwest::Client, url: &str, batas: u64) -> AppResult<Vec<u8>> {
    let res = client
        .get(url)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("gagal mengunduh berkas pembaruan: {e}")))?;
    if !res.status().is_success() {
        return Err(AppError::Network(format!(
            "berkas pembaruan HTTP {}",
            res.status()
        )));
    }
    if let Some(panjang) = res.content_length() {
        if panjang > batas {
            return Err(AppError::invalid(format!(
                "berkas pembaruan melebihi batas {batas} byte"
            )));
        }
    }
    let bytes = res
        .bytes()
        .await
        .map_err(|e| AppError::Network(format!("gagal membaca berkas pembaruan: {e}")))?;
    if bytes.len() as u64 > batas {
        return Err(AppError::invalid(format!(
            "berkas pembaruan melebihi batas {batas} byte"
        )));
    }
    Ok(bytes.to_vec())
}

/// Stream aset ke `part` sambil menghitung SHA-256; mengembalikan hex digest.
async fn unduh_ke_part(
    client: &reqwest::Client,
    url: &str,
    batas: u64,
    part: &Path,
) -> AppResult<String> {
    let mut res = client
        .get(url)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("gagal mengunduh aset pembaruan: {e}")))?;
    if !res.status().is_success() {
        return Err(AppError::Network(format!(
            "aset pembaruan HTTP {}",
            res.status()
        )));
    }
    if let Some(panjang) = res.content_length() {
        if panjang > batas {
            return Err(AppError::invalid(format!(
                "aset pembaruan melebihi batas {batas} byte"
            )));
        }
    }

    let mut berkas = tokio::fs::File::create(part).await?;
    let mut hasher = Sha256::new();
    let mut total = 0u64;

    loop {
        let potongan = match res.chunk().await {
            Ok(Some(c)) => c,
            Ok(None) => break,
            Err(e) => {
                drop(berkas);
                buang_part(part).await;
                return Err(AppError::Network(format!(
                    "gagal membaca aset pembaruan: {e}"
                )));
            }
        };

        total = total.saturating_add(potongan.len() as u64);
        if total > batas {
            drop(berkas);
            buang_part(part).await;
            return Err(AppError::invalid(format!(
                "aset pembaruan melebihi batas {batas} byte"
            )));
        }

        hasher.update(&potongan);
        if let Err(e) = berkas.write_all(&potongan).await {
            drop(berkas);
            buang_part(part).await;
            return Err(e.into());
        }
    }

    if let Err(e) = berkas.flush().await {
        drop(berkas);
        buang_part(part).await;
        return Err(e.into());
    }

    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha256_hex(bytes: &[u8]) -> String {
        hex_dari(bytes)
    }

    const ASET: &str =
        "https://github.com/Greeezzz/Kaset-E/releases/download/v0.2.0/Kaset_0.2.0_x64-setup.exe";

    #[test]
    fn url_aset_sah_menerima_aset_repo_dan_menolak_variasi_berbahaya() {
        assert!(url_aset_sah(ASET));
        assert!(url_aset_sah(&format!("{ASET}.sha256")));

        assert!(!url_aset_sah(&ASET.replace("https://", "http://")));
        assert!(!url_aset_sah(
            "https://evil.com/Greeezzz/Kaset-E/releases/download/v1/x.apk"
        ));
        assert!(!url_aset_sah(
            "https://github.com/Greeezzz/Kaset-E/releases/tag/v1"
        ));
        assert!(!url_aset_sah(&format!("{ASET}?x=1")));
        assert!(!url_aset_sah(&format!("{ASET}#frag")));
        assert!(!url_aset_sah(
            "https://github.com/someone/else/releases/download/v1/x.apk"
        ));
        assert!(!url_aset_sah(
            "https://github.com/Greeezzz/Kaset-E/releases/download/"
        ));
    }

    #[test]
    fn parse_sha256sum_mencocokkan_nama_berkas_dengan_benar() {
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        let isi = format!("{a}  Kaset.apk\n{b}  Kaset_0.2.0_x64-setup.exe\n");

        assert_eq!(
            parse_sha256sum(&isi, "Kaset_0.2.0_x64-setup.exe").as_deref(),
            Some(b.as_str())
        );
        assert_eq!(
            parse_sha256sum(&isi, "kaset_0.2.0_x64-SETUP.EXE").as_deref(),
            Some(b.as_str())
        );
        assert_eq!(parse_sha256sum(&isi, "Kaset.dmg"), None);
        assert_eq!(parse_sha256sum(&isi, ""), None);

        // Mode biner `sha256sum -b` memakai tanda bintang.
        assert_eq!(
            parse_sha256sum(&format!("{a} *Kaset.apk\n"), "Kaset.apk").as_deref(),
            Some(a.as_str())
        );

        // Hex tidak lengkap / bukan hex dilewati, bukan dianggap cocok.
        assert_eq!(parse_sha256sum("abc123  Kaset.apk\n", "Kaset.apk"), None);
        assert_eq!(
            parse_sha256sum(&format!("{}  Kaset.apk\n", "z".repeat(64)), "Kaset.apk"),
            None
        );

        // Entri berawalan path (`./nsis/Kaset.apk`) TIDAK cocok: aset diunggah
        // dengan nama dasar, dan pencocokan path akan menerima entri milik
        // berkas lain dengan nama sama di folder berbeda.
        assert_eq!(
            parse_sha256sum(&format!("{a}  ./nsis/Kaset.apk\n"), "Kaset.apk"),
            None
        );
    }

    #[test]
    fn nama_berkas_aman_menolak_path_berbahaya() {
        assert_eq!(
            nama_berkas_aman(ASET).as_deref(),
            Some("Kaset_0.2.0_x64-setup.exe")
        );
        assert_eq!(
            nama_berkas_aman(&format!("{ASET}.sha256")).as_deref(),
            Some("Kaset_0.2.0_x64-setup.exe.sha256")
        );

        assert_eq!(
            nama_berkas_aman("https://github.com/Greeezzz/Kaset-E/releases/download/v1/.."),
            None
        );
        assert_eq!(
            nama_berkas_aman("https://github.com/Greeezzz/Kaset-E/releases/download/v1/a%2Fb.exe"),
            None
        );
        assert_eq!(
            nama_berkas_aman("https://github.com/Greeezzz/Kaset-E/releases/download/v1/a\\b.exe"),
            None
        );
        assert_eq!(
            nama_berkas_aman("https://github.com/Greeezzz/Kaset-E/releases/download/v1/"),
            None
        );
    }

    #[test]
    fn verifikasi_dan_tulis_menerima_hash_yang_cocok() {
        let dir = tempfile::tempdir().expect("tempdir");
        let tujuan = dir.path().join("Kaset-setup.exe");
        let bytes = b"isi installer";
        let isi = format!("{}  Kaset-setup.exe\n", sha256_hex(bytes));

        verifikasi_dan_tulis(bytes, &isi, "Kaset-setup.exe", &tujuan, 1024)
            .expect("hash cocok harus lolos");

        assert_eq!(std::fs::read(&tujuan).expect("baca hasil"), bytes);
        assert!(!dir.path().join("Kaset-setup.exe.part").exists());
    }

    #[test]
    fn verifikasi_dan_tulis_menolak_hash_tidak_cocok_tanpa_sisa_berkas() {
        let dir = tempfile::tempdir().expect("tempdir");
        let tujuan = dir.path().join("Kaset-setup.exe");
        let isi = format!("{}  Kaset-setup.exe\n", sha256_hex(b"berkas lain"));

        let err = verifikasi_dan_tulis(b"isi installer", &isi, "Kaset-setup.exe", &tujuan, 1024)
            .expect_err("hash berbeda harus ditolak");
        assert!(err.to_string().contains("tidak cocok"), "{err}");

        assert!(!tujuan.exists());
        assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 0);
    }

    #[test]
    fn verifikasi_dan_tulis_menolak_aset_melebihi_batas_tanpa_sisa_berkas() {
        let dir = tempfile::tempdir().expect("tempdir");
        let tujuan = dir.path().join("Kaset-setup.exe");
        let bytes = b"1234567890";
        let isi = format!("{}  Kaset-setup.exe\n", sha256_hex(bytes));

        let err = verifikasi_dan_tulis(bytes, &isi, "Kaset-setup.exe", &tujuan, 4)
            .expect_err("batas harus ditegakkan");
        assert!(err.to_string().contains("batas"), "{err}");

        assert!(!tujuan.exists());
        assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 0);
    }

    #[test]
    fn verifikasi_dan_tulis_menolak_checksum_tanpa_entri_berkas_ini() {
        let dir = tempfile::tempdir().expect("tempdir");
        let tujuan = dir.path().join("Kaset-setup.exe");
        let isi = format!("{}  Kaset.dmg\n", sha256_hex(b"x"));

        let err = verifikasi_dan_tulis(b"x", &isi, "Kaset-setup.exe", &tujuan, 1024)
            .expect_err("entri berkas lain tidak boleh dipakai");
        assert!(err.to_string().contains("tidak memuat hash"), "{err}");
        assert_eq!(std::fs::read_dir(dir.path()).expect("dir").count(), 0);
    }

    /// Server HTTP mini di loopback: baca satu request, balas `200`, lalu tutup.
    /// Dipakai menguji jalur jaringan `unduh_ke_part` tanpa menyentuh GitHub.
    ///
    /// Request harus dibaca dulu sebelum socket ditutup: menutup koneksi dengan
    /// data masuk yang belum dibaca membuat Windows mengirim RST, bukan FIN,
    /// dan reqwest melihat `ConnectionAborted`.
    async fn layani_sekali(isi: Vec<u8>) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback");
        let alamat = listener.local_addr().expect("alamat");
        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                // Baca sampai akhir header, bukan satu `read`: request bisa
                // datang terpotong, dan menutup socket sebelum semua data
                // dibaca membuat Windows mengirim RST.
                let mut buf = Vec::new();
                let mut chunk = [0u8; 1024];
                loop {
                    match stream.read(&mut chunk).await {
                        Ok(0) => break,
                        Ok(n) => {
                            buf.extend_from_slice(&chunk[..n]);
                            if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() >= 64 * 1024 {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    isi.len()
                );
                let _ = stream.write_all(header.as_bytes()).await;
                let _ = stream.write_all(&isi).await;
                let _ = stream.shutdown().await;
            }
        });
        format!("http://{alamat}/aset")
    }

    /// Server HTTP mini yang membalas `302` ke `tujuan`, lalu tutup.
    async fn layani_redirect_sekali(tujuan: String) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback");
        let alamat = listener.local_addr().expect("alamat");
        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf).await;
                let header = format!(
                    "HTTP/1.1 302 Found\r\nLocation: {tujuan}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(header.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        });
        format!("http://{alamat}/x")
    }

    #[tokio::test]
    async fn klien_pembaruan_menolak_redirect_ke_host_tidak_diizinkan() {
        let tujuan = layani_sekali(Vec::new()).await;
        let url = layani_redirect_sekali(tujuan).await;
        let client = klien_pembaruan().expect("klien");

        let err = client
            .get(&url)
            .send()
            .await
            .expect_err("redirect ke host lain harus ditolak");
        assert!(err.to_string().contains("redirect"), "{err}");
    }

    #[tokio::test]
    async fn unduh_ke_part_menulis_dan_menghitung_hash() {
        let isi = b"isi installer dari server lokal".to_vec();
        let url = layani_sekali(isi.clone()).await;
        let client = crate::http_client::new_client().expect("klien");
        let dir = tempfile::tempdir().expect("tempdir");
        let part = dir.path().join("aset.part");

        let hex = unduh_ke_part(&client, &url, 1024, &part)
            .await
            .expect("unduhan harus berhasil");

        assert_eq!(hex, sha256_hex(&isi));
        assert_eq!(std::fs::read(&part).expect("baca part"), isi);
    }

    #[tokio::test]
    async fn unduh_ke_part_menolak_batas_dan_tidak_meninggalkan_part() {
        let isi = b"1234567890".to_vec();
        let url = layani_sekali(isi).await;
        let client = crate::http_client::new_client().expect("klien");
        let dir = tempfile::tempdir().expect("tempdir");
        let part = dir.path().join("aset.part");

        let err = unduh_ke_part(&client, &url, 4, &part)
            .await
            .expect_err("batas harus ditegakkan");
        assert!(err.to_string().contains("batas"), "{err}");
        assert!(!part.exists(), "berkas .part harus dibersihkan");
    }
}
