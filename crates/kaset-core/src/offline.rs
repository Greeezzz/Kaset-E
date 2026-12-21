//! Mesin unduhan offline (Phase 4B-1).
//!
//! Menyimpan stream audio ASLI dari resolver tanpa re-encode: `audio/mp4` →
//! `.m4a`, `audio/webm` → `.webm`, selain itu `.audio`. Penulisan atomik:
//! unduh ke `<nama>.part`, verifikasi ukuran, lalu `rename` ke nama final.
//! File `.part` selalu dibersihkan saat gagal/batal.
//!
//! Tidak ada FFmpeg dan tidak ada konversi MP3 — apa pun yang dikirim server,
//! itu yang diputar ulang secara lokal.

use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use tokio::io::{AsyncSeekExt, AsyncWriteExt};

use crate::db::offline::{self, OfflineDownload, UnduhanBaru};
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::models::ResolvedStream;
use crate::unduh::{rentang_byte, CHUNK_UNDUH, MAKS_PARALEL};

/// Hasil lookup lokal untuk player (local-first).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineAudioFile {
    pub path: PathBuf,
    pub mime_type: String,
    pub file_size_bytes: u64,
}

/// Ekstensi file sesuai MIME asli server.
pub fn ekstensi_dari_mime(mime: &str) -> &'static str {
    let m = mime.to_ascii_lowercase();
    if m.contains("mp4") || m.contains("m4a") {
        "m4a"
    } else if m.contains("webm") {
        "webm"
    } else if m.contains("mpeg") || m.contains("mp3") {
        "mp3"
    } else {
        "audio"
    }
}

