//! Ambil metadata playlist YouTube lewat InnerTube `browse`.
//!
//! Jalur `ytplaylist::ambil` bergantung pada yt-dlp (proses anak) dan selalu
//! gagal di Android. Endpoint browse mengembalikan `playlistVideoRenderer`
//! dengan info yang sama, jadi satu implementasi Rust ini dipakai HP tanpa
//! binary eksternal.
//!
//! Parsing sengaja rekursif: YouTube sering menggeser renderer antar
//! `sectionListRenderer`, dan pencarian berdasarkan jalur pasti akan patah.

use std::collections::HashSet;
use std::time::Duration;

use crate::error::{AppError, AppResult};
use crate::models::Track;

use super::ytplaylist::{entri_tidak_tersedia, HasilAmbil};

const ENDPOINT: &str = "https://youtubei.googleapis.com/youtubei/v1/browse?prettyPrint=false";
const MAKS: usize = 5_000;

/// Ambil playlist dari id (`PL…`, `OLAK5uy_…`, `RD…`).
pub async fn ambil(id: &str) -> AppResult<HasilAmbil> {
    let id = id.trim();
    if !(10..=100).contains(&id.len())
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(AppError::invalid("id playlist YouTube tidak valid"));
    }

    let client = crate::http_client::new_client_with_timeout(Duration::from_secs(30))
        .map_err(|e| AppError::Network(format!("gagal membuat HTTP client: {e}")))?;
    let body = serde_json::json!({
        "context": {
            "client": {
                "clientName": "ANDROID",
                "clientVersion": "20.10.38",
                "androidSdkVersion": 30,
                "osName": "Android",
                "osVersion": "11",
                "hl": "en"
            }
        },
        "browseId": format!("VL{id}")
    });
    let resp = client
        .post(ENDPOINT)
        .header("Content-Type", "application/json")
        .header("X-YouTube-Client-Name", "3")
        .header("X-YouTube-Client-Version", "20.10.38")
        .header(
            "User-Agent",
            "com.google.android.youtube/20.10.38 (Linux; U; Android 11) gzip",
        )
        .body(body.to_string())
        .send()
        .await
        .map_err(|e| AppError::Network(format!("browse playlist: {e}")))?;
    let status = resp.status();
    let teks = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(AppError::Network(format!(
            "YouTube menolak permintaan playlist ({status})"
        )));
    }
    urai(&teks)
}

/// Pisahkan parsing dari jaringan supaya bisa diuji dengan JSON contoh.
pub(crate) fn urai(teks: &str) -> AppResult<HasilAmbil> {
    let v: serde_json::Value = serde_json::from_str(teks)
        .map_err(|e| AppError::catalog(format!("respons playlist tidak valid: {e}")))?;

    let judul = cari_judul(&v).unwrap_or_else(|| "Playlist YouTube".to_string());

    let mut lagu = Vec::new();
    let mut sudah = HashSet::new();
    let mut dilewati = 0usize;
    let mut dobel = 0usize;
    kumpulkan(&v, &mut lagu, &mut sudah, &mut dilewati, &mut dobel);

    if lagu.is_empty() {
        return Err(AppError::invalid(
            "playlist itu tidak berisi lagu yang bisa dibaca (mungkin privat)",
        ));
    }
    Ok(HasilAmbil {
        judul,
        lagu,
        dilewati,
        dobel,
    })
}

fn kumpulkan(
    v: &serde_json::Value,
    out: &mut Vec<Track>,
    sudah: &mut HashSet<String>,
    dilewati: &mut usize,
    dobel: &mut usize,
) {
    if out.len() >= MAKS {
        return;
    }
    match v {
        serde_json::Value::Object(o) => {
            if let Some(p) = o.get("playlistVideoRenderer") {
                let id = p
                    .get("videoId")
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let judul = teks_sederhana(p.get("title")).unwrap_or_default();
                if !(6..=32).contains(&id.len()) || judul.is_empty() || entri_tidak_tersedia(&judul)
                {
                    *dilewati += 1;
                } else if !sudah.insert(id.clone()) {
                    *dobel += 1;
                } else {
                    let artis = p
                        .get("shortBylineText")
                        .and_then(teks_dari_runs)
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "Artis tidak diketahui".to_string());
                    let durasi_ms = p
                        .get("lengthText")
                        .and_then(|t| t.get("simpleText"))
                        .and_then(|t| t.as_str())
                        .and_then(parse_durasi);
                    out.push(Track {
                        cover_key: Track::cover_key_for(&id),
                        video_id: id,
                        title: judul,
                        artist: artis,
                        album: None,
                        duration_ms: durasi_ms,
                    });
                }
                return;
            }
            for val in o.values() {
                kumpulkan(val, out, sudah, dilewati, dobel);
            }
        }
        serde_json::Value::Array(a) => {
            for val in a {
                kumpulkan(val, out, sudah, dilewati, dobel);
            }
        }
        _ => {}
    }
}

