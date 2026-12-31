//! Mesin **Taste Match (Kecocokan Selera)** & **Mix Berdua (Blend)**.
//!
//! Membandingkan selera musik lokal pengguna (favorit + riwayat putar SQLite)
//! dengan profil publik teman (`top_artist`, `pinned_playlists`, dan lagu pada
//! postingan sosial) secara murni lokal tanpa endpoint backend tambahan.

use std::collections::{HashMap, HashSet};

use crate::db::{self, stats::artis_utama, Db};
use crate::models::Track;
use crate::social::{PublicProfile, SocialPost};

/// Hasil perhitungan kecocokan selera & daftar lagu **Mix Berdua (Blend)**.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TasteMatchResult {
    /// Skor kecocokan `0..=99` (0 bila salah satu belum punya riwayat lagu).
    pub score: u8,
    pub label_id: &'static str,
    pub label_en: &'static str,
    /// Hingga 6 artis yang sama-sama sering diputar kedua pendengar.
    pub shared_artists: Vec<String>,
    /// Jumlah lagu identik (`video_id` sama) yang ditemukan.
    pub shared_track_count: usize,
    /// Daftar lagu campuran (hingga 24 lagu) siap diputar atau disimpan jadi playlist.
    pub blend_tracks: Vec<Track>,
}

fn norm_artist(raw: &str) -> String {
    let utama = artis_utama(raw);
    let pilih = if utama.is_empty() { raw.trim() } else { utama };
    pilih.trim().to_ascii_lowercase()
}

fn label_for_score(score: u8) -> (&'static str, &'static str) {
    if score >= 85 {
        ("Sekufu Musik", "Musical Soulmates")
    } else if score >= 65 {
        ("Satu Frekuensi", "Same Wavelength")
    } else if score >= 40 {
        ("Nyambung Seru", "Great Vibe Mix")
    } else if score > 0 {
        ("Eksplorasi Baru", "Fresh Discovery")
    } else {
        ("Belum Cukup Data", "Not Enough Data")
    }
}

