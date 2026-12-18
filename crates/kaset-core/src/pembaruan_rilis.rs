//! Cek rilis GitHub + pemilihan aset (D3/A7).
//!
//! Modul ini hanya membaca API dan memilih berkas; unduhan serta verifikasi
//! SHA-256 tetap di `pembaruan` (`unduh_terverifikasi`) supaya jalur keamanan
//! hanya ada satu. Pemisahan ini membuat pemilihan aset/versi bisa diuji tanpa
//! jaringan.

use std::cmp::Ordering;

use reqwest::Url;
use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::http_client::new_client_builder;
use crate::pembaruan::url_aset_sah;

/// Repo rilis resmi. Hard-coded (bukan input pengguna) supaya API dan aset
/// tidak bisa diarahkan ke repo lain lewat settings/FFI.
pub const REPO_OWNER: &str = "Greeezzz";
pub const REPO_NAME: &str = "Kaset-E";
const API_RILIS: &str = "https://api.github.com/repos/Greeezzz/Kaset-E/releases/latest";

/// Satu aset rilis. `browser_download_url` divalidasi sebelum dipakai.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct AsetRilis {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: Option<u64>,
}

/// Data minimum dari `GET /repos/.../releases/latest`.
#[derive(Debug, Clone, Deserialize)]
pub struct RilisApi {
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    pub html_url: String,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub assets: Vec<AsetRilis>,
}

/// Target unduhan. Android disertakan supaya A7 tinggal memakai fungsi yang
/// sama; desktop hanya memakai `Windows`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Android,
}

impl Platform {
    pub fn dari_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "android" | "apk" => Self::Android,
            _ => Self::Windows,
        }
    }
}

/// Hasil siap tampil di UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfoPembaruan {
    pub versi_sekarang: String,
    pub versi_terbaru: String,
    pub tersedia: bool,
    pub catatan: String,
    pub halaman_rilis: String,
    pub diterbitkan: Option<String>,
    pub aset: Option<AsetRilis>,
    pub checksum: Option<AsetRilis>,
}

/// Bandingkan semver sederhana (`v1.2.3`, `1.2.3-beta.1`).
///
/// Pre-release selalu lebih kecil daripada rilis stabil dengan nomor sama,
/// sesuai semver. Bagian numerik hilang dianggap 0.
pub fn bandingkan_versi(a: &str, b: &str) -> Ordering {
    fn inti(v: &str) -> ([u64; 3], bool) {
        let bersih = v.trim().trim_start_matches(['v', 'V']);
        let pra = bersih.contains('-');
        let dasar = bersih.split('-').next().unwrap_or("");
        let mut out = [0u64; 3];
        for (i, p) in dasar.split('.').take(3).enumerate() {
            out[i] = p.parse().unwrap_or(0);
        }
        (out, pra)
    }
    let (a3, a_pra) = inti(a);
    let (b3, b_pra) = inti(b);
    match a3.cmp(&b3) {
        Ordering::Equal => match (a_pra, b_pra) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            _ => Ordering::Equal,
        },
        lain => lain,
    }
}

/// Halaman rilis harus https + host `github.com` + path repo ini.
pub fn url_rilis_sah(url: &str) -> bool {
    let Ok(u) = Url::parse(url) else {
        return false;
    };
    u.scheme() == "https"
        && u.host_str() == Some("github.com")
        && u.port().is_none()
        && u.query().is_none()
        && u.fragment().is_none()
        && u.path()
            .starts_with(&format!("/{REPO_OWNER}/{REPO_NAME}/releases/"))
}

/// Pilih installer yang cocok: installer `.exe` (`*-setup.exe` atau `*-setup-*.exe`,
/// bukan portabel) → `.msi` untuk Windows, APK (non-unsigned) untuk Android.
///
/// `.exe` polos tanpa kata `setup` sengaja tidak dipakai sebagai fallback:
/// di halaman rilis bisa ada biner lain (portable, helper, update sig) yang
/// bukan installer.
pub fn pilih_aset(assets: &[AsetRilis], platform: Platform) -> Option<AsetRilis> {
    let cocok = |a: &&AsetRilis, akhiran: &str| {
        a.name.to_ascii_lowercase().ends_with(akhiran) && url_aset_sah(&a.browser_download_url)
    };
    let cocok_setup_exe = |a: &&AsetRilis| {
        let lower = a.name.to_ascii_lowercase();
        (lower.ends_with("-setup.exe")
            || (lower.contains("setup") && lower.ends_with(".exe") && !lower.contains("portable")))
            && url_aset_sah(&a.browser_download_url)
    };
    match platform {
        Platform::Windows => assets
            .iter()
            .find(|a| cocok(a, "-setup.exe"))
            .or_else(|| assets.iter().find(|a| cocok_setup_exe(a)))
            .or_else(|| assets.iter().find(|a| cocok(a, ".msi")))
            .cloned(),
        Platform::Android => assets
            .iter()
            .find(|a| cocok(a, ".apk") && !a.name.to_ascii_lowercase().contains("unsigned"))
            .or_else(|| assets.iter().find(|a| cocok(a, ".apk")))
            .cloned(),
    }
}

