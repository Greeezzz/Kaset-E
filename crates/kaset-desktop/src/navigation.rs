//! Navigasi tampilan utama: `set_view`, pemuatan playlist/koleksi, DEK KASET, dan data Home.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use gpui::Context;

use kaset_core::db;
use kaset_core::deck_sfx::SfxDek;
use kaset_core::models::Track;

use crate::model::{muat_recent, ActiveView, PlaylistRow, SearchState, TrackRow};
use crate::{settings_view, stats_view, Root};

impl Root {
    pub(crate) fn home_recs_muat(&mut self, paksa: bool) {
        if !paksa && !self.home_recs.is_empty() {
            return;
        }
        let gen = self.home_recs_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.home_recs_loading = true;
        let state = Arc::clone(&self.state);
        let slot = Arc::clone(&self.home_recs_slot);
        let mut kecualikan = self.saved_track_ids.clone();
        kecualikan.extend(self.unavailable_ids.iter().cloned());
        self.rt.spawn(async move {
            if !state.catalog_is_live() {
                state.upgrade_catalog().await;
            }
            let hasil = kaset_core::rekomendasi::saran_home(
                state.catalog().as_ref(),
                &state.db,
                &kecualikan,
                12,
            )
            .await
            .unwrap_or_default();
            if let Ok(mut g) = slot.lock() {
                *g = Some((gen, hasil));
            }
        });
    }

    /// Satu-satunya pintu masuk perubahan tampilan utama.
    ///
    /// Semua jalur (sidebar, koleksi, settings) lewat sini supaya `view`,
    /// `selected_playlist`, daftar track, dan pencarian tidak pernah berbeda.
    pub(crate) fn set_view(&mut self, view: ActiveView, cx: &mut Context<Self>) {
        // Klik item sidebar harus keluar dari hasil pencarian.
        self.search_state = SearchState::Idle;
        self.search_query.clear();
        self.search_note = None;

        self.keluar_lirik_bersih();
        if self.view == ActiveView::Kaset && view != ActiveView::Kaset {
            self.sfx(SfxDek::TutupDek);
        }
        self.view = view;
        match view {
            ActiveView::Home => {
                self.selected_playlist = None;
                self.tracks.clear();
                self.tracks_error = None;
                self.home_recent = muat_recent(&self.state, 6);
                self.home_recs_muat(false);
                cx.notify();
            }
            ActiveView::Playlist(id) => {
                let row = self.load.playlists.iter().find(|p| p.id == id).cloned();
                match row {
                    Some(row) => {
                        self.selected_playlist = Some(row.clone());
                        self.load_playlist_tracks(&row, cx);
                    }
                    None => {
                        self.selected_playlist = None;
                        self.tracks.clear();
                        self.tracks_error = Some(
                            self.bi(
                                "Playlist tidak ditemukan (mungkin baru dihapus).",
                                "Playlist not found (it may have been deleted).",
                            )
                            .into(),
                        );
                        cx.notify();
                    }
                }
            }
            ActiveView::Favorites | ActiveView::History | ActiveView::Offline => {
                self.selected_playlist = None;
                self.load_collection(cx);
            }
            ActiveView::Settings => {
                self.selected_playlist = None;
                settings_view::siapkan(self, cx);
            }
            ActiveView::Stats => {
                self.selected_playlist = None;
                self.tracks.clear();
                self.stats_reset_open = false;
                stats_view::muat(self);
                cx.notify();
            }
            ActiveView::Profile => {
                self.selected_playlist = None;
                self.profile_pin_picker_open = false;
                crate::seasonal_ui::sinkron_hadiah_dev(self);
                crate::seasonal_ui::muat_profil_cache(self);
                self.refresh_my_social_async();
                self.ensure_anim_loop(cx);
                cx.notify();
            }
            ActiveView::Social => {
                self.selected_playlist = None;
                self.search_state = crate::model::SearchState::Idle;
                if !self.social.feed_loaded_once {
                    let initial_tab = if self.auth.masuk() {
                        crate::social_state::FeedTab::Following
                    } else {
                        crate::social_state::FeedTab::Explore
                    };
                    self.load_social_feed(initial_tab, cx);
                } else {
                    cx.notify();
                }
            }
            ActiveView::PublicProfile => {
                self.selected_playlist = None;
                self.search_state = crate::model::SearchState::Idle;
                self.ensure_anim_loop(cx);
                cx.notify();
            }
            ActiveView::Kaset => {
                cx.notify();
            }
            ActiveView::Artist => {
                self.selected_playlist = None;
                self.load_collection(cx);
            }
            ActiveView::Standby => {
                self.selected_playlist = None;
                self.tracks.clear();
                self.tracks_error = None;
                cx.notify();
            }
        }
    }

