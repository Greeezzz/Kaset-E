//! **Kirim Kaset** — codec Mixtape C-60 (*Side A* & *Side B*) mandiri berbasis
//! tautan/kode (`k1_<base64url>`) tanpa memerlukan tabel server tambahan.
//!
//! Satu pita memuat hingga 12 lagu (lagu 1–6 = Side A, lagu 7–12 = Side B),
//! judul pita, pengirim, catatan pribadi, dan warna casing kaset.

use serde::{Deserialize, Serialize};

use crate::models::Track;

/// Batas maksimum lagu dalam satu kaset C-60 (6 Side A + 6 Side B).
pub const MAX_MIXTAPE_TRACKS: usize = 12;
/// Awalan versi format kode pita.
pub const MIXTAPE_PREFIX: &str = "k1_";
/// Domain publik halaman penerima Mixtape Kaset.
pub const MIXTAPE_WEB_BASE: &str = "https://kaset.cheloarchive.my.id/m";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixtapeTrack {
    #[serde(rename = "v")]
    pub video_id: String,
    #[serde(rename = "t")]
    pub title: String,
    #[serde(rename = "a", default, skip_serializing_if = "String::is_empty")]
    pub artist: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixtapeCard {
    #[serde(rename = "n")]
    pub title: String,
    #[serde(rename = "f", default, skip_serializing_if = "String::is_empty")]
    pub from: String,
    #[serde(rename = "m", default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(rename = "c", default = "default_shell")]
    pub shell: String,
    #[serde(rename = "k")]
    pub tracks: Vec<MixtapeTrack>,
}

fn default_shell() -> String {
    "amber".to_string()
}

fn clamp_chars(raw: &str, max: usize) -> String {
    raw.trim().chars().take(max).collect()
}

/// Pilih preset warna casing C-60 paling dekat dari warna aksen `0x00RRGGBB`.
pub fn shell_for_accent_rgb(rgb: u32) -> &'static str {
    let r = ((rgb >> 16) & 0xFF) as i32;
    let g = ((rgb >> 8) & 0xFF) as i32;
    let b = (rgb & 0xFF) as i32;
    let presets: &[(&str, (i32, i32, i32))] = &[
        ("amber", (0xF2, 0xC9, 0x00)),
        ("ice", (0x7D, 0xD3, 0xFC)),
        ("mint", (0x10, 0xB9, 0x81)),
        ("sakura", (0xF4, 0x72, 0xB6)),
        ("violet", (0xA7, 0x8B, 0xFA)),
        ("obsidian", (0x25, 0x29, 0x36)),
    ];
    presets
        .iter()
        .min_by_key(|(_, (pr, pg, pb))| {
            let dr = r - pr;
            let dg = g - pg;
            let db = b - pb;
            dr * dr + dg * dg + db * db
        })
        .map(|(name, _)| *name)
        .unwrap_or("amber")
}

impl MixtapeCard {
    /// Bangun kartu mixtape tervalidasi (maks 12 lagu, panjang string terjaga).
    pub fn new(
        title: &str,
        from: &str,
        note: &str,
        shell: &str,
        tracks: impl IntoIterator<Item = Track>,
    ) -> Option<Self> {
        let mut items = Vec::with_capacity(MAX_MIXTAPE_TRACKS);
        for t in tracks {
            let vid = t.video_id.trim();
            if vid.is_empty() || vid.len() > 24 {
                continue;
            }
            items.push(MixtapeTrack {
                video_id: vid.to_string(),
                title: clamp_chars(&t.title, 52),
                artist: clamp_chars(&t.artist, 36),
            });
            if items.len() >= MAX_MIXTAPE_TRACKS {
                break;
            }
        }
        if items.is_empty() {
            return None;
        }
        let clean_title = clamp_chars(title, 48);
        Some(Self {
            title: if clean_title.is_empty() {
                "Mixtape C-60".to_string()
            } else {
                clean_title
            },
            from: clamp_chars(from, 32),
            note: clamp_chars(note, 140),
            shell: match shell.trim().to_ascii_lowercase().as_str() {
                "amber" | "ice" | "mint" | "sakura" | "violet" | "obsidian" => {
                    shell.trim().to_ascii_lowercase()
                }
                _ => default_shell(),
            },
            tracks: items,
        })
    }

    pub fn to_tracks(&self) -> Vec<Track> {
        self.tracks
            .iter()
            .map(|t| Track {
                video_id: t.video_id.clone(),
                title: if t.title.is_empty() {
                    "Tanpa Judul".into()
                } else {
                    t.title.clone()
                },
                artist: t.artist.clone(),
                album: None,
                duration_ms: None,
                cover_key: Track::cover_key_for(&t.video_id),
            })
            .collect()
    }
}