/// Pilih berkas checksum pasangan aset: `<aset>.sha256`, satu-satunya berkas
/// berawalan nama aset, atau daftar umum (`SHA256SUMS`, `checksums.txt`).
pub fn pilih_checksum(assets: &[AsetRilis], nama_aset: &str) -> Option<AsetRilis> {
    let dasar = nama_aset.to_ascii_lowercase();
    let daftar = |n: &str| {
        matches!(
            n.to_ascii_lowercase().as_str(),
            "sha256sums" | "sha256sums.txt" | "sha256sums.sha256" | "checksums.txt"
        )
    };
    let sha: Vec<&AsetRilis> = assets
        .iter()
        .filter(|a| {
            let n = a.name.to_ascii_lowercase();
            (n.ends_with(".sha256") || daftar(&n)) && url_aset_sah(&a.browser_download_url)
        })
        .collect();
    let pilih = sha
        .iter()
        .find(|a| a.name.to_ascii_lowercase() == format!("{dasar}.sha256"))
        .copied()
        .or_else(|| {
            (sha.len() == 1
                && sha[0]
                    .name
                    .to_ascii_lowercase()
                    .starts_with(&format!("{dasar}.")))
            .then(|| sha[0])
        })
        .or_else(|| sha.iter().find(|a| daftar(&a.name)).copied());
    pilih.cloned()
}

/// Cek rilis terbaru. `versi_sekarang` dibandingkan semver; hasil selalu
/// membawa `versi_terbaru` walau tidak ada pembaruan.
pub async fn cek_rilis_terbaru(
    versi_sekarang: &str,
    platform: Platform,
) -> AppResult<InfoPembaruan> {
    let client = new_client_builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .read_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| AppError::Network(format!("gagal membuat HTTP client pembaruan: {e}")))?;
    let resp = client
        .get(API_RILIS)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "Kaset-Desktop")
        .send()
        .await
        .map_err(|e| AppError::Network(format!("gagal menghubungi GitHub: {e}")))?;
    let status = resp.status();
    let teks = resp.text().await.unwrap_or_default();
    if status.as_u16() == 403 || status.as_u16() == 429 {
        return Err(AppError::Network(
            "GitHub membatasi permintaan (rate limit). Coba lagi nanti.".into(),
        ));
    }
    if !status.is_success() {
        return Err(AppError::Network(format!(
            "GitHub membalas {status} saat memeriksa rilis"
        )));
    }
    let rilis: RilisApi = serde_json::from_str(&teks)
        .map_err(|e| AppError::Network(format!("respons rilis tidak valid: {e}")))?;
    Ok(info_dari_rilis(versi_sekarang, platform, rilis))
}