/// `video_id` YouTube aman dipakai sebagai nama file: 1-64 karakter
/// `[A-Za-z0-9_-]`. Menolak `.`, `..`, dan pemisah path.
pub fn video_id_aman(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Nama file relatif di `<data_dir>/downloads`, mis. `Lur-rvf6A1c.m4a`.
pub fn nama_file_unduhan(video_id: &str, mime: &str) -> Option<String> {
    video_id_aman(video_id).then(|| format!("{video_id}.{}", ekstensi_dari_mime(mime)))
}

/// Callback progres: `(terunduh, total_opsional)`.
pub type Progres<'a> = &'a (dyn Fn(u64, Option<u64>) + Send + Sync);

fn batal_err() -> AppError {
    AppError::stream("unduhan dibatalkan", false)
}

/// Unduh `url` ke `path` dengan chunk paralel `Range`.
///
/// - Server mendukung range (206): chunk pertama 0..CHUNK-1 menentukan total,
///   sisanya diunduh paralel `MAKS_PARALEL` koneksi.
/// - Server mengabaikan range (200): body penuh ditulis sekuensial.
///
/// Mengembalikan ukuran byte yang ditulis. Pemanggil yang mengurus rename.
async fn unduh_ke_part(
    client: &reqwest::Client,
    url: &str,
    user_agent: Option<&str>,
    part: &Path,
    batal: &AtomicBool,
    progres: Progres<'_>,
) -> AppResult<u64> {
    if batal.load(Ordering::Relaxed) {
        return Err(batal_err());
    }

    let mut file = tokio::fs::File::create(part)
        .await
        .map_err(|e| AppError::stream(format!("gagal membuat file unduhan: {e}"), false))?;

    let minta = |start: u64, end: u64| {
        let mut req = client
            .get(url)
            .header(reqwest::header::RANGE, format!("bytes={start}-{end}"))
            .header(reqwest::header::ACCEPT, "*/*");
        if let Some(ua) = user_agent {
            req = req.header(reqwest::header::USER_AGENT, ua);
        }
        req
    };

    let mut resp = minta(0, CHUNK_UNDUH - 1)
        .send()
        .await
        .map_err(|e| AppError::stream(format!("permintaan unduhan gagal: {e}"), false))?;
    if !resp.status().is_success() {
        let status = resp.status();
        tracing::warn!(
            http_status = status.as_u16(),
            "googlevideo menolak unduhan awal"
        );
        return Err(AppError::stream(
            format!("server menolak unduhan: HTTP {status}"),
            false,
        ));
    }

    let total = total_dari_header(&resp);
    let mut terunduh: u64 = 0;

    // Server mengabaikan Range: tulis body penuh apa adanya.
    if resp.status() == reqwest::StatusCode::OK {
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| AppError::stream(format!("stream terputus: {e}"), false))?
        {
            if batal.load(Ordering::Relaxed) {
                return Err(batal_err());
            }
            file.write_all(&chunk)
                .await
                .map_err(|e| AppError::stream(format!("gagal menulis file: {e}"), false))?;
            terunduh += chunk.len() as u64;
            progres(terunduh, total);
        }
        file.flush().await.ok();
        return Ok(terunduh);
    }

    // Jalur 206: simpan chunk pertama, lalu paralelkan sisanya.
    let mut buf_pertama = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| AppError::stream(format!("stream terputus: {e}"), false))?
    {
        if batal.load(Ordering::Relaxed) {
            return Err(batal_err());
        }
        buf_pertama.extend_from_slice(&chunk);
        terunduh += chunk.len() as u64;
        progres(terunduh, total);
        if buf_pertama.len() as u64 >= CHUNK_UNDUH {
            break;
        }
    }
    file.write_all(&buf_pertama)
        .await
        .map_err(|e| AppError::stream(format!("gagal menulis file: {e}"), false))?;

    let Some(total) = total else {
        // Tanpa Content-Range kita tidak bisa memecah; lanjutkan body pertama
        // yang sudah diterima dan hentikan di EOF.
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| AppError::stream(format!("stream terputus: {e}"), false))?
        {
            if batal.load(Ordering::Relaxed) {
                return Err(batal_err());
            }
            file.write_all(&chunk)
                .await
                .map_err(|e| AppError::stream(format!("gagal menulis file: {e}"), false))?;
            terunduh += chunk.len() as u64;
            progres(terunduh, Some(terunduh));
        }
        file.flush().await.ok();
        return Ok(terunduh);
    };

    let sisa = rentang_byte(total, terunduh, CHUNK_UNDUH);
    let progres_bersama = Arc::new(AtomicU64::new(terunduh));
    let mut handles = Vec::new();
    let mut antre = sisa.into_iter();
    loop {
        let mut batch = Vec::new();
        for _ in 0..MAKS_PARALEL {
            match antre.next() {
                Some(r) => batch.push(r),
                None => break,
            }
        }
        if batch.is_empty() {
            break;
        }
        for (start, end) in batch {
            let c = client.clone();
            let u = url.to_string();
            let ua = user_agent.map(str::to_string);
            let p = Arc::clone(&progres_bersama);
            let expected_len = (end - start + 1) as usize;
            handles.push(tokio::spawn(async move {
                let mut req = c
                    .get(&u)
                    .header(reqwest::header::RANGE, format!("bytes={start}-{end}"))
                    .header(reqwest::header::ACCEPT, "*/*");
                if let Some(ua) = ua {
                    req = req.header(reqwest::header::USER_AGENT, ua);
                }
                let resp = req
                    .send()
                    .await
                    .map_err(|e| AppError::stream(format!("chunk gagal: {e}"), false))?;
                if resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
                    let status = resp.status();
                    tracing::warn!(
                        http_status = status.as_u16(),
                        start,
                        end,
                        "googlevideo menolak chunk unduhan"
                    );
                    return Err(AppError::stream(
                        format!("chunk ditolak: HTTP {status}"),
                        false,
                    ));
                }
                let body = resp
                    .bytes()
                    .await
                    .map_err(|e| AppError::stream(format!("chunk terputus: {e}"), false))?;
                if body.len() != expected_len {
                    return Err(AppError::stream(
                        format!(
                            "chunk tidak lengkap: dapat {} dari {} byte",
                            body.len(),
                            expected_len
                        ),
                        false,
                    ));
                }
                p.fetch_add(body.len() as u64, Ordering::Relaxed);
                Ok::<_, AppError>((start, body))
            }));
        }

        // Tulis berurutan supaya offset file selalu valid.
        let mut iter = handles.drain(..);
        while let Some(h) = iter.next() {
            if batal.load(Ordering::Relaxed) {
                h.abort();
                for sisa_h in iter {
                    sisa_h.abort();
                }
                return Err(batal_err());
            }
            let hasil = h
                .await
                .map_err(|e| AppError::stream(format!("worker chunk mati: {e}"), false))?;
            let (start, body) = match hasil {
                Ok(v) => v,
                Err(e) => {
                    for sisa_h in iter {
                        sisa_h.abort();
                    }
                    return Err(e);
                }
            };
            file.seek(SeekFrom::Start(start))
                .await
                .map_err(|e| AppError::stream(format!("seek gagal: {e}"), false))?;
            file.write_all(&body)
                .await
                .map_err(|e| AppError::stream(format!("gagal menulis file: {e}"), false))?;
            progres(progres_bersama.load(Ordering::Relaxed), Some(total));
        }
    }
    file.flush().await.ok();
    Ok(terunduh.max(total))
}