    /// Muat lagu satu playlist dan jadikan isinya antrean aktif.
    fn load_playlist_tracks(&mut self, pl: &PlaylistRow, cx: &mut Context<Self>) {
        self.view = ActiveView::Playlist(pl.id);
        self.selected_playlist = Some(pl.clone());
        match db::playlist::tracks(&self.state.db, pl.id) {
            Ok(items) => {
                tracing::info!(playlist = %pl.name, count = items.len(), "lagu playlist dimuat");
                self.tracks = items.iter().map(TrackRow::from_track).collect();
                self.tracks_rev += 1;
                self.tracks_error = None;
            }
            Err(e) => {
                tracing::warn!(playlist = %pl.name, error = %e, "gagal memuat lagu playlist");
                self.tracks.clear();
                self.tracks_error = Some(format!("Gagal membaca lagu playlist: {e}"));
            }
        }
        self.current_index = None;
        self.refresh_queue();
        cx.notify();
    }

    pub(crate) fn select_playlist(&mut self, pl: PlaylistRow, cx: &mut Context<Self>) {
        if self.klik_diblokir() {
            return;
        }
        self.set_view(ActiveView::Playlist(pl.id), cx);
    }

    /// Buka DEK KASET, mengingat view sebelumnya untuk tombol TUTUP/Esc.
    /// Taruh kursor di kolom cari atas (Ctrl+K dan tombol "CARI LAGU").
    pub(crate) fn fokus_cari(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        self.search_force_closed = false;
        self.search_state = SearchState::Idle;
        self.search_focus.focus(window);
        cx.notify();
    }

    pub(crate) fn buka_kaset(&mut self, cx: &mut Context<Self>) {
        if self.view != ActiveView::Kaset {
            self.kaset_prev = self.view;
            self.sfx(SfxDek::BukaDek);
        }
        // Lirik lebar menimpa area tengah; tutup supaya deknya kelihatan.
        self.keluar_lirik_bersih();
        self.view = ActiveView::Kaset;
        self.search_state = SearchState::Idle;
        cx.notify();
    }

    pub(crate) fn tutup_kaset(&mut self, cx: &mut Context<Self>) {
        let balik = self.kaset_prev;
        self.kaset_prev = ActiveView::Standby;
        self.set_view(balik, cx);
    }

    /// Kunci transisi halaman; berubah saat view/search/lirik berganti.
    pub(crate) fn view_key(&self) -> String {
        if self.lyrics_open {
            "lyrics".to_string()
        } else if !matches!(self.search_state, SearchState::Idle) {
            "search".to_string()
        } else {
            format!("{:?}", self.view)
        }
    }

    pub(crate) fn load_collection(&mut self, cx: &mut Context<Self>) {
        self.tracks_error = None;
        self.pl_header_collapsed = false;
        let items = match self.view {
            ActiveView::Playlist(id) => {
                db::playlist::tracks(&self.state.db, id).map_err(|e| e.to_string())
            }
            ActiveView::Favorites => {
                db::library::list_favorites(&self.state.db).map_err(|e| e.to_string())
            }
            ActiveView::History => {
                db::library::list_history(&self.state.db, 200).map_err(|e| e.to_string())
            }
            ActiveView::Offline => Ok(self
                .offline_snap
                .tracks
                .iter()
                .map(|o| Track {
                    video_id: o.video_id.clone(),
                    title: o.title.clone(),
                    artist: o.artist.clone(),
                    album: (!o.album.is_empty()).then(|| o.album.clone()),
                    duration_ms: (o.duration_secs > 0).then_some((o.duration_secs * 1000) as u64),
                    cover_key: Track::cover_key_for(&o.video_id),
                })
                .collect()),
            ActiveView::Artist => Ok(self.artis_tracks_aktif()),
            ActiveView::Home
            | ActiveView::Settings
            | ActiveView::Stats
            | ActiveView::Profile
            | ActiveView::Social
            | ActiveView::PublicProfile
            | ActiveView::Kaset
            | ActiveView::Standby => Ok(Vec::new()),
        };
        match items {
            Ok(v) => {
                self.tracks = v.iter().map(TrackRow::from_track).collect();
                self.tracks_rev += 1;
            }
            Err(e) => {
                self.tracks.clear();
                self.tracks_rev += 1;
                self.tracks_error = Some(e);
            }
        }
        self.fav_ids = db::library::list_favorites(&self.state.db)
            .map(|v| v.into_iter().map(|t| t.video_id).collect())
            .unwrap_or_default();
        cx.notify();
    }
}