/// Bersihkan body release notes GitHub dari sintaks Markdown mentah (`###`, `**`,
/// `-`, dsb.) dan lewati judul generik seperti `Unduhan & Instalasi` agar banner
/// update menampilkan ringkasan perubahan yang bersih.
pub fn bersihkan_ringkasan_rilis(raw: &str) -> String {
    let mut baris_bersih = Vec::new();
    for line in raw.lines() {
        let mut s = line.trim();
        if s.is_empty() {
            continue;
        }
        // Lewati garis pemisah markdown (---, ***, ___)
        if s.len() >= 3 && s.chars().all(|c| matches!(c, '-' | '*' | '_' | '=' | ' ')) {
            continue;
        }
        // Kupas heading (#), blockquote (>), dan bullet (-, *, •)
        while let Some(rest) = s
            .strip_prefix('#')
            .or_else(|| s.strip_prefix('>'))
            .or_else(|| s.strip_prefix("- "))
            .or_else(|| s.strip_prefix("* "))
            .or_else(|| s.strip_prefix("• "))
        {
            s = rest.trim_start();
        }
        let cleaned = s
            .replace("**", "")
            .replace("__", "")
            .replace('`', "")
            .trim()
            .to_string();
        if cleaned.is_empty() {
            continue;
        }
        let lower = cleaned.to_ascii_lowercase();
        let generik = lower == "unduhan & instalasi"
            || lower == "unduhan dan instalasi"
            || lower == "download & installation"
            || lower == "downloads"
            || lower == "instalasi"
            || lower == "installation"
            || lower == "verifikasi checksum"
            || lower == "checksum"
            || lower == "catatan rilis"
            || lower == "release notes"
            || lower == "what's changed"
            || lower.starts_with("full changelog:");
        if generik {
            continue;
        }
        baris_bersih.push(cleaned);
        if baris_bersih.len() >= 3 {
            break;
        }
    }
    baris_bersih.join(" · ")
}