fn total_dari_header(resp: &reqwest::Response) -> Option<u64> {
    resp.headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.rsplit('/').next())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .or_else(|| {
            (resp.status() == reqwest::StatusCode::OK)
                .then(|| resp.content_length())
                .flatten()
        })
}

/// Unduh audio dari `stream` ke folder `downloads_dir`, secara atomik.
/// Mengembalikan nama file final (relatif) dan ukuran byte.
pub async fn unduh_lagu_offline(
    client: &reqwest::Client,
    stream: &ResolvedStream,
    video_id: &str,
    downloads_dir: &Path,
    batal: &AtomicBool,
    progres: Progres<'_>,
) -> AppResult<(String, u64)> {
    let nama = nama_file_unduhan(video_id, &stream.mime)
        .ok_or_else(|| AppError::stream("video_id tidak aman untuk nama file", true))?;
    tokio::fs::create_dir_all(downloads_dir)
        .await
        .map_err(|e| AppError::stream(format!("gagal membuat folder downloads: {e}"), false))?;

    let final_path = downloads_dir.join(&nama);
    let part = downloads_dir.join(format!("{nama}.part"));

    let hasil = unduh_ke_part(
        client,
        &stream.url,
        stream.user_agent.as_deref(),
        &part,
        batal,
        progres,
    )
    .await;

    let ukuran = match hasil {
        Ok(u) => u,
        Err(e) => {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(e);
        }
    };
    if ukuran == 0 {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(AppError::stream("unduhan menghasilkan file kosong", false));
    }

    if let Err(e) = tokio::fs::rename(&part, &final_path).await {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(AppError::stream(format!("rename atomik gagal: {e}"), false));
    }
    Ok((nama, ukuran))
}

/// Apakah kegagalan unduhan berasal dari URL googlevideo yang kedaluwarsa/ditolak
/// (`403`/`410`) atau EOF awal sehingga layak melakukan *fresh resolve* ke client
/// fallback berikutnya.
pub fn perlu_resolve_ulang_unduh(err: &AppError) -> bool {
    let msg = err.to_string().to_ascii_lowercase();
    msg.contains("http 403")
        || msg.contains("http 410")
        || msg.contains("file kosong")
        || msg.contains("chunk tidak lengkap")
        || msg.contains("unexpected eof")
}

/// Jalur unduhan terpadu untuk Desktop & Android:
/// 1. Memakai `build_streaming_client` (IPv4-bound, konsisten dengan `/player`
///    InnerTube sehingga URL terikat-IP tidak kena 403 di jaringan dual-stack).
/// 2. Memakai `User-Agent` & header yang cocok persis dengan client penghasil URL.
/// 3. Jika `googlevideo.com` membalas `403`, `410`, atau EOF awal, melakukan
///    *fresh resolve* dengan mengecualikan client yang gagal (rotasi fallback)
///    hingga 2 kali sebelum menyerah.
pub async fn unduh_lagu_offline_dengan_fallback(
    resolver: &dyn crate::catalog::StreamResolver,
    video_id: &str,
    quality: crate::models::Quality,
    downloads_dir: &Path,
    batal: &AtomicBool,
    progres: Progres<'_>,
) -> AppResult<(String, u64, ResolvedStream)> {
    const MAKS_RETRY_RESOLVE: usize = 2;
    let client = crate::http_client::build_streaming_client(
        Some(std::time::Duration::from_secs(120)),
        Some(std::time::Duration::from_secs(15)),
    )
    .map_err(|e| AppError::stream(format!("gagal membuat HTTP client unduhan: {e}"), false))?;

    let mut excluded_clients: Vec<String> = Vec::new();
    let mut attempt: usize = 0;

    loop {
        if batal.load(Ordering::Relaxed) {
            return Err(batal_err());
        }

        let stream = if excluded_clients.is_empty() {
            resolver.resolve(video_id, quality).await?
        } else {
            let filter = format!("exclude:{}", excluded_clients.join(","));
            resolver
                .resolve_with_client(video_id, quality, &filter)
                .await?
        };

        if batal.load(Ordering::Relaxed) {
            return Err(batal_err());
        }

        match unduh_lagu_offline(&client, &stream, video_id, downloads_dir, batal, progres).await {
            Ok((nama, ukuran)) => return Ok((nama, ukuran, stream)),
            Err(err)
                if !batal.load(Ordering::Relaxed)
                    && attempt < MAKS_RETRY_RESOLVE
                    && perlu_resolve_ulang_unduh(&err) =>
            {
                attempt += 1;
                if let Some(c) = stream.client.as_deref() {
                    if !excluded_clients.iter().any(|x| x.eq_ignore_ascii_case(c)) {
                        excluded_clients.push(c.to_string());
                    }
                }
                tracing::warn!(
                    video_id,
                    client = stream.client.as_deref().unwrap_or("?"),
                    attempt,
                    excluded = %excluded_clients.join(","),
                    error = %err,
                    "unduhan ditolak (403/410/EOF); fresh resolve ke client fallback berikutnya"
                );
            }
            Err(err) => return Err(err),
        }
    }
}

