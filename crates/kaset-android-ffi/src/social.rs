//! Permukaan FFI Sosial & Kartu QR (Tahap 2–3 Android).
//!
//! Seluruh logika bisnis tetap di `kaset_core::social` & `kaset_core::qr_card`.
//! Semua panggilan `reqwest` dibungkus di dalam `self.runtime.block_on(async { ... })`.
//! Sesi Supabase diselesaikan internal di Rust (auto-refresh JWT + retry 401 +
//! fallback `SUPABASE_ANON_KEY` untuk baca publik) sehingga Kotlin tidak pernah
//! memegang `access_token` mentah.

use super::*;

use kaset_core::qr_card::{self, QrCardSpec, QrCardTheme};
use kaset_core::social::{
    self, FollowSummary, PinnedPlaylistSummary, PinnedTrackPreview, PublicProfile,
    PublicProfileUpsert, SocialError, SocialPost, SocialPostInput,
};

const KEY_PROFILE_HANDLE: &str = "profile.handle";

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidQrMatrix {
    pub size: u32,
    pub modules: Vec<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidQrCardSpec {
    pub display_name: String,
    pub handle: String,
    pub equipped_title: Option<String>,
    pub bio: Option<String>,
    pub listening_hours: i32,
    pub active_streak: i32,
    pub avatar_bytes: Option<Vec<u8>>,
    pub dark_theme: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidPinnedTrackPreview {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub duration_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidPinnedPlaylistSummary {
    pub id: String,
    pub name: String,
    pub track_count: u32,
    pub cover_url: Option<String>,
    pub preview_tracks: Vec<AndroidPinnedTrackPreview>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidPublicProfile {
    pub user_id: String,
    pub handle: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub bio: String,
    pub equipped_border: String,
    pub equipped_title: Option<String>,
    pub featured_collectibles: Vec<String>,
    pub pinned_playlists: Vec<AndroidPinnedPlaylistSummary>,
    pub listening_hours: i32,
    pub active_streak: i32,
    pub top_artist: Option<String>,
    pub is_dev: bool,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidFollowSummary {
    pub followers_count: u32,
    pub following_count: u32,
    pub followers: Vec<AndroidPublicProfile>,
    pub following: Vec<AndroidPublicProfile>,
    pub is_following: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidSocialPostInput {
    pub body: String,
    pub video_id: Option<String>,
    pub track_title: Option<String>,
    pub track_artist: Option<String>,
    pub track_cover_url: Option<String>,
    pub quote_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidSocialPost {
    pub id: String,
    pub user_id: String,
    pub body: String,
    pub video_id: Option<String>,
    pub track_title: Option<String>,
    pub track_artist: Option<String>,
    pub track_cover_url: Option<String>,
    pub quote_text: Option<String>,
    pub created_at: String,
    pub author: Option<AndroidPublicProfile>,
    pub like_count: u32,
    pub liked_by_me: bool,
}

fn map_profile(p: PublicProfile) -> AndroidPublicProfile {
    AndroidPublicProfile {
        user_id: p.user_id,
        handle: p.handle,
        display_name: p.display_name,
        avatar_url: p.avatar_url,
        bio: p.bio,
        equipped_border: p.equipped_border,
        equipped_title: p.equipped_title,
        featured_collectibles: p.featured_collectibles,
        pinned_playlists: p
            .pinned_playlists
            .into_iter()
            .map(|pl| AndroidPinnedPlaylistSummary {
                id: pl.id,
                name: pl.name,
                track_count: pl.track_count as u32,
                cover_url: pl.cover_url,
                preview_tracks: pl
                    .preview_tracks
                    .into_iter()
                    .map(|t| AndroidPinnedTrackPreview {
                        video_id: t.video_id,
                        title: t.title,
                        artist: t.artist,
                        duration_ms: t.duration_ms.map(|d| d as i64),
                    })
                    .collect(),
            })
            .collect(),
        listening_hours: p.listening_hours,
        active_streak: p.active_streak,
        top_artist: p.top_artist,
        is_dev: p.is_dev,
        updated_at: p.updated_at,
    }
}

fn map_follows(f: FollowSummary) -> AndroidFollowSummary {
    AndroidFollowSummary {
        followers_count: f.followers_count as u32,
        following_count: f.following_count as u32,
        followers: f.followers.into_iter().map(map_profile).collect(),
        following: f.following.into_iter().map(map_profile).collect(),
        is_following: f.is_following,
    }
}

fn map_post(p: SocialPost) -> AndroidSocialPost {
    AndroidSocialPost {
        id: p.id,
        user_id: p.user_id,
        body: p.body,
        video_id: p.video_id,
        track_title: p.track_title,
        track_artist: p.track_artist,
        track_cover_url: p.track_cover_url,
        quote_text: p.quote_text,
        created_at: p.created_at,
        author: p.author.map(map_profile),
        like_count: p.like_count as u32,
        liked_by_me: p.liked_by_me,
    }
}

/// Selesaikan sesi aktif opsional (refresh otomatis bila kedaluwarsa; jatuh ke `None`
/// agar baca publik tetap berjalan lewat `SUPABASE_ANON_KEY`).
async fn resolve_optional_session() -> (Option<String>, Option<String>) {
    let mut sesi = match muat_sesi() {
        Some(s) => s,
        None => return (None, None),
    };
    if sesi.kedaluwarsa() {
        if let (Some((base, key)), Ok(client)) = (supabase(), klien_http()) {
            if segarkan(&client, &base, &key, &mut sesi).await.is_err() {
                return (None, None);
            }
        } else {
            return (None, None);
        }
    }
    (Some(sesi.access_token), Some(sesi.user_id))
}

/// Paksa refresh token saat server mengembalikan `401 Unauthorized`.
async fn force_refresh_session() -> Option<Sesi> {
    let mut sesi = muat_sesi()?;
    let (base, key) = supabase()?;
    let client = klien_http().ok()?;
    sesi.expires_at = 0;
    segarkan(&client, &base, &key, &mut sesi).await.ok()?;
    Some(sesi)
}

/// Selesaikan sesi wajib untuk aksi tulis / feed mengikuti.
async fn resolve_required_session() -> Result<Sesi, FfiError> {
    let mut sesi =
        muat_sesi().ok_or_else(|| FfiError::baru("Masuk dengan Google terlebih dahulu."))?;
    if sesi.kedaluwarsa() {
        let (base, key) = supabase()
            .ok_or_else(|| FfiError::baru("Supabase belum dikonfigurasi pada build ini."))?;
        let client = klien_http()?;
        segarkan(&client, &base, &key, &mut sesi)
            .await
            .map_err(|_| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
    }
    Ok(sesi)
}

fn is_unauthorized(err: &SocialError) -> bool {
    matches!(err, SocialError::Unauthorized) || matches!(err, SocialError::Api { status: 401, .. })
}

#[uniffi::export]
pub fn public_profile_base_url() -> String {
    qr_card::PUBLIC_PROFILE_BASE_URL.to_string()
}

#[uniffi::export]
pub fn profile_share_url(handle: String) -> String {
    qr_card::profile_deep_link(&handle)
}

#[uniffi::export]
pub fn validate_social_handle(raw: String) -> Result<String, FfiError> {
    social::validate_handle(&raw).map_err(|e| FfiError::baru(e.to_string()))
}

#[uniffi::export]
pub fn parse_social_profile_target(raw: String) -> Option<String> {
    social::parse_profile_target(&raw)
}

#[uniffi::export]
pub fn generate_default_social_handle(display_name: String, user_id: String) -> String {
    social::generate_default_handle(&display_name, &user_id)
}

#[uniffi::export]
pub fn build_qr_matrix(payload: String) -> Result<AndroidQrMatrix, FfiError> {
    let m = qr_card::qr_matrix(&payload).map_err(FfiError::from)?;
    Ok(AndroidQrMatrix {
        size: m.size as u32,
        modules: m.modules,
    })
}

#[uniffi::export]
pub fn render_profile_qr_card_png(spec: AndroidQrCardSpec) -> Result<Vec<u8>, FfiError> {
    let core_spec = QrCardSpec {
        display_name: spec.display_name,
        handle: spec.handle,
        equipped_title: spec.equipped_title,
        bio: spec.bio,
        listening_hours: spec.listening_hours,
        active_streak: spec.active_streak,
        avatar_bytes: spec.avatar_bytes,
        theme: if spec.dark_theme {
            QrCardTheme::Dark
        } else {
            QrCardTheme::Light
        },
    };
    qr_card::render_qr_card_png(&core_spec).map_err(FfiError::from)
}

#[uniffi::export]
impl KasetCoreHandle {
    pub fn get_profile_handle(&self) -> String {
        kaset_core::db::get_setting(&self.state.db, KEY_PROFILE_HANDLE)
            .ok()
            .flatten()
            .and_then(|s| social::validate_handle(&s).ok())
            .unwrap_or_default()
    }

    pub fn set_profile_handle(&self, raw: String) -> Result<String, FfiError> {
        let valid = social::validate_handle(&raw).map_err(|e| FfiError::baru(e.to_string()))?;
        kaset_core::db::set_setting(&self.state.db, KEY_PROFILE_HANDLE, &valid)
            .map_err(FfiError::from)?;
        Ok(valid)
    }

    /// Baca byte avatar lokal (`profil_avatar.jpg`) bila ada untuk merender Kartu QR PNG.
    pub fn read_local_avatar_bytes(&self) -> Option<Vec<u8>> {
        let path = self.state.data_dir.join("profil_avatar.jpg");
        std::fs::read(path).ok().filter(|b| !b.is_empty())
    }

    pub fn social_check_handle_available(&self, handle: String) -> Result<bool, FfiError> {
        self.runtime
            .block_on(async {
                let (tok, uid) = resolve_optional_session().await;
                match social::check_handle_available(tok.as_deref(), &handle, uid.as_deref()).await
                {
                    Ok(avail) => Ok(avail),
                    Err(e) if is_unauthorized(&e) && tok.is_some() => {
                        let fresh = force_refresh_session().await;
                        let tok2 = fresh.as_ref().map(|s| s.access_token.as_str());
                        social::check_handle_available(tok2, &handle, uid.as_deref()).await
                    }
                    Err(e) => Err(e),
                }
            })
            .map_err(|e| FfiError::baru(e.to_string()))
    }

    /// Kumpulkan profil lokal (nama, `@handle`, bio, border, title, collectibles,
    /// hingga 4 playlist pilihan, dan ringkasan statistik) lalu push ke `public_profiles`.
    pub fn social_sync_my_public_profile(
        &self,
        equipped_border: String,
        featured_collectibles: Vec<String>,
    ) -> Result<AndroidPublicProfile, FfiError> {
        let info = self.get_profile_info();
        let display_name = info
            .name
            .trim()
            .chars()
            .take(social::MAX_DISPLAY_NAME_LEN)
            .collect::<String>();
        let bio = self.get_profile_bio();
        let equipped_title = self.get_profile_equipped_title();
        let pinned_ids = self.get_profile_pinned_playlists();

        // Kumpulkan hingga 4 playlist pilihan beserta pratinjau maks 10 lagu
        let all_playlists = self.list_playlists().unwrap_or_default();
        let mut pinned_playlists = Vec::new();
        for pid in pinned_ids.iter().take(social::MAX_PINNED_PLAYLISTS) {
            if let Some(pl) = all_playlists.iter().find(|p| p.id == *pid) {
                let tracks = self.get_playlist_tracks(pl.id.clone()).unwrap_or_default();
                let cover_url = tracks
                    .first()
                    .map(|t| format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", t.video_id.trim()));
                let preview_tracks = tracks
                    .iter()
                    .take(social::MAX_PREVIEW_TRACKS)
                    .map(|t| PinnedTrackPreview {
                        video_id: t.video_id.clone(),
                        title: t.title.clone(),
                        artist: t.artist.clone(),
                        duration_ms: t.duration_ms.filter(|d| *d >= 0).map(|d| d as u64),
                    })
                    .collect();
                pinned_playlists.push(PinnedPlaylistSummary {
                    id: pl.id.clone(),
                    name: pl.name.clone(),
                    track_count: tracks.len(),
                    cover_url,
                    preview_tracks,
                });
            }
        }

        // Ringkasan statistik ringan (`all`)
        let stats = self.get_listening_stats("all".into()).ok();
        let listening_hours = stats
            .as_ref()
            .map(|s| (s.total_ms / 3_600_000) as i32)
            .unwrap_or(0);
        let active_streak = stats.as_ref().map(|s| s.streak_hari as i32).unwrap_or(0);
        let top_artist = stats
            .as_ref()
            .and_then(|s| s.top_artis.first())
            .map(|a| a.artist.clone());

        let saved_handle = self.get_profile_handle();
        let cached_avatar_url =
            kaset_core::db::get_setting(&self.state.db, "profil_avatar_cached_url")
                .ok()
                .flatten()
                .map(|s| s.trim().to_string())
                .filter(|u| u.starts_with("http://") || u.starts_with("https://"));

        let prof = self.runtime.block_on(async {
            let sesi = resolve_required_session().await?;
            // Selalu cek profil cloud terlebih dulu agar login ulang (state lokal kosong)
            // tidak pernah menimpa handle/bio/title/border/collectibles yang sudah ada di server.
            let remote =
                social::fetch_public_profile_by_id(Some(&sesi.access_token), &sesi.user_id)
                    .await
                    .ok()
                    .flatten();

            let handle = if !saved_handle.is_empty() {
                saved_handle.clone()
            } else {
                let chosen = remote
                    .as_ref()
                    .map(|r| r.handle.clone())
                    .filter(|h| social::validate_handle(h).is_ok())
                    .unwrap_or_else(|| {
                        social::generate_default_handle(&display_name, &sesi.user_id)
                    });
                let _ = kaset_core::db::set_setting(&self.state.db, KEY_PROFILE_HANDLE, &chosen);
                chosen
            };

            let effective_bio = if !bio.trim().is_empty() {
                bio
            } else if let Some(rb) = remote
                .as_ref()
                .map(|r| r.bio.trim())
                .filter(|b| !b.is_empty())
            {
                let _ = self.set_profile_bio(rb.to_string());
                rb.to_string()
            } else {
                String::new()
            };

            let effective_title = if equipped_title.is_some() {
                equipped_title
            } else if let Some(rt) = remote
                .as_ref()
                .and_then(|r| r.equipped_title.clone())
                .filter(|t| !t.trim().is_empty())
            {
                let _ = self.set_profile_equipped_title(Some(rt.clone()));
                Some(rt)
            } else {
                None
            };

            let effective_border = {
                let local_b = equipped_border.trim();
                if !local_b.is_empty() && local_b != "default" {
                    local_b.to_string()
                } else if let Some(rb) = remote
                    .as_ref()
                    .map(|r| r.equipped_border.trim())
                    .filter(|b| !b.is_empty() && *b != "default")
                {
                    rb.to_string()
                } else {
                    "default".to_string()
                }
            };

            let effective_collectibles = if !featured_collectibles.is_empty() {
                featured_collectibles.into_iter().take(3).collect()
            } else if let Some(rc) = remote
                .as_ref()
                .map(|r| &r.featured_collectibles)
                .filter(|c| !c.is_empty())
            {
                rc.iter().take(3).cloned().collect()
            } else {
                Vec::new()
            };

            let effective_pinned = if !pinned_playlists.is_empty() {
                pinned_playlists
            } else if let Some(rp) = remote
                .as_ref()
                .map(|r| &r.pinned_playlists)
                .filter(|p| !p.is_empty())
            {
                rp.clone()
            } else {
                Vec::new()
            };

            let avatar_url = cached_avatar_url
                .or_else(|| {
                    remote
                        .as_ref()
                        .and_then(|r| r.avatar_url.clone())
                        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
                })
                .or_else(|| {
                    sesi.avatar_url
                        .as_deref()
                        .map(str::trim)
                        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
                        .map(str::to_string)
                });

            let payload = PublicProfileUpsert {
                user_id: sesi.user_id.clone(),
                handle,
                display_name: if display_name.is_empty() {
                    remote
                        .as_ref()
                        .map(|r| r.display_name.clone())
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or_else(|| "Kaset Listener".into())
                } else {
                    display_name
                },
                avatar_url,
                bio: effective_bio,
                equipped_border: effective_border,
                equipped_title: effective_title,
                featured_collectibles: effective_collectibles,
                pinned_playlists: effective_pinned,
                listening_hours,
                active_streak,
                top_artist,
            };

            match social::upsert_public_profile(&sesi.access_token, &payload).await {
                Ok(p) => Ok(p),
                Err(e) if is_unauthorized(&e) => {
                    let fresh = force_refresh_session()
                        .await
                        .ok_or_else(|| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
                    social::upsert_public_profile(&fresh.access_token, &payload)
                        .await
                        .map_err(|err| FfiError::baru(err.to_string()))
                }
                Err(e) => Err(FfiError::baru(e.to_string())),
            }
        })?;

        let _ = kaset_core::db::set_setting(&self.state.db, KEY_PROFILE_HANDLE, &prof.handle);
        Ok(map_profile(prof))
    }

    pub fn social_fetch_profile_by_id(
        &self,
        user_id: String,
    ) -> Result<Option<AndroidPublicProfile>, FfiError> {
        let prof = self
            .runtime
            .block_on(async {
                let (tok, _) = resolve_optional_session().await;
                match social::fetch_public_profile_by_id(tok.as_deref(), &user_id).await {
                    Ok(p) => Ok(p),
                    Err(e) if is_unauthorized(&e) && tok.is_some() => {
                        let fresh = force_refresh_session().await;
                        let tok2 = fresh.as_ref().map(|s| s.access_token.as_str());
                        social::fetch_public_profile_by_id(tok2, &user_id).await
                    }
                    Err(e) => Err(e),
                }
            })
            .map_err(|e| FfiError::baru(e.to_string()))?;
        Ok(prof.map(map_profile))
    }

    pub fn social_fetch_profile_by_handle(
        &self,
        handle: String,
    ) -> Result<Option<AndroidPublicProfile>, FfiError> {
        let prof = self
            .runtime
            .block_on(async {
                let (tok, _) = resolve_optional_session().await;
                match social::fetch_public_profile_by_handle(tok.as_deref(), &handle).await {
                    Ok(p) => Ok(p),
                    Err(e) if is_unauthorized(&e) && tok.is_some() => {
                        let fresh = force_refresh_session().await;
                        let tok2 = fresh.as_ref().map(|s| s.access_token.as_str());
                        social::fetch_public_profile_by_handle(tok2, &handle).await
                    }
                    Err(e) => Err(e),
                }
            })
            .map_err(|e| FfiError::baru(e.to_string()))?;
        Ok(prof.map(map_profile))
    }

    pub fn social_search_users(
        &self,
        query: String,
        limit: u32,
    ) -> Result<Vec<AndroidPublicProfile>, FfiError> {
        let list = self
            .runtime
            .block_on(async {
                let (tok, _) = resolve_optional_session().await;
                match social::search_users(tok.as_deref(), &query, limit as usize).await {
                    Ok(rows) => Ok(rows),
                    Err(e) if is_unauthorized(&e) && tok.is_some() => {
                        let fresh = force_refresh_session().await;
                        let tok2 = fresh.as_ref().map(|s| s.access_token.as_str());
                        social::search_users(tok2, &query, limit as usize).await
                    }
                    Err(e) => Err(e),
                }
            })
            .map_err(|e| FfiError::baru(e.to_string()))?;
        Ok(list.into_iter().map(map_profile).collect())
    }

    pub fn social_follow_user(&self, following_id: String) -> Result<(), FfiError> {
        self.runtime.block_on(async {
            let sesi = resolve_required_session().await?;
            match social::follow_user(&sesi.access_token, &sesi.user_id, &following_id).await {
                Ok(()) => Ok(()),
                Err(e) if is_unauthorized(&e) => {
                    let fresh = force_refresh_session()
                        .await
                        .ok_or_else(|| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
                    social::follow_user(&fresh.access_token, &fresh.user_id, &following_id)
                        .await
                        .map_err(|err| FfiError::baru(err.to_string()))
                }
                Err(e) => Err(FfiError::baru(e.to_string())),
            }
        })
    }

    pub fn social_unfollow_user(&self, following_id: String) -> Result<(), FfiError> {
        self.runtime.block_on(async {
            let sesi = resolve_required_session().await?;
            match social::unfollow_user(&sesi.access_token, &sesi.user_id, &following_id).await {
                Ok(()) => Ok(()),
                Err(e) if is_unauthorized(&e) => {
                    let fresh = force_refresh_session()
                        .await
                        .ok_or_else(|| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
                    social::unfollow_user(&fresh.access_token, &fresh.user_id, &following_id)
                        .await
                        .map_err(|err| FfiError::baru(err.to_string()))
                }
                Err(e) => Err(FfiError::baru(e.to_string())),
            }
        })
    }

    pub fn social_fetch_follows(
        &self,
        target_user_id: String,
    ) -> Result<AndroidFollowSummary, FfiError> {
        let summary = self
            .runtime
            .block_on(async {
                let (tok, viewer_uid) = resolve_optional_session().await;
                match social::fetch_follow_counts_and_lists(
                    tok.as_deref(),
                    &target_user_id,
                    viewer_uid.as_deref(),
                )
                .await
                {
                    Ok(s) => Ok(s),
                    Err(e) if is_unauthorized(&e) && tok.is_some() => {
                        let fresh = force_refresh_session().await;
                        let tok2 = fresh.as_ref().map(|s| s.access_token.as_str());
                        let uid2 = fresh.as_ref().map(|s| s.user_id.as_str());
                        social::fetch_follow_counts_and_lists(tok2, &target_user_id, uid2).await
                    }
                    Err(e) => Err(e),
                }
            })
            .map_err(|e| FfiError::baru(e.to_string()))?;
        Ok(map_follows(summary))
    }

    pub fn social_create_post(
        &self,
        input: AndroidSocialPostInput,
    ) -> Result<AndroidSocialPost, FfiError> {
        let core_input = SocialPostInput {
            body: input.body,
            video_id: input.video_id,
            track_title: input.track_title,
            track_artist: input.track_artist,
            track_cover_url: input.track_cover_url,
            quote_text: input.quote_text,
        };
        let post = self.runtime.block_on(async {
            let sesi = resolve_required_session().await?;
            match social::create_post(&sesi.access_token, &sesi.user_id, &core_input).await {
                Ok(p) => Ok(p),
                Err(e) if is_unauthorized(&e) => {
                    let fresh = force_refresh_session()
                        .await
                        .ok_or_else(|| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
                    social::create_post(&fresh.access_token, &fresh.user_id, &core_input)
                        .await
                        .map_err(|err| FfiError::baru(err.to_string()))
                }
                Err(e) => Err(FfiError::baru(e.to_string())),
            }
        })?;
        Ok(map_post(post))
    }

    pub fn social_delete_post(&self, post_id: String) -> Result<(), FfiError> {
        self.runtime.block_on(async {
            let sesi = resolve_required_session().await?;
            match social::delete_post(&sesi.access_token, &post_id).await {
                Ok(()) => Ok(()),
                Err(e) if is_unauthorized(&e) => {
                    let fresh = force_refresh_session()
                        .await
                        .ok_or_else(|| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
                    social::delete_post(&fresh.access_token, &post_id)
                        .await
                        .map_err(|err| FfiError::baru(err.to_string()))
                }
                Err(e) => Err(FfiError::baru(e.to_string())),
            }
        })
    }

    pub fn social_toggle_post_like(
        &self,
        post_id: String,
        currently_liked: bool,
    ) -> Result<bool, FfiError> {
        self.runtime.block_on(async {
            let sesi = resolve_required_session().await?;
            match social::toggle_post_like(
                &sesi.access_token,
                &post_id,
                &sesi.user_id,
                currently_liked,
            )
            .await
            {
                Ok(liked) => Ok(liked),
                Err(e) if is_unauthorized(&e) => {
                    let fresh = force_refresh_session()
                        .await
                        .ok_or_else(|| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
                    social::toggle_post_like(
                        &fresh.access_token,
                        &post_id,
                        &fresh.user_id,
                        currently_liked,
                    )
                    .await
                    .map_err(|err| FfiError::baru(err.to_string()))
                }
                Err(e) => Err(FfiError::baru(e.to_string())),
            }
        })
    }

    pub fn social_fetch_following_feed(
        &self,
        limit: u32,
    ) -> Result<Vec<AndroidSocialPost>, FfiError> {
        let posts = self.runtime.block_on(async {
            let sesi = resolve_required_session().await?;
            match social::fetch_following_feed(
                Some(&sesi.access_token),
                &sesi.user_id,
                limit as usize,
            )
            .await
            {
                Ok(rows) => Ok(rows),
                Err(e) if is_unauthorized(&e) => {
                    let fresh = force_refresh_session()
                        .await
                        .ok_or_else(|| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
                    social::fetch_following_feed(
                        Some(&fresh.access_token),
                        &fresh.user_id,
                        limit as usize,
                    )
                    .await
                    .map_err(|err| FfiError::baru(err.to_string()))
                }
                Err(e) => Err(FfiError::baru(e.to_string())),
            }
        })?;
        Ok(posts.into_iter().map(map_post).collect())
    }

    pub fn social_fetch_explore_feed(
        &self,
        limit: u32,
    ) -> Result<Vec<AndroidSocialPost>, FfiError> {
        let posts = self
            .runtime
            .block_on(async {
                let (tok, viewer_uid) = resolve_optional_session().await;
                match social::fetch_explore_feed(
                    tok.as_deref(),
                    viewer_uid.as_deref(),
                    limit as usize,
                )
                .await
                {
                    Ok(rows) => Ok(rows),
                    Err(e) if is_unauthorized(&e) && tok.is_some() => {
                        let fresh = force_refresh_session().await;
                        let tok2 = fresh.as_ref().map(|s| s.access_token.as_str());
                        let uid2 = fresh.as_ref().map(|s| s.user_id.as_str());
                        social::fetch_explore_feed(tok2, uid2, limit as usize).await
                    }
                    Err(e) => Err(e),
                }
            })
            .map_err(|e| FfiError::baru(e.to_string()))?;
        Ok(posts.into_iter().map(map_post).collect())
    }

    pub fn social_fetch_user_posts(
        &self,
        target_user_id: String,
        limit: u32,
    ) -> Result<Vec<AndroidSocialPost>, FfiError> {
        let posts = self
            .runtime
            .block_on(async {
                let (tok, viewer_uid) = resolve_optional_session().await;
                match social::fetch_user_posts(
                    tok.as_deref(),
                    &target_user_id,
                    viewer_uid.as_deref(),
                    limit as usize,
                )
                .await
                {
                    Ok(rows) => Ok(rows),
                    Err(e) if is_unauthorized(&e) && tok.is_some() => {
                        let fresh = force_refresh_session().await;
                        let tok2 = fresh.as_ref().map(|s| s.access_token.as_str());
                        let uid2 = fresh.as_ref().map(|s| s.user_id.as_str());
                        social::fetch_user_posts(tok2, &target_user_id, uid2, limit as usize).await
                    }
                    Err(e) => Err(e),
                }
            })
            .map_err(|e| FfiError::baru(e.to_string()))?;
        Ok(posts.into_iter().map(map_post).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_dan_handle_ffi_berjalan_offline() {
        assert_eq!(
            public_profile_base_url(),
            "https://kaset.cheloarchive.my.id/u/"
        );
        assert_eq!(
            profile_share_url("@Chelo.Kaset".into()),
            "https://kaset.cheloarchive.my.id/u/chelo.kaset"
        );
        assert_eq!(
            validate_social_handle("  Chelo_99 ".into()).expect("valid"),
            "chelo_99"
        );
        assert!(validate_social_handle("..bad".into()).is_err());
        assert_eq!(
            parse_social_profile_target("https://kaset.cheloarchive.my.id/u/Chelo.Dev".into()),
            Some("chelo.dev".into())
        );

        let mat = build_qr_matrix(profile_share_url("chelo".into())).expect("qr");
        assert!(mat.size >= 21);
        assert_eq!(mat.modules.len(), (mat.size * mat.size) as usize);

        let png = render_profile_qr_card_png(AndroidQrCardSpec {
            display_name: "Chelo".into(),
            handle: "chelo".into(),
            equipped_title: Some("Winter '26".into()),
            bio: Some("Pendengar malam".into()),
            listening_hours: 42,
            active_streak: 7,
            avatar_bytes: None,
            dark_theme: true,
        })
        .expect("png");
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
    }

    #[test]
    fn profil_ekstra_dan_mode_terjemahan_auto_lewat_ffi() {
        let dir = tempfile::tempdir().expect("tempdir");
        let h =
            crate::KasetCoreHandle::init(dir.path().to_string_lossy().into_owned()).expect("init");

        h.set_profile_bio("Kolektor OST game".into()).expect("bio");
        assert_eq!(h.get_profile_bio(), "Kolektor OST game");
        h.set_profile_equipped_title(Some("Winter '26".into()))
            .expect("title");
        assert_eq!(
            h.get_profile_equipped_title().as_deref(),
            Some("Winter '26")
        );
        h.set_profile_pinned_playlists(vec![
            "1".into(),
            "2".into(),
            "3".into(),
            "4".into(),
            "5".into(),
        ])
        .expect("pin");
        assert_eq!(h.get_profile_pinned_playlists(), vec!["1", "2", "3", "4"]);
        assert_eq!(
            h.set_profile_handle("Chelo.Dev".into()).expect("h"),
            "chelo.dev"
        );
        assert_eq!(h.get_profile_handle(), "chelo.dev");
        assert!(h.read_local_avatar_bytes().is_none());

        let st = h.get_listening_stats("week".into()).expect("stats");
        assert_eq!(st.per_hari_jam.len(), 168);

        assert_eq!(h.get_lyrics_translation_mode(), "off");
        assert_eq!(
            h.set_lyrics_translation_mode("auto".into()).expect("mode"),
            "auto"
        );
        assert_eq!(h.get_lyrics_translation_mode(), "auto");
        assert_eq!(
            detect_lyrics_auto_target_ffi(vec!["自由の翼".into(), "隠された真実".into()]),
            Some("en".into())
        );
        assert_eq!(
            detect_lyrics_auto_target_ffi(vec![
                "I will always remember the night with you".into(),
                "When the stars were shining in your eyes".into(),
            ]),
            Some("id".into())
        );
        assert_eq!(
            detect_lyrics_auto_target_ffi(vec![
                "Aku dan kamu berjalan bersama di bawah hujan".into(),
                "Karena cinta ini tidak pernah padam".into(),
            ]),
            None
        );
    }
}
