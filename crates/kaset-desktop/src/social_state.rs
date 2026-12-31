//! State & controller latar untuk Kaset Social (profil publik, follow, feed,
//! pencarian pengguna, dan sinkronisasi otomatis `public_profiles`).
//!
//! Aturan wajib:
//! - 0 network / SQLite call di dalam `render()`.
//! - Setiap task latar membawa `auth_gen`; hasil dari sesi lama langsung dibuang.
//! - Semua panggilan `reqwest` berada di dalam blok `async` Tokio.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use gpui::{Context, FocusHandle, Window};

use kaset_core::db;
use kaset_core::qr_card::{qr_matrix, QrCardTheme, QrMatrix};
use kaset_core::social::{
    self, FollowSummary, PinnedPlaylistSummary, PinnedTrackPreview, PublicProfile,
    PublicProfileUpsert, SocialError, SocialPost, SocialPostInput,
};

use crate::model::{ActiveView, ToastKind, TrackRow};
use crate::overlay::Overlay;
use crate::{auth_sync, bidang_teks, text_input, Root};

pub const SETTING_PROFILE_HANDLE: &str = "profile.handle";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FeedTab {
    Following,
    Explore,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProfileTab {
    Overview,
    Posts,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SearchResultTab {
    Tracks,
    Users,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HandleCheckState {
    Idle,
    Checking(String),
    Available(String),
    Taken(String),
    Invalid(String),
}

#[derive(Clone, Debug)]
pub struct AttachedTrack {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub cover_url: String,
}

#[derive(Clone, Debug)]
pub struct QrDialogState {
    pub user_id: String,
    pub avatar_url: Option<String>,
    pub display_name: String,
    pub handle: String,
    pub equipped_title: Option<String>,
    pub bio: Option<String>,
    pub listening_hours: i32,
    pub active_streak: i32,
    pub theme: QrCardTheme,
    pub matrix: Option<QrMatrix>,
}

pub enum SocialEvent {
    SessionRefreshed {
        auth_gen: u64,
        session: Box<auth_sync::Session>,
    },
    MyProfileSynced {
        auth_gen: u64,
        result: Result<PublicProfile, String>,
    },
    MySocialLoaded {
        auth_gen: u64,
        profile: Option<PublicProfile>,
        follows: Option<FollowSummary>,
        posts: Option<Vec<SocialPost>>,
    },
    PublicProfileLoaded {
        auth_gen: u64,
        target_key: String,
        result: Result<(PublicProfile, FollowSummary, Vec<SocialPost>), String>,
    },
    FeedLoaded {
        auth_gen: u64,
        tab: FeedTab,
        result: Result<Vec<SocialPost>, String>,
    },
    UsersSearched {
        auth_gen: u64,
        is_global: bool,
        query: String,
        result: Result<Vec<PublicProfile>, String>,
    },
    FollowToggled {
        auth_gen: u64,
        target_user_id: String,
        desired_follow: bool,
        result: Result<(), String>,
    },
    PostCreated {
        auth_gen: u64,
        result: Result<SocialPost, String>,
    },
    PostDeleted {
        auth_gen: u64,
        post_id: String,
        result: Result<(), String>,
    },
    PostLikeToggled {
        auth_gen: u64,
        post_id: String,
        desired_liked: bool,
        result: Result<bool, String>,
    },
    HandleChecked {
        auth_gen: u64,
        seq: u64,
        candidate: String,
        result: Result<bool, String>,
    },
    AvatarCached {
        auth_gen: u64,
        url: String,
        path: Option<PathBuf>,
    },
}

impl SocialEvent {
    fn auth_gen(&self) -> u64 {
        match self {
            SocialEvent::SessionRefreshed { auth_gen, .. }
            | SocialEvent::MyProfileSynced { auth_gen, .. }
            | SocialEvent::MySocialLoaded { auth_gen, .. }
            | SocialEvent::PublicProfileLoaded { auth_gen, .. }
            | SocialEvent::FeedLoaded { auth_gen, .. }
            | SocialEvent::UsersSearched { auth_gen, .. }
            | SocialEvent::FollowToggled { auth_gen, .. }
            | SocialEvent::PostCreated { auth_gen, .. }
            | SocialEvent::PostDeleted { auth_gen, .. }
            | SocialEvent::PostLikeToggled { auth_gen, .. }
            | SocialEvent::HandleChecked { auth_gen, .. }
            | SocialEvent::AvatarCached { auth_gen, .. } => *auth_gen,
        }
    }
}

pub struct SocialState {
    pub tx: Sender<SocialEvent>,
    pub rx: Receiver<SocialEvent>,

    // Profil pribadi (cache sosial)
    pub my_handle: String,
    pub my_profile: Option<PublicProfile>,
    pub my_follows: FollowSummary,
    pub my_posts: Vec<SocialPost>,
    pub my_profile_tab: ProfileTab,

    // Cek ketersediaan handle real-time di modal Edit Profil
    pub handle_check: HandleCheckState,
    pub handle_check_seq: u64,
    pub handle_check_pending: Option<(String, Instant)>,

    // Profil publik pengguna lain (ActiveView::PublicProfile)
    pub prev_view: ActiveView,
    pub viewing_key: String,
    pub viewing_profile: Option<PublicProfile>,
    pub viewing_follows: FollowSummary,
    pub viewing_posts: Vec<SocialPost>,
    pub viewing_loading: bool,
    pub viewing_error: Option<String>,
    pub viewing_tab: ProfileTab,
    pub viewing_taste_match: Option<kaset_core::taste_match::TasteMatchResult>,
    pub follow_busy: bool,

    // Halaman Sosial (ActiveView::Social)
    pub feed_tab: FeedTab,
    pub feed_posts: Vec<SocialPost>,
    pub feed_loading: bool,
    pub feed_error: Option<String>,
    pub feed_loaded_once: bool,

    // Cari pengguna / tempel tautan kaset://u/... di halaman Sosial
    pub search_input: String,
    pub search_caret: text_input::Caret,
    pub search_focus: FocusHandle,
    pub search_tampil: Rc<bidang_teks::Keadaan>,
    pub search_results: Vec<PublicProfile>,
    pub search_loading: bool,
    pub search_done: bool,

    // Composer postingan ringkas di halaman Sosial
    pub composer_input: String,
    pub composer_caret: text_input::Caret,
    pub composer_focus: FocusHandle,
    pub composer_tampil: Rc<bidang_teks::Keadaan>,
    pub composer_quote_open: bool,
    pub composer_quote: String,
    pub composer_quote_caret: text_input::Caret,
    pub composer_quote_focus: FocusHandle,
    pub composer_quote_tampil: Rc<bidang_teks::Keadaan>,
    pub composer_attach: Option<AttachedTrack>,
    pub composer_busy: bool,

    // Tab Pengguna di pencarian global (search_view.rs)
    pub global_search_tab: SearchResultTab,
    pub global_user_query: String,
    pub global_user_results: Vec<PublicProfile>,
    pub global_user_loading: bool,

    // Modal Kartu QR Profil
    pub qr_modal: Option<QrDialogState>,

    // Cache gambar HTTPS lokal (avatar profil publik & cover kustom playlist publik)
    // karena GPUI 0.2.2 tidak memiliki HTTP client bawaan untuk `img(https://...)`.
    pub avatar_cache: HashMap<String, PathBuf>,
    pub avatar_pending: HashSet<String>,
    pub avatar_failed: HashSet<String>,
}

impl SocialState {
    pub fn new(db: &db::Db, cx: &mut Context<Root>) -> Self {
        let (tx, rx) = mpsc::channel();
        let my_handle = db::get_setting(db, SETTING_PROFILE_HANDLE)
            .ok()
            .flatten()
            .and_then(|s| social::validate_handle(&s).ok())
            .unwrap_or_default();
        Self {
            tx,
            rx,
            my_handle,
            my_profile: None,
            my_follows: FollowSummary::default(),
            my_posts: Vec::new(),
            my_profile_tab: ProfileTab::Overview,
            handle_check: HandleCheckState::Idle,
            handle_check_seq: 0,
            handle_check_pending: None,
            prev_view: ActiveView::Social,
            viewing_key: String::new(),
            viewing_profile: None,
            viewing_follows: FollowSummary::default(),
            viewing_posts: Vec::new(),
            viewing_loading: false,
            viewing_error: None,
            viewing_tab: ProfileTab::Overview,
            viewing_taste_match: None,
            follow_busy: false,
            feed_tab: FeedTab::Following,
            feed_posts: Vec::new(),
            feed_loading: false,
            feed_error: None,
            feed_loaded_once: false,
            search_input: String::new(),
            search_caret: text_input::Caret::default(),
            search_focus: cx.focus_handle(),
            search_tampil: Default::default(),
            search_results: Vec::new(),
            search_loading: false,
            search_done: false,
            composer_input: String::new(),
            composer_caret: text_input::Caret::default(),
            composer_focus: cx.focus_handle(),
            composer_tampil: Default::default(),
            composer_quote_open: false,
            composer_quote: String::new(),
            composer_quote_caret: text_input::Caret::default(),
            composer_quote_focus: cx.focus_handle(),
            composer_quote_tampil: Default::default(),
            composer_attach: None,
            composer_busy: false,
            global_search_tab: SearchResultTab::Tracks,
            global_user_query: String::new(),
            global_user_results: Vec::new(),
            global_user_loading: false,
            qr_modal: None,
            avatar_cache: HashMap::new(),
            avatar_pending: HashSet::new(),
            avatar_failed: HashSet::new(),
        }
    }

    /// Bersihkan seluruh state sosial terkait akun saat logout / ganti akun.
    pub fn reset_on_logout(&mut self) {
        self.my_handle.clear();
        self.my_profile = None;
        self.my_follows = FollowSummary::default();
        self.my_posts.clear();
        self.handle_check = HandleCheckState::Idle;
        self.handle_check_pending = None;
        self.viewing_profile = None;
        self.viewing_follows = FollowSummary::default();
        self.viewing_posts.clear();
        self.viewing_loading = false;
        self.viewing_error = None;
        self.follow_busy = false;
        self.feed_posts.clear();
        self.feed_loading = false;
        self.feed_error = None;
        self.feed_loaded_once = false;
        self.composer_input.clear();
        self.composer_quote.clear();
        self.composer_quote_open = false;
        self.composer_attach = None;
        self.composer_busy = false;
        self.qr_modal = None;
    }
}

/// Segarkan token sesi untuk operasi baca publik; bila refresh gagal atau belum login,
/// kembalikan `None` supaya request tetap berjalan mulus memakai `SUPABASE_ANON_KEY`.
async fn token_baca_segar(
    session: Option<auth_sync::Session>,
    auth_gen: u64,
    tx: &Sender<SocialEvent>,
) -> Option<String> {
    let mut sesi = session?;
    let lama = sesi.access_token.clone();
    match auth_sync::pastikan_token_segar(&mut sesi, auth_gen, false).await {
        Ok(tok) => {
            if tok != lama {
                let _ = tx.send(SocialEvent::SessionRefreshed {
                    auth_gen,
                    session: Box::new(sesi),
                });
            }
            Some(tok)
        }
        Err(_) => None,
    }
}

/// Segarkan token sesi untuk operasi tulis terautentikasi (push profil, follow, post, like).
async fn token_tulis_segar(
    sesi: &mut auth_sync::Session,
    auth_gen: u64,
    tx: &Sender<SocialEvent>,
    paksa: bool,
) -> Result<String, SocialError> {
    let lama = sesi.access_token.clone();
    match auth_sync::pastikan_token_segar(sesi, auth_gen, paksa).await {
        Ok(tok) => {
            if tok != lama {
                let _ = tx.send(SocialEvent::SessionRefreshed {
                    auth_gen,
                    session: Box::new(sesi.clone()),
                });
            }
            Ok(tok)
        }
        Err(_) => Err(SocialError::Unauthorized),
    }
}

fn format_social_err(err: SocialError, bahasa: kaset_core::i18n::Bahasa) -> String {
    match err {
        SocialError::HandleTaken => crate::ui::bi(
            bahasa,
            "Handle sudah dipakai pengguna lain.",
            "This handle is already taken.",
        )
        .to_string(),
        SocialError::Unauthorized => crate::ui::bi(
            bahasa,
            "Masuk dengan Google terlebih dahulu.",
            "Please sign in with Google first.",
        )
        .to_string(),
        SocialError::NotFound => {
            crate::ui::bi(bahasa, "Profil tidak ditemukan.", "Profile not found.").to_string()
        }
        SocialError::InvalidHandle(e) => e.to_string(),
        SocialError::Validation(m) => m,
        SocialError::Network(m) => format!(
            "{}: {m}",
            crate::ui::bi(bahasa, "Koneksi bermasalah", "Network error")
        ),
        SocialError::Api { message, .. } => message,
        SocialError::Payload(m) => m,
    }
}

impl Root {
    /// Handle tampilan lokal yang selalu ada (cache SQLite atau fallback deterministik).
    pub(crate) fn effective_handle(&self) -> String {
        if let Ok(valid) = social::validate_handle(&self.social.my_handle) {
            return valid;
        }
        if let Some(p) = &self.social.my_profile {
            if let Ok(valid) = social::validate_handle(&p.handle) {
                return valid;
            }
        }
        let nama = self
            .profile_display_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| self.auth.nama());
        let uid = self
            .auth
            .session
            .as_ref()
            .map(|s| s.user_id.as_str())
            .unwrap_or("0000");
        social::generate_default_handle(nama, uid)
    }

    /// Bangun payload `PublicProfileUpsert` dari cache `Root` + daftar playlist lokal.
    fn build_public_profile_upsert(&self) -> Option<(String, PublicProfileUpsert)> {
        let session = self.auth.session.as_ref()?;
        let token = session.access_token.clone();
        let display_name = self
            .profile_display_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                let n = session.name.trim();
                if n.is_empty() {
                    "Kaset Listener".to_string()
                } else {
                    n.to_string()
                }
            });
        let handle = self.effective_handle();
        let avatar_url = db::get_setting(&self.state.db, "profil_avatar_cached_url")
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| session.avatar_url.clone());

        let pinned_rows: Vec<&crate::model::PlaylistRow> =
            if !self.profile_pinned_playlists.is_empty() {
                self.profile_pinned_playlists
                    .iter()
                    .filter_map(|pid| self.load.playlists.iter().find(|p| p.id == *pid))
                    .take(social::MAX_PINNED_PLAYLISTS)
                    .collect()
            } else {
                let mut urut: Vec<&crate::model::PlaylistRow> =
                    self.load.playlists.iter().collect();
                urut.sort_by_key(|a| std::cmp::Reverse(a.track_count));
                urut.into_iter()
                    .take(social::MAX_PINNED_PLAYLISTS)
                    .collect()
            };

        let cover_urls: std::collections::HashMap<i64, String> = db::playlist::list(&self.state.db)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|p| p.cover_url.map(|u| (p.id, u)))
            .collect();

        let mut pinned_playlists = Vec::with_capacity(pinned_rows.len());
        for pl in pinned_rows {
            let tracks = db::playlist::tracks(&self.state.db, pl.id).unwrap_or_default();
            let preview_tracks: Vec<PinnedTrackPreview> = tracks
                .into_iter()
                .take(social::MAX_PREVIEW_TRACKS)
                .map(|t| PinnedTrackPreview {
                    video_id: t.video_id,
                    title: t.title,
                    artist: t.artist,
                    duration_ms: t.duration_ms,
                })
                .collect();
            let cover_url = cover_urls.get(&pl.id).cloned().or_else(|| {
                pl.first_video
                    .as_deref()
                    .map(|v| format!("https://i.ytimg.com/vi/{v}/hqdefault.jpg"))
            });
            pinned_playlists.push(PinnedPlaylistSummary {
                id: pl.id.to_string(),
                name: pl.name.clone(),
                track_count: pl.track_count.max(0) as usize,
                cover_url,
                preview_tracks,
            });
        }

        let (listening_hours, active_streak, top_artist) = match &self.profile_stats {
            Some(st) => (
                (st.total_ms.max(0) / 3_600_000) as i32,
                st.streak_hari as i32,
                st.artis_teratas.first().map(|a| a.artis.clone()),
            ),
            None => {
                let sekarang_ms = kaset_core::clock::trusted_now_ms(&self.state.db);
                let tz_min = chrono::Local::now().offset().local_minus_utc() / 60;
                match kaset_core::db::stats::hitung(
                    &self.state.db,
                    kaset_core::db::stats::Rentang::Semua,
                    tz_min,
                    sekarang_ms,
                    3,
                ) {
                    Ok(st) => (
                        (st.total_ms.max(0) / 3_600_000) as i32,
                        st.streak_hari as i32,
                        st.artis_teratas.first().map(|a| a.artis.clone()),
                    ),
                    Err(_) => (0, 0, None),
                }
            }
        };

        let equipped_border = self
            .profile_rewards
            .equipped_border
            .clone()
            .unwrap_or_else(|| "default".to_string());

        Some((
            token,
            PublicProfileUpsert {
                user_id: session.user_id.clone(),
                handle,
                display_name,
                avatar_url,
                bio: self.profile_bio.clone(),
                equipped_border,
                equipped_title: self.profile_equipped_title.clone(),
                featured_collectibles: self.profile_rewards.featured_collectibles.clone(),
                pinned_playlists,
                listening_hours,
                active_streak,
                top_artist,
            },
        ))
    }

    /// Push profil publik pengguna aktif ke Supabase di background (terikat `AUTH_GEN`).
    pub(crate) fn push_public_profile_async(&mut self) {
        let Some(mut session) = self.auth.session.clone() else {
            return;
        };
        let Some((_, payload)) = self.build_public_profile_upsert() else {
            return;
        };
        if self.social.my_handle.is_empty() {
            self.social.my_handle = payload.handle.clone();
            let _ = db::set_setting(&self.state.db, SETTING_PROFILE_HANDLE, &payload.handle);
        }
        let auth_gen = auth_sync::auth_gen_sekarang();
        let tx = self.social.tx.clone();
        let bahasa = self.bahasa_aktif();
        self.rt.spawn(async move {
            let res = async {
                let tok = token_tulis_segar(&mut session, auth_gen, &tx, false).await?;
                match social::upsert_public_profile(&tok, &payload).await {
                    Err(SocialError::Unauthorized) => {
                        let tok2 = token_tulis_segar(&mut session, auth_gen, &tx, true).await?;
                        social::upsert_public_profile(&tok2, &payload).await
                    }
                    other => other,
                }
            }
            .await
            .map_err(|e| format_social_err(e, bahasa));
            let _ = tx.send(SocialEvent::MyProfileSynced {
                auth_gen,
                result: res,
            });
        });
    }

    /// Muat profil publik, jumlah follow, dan postingan sendiri di background.
    pub(crate) fn refresh_my_social_async(&mut self) {
        let Some(session) = self.auth.session.clone() else {
            return;
        };
        let auth_gen = auth_sync::auth_gen_sekarang();
        let tx = self.social.tx.clone();
        let uid = session.user_id.clone();
        self.rt.spawn(async move {
            let tok = token_baca_segar(Some(session), auth_gen, &tx).await;
            let profile = social::fetch_public_profile_by_id(tok.as_deref(), &uid)
                .await
                .ok()
                .flatten();
            let follows = social::fetch_follow_counts_and_lists(tok.as_deref(), &uid, Some(&uid))
                .await
                .ok();
            let posts = social::fetch_user_posts(tok.as_deref(), &uid, Some(&uid), 30)
                .await
                .ok();
            let _ = tx.send(SocialEvent::MySocialLoaded {
                auth_gen,
                profile,
                follows,
                posts,
            });
        });
    }

    /// Buka halaman profil publik pengguna lain (by `user_id` atau `@handle`).
    pub(crate) fn open_public_profile_by_id(&mut self, user_id: String, cx: &mut Context<Self>) {
        if self
            .auth
            .session
            .as_ref()
            .is_some_and(|s| s.user_id == user_id)
        {
            self.set_view(ActiveView::Profile, cx);
            return;
        }
        if self.view != ActiveView::PublicProfile {
            self.social.prev_view = self.view;
        }
        self.keluar_lirik_bersih();
        self.search_state = crate::model::SearchState::Idle;
        self.view = ActiveView::PublicProfile;
        self.social.viewing_key = user_id.clone();
        self.social.viewing_loading = true;
        self.social.viewing_error = None;
        self.social.viewing_tab = ProfileTab::Overview;
        self.social.viewing_profile = None;
        self.social.viewing_follows = FollowSummary::default();
        self.social.viewing_posts.clear();
        cx.notify();

        let auth_gen = auth_sync::auth_gen_sekarang();
        let session = self.auth.session.clone();
        let viewer_id = session.as_ref().map(|s| s.user_id.clone());
        let tx = self.social.tx.clone();
        let bahasa = self.bahasa_aktif();
        let target_key = user_id.clone();

        self.rt.spawn(async move {
            let token = token_baca_segar(session, auth_gen, &tx).await;
            let res = async {
                let prof = social::fetch_public_profile_by_id(token.as_deref(), &user_id)
                    .await
                    .map_err(|e| format_social_err(e, bahasa))?
                    .ok_or_else(|| {
                        crate::ui::bi(bahasa, "Profil tidak ditemukan.", "Profile not found.")
                            .to_string()
                    })?;
                let follows = social::fetch_follow_counts_and_lists(
                    token.as_deref(),
                    &prof.user_id,
                    viewer_id.as_deref(),
                )
                .await
                .unwrap_or_default();
                let posts = social::fetch_user_posts(
                    token.as_deref(),
                    &prof.user_id,
                    viewer_id.as_deref(),
                    30,
                )
                .await
                .unwrap_or_default();
                Ok((prof, follows, posts))
            }
            .await;
            let _ = tx.send(SocialEvent::PublicProfileLoaded {
                auth_gen,
                target_key,
                result: res,
            });
        });
    }

    pub(crate) fn open_public_profile_by_handle(&mut self, handle: String, cx: &mut Context<Self>) {
        let Some(clean) = social::parse_profile_target(&handle) else {
            self.show_toast(
                self.bi(
                    "Format @handle atau tautan profil tidak valid",
                    "Invalid @handle or profile link format",
                ),
                ToastKind::Danger,
            );
            cx.notify();
            return;
        };
        if self.auth.masuk() && self.effective_handle().eq_ignore_ascii_case(&clean) {
            self.set_view(ActiveView::Profile, cx);
            return;
        }
        if self.view != ActiveView::PublicProfile {
            self.social.prev_view = self.view;
        }
        self.keluar_lirik_bersih();
        self.search_state = crate::model::SearchState::Idle;
        self.view = ActiveView::PublicProfile;
        self.social.viewing_key = clean.clone();
        self.social.viewing_loading = true;
        self.social.viewing_error = None;
        self.social.viewing_tab = ProfileTab::Overview;
        self.social.viewing_profile = None;
        self.social.viewing_follows = FollowSummary::default();
        self.social.viewing_posts.clear();
        cx.notify();

        let auth_gen = auth_sync::auth_gen_sekarang();
        let session = self.auth.session.clone();
        let viewer_id = session.as_ref().map(|s| s.user_id.clone());
        let tx = self.social.tx.clone();
        let bahasa = self.bahasa_aktif();
        let target_key = clean.clone();

        self.rt.spawn(async move {
            let token = token_baca_segar(session, auth_gen, &tx).await;
            let res = async {
                let prof = social::fetch_public_profile_by_handle(token.as_deref(), &clean)
                    .await
                    .map_err(|e| format_social_err(e, bahasa))?
                    .ok_or_else(|| {
                        crate::ui::bi(
                            bahasa,
                            "Pengguna dengan handle tersebut tidak ditemukan.",
                            "No user found with that handle.",
                        )
                        .to_string()
                    })?;
                let follows = social::fetch_follow_counts_and_lists(
                    token.as_deref(),
                    &prof.user_id,
                    viewer_id.as_deref(),
                )
                .await
                .unwrap_or_default();
                let posts = social::fetch_user_posts(
                    token.as_deref(),
                    &prof.user_id,
                    viewer_id.as_deref(),
                    30,
                )
                .await
                .unwrap_or_default();
                Ok((prof, follows, posts))
            }
            .await;
            let _ = tx.send(SocialEvent::PublicProfileLoaded {
                auth_gen,
                target_key,
                result: res,
            });
        });
    }

    /// Muat feed `Mengikuti` atau `Jelajah`.
    pub(crate) fn load_social_feed(&mut self, tab: FeedTab, cx: &mut Context<Self>) {
        self.social.feed_tab = tab;
        self.social.feed_loading = true;
        self.social.feed_error = None;
        self.social.feed_loaded_once = true;
        cx.notify();

        let auth_gen = auth_sync::auth_gen_sekarang();
        let session = self.auth.session.clone();
        let viewer_id = session.as_ref().map(|s| s.user_id.clone());
        let tx = self.social.tx.clone();
        let bahasa = self.bahasa_aktif();

        self.rt.spawn(async move {
            let token = token_baca_segar(session, auth_gen, &tx).await;
            let res = match (tab, viewer_id.as_deref()) {
                (FeedTab::Following, Some(uid)) => {
                    social::fetch_following_feed(token.as_deref(), uid, 30)
                        .await
                        .map_err(|e| format_social_err(e, bahasa))
                }
                (FeedTab::Following, None) => Ok(Vec::new()),
                (FeedTab::Explore, vid) => social::fetch_explore_feed(token.as_deref(), vid, 30)
                    .await
                    .map_err(|e| format_social_err(e, bahasa)),
            };
            let _ = tx.send(SocialEvent::FeedLoaded {
                auth_gen,
                tab,
                result: res,
            });
        });
    }

    /// Jalankan pencarian pengguna (`is_global = true` untuk tab `Pengguna` di `search_view.rs`).
    pub(crate) fn search_social_users(
        &mut self,
        query: String,
        is_global: bool,
        cx: &mut Context<Self>,
    ) {
        let trimmed = query.trim().to_string();
        if trimmed.is_empty() {
            if is_global {
                self.social.global_user_results.clear();
                self.social.global_user_loading = false;
            } else {
                self.social.search_results.clear();
                self.social.search_loading = false;
                self.social.search_done = false;
            }
            cx.notify();
            return;
        }
        // Tautan langsung `https://.../u/...` atau `kaset://u/...` langsung lompat ke profil!
        let lower = trimmed.to_ascii_lowercase();
        if !is_global && (lower.starts_with("kaset://") || lower.contains("/u/")) {
            self.open_public_profile_by_handle(trimmed, cx);
            return;
        }

        if is_global {
            self.social.global_user_query = trimmed.clone();
            self.social.global_user_loading = true;
        } else {
            self.social.search_loading = true;
            self.social.search_done = false;
        }
        cx.notify();

        let auth_gen = auth_sync::auth_gen_sekarang();
        let session = self.auth.session.clone();
        let tx = self.social.tx.clone();
        let bahasa = self.bahasa_aktif();

        self.rt.spawn(async move {
            let token = token_baca_segar(session, auth_gen, &tx).await;
            let res = social::search_users(token.as_deref(), &trimmed, 20)
                .await
                .map_err(|e| format_social_err(e, bahasa));
            let _ = tx.send(SocialEvent::UsersSearched {
                auth_gen,
                is_global,
                query: trimmed,
                result: res,
            });
        });
    }

    /// Optimistic follow / unfollow pada halaman profil publik yang sedang dibuka.
    pub(crate) fn toggle_follow_viewing(&mut self, cx: &mut Context<Self>) {
        let Some(mut session) = self.auth.session.clone() else {
            self.show_toast(
                self.bi(
                    "Masuk dengan Google untuk mengikuti pengguna.",
                    "Sign in with Google to follow users.",
                ),
                ToastKind::Info,
            );
            cx.notify();
            return;
        };
        if self.social.follow_busy {
            return;
        }
        let Some(target) = self.social.viewing_profile.clone() else {
            return;
        };
        if target.user_id == session.user_id {
            return;
        }

        let desired = !self.social.viewing_follows.is_following;
        self.social.follow_busy = true;
        self.social.viewing_follows.is_following = desired;
        if desired {
            self.social.viewing_follows.followers_count += 1;
        } else {
            self.social.viewing_follows.followers_count = self
                .social
                .viewing_follows
                .followers_count
                .saturating_sub(1);
        }
        cx.notify();

        let ensure_upsert = if self.social.my_profile.is_none() {
            self.build_public_profile_upsert().map(|(_, p)| p)
        } else {
            None
        };
        let auth_gen = auth_sync::auth_gen_sekarang();
        let tx = self.social.tx.clone();
        let bahasa = self.bahasa_aktif();
        let follower_id = session.user_id.clone();
        let following_id = target.user_id;

        self.rt.spawn(async move {
            let res = async {
                let mut tok = token_tulis_segar(&mut session, auth_gen, &tx, false).await?;
                if let Some(upsert) = ensure_upsert.as_ref() {
                    let _ = social::upsert_public_profile(&tok, upsert).await;
                }
                let first = if desired {
                    social::follow_user(&tok, &follower_id, &following_id).await
                } else {
                    social::unfollow_user(&tok, &follower_id, &following_id).await
                };
                match first {
                    Err(SocialError::Unauthorized) => {
                        tok = token_tulis_segar(&mut session, auth_gen, &tx, true).await?;
                        if let Some(upsert) = ensure_upsert.as_ref() {
                            let _ = social::upsert_public_profile(&tok, upsert).await;
                        }
                        if desired {
                            social::follow_user(&tok, &follower_id, &following_id).await
                        } else {
                            social::unfollow_user(&tok, &follower_id, &following_id).await
                        }
                    }
                    other => other,
                }
            }
            .await
            .map_err(|e| format_social_err(e, bahasa));

            let _ = tx.send(SocialEvent::FollowToggled {
                auth_gen,
                target_user_id: following_id,
                desired_follow: desired,
                result: res,
            });
        });
    }

    /// Lampirkan lagu yang sedang diputar ke composer postingan.
    pub(crate) fn attach_current_track_to_composer(&mut self, cx: &mut Context<Self>) {
        let Some(trk) = self.selected_track.clone() else {
            self.show_toast(
                self.bi(
                    "Belum ada lagu yang sedang diputar.",
                    "No track is currently playing.",
                ),
                ToastKind::Info,
            );
            cx.notify();
            return;
        };
        self.covers
            .prefetch(&self.rt, std::slice::from_ref(&trk.video_id));
        self.social.composer_attach = Some(AttachedTrack {
            cover_url: format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", trk.video_id),
            video_id: trk.video_id,
            title: trk.title,
            artist: trk.artist,
        });
        cx.notify();
    }

    /// Kirim postingan baru dari composer Sosial.
    pub(crate) fn submit_social_post(&mut self, cx: &mut Context<Self>) {
        let Some(mut session) = self.auth.session.clone() else {
            self.show_toast(
                self.bi(
                    "Masuk dengan Google untuk membuat postingan.",
                    "Sign in with Google to create a post.",
                ),
                ToastKind::Info,
            );
            cx.notify();
            return;
        };
        if self.social.composer_busy {
            return;
        }
        let body = self.social.composer_input.trim().to_string();
        if body.is_empty() {
            self.show_toast(
                self.bi(
                    "Tulis catatan singkat terlebih dahulu.",
                    "Write a short note first.",
                ),
                ToastKind::Danger,
            );
            cx.notify();
            return;
        }
        let attach = self.social.composer_attach.clone();
        let quote = if self.social.composer_quote_open {
            let q = self.social.composer_quote.trim();
            (!q.is_empty()).then(|| q.to_string())
        } else {
            None
        };
        let input = SocialPostInput {
            body,
            video_id: attach.as_ref().map(|a| a.video_id.clone()),
            track_title: attach.as_ref().map(|a| a.title.clone()),
            track_artist: attach.as_ref().map(|a| a.artist.clone()),
            track_cover_url: attach.as_ref().map(|a| a.cover_url.clone()),
            quote_text: quote,
        };
        let ensure_upsert = if self.social.my_profile.is_none() {
            self.build_public_profile_upsert().map(|(_, p)| p)
        } else {
            None
        };

        self.social.composer_busy = true;
        cx.notify();

        let auth_gen = auth_sync::auth_gen_sekarang();
        let tx = self.social.tx.clone();
        let bahasa = self.bahasa_aktif();
        let uid = session.user_id.clone();

        self.rt.spawn(async move {
            let res = async {
                let mut tok = token_tulis_segar(&mut session, auth_gen, &tx, false).await?;
                if let Some(upsert) = ensure_upsert.as_ref() {
                    let _ = social::upsert_public_profile(&tok, upsert).await;
                }
                match social::create_post(&tok, &uid, &input).await {
                    Err(SocialError::Unauthorized) => {
                        tok = token_tulis_segar(&mut session, auth_gen, &tx, true).await?;
                        if let Some(upsert) = ensure_upsert.as_ref() {
                            let _ = social::upsert_public_profile(&tok, upsert).await;
                        }
                        social::create_post(&tok, &uid, &input).await
                    }
                    other => other,
                }
            }
            .await
            .map_err(|e| format_social_err(e, bahasa));
            let _ = tx.send(SocialEvent::PostCreated {
                auth_gen,
                result: res,
            });
        });
    }

    /// Hapus postingan milik sendiri.
    pub(crate) fn delete_social_post(&mut self, post_id: String, cx: &mut Context<Self>) {
        let Some(mut session) = self.auth.session.clone() else {
            return;
        };
        let auth_gen = auth_sync::auth_gen_sekarang();
        let tx = self.social.tx.clone();
        let bahasa = self.bahasa_aktif();
        let pid = post_id.clone();

        self.rt.spawn(async move {
            let res = async {
                let tok = token_tulis_segar(&mut session, auth_gen, &tx, false).await?;
                match social::delete_post(&tok, &pid).await {
                    Err(SocialError::Unauthorized) => {
                        let tok2 = token_tulis_segar(&mut session, auth_gen, &tx, true).await?;
                        social::delete_post(&tok2, &pid).await
                    }
                    other => other,
                }
            }
            .await
            .map_err(|e| format_social_err(e, bahasa));
            let _ = tx.send(SocialEvent::PostDeleted {
                auth_gen,
                post_id: pid,
                result: res,
            });
        });
        cx.notify();
    }

    /// Optimistic toggle suka postingan di semua daftar cache (feed, profil sendiri, profil publik).
    pub(crate) fn toggle_post_like_ui(
        &mut self,
        post_id: String,
        currently_liked: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(mut session) = self.auth.session.clone() else {
            self.show_toast(
                self.bi(
                    "Masuk dengan Google untuk menyukai postingan.",
                    "Sign in with Google to like posts.",
                ),
                ToastKind::Info,
            );
            cx.notify();
            return;
        };
        let desired = !currently_liked;
        self.apply_post_like_local(&post_id, desired);
        cx.notify();

        let auth_gen = auth_sync::auth_gen_sekarang();
        let tx = self.social.tx.clone();
        let bahasa = self.bahasa_aktif();
        let uid = session.user_id.clone();
        let pid = post_id.clone();

        self.rt.spawn(async move {
            let res = async {
                let tok = token_tulis_segar(&mut session, auth_gen, &tx, false).await?;
                match social::toggle_post_like(&tok, &pid, &uid, currently_liked).await {
                    Err(SocialError::Unauthorized) => {
                        let tok2 = token_tulis_segar(&mut session, auth_gen, &tx, true).await?;
                        social::toggle_post_like(&tok2, &pid, &uid, currently_liked).await
                    }
                    other => other,
                }
            }
            .await
            .map_err(|e| format_social_err(e, bahasa));
            let _ = tx.send(SocialEvent::PostLikeToggled {
                auth_gen,
                post_id: pid,
                desired_liked: desired,
                result: res,
            });
        });
    }

    fn apply_post_like_local(&mut self, post_id: &str, liked: bool) {
        for list in [
            &mut self.social.feed_posts,
            &mut self.social.my_posts,
            &mut self.social.viewing_posts,
        ] {
            for post in list.iter_mut() {
                if post.id == post_id && post.liked_by_me != liked {
                    post.liked_by_me = liked;
                    if liked {
                        post.like_count += 1;
                    } else {
                        post.like_count = post.like_count.saturating_sub(1);
                    }
                }
            }
        }
    }

    /// Buka modal daftar Pengikut / Mengikuti.
    pub(crate) fn open_follow_list_modal(
        &mut self,
        is_followers: bool,
        users: Vec<PublicProfile>,
        cx: &mut Context<Self>,
    ) {
        self.overlay = Some(Overlay::FollowList {
            is_followers,
            users,
        });
        cx.notify();
    }

    /// Path lokal untuk avatar pengguna di UI Sosial (0 network / 0 SQLite saat `render()`).
    /// Untuk akun sendiri selalu fallback ke avatar lokal `self.auth.avatar()`.
    pub(crate) fn resolve_social_avatar(
        &self,
        user_id: &str,
        avatar_url: Option<&str>,
    ) -> Option<PathBuf> {
        if self
            .auth
            .session
            .as_ref()
            .is_some_and(|s| s.user_id == user_id)
        {
            if let Some(local) = self.auth.avatar() {
                return Some(local);
            }
        }
        avatar_url
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .and_then(|u| self.social.avatar_cache.get(u).cloned())
    }

    /// Path lokal untuk URL gambar remote yang sudah ter-cache (mis. cover kustom playlist publik).
    pub(crate) fn resolve_cached_remote_image(&self, url: Option<&str>) -> Option<PathBuf> {
        url.map(str::trim)
            .filter(|u| !u.is_empty())
            .and_then(|u| self.social.avatar_cache.get(u).cloned())
    }

    /// Prefetch avatar HTTPS ke `<data_dir>/social_avatars/` di background (terikat `AUTH_GEN`)
    /// dan cover lagu lewat `CoverCache` supaya GPUI selalu merender `PathBuf` lokal yang tajam.
    fn prefetch_social_media(&mut self, profiles: &[PublicProfile], posts: &[SocialPost]) {
        let mut urls: Vec<String> = Vec::new();
        let mut video_ids: Vec<String> = Vec::new();

        for p in profiles {
            if let Some(u) = p
                .avatar_url
                .as_deref()
                .map(str::trim)
                .filter(|s| s.starts_with("https://"))
            {
                urls.push(u.to_string());
            }
            for pl in &p.pinned_playlists {
                if let Some(u) = pl
                    .cover_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| s.starts_with("https://") && !s.contains("i.ytimg.com"))
                {
                    urls.push(u.to_string());
                }
                for trk in &pl.preview_tracks {
                    if !trk.video_id.is_empty() {
                        video_ids.push(trk.video_id.clone());
                    }
                }
            }
        }
        for post in posts {
            if let Some(author) = &post.author {
                if let Some(u) = author
                    .avatar_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| s.starts_with("https://"))
                {
                    urls.push(u.to_string());
                }
            }
            if let Some(vid) = post.video_id.as_deref().filter(|s| !s.is_empty()) {
                video_ids.push(vid.to_string());
            }
        }

        if !video_ids.is_empty() {
            self.covers.prefetch(&self.rt, &video_ids);
        }
        self.prefetch_remote_images(&urls);
    }

    fn prefetch_remote_images(&mut self, urls: &[String]) {
        let Some(dir) = kaset_core::paths::data_dir().map(|d| d.join("social_avatars")) else {
            return;
        };
        let auth_gen = auth_sync::auth_gen_sekarang();
        for url in urls {
            let clean = url.trim();
            if !clean.starts_with("https://")
                || self.social.avatar_cache.contains_key(clean)
                || self.social.avatar_pending.contains(clean)
                || self.social.avatar_failed.contains(clean)
            {
                continue;
            }
            let hash = hex_hash16(clean);
            let target = dir.join(format!("{hash}.img"));
            if target.is_file() {
                self.social.avatar_cache.insert(clean.to_string(), target);
                continue;
            }
            self.social.avatar_pending.insert(clean.to_string());
            let tx = self.social.tx.clone();
            let u = clean.to_string();
            let dir_c = dir.clone();
            self.rt.spawn(async move {
                let res = async {
                    let client =
                        kaset_core::http_client::new_client_with_timeout(Duration::from_secs(12))
                            .ok()?;
                    let resp = client.get(&u).send().await.ok()?;
                    if !resp.status().is_success() {
                        return None;
                    }
                    let is_img_ct = resp
                        .headers()
                        .get(reqwest::header::CONTENT_TYPE)
                        .and_then(|v| v.to_str().ok())
                        .is_some_and(|ct| ct.trim().to_ascii_lowercase().starts_with("image/"));
                    let bytes = resp.bytes().await.ok()?;
                    if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
                        return None;
                    }
                    if !is_img_ct && image::guess_format(&bytes).is_err() {
                        return None;
                    }
                    std::fs::create_dir_all(&dir_c).ok()?;
                    let tmp = target.with_extension("part");
                    std::fs::write(&tmp, &bytes).ok()?;
                    let _ = std::fs::rename(&tmp, &target);
                    Some(target)
                }
                .await;
                let _ = tx.send(SocialEvent::AvatarCached {
                    auth_gen,
                    url: u,
                    path: res,
                });
            });
        }
    }

    /// Buka modal Kartu QR untuk profil pribadi atau profil publik.
    pub(crate) fn open_my_qr_dialog(&mut self, cx: &mut Context<Self>) {
        let display_name = self
            .profile_display_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| self.auth.nama().to_string());
        let handle = self.effective_handle();
        let payload = kaset_core::qr_card::profile_deep_link(&handle);
        let matrix = qr_matrix(&payload).ok();
        let (listening_hours, active_streak) = match &self.profile_stats {
            Some(st) => (
                (st.total_ms.max(0) / 3_600_000) as i32,
                st.streak_hari as i32,
            ),
            None => (0, 0),
        };
        let theme = match self.theme_mode {
            crate::theme::Mode::Dark => QrCardTheme::Dark,
            crate::theme::Mode::Light => QrCardTheme::Light,
        };
        let user_id = self
            .auth
            .session
            .as_ref()
            .map(|s| s.user_id.clone())
            .unwrap_or_default();
        let avatar_url = self
            .social
            .my_profile
            .as_ref()
            .and_then(|p| p.avatar_url.clone())
            .or_else(|| {
                self.auth
                    .session
                    .as_ref()
                    .and_then(|s| s.avatar_url.clone())
            });
        self.social.qr_modal = Some(QrDialogState {
            user_id,
            avatar_url,
            display_name,
            handle,
            equipped_title: self.profile_equipped_title.clone(),
            bio: (!self.profile_bio.trim().is_empty()).then(|| self.profile_bio.clone()),
            listening_hours,
            active_streak,
            theme,
            matrix,
        });
        cx.notify();
    }

    pub(crate) fn open_public_qr_dialog(&mut self, prof: &PublicProfile, cx: &mut Context<Self>) {
        let payload = kaset_core::qr_card::profile_deep_link(&prof.handle);
        let matrix = qr_matrix(&payload).ok();
        let theme = match self.theme_mode {
            crate::theme::Mode::Dark => QrCardTheme::Dark,
            crate::theme::Mode::Light => QrCardTheme::Light,
        };
        if let Some(u) = prof.avatar_url.clone() {
            self.prefetch_remote_images(&[u]);
        }
        self.social.qr_modal = Some(QrDialogState {
            user_id: prof.user_id.clone(),
            avatar_url: prof.avatar_url.clone(),
            display_name: prof.display_name.clone(),
            handle: prof.handle.clone(),
            equipped_title: prof.equipped_title.clone(),
            bio: (!prof.bio.trim().is_empty()).then(|| prof.bio.clone()),
            listening_hours: prof.listening_hours,
            active_streak: prof.active_streak,
            theme,
            matrix,
        });
        cx.notify();
    }

    /// Jadwalkan cek ketersediaan handle secara debounced (350 ms) dari modal Edit Profil.
    pub(crate) fn schedule_handle_check(&mut self, raw: &str) {
        let trimmed = raw.trim().to_ascii_lowercase();
        match social::validate_handle(&trimmed) {
            Err(e) => {
                self.social.handle_check_pending = None;
                self.social.handle_check = HandleCheckState::Invalid(e.to_string());
            }
            Ok(valid) => {
                if valid == self.effective_handle() {
                    self.social.handle_check_pending = None;
                    self.social.handle_check = HandleCheckState::Available(valid);
                } else {
                    self.social.handle_check = HandleCheckState::Checking(valid.clone());
                    self.social.handle_check_pending = Some((valid, Instant::now()));
                }
            }
        }
    }

    /// Putar lagu dari postingan sosial atau playlist pilihan profil publik.
    pub(crate) fn play_social_track(
        &mut self,
        video_id: String,
        title: String,
        artist: String,
        duration_ms: Option<u64>,
        cx: &mut Context<Self>,
    ) {
        let row = TrackRow {
            video_id,
            title,
            artist,
            duration_ms,
        };
        self.play_search_track(row, cx);
    }

    /// Dipanggil dari loop poll 250 ms di `init.rs`. Mengembalikan `true` jika UI berubah.
    pub(crate) fn poll_social(&mut self, cx: &mut Context<Self>) -> bool {
        let mut berubah = false;

        // Debounce 350 ms cek ketersediaan handle.
        if let Some((candidate, at)) = self.social.handle_check_pending.clone() {
            if at.elapsed() >= Duration::from_millis(350) {
                self.social.handle_check_pending = None;
                self.social.handle_check_seq = self.social.handle_check_seq.wrapping_add(1);
                let seq = self.social.handle_check_seq;
                let auth_gen = auth_sync::auth_gen_sekarang();
                let session = self.auth.session.clone();
                let my_uid = session.as_ref().map(|s| s.user_id.clone());
                let tx = self.social.tx.clone();
                let bahasa = self.bahasa_aktif();
                self.rt.spawn(async move {
                    let token = token_baca_segar(session, auth_gen, &tx).await;
                    let res = social::check_handle_available(
                        token.as_deref(),
                        &candidate,
                        my_uid.as_deref(),
                    )
                    .await
                    .map_err(|e| format_social_err(e, bahasa));
                    let _ = tx.send(SocialEvent::HandleChecked {
                        auth_gen,
                        seq,
                        candidate,
                        result: res,
                    });
                });
            }
        }

        while let Ok(ev) = self.social.rx.try_recv() {
            if !auth_sync::auth_gen_aktif(ev.auth_gen()) {
                continue;
            }
            berubah = true;
            match ev {
                SocialEvent::SessionRefreshed { session, .. } => {
                    if let Some(lama) = self.auth.session.as_ref() {
                        if lama.user_id == session.user_id {
                            let mut baru = *session;
                            baru.merge_provider_token_from(lama);
                            self.auth.session = Some(baru);
                        }
                    }
                }
                SocialEvent::MyProfileSynced { result, .. } => match result {
                    Ok(prof) => {
                        self.social.my_handle = prof.handle.clone();
                        let _ =
                            db::set_setting(&self.state.db, SETTING_PROFILE_HANDLE, &prof.handle);
                        self.prefetch_social_media(std::slice::from_ref(&prof), &[]);
                        self.social.my_profile = Some(prof);
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "sinkronisasi profil publik gagal");
                    }
                },
                SocialEvent::MySocialLoaded {
                    profile,
                    follows,
                    posts,
                    ..
                } => {
                    let mut all_profs: Vec<PublicProfile> = Vec::new();
                    if let Some(p) = profile {
                        self.social.my_handle = p.handle.clone();
                        let _ = db::set_setting(&self.state.db, SETTING_PROFILE_HANDLE, &p.handle);
                        all_profs.push(p.clone());
                        self.social.my_profile = Some(p);
                    }
                    if let Some(f) = follows {
                        all_profs.extend(f.followers.iter().cloned());
                        all_profs.extend(f.following.iter().cloned());
                        self.social.my_follows = f;
                    }
                    if let Some(ps) = posts {
                        self.prefetch_social_media(&all_profs, &ps);
                        self.social.my_posts = ps;
                    } else if !all_profs.is_empty() {
                        self.prefetch_social_media(&all_profs, &[]);
                    }
                }
                SocialEvent::PublicProfileLoaded {
                    target_key, result, ..
                } => {
                    if target_key != self.social.viewing_key {
                        continue;
                    }
                    self.social.viewing_loading = false;
                    match result {
                        Ok((prof, follows, posts)) => {
                            let mut all_profs = vec![prof.clone()];
                            all_profs.extend(follows.followers.iter().cloned());
                            all_profs.extend(follows.following.iter().cloned());
                            self.prefetch_social_media(&all_profs, &posts);
                            let is_self = self
                                .auth
                                .session
                                .as_ref()
                                .is_some_and(|s| s.user_id == prof.user_id);
                            self.social.viewing_taste_match = if is_self {
                                None
                            } else {
                                Some(kaset_core::taste_match::compute_taste_match(
                                    &self.state.db,
                                    &prof,
                                    &posts,
                                ))
                            };
                            self.social.viewing_profile = Some(prof);
                            self.social.viewing_follows = follows;
                            self.social.viewing_posts = posts;
                            self.social.viewing_error = None;
                        }
                        Err(e) => {
                            self.social.viewing_profile = None;
                            self.social.viewing_taste_match = None;
                            self.social.viewing_error = Some(e);
                        }
                    }
                }
                SocialEvent::FeedLoaded { tab, result, .. } => {
                    if tab != self.social.feed_tab {
                        continue;
                    }
                    self.social.feed_loading = false;
                    match result {
                        Ok(posts) => {
                            self.prefetch_social_media(&[], &posts);
                            self.social.feed_posts = posts;
                            self.social.feed_error = None;
                        }
                        Err(e) => {
                            self.social.feed_error = Some(e);
                        }
                    }
                }
                SocialEvent::UsersSearched {
                    is_global,
                    query,
                    result,
                    ..
                } => {
                    if is_global {
                        if query != self.social.global_user_query {
                            continue;
                        }
                        self.social.global_user_loading = false;
                        let list = result.unwrap_or_default();
                        self.prefetch_social_media(&list, &[]);
                        self.social.global_user_results = list;
                    } else {
                        self.social.search_loading = false;
                        self.social.search_done = true;
                        match result {
                            Ok(list) => {
                                self.prefetch_social_media(&list, &[]);
                                self.social.search_results = list;
                            }
                            Err(e) => {
                                self.social.search_results.clear();
                                self.show_toast(e, ToastKind::Danger);
                            }
                        }
                    }
                }
                SocialEvent::FollowToggled {
                    target_user_id,
                    desired_follow,
                    result,
                    ..
                } => {
                    self.social.follow_busy = false;
                    match result {
                        Ok(()) => {
                            self.refresh_my_social_async();
                        }
                        Err(e) => {
                            // Rollback optimistic update bila gagal.
                            if self
                                .social
                                .viewing_profile
                                .as_ref()
                                .is_some_and(|p| p.user_id == target_user_id)
                            {
                                self.social.viewing_follows.is_following = !desired_follow;
                                if desired_follow {
                                    self.social.viewing_follows.followers_count = self
                                        .social
                                        .viewing_follows
                                        .followers_count
                                        .saturating_sub(1);
                                } else {
                                    self.social.viewing_follows.followers_count += 1;
                                }
                            }
                            self.show_toast(e, ToastKind::Danger);
                        }
                    }
                }
                SocialEvent::PostCreated { result, .. } => {
                    self.social.composer_busy = false;
                    match result {
                        Ok(post) => {
                            self.social.composer_input.clear();
                            self.social.composer_caret = text_input::Caret::default();
                            self.social.composer_quote.clear();
                            self.social.composer_quote_caret = text_input::Caret::default();
                            self.social.composer_quote_open = false;
                            self.social.composer_attach = None;
                            self.social.feed_posts.insert(0, post.clone());
                            self.social.my_posts.insert(0, post);
                            self.show_toast(
                                self.bi("Postingan diterbitkan", "Post published"),
                                ToastKind::Ok,
                            );
                        }
                        Err(e) => {
                            self.show_toast(e, ToastKind::Danger);
                        }
                    }
                }
                SocialEvent::PostDeleted {
                    post_id, result, ..
                } => match result {
                    Ok(()) => {
                        self.social.feed_posts.retain(|p| p.id != post_id);
                        self.social.my_posts.retain(|p| p.id != post_id);
                        self.social.viewing_posts.retain(|p| p.id != post_id);
                        self.show_toast(
                            self.bi("Postingan dihapus", "Post deleted"),
                            ToastKind::Info,
                        );
                    }
                    Err(e) => self.show_toast(e, ToastKind::Danger),
                },
                SocialEvent::PostLikeToggled {
                    post_id,
                    desired_liked,
                    result,
                    ..
                } => match result {
                    Ok(actual) => {
                        self.apply_post_like_local(&post_id, actual);
                    }
                    Err(e) => {
                        self.apply_post_like_local(&post_id, !desired_liked);
                        self.show_toast(e, ToastKind::Danger);
                    }
                },
                SocialEvent::HandleChecked {
                    seq,
                    candidate,
                    result,
                    ..
                } => {
                    if seq != self.social.handle_check_seq {
                        continue;
                    }
                    self.social.handle_check = match result {
                        Ok(true) => HandleCheckState::Available(candidate),
                        Ok(false) => HandleCheckState::Taken(candidate),
                        Err(e) => HandleCheckState::Invalid(e),
                    };
                }
                SocialEvent::AvatarCached { url, path, .. } => {
                    self.social.avatar_pending.remove(&url);
                    if let Some(p) = path {
                        self.social.avatar_cache.insert(url, p);
                    } else {
                        self.social.avatar_failed.insert(url);
                    }
                }
            }
        }

        if berubah {
            cx.notify();
        }
        berubah
    }

    /// Putar langsung hasil **Mix Berdua (Blend)** dari profil publik yang sedang dibuka.
    pub(crate) fn putar_mix_berdua(&mut self, cx: &mut Context<Self>) {
        let Some(tm) = self.social.viewing_taste_match.clone() else {
            return;
        };
        if tm.blend_tracks.is_empty() {
            return;
        }
        let first = TrackRow::from_track(&tm.blend_tracks[0]);
        let tracks = tm.blend_tracks;
        self.playing_source = None;
        self.state.with_queue(|q| q.replace(tracks, 0));
        self.simpan_queue();
        self.refresh_queue();
        self.start_playback(first, cx);
        let handle = self
            .social
            .viewing_profile
            .as_ref()
            .map(|p| format!("@{}", p.handle))
            .unwrap_or_default();
        self.show_toast(
            format!(
                "{} {handle}",
                self.bi("Memutar Mix Berdua bersama", "Playing Blend with")
            ),
            ToastKind::Ok,
        );
    }

    /// Simpan hasil **Mix Berdua (Blend)** sebagai playlist lokal baru lalu buka.
    pub(crate) fn simpan_mix_berdua(&mut self, cx: &mut Context<Self>) {
        let Some(tm) = self.social.viewing_taste_match.clone() else {
            return;
        };
        let Some(prof) = self.social.viewing_profile.clone() else {
            return;
        };
        if tm.blend_tracks.is_empty() {
            return;
        }
        let nama = format!("Mix Berdua · @{}", prof.handle);
        let pl = match db::playlist::create(&self.state.db, &nama) {
            Ok(p) => p,
            Err(e) => {
                self.show_toast(
                    format!(
                        "{}: {e}",
                        self.bi(
                            "Gagal membuat playlist Blend",
                            "Failed to create Blend playlist"
                        )
                    ),
                    ToastKind::Danger,
                );
                cx.notify();
                return;
            }
        };
        let desc = format!(
            "{} {}% · @{}",
            self.bi("Kecocokan selera", "Taste match"),
            tm.score,
            prof.handle
        );
        let _ = db::playlist::update_details(
            &self.state.db,
            pl.id,
            None,
            Some(Some(&desc)),
            None,
            None,
        );
        for tr in &tm.blend_tracks {
            let _ = db::playlist::add_track(&self.state.db, pl.id, tr);
        }
        self.load = crate::model::muat_playlist(&self.state);
        self.saved_dirty = true;
        self.jadwalkan_auto_sync();
        if let Some(row) = self.load.playlists.iter().find(|p| p.id == pl.id).cloned() {
            self.select_playlist(row, cx);
        }
        self.show_toast(
            format!(
                "{}: {nama}",
                self.bi("Playlist Mix Berdua tersimpan", "Blend playlist saved")
            ),
            ToastKind::Ok,
        );
        cx.notify();
    }

    /// Bantu fokus cepat ke kolom pencarian Sosial atau composer.
    #[allow(dead_code)]
    pub(crate) fn focus_social_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.social.search_focus.focus(window);
        cx.notify();
    }
}

fn hex_hash16(input: &str) -> String {
    let digest = Sha256::digest(input.as_bytes());
    let mut out = String::with_capacity(16);
    for b in digest.iter().take(8) {
        out.push_str(&format!("{b:02x}"));
    }
    out
}