/// Petakan data API ke `InfoPembaruan` (tanpa jaringan; dipakai test).
pub fn info_dari_rilis(versi_sekarang: &str, platform: Platform, r: RilisApi) -> InfoPembaruan {
    let aset = pilih_aset(&r.assets, platform);
    let checksum = aset
        .as_ref()
        .and_then(|a| pilih_checksum(&r.assets, &a.name));
    let versi_sekarang_bersih = versi_sekarang.trim().trim_start_matches(['v', 'V']);
    let versi_terbaru_bersih = r.tag_name.trim().trim_start_matches(['v', 'V']);
    InfoPembaruan {
        versi_sekarang: versi_sekarang_bersih.to_string(),
        versi_terbaru: versi_terbaru_bersih.to_string(),
        tersedia: bandingkan_versi(versi_terbaru_bersih, versi_sekarang_bersih)
            == Ordering::Greater,
        catatan: bersihkan_ringkasan_rilis(&r.body.unwrap_or_default()),
        halaman_rilis: if url_rilis_sah(&r.html_url) {
            r.html_url
        } else {
            format!("https://github.com/{REPO_OWNER}/{REPO_NAME}/releases")
        },
        diterbitkan: r.published_at,
        aset,
        checksum,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aset(nama: &str) -> AsetRilis {
        AsetRilis {
            name: nama.into(),
            browser_download_url: format!(
                "https://github.com/Greeezzz/Kaset-E/releases/download/v1.2.3/{nama}"
            ),
            size: Some(10),
        }
    }

    #[test]
    fn semver_urutan_dan_prerelease() {
        assert_eq!(bandingkan_versi("v1.2.3", "1.2.4"), Ordering::Less);
        assert_eq!(bandingkan_versi("1.3.0", "v1.2.9"), Ordering::Greater);
        assert_eq!(bandingkan_versi("v1.0", "1.0.0"), Ordering::Equal);
        assert_eq!(
            bandingkan_versi("1.2.3-beta.1", "1.2.3"),
            Ordering::Less,
            "prerelease lebih kecil"
        );
        assert_eq!(bandingkan_versi("v2", "2.0.0"), Ordering::Equal);
    }

    #[test]
    fn tolak_url_rilis_dan_aset_berbahaya() {
        assert!(url_rilis_sah(
            "https://github.com/Greeezzz/Kaset-E/releases/tag/v1.2.3"
        ));
        for buruk in [
            "http://github.com/Greeezzz/Kaset-E/releases/tag/v1.2.3",
            "https://evil.com/Greeezzz/Kaset-E/releases/tag/v1.2.3",
            "https://github.com/Greeezzz/Lain/releases/tag/v1",
            "https://github.com/Greeezzz/Kaset-E/releases/tag/v1?x=1",
        ] {
            assert!(!url_rilis_sah(buruk), "{buruk} harus ditolak");
        }
        assert!(url_aset_sah(
            "https://github.com/Greeezzz/Kaset-E/releases/download/v1/kaset-setup.exe"
        ));
        for buruk in [
            "https://objects.githubusercontent.com/a.exe",
            "https://github.com/evil/repo/releases/download/v1/a.exe",
            "http://github.com/Greeezzz/Kaset-E/releases/download/v1/a.exe",
        ] {
            assert!(!url_aset_sah(buruk), "{buruk} harus ditolak");
        }
    }

    #[test]
    fn pilih_aset_per_platform() {
        let daftar = vec![
            aset("kaset_1.2.3_amd64.deb"),
            aset("Kaset_1.2.3_x64-setup.exe"),
        ];
        let w = pilih_aset(&daftar, Platform::Windows).unwrap();
        assert_eq!(w.name, "Kaset_1.2.3_x64-setup.exe");

        let apk = vec![aset("kaset-release-unsigned.apk"), aset("kaset-arm64.apk")];
        assert_eq!(
            pilih_aset(&apk, Platform::Android).unwrap().name,
            "kaset-arm64.apk"
        );
    }

    #[test]
    fn windows_tidak_memakai_exe_polos_sebagai_installer() {
        // Biner portable/helper di halaman rilis bukan installer.
        let hanya_exe = vec![aset("Kaset_1.2.3_x64.exe")];
        assert!(
            pilih_aset(&hanya_exe, Platform::Windows).is_none(),
            "exe polos tidak boleh dipilih"
        );

        let ada_msi = vec![
            aset("Kaset_1.2.3_x64.exe"),
            aset("Kaset_1.2.3_x64_en-US.msi"),
        ];
        assert_eq!(
            pilih_aset(&ada_msi, Platform::Windows).unwrap().name,
            "Kaset_1.2.3_x64_en-US.msi"
        );

        let inno_x64 = vec![
            aset("Kaset-Portable-1.0.0-x64.zip"),
            aset("Kaset-Setup-1.0.0-x64.exe"),
            aset("SHA256SUMS.txt"),
        ];
        let win = pilih_aset(&inno_x64, Platform::Windows).unwrap();
        assert_eq!(win.name, "Kaset-Setup-1.0.0-x64.exe");
        assert_eq!(
            pilih_checksum(&inno_x64, &win.name).unwrap().name,
            "SHA256SUMS.txt"
        );
    }

    #[test]
    fn checksum_persis_dan_daftar_umum() {
        let daftar = vec![
            aset("Kaset_1.2.3_x64-setup.exe"),
            aset("Kaset_1.2.3_x64-setup.exe.sha256"),
            aset("SHA256SUMS"),
        ];
        assert_eq!(
            pilih_checksum(&daftar, "Kaset_1.2.3_x64-setup.exe")
                .unwrap()
                .name,
            "Kaset_1.2.3_x64-setup.exe.sha256"
        );
        let umum = vec![aset("Kaset_1.2.3_x64-setup.exe"), aset("checksums.txt")];
        assert_eq!(
            pilih_checksum(&umum, "Kaset_1.2.3_x64-setup.exe")
                .unwrap()
                .name,
            "checksums.txt"
        );
        assert!(pilih_checksum(&[aset("x.exe")], "x.exe").is_none());
    }

    #[test]
    fn info_rilis_memilih_aset_dan_menolak_halaman_asing() {
        let r = RilisApi {
            tag_name: "v9.9.9".into(),
            name: Some("Rilis".into()),
            body: Some("catatan".into()),
            html_url: "https://evil.example/x".into(),
            published_at: None,
            assets: vec![aset("Kaset_9.9.9_x64-setup.exe")],
        };
        let i = info_dari_rilis("1.0.0", Platform::Windows, r);
        assert!(i.tersedia);
        assert_eq!(i.versi_terbaru, "9.9.9");
        assert_eq!(i.aset.unwrap().name, "Kaset_9.9.9_x64-setup.exe");
        assert!(i
            .halaman_rilis
            .starts_with("https://github.com/Greeezzz/Kaset-E/"));
    }

    #[test]
    fn versi_sama_atau_lebih_lama_tidak_menampilkan_banner() {
        let r = RilisApi {
            tag_name: "v1.4.1".into(),
            name: None,
            body: Some(
                "### Unduhan & Instalasi\n- **Perbaikan** banner update\n- Border profil baru"
                    .into(),
            ),
            html_url: "https://github.com/Greeezzz/Kaset-E/releases/tag/v1.4.1".into(),
            published_at: None,
            assets: vec![aset("Kaset-1.4.1-arm64.apk")],
        };
        let sama = info_dari_rilis("1.4.1", Platform::Android, r.clone());
        assert!(!sama.tersedia);
        assert_eq!(sama.catatan, "Perbaikan banner update · Border profil baru");

        let lebih_baru = info_dari_rilis("v1.4.2", Platform::Android, r);
        assert!(!lebih_baru.tersedia);
    }
}