/// Simpan baris DB setelah file final ada di disk.
#[allow(clippy::too_many_arguments)]
pub fn catat_unduhan(
    db: &Db,
    video_id: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration_secs: i64,
    cover_url: &str,
    file_name: &str,
    mime: &str,
    file_size_bytes: u64,
) -> AppResult<()> {
    offline::simpan_unduhan_offline(
        db,
        &UnduhanBaru {
            video_id,
            title,
            artist,
            album,
            duration_secs,
            cover_url,
            file_name,
            mime_type: mime,
            file_size_bytes: file_size_bytes as i64,
        },
    )
}

/// Local-first: baris DB + file fisik harus sama-sama valid.
///
/// Bila baris ada tetapi file hilang/0 byte, baris basi dihapus (self-healing)
/// dan `None` dikembalikan supaya player jatuh ke streaming.
pub fn resolusi_file_offline(
    db: &Db,
    downloads_dir: &Path,
    video_id: &str,
) -> Option<OfflineAudioFile> {
    let row = offline::ambil_unduhan_offline(db, video_id)
        .ok()
        .flatten()?;
    let path = downloads_dir.join(&row.file_name);
    let valid = std::fs::metadata(&path)
        .map(|m| m.len() > 0)
        .unwrap_or(false);
    if !valid {
        let _ = offline::hapus_unduhan_offline(db, video_id);
        return None;
    }
    let ukuran = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Some(OfflineAudioFile {
        path,
        mime_type: row.mime_type,
        file_size_bytes: ukuran,
    })
}

/// Hapus file + baris. Tidak error jika file sudah hilang.
pub fn hapus_unduhan(db: &Db, downloads_dir: &Path, video_id: &str) -> AppResult<()> {
    if let Some(row) = offline::ambil_unduhan_offline(db, video_id)? {
        let path = downloads_dir.join(&row.file_name);
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(AppError::stream(
                    format!("gagal menghapus file unduhan: {e}"),
                    false,
                ))
            }
        }
    }
    offline::hapus_unduhan_offline(db, video_id)?;
    Ok(())
}

/// Hapus semua unduhan (file + baris). Mengembalikan jumlah baris terhapus.
pub fn hapus_semua_unduhan(db: &Db, downloads_dir: &Path) -> AppResult<usize> {
    for row in offline::daftar_unduhan_offline(db)? {
        let path = downloads_dir.join(&row.file_name);
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                tracing::warn!(error = %e, file = %path.display(), "gagal hapus file unduhan")
            }
        }
    }
    offline::hapus_semua_unduhan_offline(db)
}

/// Sapu sisa `<nama>.part` dari unduhan yang terputus. File final tidak disentuh.
pub fn bersihkan_file_part_yatim(downloads_dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(downloads_dir) else {
        return 0;
    };
    let mut dihapus = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(".part"))
            && std::fs::remove_file(&path).is_ok()
        {
            dihapus += 1;
        }
    }
    dihapus
}