/// Hitung kecocokan selera lokal terhadap profil publik `other` beserta postingannya.
pub fn compute_taste_match(
    db: &Db,
    other: &PublicProfile,
    other_posts: &[SocialPost],
) -> TasteMatchResult {
    let mut my_tracks: Vec<Track> = Vec::new();
    let mut seen_my: HashSet<String> = HashSet::new();

    if let Ok(favs) = db::library::list_favorites(db) {
        for t in favs {
            if seen_my.insert(t.video_id.clone()) {
                my_tracks.push(t);
            }
        }
    }
    if let Ok(hist) = db::library::list_history(db, 160) {
        for t in hist {
            if seen_my.insert(t.video_id.clone()) {
                my_tracks.push(t);
            }
        }
    }

    // Kumpulkan lagu & artis milik profil tujuan.
    let mut their_tracks: Vec<Track> = Vec::new();
    let mut seen_their: HashSet<String> = HashSet::new();

    for pl in &other.pinned_playlists {
        for pt in &pl.preview_tracks {
            let vid = pt.video_id.trim();
            if vid.is_empty() || !seen_their.insert(vid.to_string()) {
                continue;
            }
            their_tracks.push(Track {
                video_id: vid.to_string(),
                title: pt.title.clone(),
                artist: pt.artist.clone(),
                album: None,
                duration_ms: pt.duration_ms.filter(|&d| d > 0).map(|d| d as u64),
                cover_key: Track::cover_key_for(vid),
            });
        }
    }
    for post in other_posts {
        let Some(vid) = post
            .video_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if !seen_their.insert(vid.to_string()) {
            continue;
        }
        their_tracks.push(Track {
            video_id: vid.to_string(),
            title: post
                .track_title
                .clone()
                .unwrap_or_else(|| "Tanpa Judul".into()),
            artist: post.track_artist.clone().unwrap_or_default(),
            album: None,
            duration_ms: None,
            cover_key: Track::cover_key_for(vid),
        });
    }

    let mut my_artists: HashMap<String, String> = HashMap::new();
    for t in &my_tracks {
        let key = norm_artist(&t.artist);
        if !key.is_empty() {
            my_artists
                .entry(key)
                .or_insert_with(|| artis_utama(&t.artist).to_string());
        }
    }

    let mut their_artists: HashMap<String, String> = HashMap::new();
    if let Some(top) = other
        .top_artist
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let key = norm_artist(top);
        if !key.is_empty() {
            their_artists.entry(key).or_insert_with(|| top.to_string());
        }
    }
    for t in &their_tracks {
        let key = norm_artist(&t.artist);
        if !key.is_empty() {
            their_artists
                .entry(key)
                .or_insert_with(|| artis_utama(&t.artist).to_string());
        }
    }

    if my_artists.is_empty() && their_artists.is_empty() {
        let (label_id, label_en) = label_for_score(0);
        return TasteMatchResult {
            score: 0,
            label_id,
            label_en,
            shared_artists: Vec::new(),
            shared_track_count: 0,
            blend_tracks: Vec::new(),
        };
    }

    // Artis yang sama-sama didengar.
    let mut shared_artists: Vec<String> = their_artists
        .iter()
        .filter(|(k, _)| my_artists.contains_key(*k))
        .map(|(_, display)| display.clone())
        .collect();
    shared_artists.sort_by_key(|a| a.to_ascii_lowercase());
    let total_shared_artists = shared_artists.len();
    shared_artists.truncate(6);

    // Lagu identik.
    let shared_ids: HashSet<String> = their_tracks
        .iter()
        .filter(|t| seen_my.contains(&t.video_id))
        .map(|t| t.video_id.clone())
        .collect();
    let shared_track_count = shared_ids.len();

    // Skor kecocokan berbobot (overlap artis + lagu identik + top artist match).
    let min_artist_pool = my_artists.len().min(their_artists.len()).max(1) as f32;
    let artist_ratio = (total_shared_artists as f32 / min_artist_pool).clamp(0.0, 1.0);
    let track_bonus = (shared_track_count as f32 * 8.0).min(24.0);
    let top_match_bonus = other
        .top_artist
        .as_deref()
        .map(norm_artist)
        .filter(|k| !k.is_empty() && my_artists.contains_key(k))
        .map(|_| 18.0)
        .unwrap_or(0.0);

    let base = if my_tracks.is_empty() || their_tracks.is_empty() && their_artists.is_empty() {
        0.0
    } else {
        22.0 + artist_ratio * 52.0 + track_bonus + top_match_bonus
    };
    let score = if base <= 0.0 {
        0
    } else {
        (base.round() as i32).clamp(18, 99) as u8
    };
    let (label_id, label_en) = label_for_score(score);

    // Bangun Mix Berdua (Blend): lagu bersama dulu, lalu selang-seling milik berdua.
    let mut blend_tracks: Vec<Track> = Vec::with_capacity(24);
    let mut used: HashSet<String> = HashSet::new();

    for t in &their_tracks {
        if shared_ids.contains(&t.video_id) && used.insert(t.video_id.clone()) {
            blend_tracks.push(t.clone());
            if blend_tracks.len() >= 24 {
                break;
            }
        }
    }

    let mut i_their = 0usize;
    let mut i_my = 0usize;
    while blend_tracks.len() < 24 && (i_their < their_tracks.len() || i_my < my_tracks.len()) {
        while i_their < their_tracks.len() {
            let t = &their_tracks[i_their];
            i_their += 1;
            if used.insert(t.video_id.clone()) {
                blend_tracks.push(t.clone());
                break;
            }
        }
        if blend_tracks.len() >= 24 {
            break;
        }
        while i_my < my_tracks.len() {
            let t = &my_tracks[i_my];
            i_my += 1;
            if used.insert(t.video_id.clone()) {
                blend_tracks.push(t.clone());
                break;
            }
        }
    }

    TasteMatchResult {
        score,
        label_id,
        label_en,
        shared_artists,
        shared_track_count,
        blend_tracks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::social::{PinnedPlaylistSummary, PinnedTrackPreview};

    fn tr(id: &str, title: &str, artist: &str) -> Track {
        Track {
            video_id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: None,
            duration_ms: Some(200_000),
            cover_key: Track::cover_key_for(id),
        }
    }

    #[test]
    fn hitung_kecocokan_dan_blend_selang_seling() {
        let db = Db::open_in_memory().unwrap();
        db::library::record_play(&db, &tr("vidA", "Seasons", "wave to earth")).unwrap();
        db::library::record_play(&db, &tr("vidB", "Bad", "wave to earth")).unwrap();
        db::library::record_play(&db, &tr("vidC", "Cinnamon Girl", "Lana Del Rey")).unwrap();

        let other = PublicProfile {
            user_id: "u2".into(),
            handle: "rea".into(),
            display_name: "Rea".into(),
            avatar_url: None,
            bio: String::new(),
            equipped_border: "default".into(),
            equipped_title: None,
            featured_collectibles: Vec::new(),
            pinned_playlists: vec![PinnedPlaylistSummary {
                id: "1".into(),
                name: "Chill".into(),
                track_count: 2,
                cover_url: None,
                preview_tracks: vec![
                    PinnedTrackPreview {
                        video_id: "vidA".into(),
                        title: "Seasons".into(),
                        artist: "wave to earth".into(),
                        duration_ms: Some(256_000),
                    },
                    PinnedTrackPreview {
                        video_id: "vidD".into(),
                        title: "Sienna".into(),
                        artist: "The Marias".into(),
                        duration_ms: Some(220_000),
                    },
                ],
            }],
            listening_hours: 40,
            active_streak: 7,
            top_artist: Some("wave to earth".into()),
            is_dev: false,
            updated_at: None,
        };

        let res = compute_taste_match(&db, &other, &[]);
        assert!(res.score >= 65, "score harus tinggi: {}", res.score);
        assert_eq!(res.shared_track_count, 1);
        assert!(res
            .shared_artists
            .iter()
            .any(|a| a.eq_ignore_ascii_case("wave to earth")));
        // Lagu bersama di posisi awal, sisanya selang-seling unik.
        assert_eq!(res.blend_tracks[0].video_id, "vidA");
        assert_eq!(res.blend_tracks.len(), 4);
    }
}