/// Encode `MixtapeCard` ke kode URL-safe `k1_<base64url>`.
pub fn encode_mixtape(card: &MixtapeCard) -> Option<String> {
    let json = serde_json::to_vec(card).ok()?;
    Some(format!("{MIXTAPE_PREFIX}{}", b64url_encode(&json)))
}

/// Bangun URL web lengkap `https://kaset.cheloarchive.my.id/m/k1_...`.
pub fn build_mixtape_url(card: &MixtapeCard) -> Option<String> {
    let code = encode_mixtape(card)?;
    Some(format!("{MIXTAPE_WEB_BASE}/{code}"))
}

/// Decode kode mentah `k1_<base64url>`.
pub fn decode_mixtape(code: &str) -> Option<MixtapeCard> {
    let trimmed = code.trim();
    let payload = trimmed.strip_prefix(MIXTAPE_PREFIX)?;
    if payload.is_empty() || payload.len() > 8192 {
        return None;
    }
    let bytes = b64url_decode(payload)?;
    let mut card: MixtapeCard = serde_json::from_slice(&bytes).ok()?;
    card.tracks.retain(|t| !t.video_id.trim().is_empty());
    card.tracks.truncate(MAX_MIXTAPE_TRACKS);
    if card.tracks.is_empty() {
        return None;
    }
    Some(card)
}

/// Terima URL web (`https://.../m/k1_...`), deep link (`kaset://m/k1_...`),
/// atau kode pita mentah (`k1_...`).
pub fn parse_mixtape_link(raw: &str) -> Option<MixtapeCard> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let code = if let Some(rest) = s.strip_prefix("kaset://m/") {
        rest.split(['?', '#', '/']).next().unwrap_or("")
    } else if let Some(idx) = s.find("/m/") {
        s[idx + 3..].split(['?', '#', '/']).next().unwrap_or("")
    } else {
        s
    };
    decode_mixtape(code)
}

// ── RFC 4648 URL-safe Base64 tanpa padding (0 dependensi eksternal) ──────────

const B64_TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn b64url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_TBL[((n >> 18) & 63) as usize] as char);
        out.push(B64_TBL[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_TBL[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(B64_TBL[(n & 63) as usize] as char);
        }
    }
    out
}

fn b64url_val(b: u8) -> Option<u32> {
    match b {
        b'A'..=b'Z' => Some((b - b'A') as u32),
        b'a'..=b'z' => Some((b - b'a' + 26) as u32),
        b'0'..=b'9' => Some((b - b'0' + 52) as u32),
        b'-' | b'+' => Some(62),
        b'_' | b'/' => Some(63),
        _ => None,
    }
}

fn b64url_decode(input: &str) -> Option<Vec<u8>> {
    let bytes: Vec<u8> = input.bytes().filter(|&b| b != b'=').collect();
    if bytes.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity((bytes.len() * 3) / 4);
    for chunk in bytes.chunks(4) {
        let v0 = b64url_val(chunk[0])?;
        let v1 = b64url_val(chunk[1])?;
        out.push(((v0 << 2) | (v1 >> 4)) as u8);
        if let Some(&c2) = chunk.get(2) {
            let v2 = b64url_val(c2)?;
            out.push((((v1 & 0x0F) << 4) | (v2 >> 2)) as u8);
            if let Some(&c3) = chunk.get(3) {
                let v3 = b64url_val(c3)?;
                out.push((((v2 & 0x03) << 6) | v3) as u8);
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tr(id: &str, title: &str, artist: &str) -> Track {
        Track {
            video_id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: None,
            duration_ms: None,
            cover_key: Track::cover_key_for(id),
        }
    }

    #[test]
    fn encode_decode_mixtape_roundtrip_dan_url() {
        let card = MixtapeCard::new(
            "Late Night Drive",
            "@chelo",
            "Buat nemenin ngoding malam",
            "ice",
            vec![
                tr("srjhoxEE4Uk", "seasons", "wave to earth"),
                tr("yIPpLTRlMDw", "Untitled", "Hindia"),
            ],
        )
        .expect("card");

        let url = build_mixtape_url(&card).expect("url");
        assert!(url.starts_with("https://kaset.cheloarchive.my.id/m/k1_"));
        let decoded = parse_mixtape_link(&url).expect("decode url");
        assert_eq!(decoded, card);

        let deep = url.replace("https://kaset.cheloarchive.my.id/m/", "kaset://m/");
        assert_eq!(parse_mixtape_link(&deep).expect("deep"), card);
    }

    #[test]
    fn shell_for_accent_memilih_warna_terdekat() {
        assert_eq!(shell_for_accent_rgb(0x7DD3FC), "ice");
        assert_eq!(shell_for_accent_rgb(0xF2C900), "amber");
        assert_eq!(shell_for_accent_rgb(0x10B981), "mint");
    }
}