fn cari_judul(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::Object(o) => {
            if let Some(h) = o.get("playlistHeaderRenderer") {
                if let Some(t) = teks_sederhana(h.get("title")) {
                    let t = t.trim().to_string();
                    if !t.is_empty() {
                        return Some(t);
                    }
                }
            }
            for val in o.values() {
                if let Some(t) = cari_judul(val) {
                    return Some(t);
                }
            }
            None
        }
        serde_json::Value::Array(a) => a.iter().find_map(cari_judul),
        _ => None,
    }
}

fn teks_dari_runs(v: &serde_json::Value) -> Option<String> {
    v.get("runs")?
        .as_array()?
        .first()?
        .get("text")?
        .as_str()
        .map(str::to_string)
}

fn teks_sederhana(v: Option<&serde_json::Value>) -> Option<String> {
    let v = v?;
    if let Some(s) = v.get("simpleText").and_then(|x| x.as_str()) {
        return Some(s.to_string());
    }
    teks_dari_runs(v)
}

/// `1:02:03` / `4:12` → milidetik. Format aneh diabaikan.
fn parse_durasi(s: &str) -> Option<u64> {
    let mut total = 0u64;
    let mut bagian = 0usize;
    for p in s.trim().split(':') {
        let n: u64 = p.trim().parse().ok()?;
        total = total.saturating_mul(60).saturating_add(n);
        bagian += 1;
    }
    (bagian > 0 && bagian <= 3 && total > 0).then_some(total * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTOH: &str = r#"{
      "contents": {
        "sectionListRenderer": {
          "contents": [
            {"itemSectionRenderer": {"contents": [
              {"playlistVideoListRenderer": {"contents": [
                {"playlistVideoRenderer": {
                  "videoId": "abc12345678",
                  "title": {"runs": [{"text": "Lagu Satu"}]},
                  "shortBylineText": {"runs": [{"text": "Artis Satu"}]},
                  "lengthText": {"simpleText": "3:45"}
                }},
                {"playlistVideoRenderer": {
                  "videoId": "abc12345678",
                  "title": {"runs": [{"text": "Lagu Dobel"}]},
                  "shortBylineText": {"runs": [{"text": "Artis Satu"}]}
                }},
                {"playlistVideoRenderer": {
                  "videoId": "xyz98765432",
                  "title": {"runs": [{"text": "[Deleted video]"}]},
                  "shortBylineText": {"runs": [{"text": ""}]}
                }}
              ]}}
            ]}}
          ]
        }
      },
      "header": {"playlistHeaderRenderer": {"title": {"simpleText": "Playlist Uji"}}}
    }"#;

    #[test]
    fn parse_browse_memetakan_judul_artis_durasi() {
        let h = urai(CONTOH).expect("harus terbaca");
        assert_eq!(h.judul, "Playlist Uji");
        assert_eq!(h.lagu.len(), 1);
        assert_eq!(h.lagu[0].video_id, "abc12345678");
        assert_eq!(h.lagu[0].title, "Lagu Satu");
        assert_eq!(h.lagu[0].artist, "Artis Satu");
        assert_eq!(h.lagu[0].duration_ms, Some(225_000));
        assert_eq!(h.dobel, 1);
        assert_eq!(h.dilewati, 1);
    }

    #[test]
    fn parse_browse_menolak_json_rusak() {
        assert!(urai("{rusak").is_err());
        assert!(urai("{}").is_err());
    }

    #[test]
    fn durasi_format_youtube() {
        assert_eq!(parse_durasi("4:12"), Some(252_000));
        assert_eq!(parse_durasi("1:02:03"), Some(3_723_000));
        assert_eq!(parse_durasi("0:00"), None);
        assert_eq!(parse_durasi("abc"), None);
    }
}