/// Baris DB untuk UI.
pub fn daftar_unduhan(db: &Db) -> AppResult<Vec<OfflineDownload>> {
    offline::daftar_unduhan_offline(db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn db_dengan_baris(id: &str, nama: &str, ukuran: i64) -> Db {
        let db = Db::open_in_memory().unwrap();
        offline::simpan_unduhan_offline(
            &db,
            &UnduhanBaru {
                video_id: id,
                title: "Clarity",
                artist: "Zedd",
                album: "",
                duration_secs: 274,
                cover_url: "",
                file_name: nama,
                mime_type: "audio/mp4",
                file_size_bytes: ukuran,
            },
        )
        .unwrap();
        db
    }

    fn dir_sementara(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "kaset-offline-{tag}-{}-{}",
            std::process::id(),
            crate::db::now_ms()
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn mime_ke_ekstensi() {
        assert_eq!(ekstensi_dari_mime("audio/mp4"), "m4a");
        assert_eq!(ekstensi_dari_mime("audio/mp4; codecs=mp4a.40.2"), "m4a");
        assert_eq!(ekstensi_dari_mime("audio/webm"), "webm");
        assert_eq!(ekstensi_dari_mime("audio/webm; codecs=opus"), "webm");
        assert_eq!(ekstensi_dari_mime("audio/mpeg"), "mp3");
        assert_eq!(ekstensi_dari_mime("application/octet-stream"), "audio");
    }

    #[test]
    fn sanitasi_nama_file_menolak_path_traversal() {
        assert_eq!(
            nama_file_unduhan("Lur-rvf6A1c", "audio/mp4").as_deref(),
            Some("Lur-rvf6A1c.m4a")
        );
        assert!(nama_file_unduhan("../evil", "audio/mp4").is_none());
        assert!(nama_file_unduhan("a/b", "audio/mp4").is_none());
        assert!(nama_file_unduhan("", "audio/mp4").is_none());
        assert!(nama_file_unduhan(&"x".repeat(65), "audio/mp4").is_none());
        assert!(nama_file_unduhan("..", "audio/mp4").is_none());
    }

    #[test]
    fn self_healing_baris_tanpa_file() {
        let dir = dir_sementara("heal");
        let db = db_dengan_baris("Lur-rvf6A1c", "Lur-rvf6A1c.m4a", 1000);
        assert!(resolusi_file_offline(&db, &dir, "Lur-rvf6A1c").is_none());
        // Baris basi ikut dibersihkan.
        assert!(offline::ambil_unduhan_offline(&db, "Lur-rvf6A1c")
            .unwrap()
            .is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn self_healing_file_kosong() {
        let dir = dir_sementara("kosong");
        std::fs::write(dir.join("Lur-rvf6A1c.m4a"), b"").unwrap();
        let db = db_dengan_baris("Lur-rvf6A1c", "Lur-rvf6A1c.m4a", 0);
        assert!(resolusi_file_offline(&db, &dir, "Lur-rvf6A1c").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn resolusi_mengembalikan_file_valid() {
        let dir = dir_sementara("valid");
        std::fs::write(dir.join("Lur-rvf6A1c.m4a"), b"abcdef").unwrap();
        let db = db_dengan_baris("Lur-rvf6A1c", "Lur-rvf6A1c.m4a", 6);
        let hasil = resolusi_file_offline(&db, &dir, "Lur-rvf6A1c").unwrap();
        assert_eq!(hasil.file_size_bytes, 6);
        assert_eq!(hasil.mime_type, "audio/mp4");
        assert!(hasil.path.ends_with("Lur-rvf6A1c.m4a"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn hapus_unduhan_menghapus_file_dan_baris() {
        let dir = dir_sementara("hapus");
        std::fs::write(dir.join("Lur-rvf6A1c.m4a"), b"abc").unwrap();
        let db = db_dengan_baris("Lur-rvf6A1c", "Lur-rvf6A1c.m4a", 3);
        hapus_unduhan(&db, &dir, "Lur-rvf6A1c").unwrap();
        assert!(!dir.join("Lur-rvf6A1c.m4a").exists());
        assert!(offline::ambil_unduhan_offline(&db, "Lur-rvf6A1c")
            .unwrap()
            .is_none());
        // File yang sudah hilang tidak boleh membuat error.
        hapus_unduhan(&db, &dir, "Lur-rvf6A1c").unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn hapus_semua_unduhan_menghapus_semua() {
        let dir = dir_sementara("semua");
        std::fs::write(dir.join("Lur-rvf6A1c.m4a"), b"abc").unwrap();
        std::fs::write(dir.join("IxxstCcJlsc.webm"), b"defg").unwrap();
        let db = db_dengan_baris("Lur-rvf6A1c", "Lur-rvf6A1c.m4a", 3);
        offline::simpan_unduhan_offline(
            &db,
            &UnduhanBaru {
                video_id: "IxxstCcJlsc",
                title: "Track",
                artist: "Artis",
                album: "",
                duration_secs: 0,
                cover_url: "",
                file_name: "IxxstCcJlsc.webm",
                mime_type: "audio/webm",
                file_size_bytes: 4,
            },
        )
        .unwrap();
        assert_eq!(hapus_semua_unduhan(&db, &dir).unwrap(), 2);
        assert!(!dir.join("Lur-rvf6A1c.m4a").exists());
        assert!(!dir.join("IxxstCcJlsc.webm").exists());
        assert_eq!(offline::statistik_unduhan_offline(&db).unwrap(), (0, 0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn bersihkan_part_yatim_tanpa_menyentuh_file_valid() {
        let dir = dir_sementara("part");
        std::fs::write(dir.join("Lur-rvf6A1c.m4a.part"), b"x").unwrap();
        std::fs::write(dir.join("Lain.webm.part"), b"x").unwrap();
        std::fs::write(dir.join("Lur-rvf6A1c.m4a"), b"audio").unwrap();
        std::fs::write(dir.join("Lain.webm"), b"audio").unwrap();
        assert_eq!(bersihkan_file_part_yatim(&dir), 2);
        assert!(dir.join("Lur-rvf6A1c.m4a").exists());
        assert!(dir.join("Lain.webm").exists());
        assert!(!dir.join("Lur-rvf6A1c.m4a.part").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[ignore = "butuh jaringan: set KASET_LIVE_PROBE=1 lalu jalankan dengan --ignored"]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn live_probe_unduh_lagu_offline() {
        use std::sync::atomic::AtomicU64;
        if std::env::var("KASET_LIVE_PROBE").ok().as_deref() != Some("1") {
            eprintln!("KASET_LIVE_PROBE!=1 — probe live dilewati");
            return;
        }

        use crate::catalog::StreamResolver;
        let video_id = std::env::var("KASET_LIVE_VIDEO").unwrap_or_else(|_| "QJsPyBsMsmg".into());
        let dir = dir_sementara("live");
        let db = Db::open_in_memory().unwrap();
        let client = crate::http_client::new_client().unwrap();
        let resolver = crate::resolver::InnerTubeResolver::new().unwrap();

        let stream = resolver
            .resolve(&video_id, crate::models::Quality::High)
            .await
            .unwrap_or_else(|e| panic!("resolve live {video_id} gagal: {e}"));
        println!(
            "live {video_id}: client={:?} mime={} ua={:?}",
            stream.client, stream.mime, stream.user_agent
        );

        let panggilan = Arc::new(AtomicU64::new(0));
        let terakhir = Arc::new(AtomicU64::new(0));
        let p2 = Arc::clone(&panggilan);
        let t2 = Arc::clone(&terakhir);
        let batal = AtomicBool::new(false);
        let (nama, ukuran) = unduh_lagu_offline(
            &client,
            &stream,
            &video_id,
            &dir,
            &batal,
            &move |terunduh, _total| {
                p2.fetch_add(1, Ordering::Relaxed);
                t2.store(terunduh, Ordering::Relaxed);
            },
        )
        .await
        .unwrap_or_else(|e| panic!("unduh live {video_id} gagal: {e}"));

        println!(
            "live {video_id}: file={nama} ukuran={ukuran} byte progress_calls={}",
            panggilan.load(Ordering::Relaxed)
        );
        assert!(
            nama.ends_with(".m4a") || nama.ends_with(".webm"),
            "ekstensi aneh: {nama}"
        );
        assert!(ukuran > 500 * 1024, "file terlalu kecil: {ukuran} byte");

        let file_final = dir.join(&nama);
        assert!(file_final.exists());
        assert_eq!(std::fs::metadata(&file_final).unwrap().len(), ukuran);
        assert!(
            panggilan.load(Ordering::Relaxed) >= 2,
            "progress tidak terpanggil"
        );
        assert_eq!(terakhir.load(Ordering::Relaxed), ukuran);
        assert!(!dir.join(format!("{nama}.part")).exists(), "ada sisa .part");

        catat_unduhan(
            &db,
            &video_id,
            "Probe",
            "Kaset",
            "",
            0,
            "",
            &nama,
            &stream.mime,
            ukuran,
        )
        .unwrap();
        let lokal = resolusi_file_offline(&db, &dir, &video_id).expect("lookup lokal gagal");
        assert!(lokal.path.exists());
        assert_eq!(lokal.file_size_bytes, ukuran);
        assert_eq!(lokal.mime_type, stream.mime);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn unduh_dibatalkan_sebelum_mulai_tidak_menyisakan_part() {
        let dir = dir_sementara("batal");
        let client = crate::http_client::new_client().unwrap();
        let stream = ResolvedStream {
            url: "http://127.0.0.1:9/tidak-ada".into(),
            mime: "audio/mp4".into(),
            bitrate_kbps: None,
            expires_at_ms: i64::MAX,
            user_agent: None,
            client: None,
            loudness_db: None,
            duration_ms: None,
        };
        let batal = AtomicBool::new(true);
        let hasil =
            unduh_lagu_offline(&client, &stream, "Lur-rvf6A1c", &dir, &batal, &|_, _| {}).await;
        assert!(hasil.is_err());
        assert!(!dir.join("Lur-rvf6A1c.m4a.part").exists());
        assert!(!dir.join("Lur-rvf6A1c.m4a").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn unduh_dengan_fallback_rotasi_client_saat_403_dan_410() {
        use std::sync::atomic::AtomicUsize;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            for i in 0..3 {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf).await;
                let resp = match i {
                    0 => "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        .to_string(),
                    1 => "HTTP/1.1 410 Gone\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        .to_string(),
                    _ => "HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n0123456789"
                        .to_string(),
                };
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.shutdown().await;
            }
        });

        struct MockRotasiResolver {
            url: String,
            calls: AtomicUsize,
            filters: parking_lot::Mutex<Vec<Option<String>>>,
        }

        #[async_trait::async_trait]
        impl crate::catalog::StreamResolver for MockRotasiResolver {
            async fn resolve(
                &self,
                _video_id: &str,
                _quality: crate::models::Quality,
            ) -> AppResult<ResolvedStream> {
                self.calls.fetch_add(1, Ordering::SeqCst);
                self.filters.lock().push(None);
                Ok(ResolvedStream {
                    url: self.url.clone(),
                    mime: "audio/mp4".into(),
                    bitrate_kbps: Some(128),
                    expires_at_ms: i64::MAX,
                    user_agent: Some("UA-1".into()),
                    client: Some("VISIONOS".into()),
                    loudness_db: None,
                    duration_ms: None,
                })
            }

            async fn resolve_with_client(
                &self,
                _video_id: &str,
                _quality: crate::models::Quality,
                client: &str,
            ) -> AppResult<ResolvedStream> {
                let n = self.calls.fetch_add(1, Ordering::SeqCst);
                self.filters.lock().push(Some(client.to_string()));
                let next_client = if n == 1 { "IOS_PRODUCER" } else { "IOS" };
                Ok(ResolvedStream {
                    url: self.url.clone(),
                    mime: "audio/mp4".into(),
                    bitrate_kbps: Some(128),
                    expires_at_ms: i64::MAX,
                    user_agent: Some("UA-2".into()),
                    client: Some(next_client.into()),
                    loudness_db: None,
                    duration_ms: None,
                })
            }
        }

        let dir = dir_sementara("fallback-403");
        let resolver = MockRotasiResolver {
            url: format!("http://{addr}/audio"),
            calls: AtomicUsize::new(0),
            filters: parking_lot::Mutex::new(Vec::new()),
        };
        let batal = AtomicBool::new(false);
        let (nama, ukuran, stream) = unduh_lagu_offline_dengan_fallback(
            &resolver,
            "Lur-rvf6A1c",
            crate::models::Quality::High,
            &dir,
            &batal,
            &|_, _| {},
        )
        .await
        .expect("harus sukses setelah rotasi 403 -> 410 -> 200");

        assert_eq!(nama, "Lur-rvf6A1c.m4a");
        assert_eq!(ukuran, 10);
        assert_eq!(stream.client.as_deref(), Some("IOS"));
        assert_eq!(resolver.calls.load(Ordering::SeqCst), 3);
        let filters = resolver.filters.lock().clone();
        assert_eq!(filters[0], None);
        assert_eq!(filters[1].as_deref(), Some("exclude:VISIONOS"));
        assert_eq!(filters[2].as_deref(), Some("exclude:VISIONOS,IOS_PRODUCER"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
