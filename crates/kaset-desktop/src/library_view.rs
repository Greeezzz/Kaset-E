//! Tampilan pustaka (playlist/favorit/riwayat/unduhan): header, daftar lagu, urutan
//! (filter + sort), dan menu urutkan.

use std::collections::HashSet;
use std::rc::Rc;

use gpui::{div, prelude::*, px, Context, Div, KeyDownEvent, MouseButton, SharedString, Window};

use kaset_core::db;
use kaset_core::models::Track;

use crate::audio::PlaybackStatus;
use crate::model::{ActiveView, TrackIndexCache, TrackSort};
use crate::overlay::Overlay;
use crate::{assets, covers, offline_manager, scrollbar, text_input, theme, track_list, ui, Root};

impl Root {
    pub(crate) fn render_library(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let (label, title, subtitle) = match self.view {
            ActiveView::Playlist(_) | ActiveView::Standby => match &self.selected_playlist {
                Some(pl) => (
                    "Playlist".to_string(),
                    pl.name.clone(),
                    pl.description.clone(),
                ),
                None => {
                    return div()
                        .flex_1()
                        .h_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .child(ui::empty_state(
                            self.bi("Belum ada playlist terpilih", "No playlist selected"),
                            self.bi(
                                "Pilih playlist di sidebar, atau tekan Ctrl+K untuk mencari lagu.",
                                "Pick a playlist from the sidebar, or press Ctrl+K to search tracks.",
                            ),
                        ))
                        .child(
                            div()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .child(SharedString::from(format!(
                                    "{} {}",
                                    self.load.playlists.len(),
                                    self.bi("playlist tersimpan", "saved playlists")
                                ))),
                        );
                }
            },
            ActiveView::Favorites => (
                self.bi("Koleksi", "Library").to_string(),
                self.bi("Disukai", "Liked").to_string(),
                None,
            ),
            ActiveView::History => (
                self.bi("Koleksi", "Library").to_string(),
                self.bi("Riwayat Putar", "Play History").to_string(),
                None,
            ),
            ActiveView::Offline => (
                self.bi("Koleksi", "Library").to_string(),
                self.bi("Unduhan Offline", "Offline Downloads").to_string(),
                Some(format!(
                    "{} {} · {}",
                    self.offline_snap.jumlah(),
                    self.bi("lagu", "tracks"),
                    offline_manager::format_ukuran(self.offline_snap.total_bytes)
                )),
            ),
            ActiveView::Home => (
                self.bi("Beranda", "Home").to_string(),
                self.bi("Beranda", "Home").to_string(),
                None,
            ),
            ActiveView::Settings => (
                self.bi("Setelan", "Settings").to_string(),
                self.bi("Setelan", "Settings").to_string(),
                None,
            ),
            ActiveView::Stats => (
                self.bi("Statistik", "Statistics").to_string(),
                self.bi("Statistik", "Statistics").to_string(),
                None,
            ),
            ActiveView::Profile => (
                self.bi("Profil", "Profile").to_string(),
                self.bi("Profil", "Profile").to_string(),
                None,
            ),
            ActiveView::Kaset => (
                self.bi("Dek Kaset", "Tape Deck").to_string(),
                self.bi("Dek Kaset", "Tape Deck").to_string(),
                None,
            ),
            ActiveView::Artist => (
                self.bi("Artis", "Artist").to_string(),
                self.bi("Artis", "Artist").to_string(),
                None,
            ),
            ActiveView::Social | ActiveView::PublicProfile => (
                self.bi("Sosial", "Social").to_string(),
                self.bi("Sosial", "Social").to_string(),
                None,
            ),
        };

        let mut container = div().flex_1().min_h(px(0.0)).flex().flex_col().gap_2();
        let pl_id = self.selected_playlist.as_ref().map(|p| p.id);
        let bio = self
            .selected_playlist
            .as_ref()
            .and_then(|p| p.description.clone())
            .unwrap_or_default();
        let kosong = bio.trim().is_empty();
        // Playlist hasil sync YouTube Liked: tampilkan status filter + BERSIHKAN.
        let liked_pid = match (self.view, self.selected_playlist.as_ref()) {
            (ActiveView::Playlist(_), Some(p)) if p.source_id.as_deref() == Some("youtube:LL") => {
                Some(p.id)
            }
            _ => None,
        };
        let filter_ui = liked_pid.map(|id| self.render_filter_liked(id, cx));

        let mut head = div()
            .flex()
            .flex_row()
            .items_end()
            .justify_between()
            .pb_2()
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_body())
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::accent_text())
                                    .child(SharedString::from(label)),
                            )
                            .when(self.view.is_playlist() && pl_id.is_some(), |el| {
                                el.child(
                                    div()
                                        .id("pl-edit-icon")
                                        .cursor_pointer()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded(theme::r_pill())
                                        .bg(theme::panel_2())
                                        .text_size(theme::ts_label())
                                        .font_family(theme::font_body())
                                        .text_color(theme::muted())
                                        .hover(|s| s.bg(theme::panel_3()).text_color(theme::ink()))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            if let Some(id) = pl_id {
                                                this.open_edit_playlist(id, window, cx);
                                            }
                                        }))
                                        .child(self.bi("Ubah", "Edit")),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(32.0))
                            .line_height(px(38.0))
                            .font_family(theme::font_display())
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme::ink())
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .line_clamp(2)
                            .child(SharedString::from(title.clone())),
                    )
                    .when(self.view.is_playlist() && pl_id.is_some(), |el| {
                        el.child(
                            div()
                                .id("pl-bio")
                                .max_w(px(560.0))
                                .cursor_pointer()
                                .rounded(theme::r_sm())
                                .px_1()
                                .py_1()
                                .text_size(theme::ts_body())
                                .font_family(theme::font_body())
                                .text_color(if kosong { theme::dim() } else { theme::muted() })
                                .hover(|s| s.bg(theme::panel_2()).text_color(theme::ink()))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if let Some(id) = pl_id {
                                        this.open_edit_playlist(id, window, cx);
                                    }
                                }))
                                .child(SharedString::from(if kosong {
                                    self.bi(
                                        "+ Tambah deskripsi playlist…",
                                        "+ Add playlist description…",
                                    )
                                    .to_string()
                                } else {
                                    bio.clone()
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(ui::badge(
                        "pl-count",
                        format!("{} {}", self.tracks.len(), self.bi("lagu", "tracks")),
                    ))
                    .when(self.view.is_history(), |el| {
                        el.child(
                            ui::ghost("hist-clear", self.bi("Bersihkan", "Clear")).on_click(
                                cx.listener(|this, _, _window, cx| {
                                    this.overlay = Some(Overlay::ConfirmClearHistory);
                                    cx.notify();
                                }),
                            ),
                        )
                    })
                    .when_some(filter_ui, |el, f| el.child(f)),
            );

        if !self.view.is_playlist() {
            if let Some(desc) = subtitle {
                if !desc.trim().is_empty() {
                    head = head.child(
                        div()
                            .w_full()
                            .pt_2()
                            .text_sm()
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .child(SharedString::from(desc)),
                    );
                }
            }
        }

        if !self.pl_header_collapsed {
            let cover = match self.view {
                ActiveView::Playlist(_) if self.selected_playlist.is_some() => {
                    let ids: Vec<String> = self
                        .tracks
                        .iter()
                        .take(4)
                        .map(|t| t.video_id.clone())
                        .collect();
                    match self.selected_playlist.as_ref() {
                        Some(pl) => covers::playlist_cover(
                            152.0,
                            pl.id,
                            &pl.name,
                            pl.cover_path.as_deref(),
                            &ids,
                            &pl.cover_mode,
                            &self.covers,
                        ),
                        None => covers::placeholder(152.0, &title),
                    }
                }
                _ => covers::placeholder(152.0, &title),
            };
            container = container.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_5()
                    .pb_2()
                    .child(
                        div()
                            .flex_none()
                            .rounded(theme::r_lg())
                            .overflow_hidden()
                            .shadow_md()
                            .child(cover),
                    )
                    .child(div().flex_1().min_w(px(0.0)).child(head)),
            );
        }

        if matches!(
            self.view,
            ActiveView::Playlist(_) | ActiveView::Favorites | ActiveView::History
        ) && !self.tracks.is_empty()
            && matches!(self.view, ActiveView::Playlist(_) | ActiveView::Favorites)
        {
            let ids_unduh: Vec<String> = self.tracks.iter().map(|t| t.video_id.clone()).collect();
            let prog_unduh = offline_manager::progres_playlist(
                &ids_unduh,
                &self.offline_snap.offline_ids,
                &self.offline_snap.downloading_ids,
                &self.offline_snap.queued_ids,
            );
            let baris_aksi = div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .id("pl-play-all")
                        .cursor_pointer()
                        .h(px(38.0))
                        .px_5()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .rounded(theme::r_pill())
                        .bg(theme::accent())
                        .text_color(theme::accent_ink())
                        .text_size(theme::ts_body())
                        .font_family(theme::font_display())
                        .font_weight(gpui::FontWeight::BOLD)
                        .hover(|s| s.opacity(0.88))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            if this.klik_diblokir() {
                                return;
                            }
                            if let Some(&first) = this.full_sorted_indices().first() {
                                this.play_view_track(first, cx);
                            }
                        }))
                        .child(assets::icon("play", 15.0, theme::accent_ink()))
                        .child(self.bi("Putar semua", "Play all")),
                )
                .child(
                    div()
                        .id("pl-shuffle-all")
                        .flex_none()
                        .cursor_pointer()
                        .h(px(38.0))
                        .px_3p5()
                        .rounded(theme::r_pill())
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .bg(if self.shuffle_on {
                            theme::accent_soft()
                        } else {
                            theme::panel_2()
                        })
                        .hover(|s| s.bg(theme::panel_3()))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            if this.klik_diblokir() {
                                return;
                            }
                            if !this.shuffle_on {
                                this.toggle_shuffle(cx);
                            }
                            let order = this.full_sorted_indices();
                            if !order.is_empty() {
                                let jitter = std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.subsec_nanos() as usize)
                                    .unwrap_or(0);
                                let start = order[jitter % order.len()];
                                this.play_order(order, start, cx);
                            }
                        }))
                        .child(assets::icon(
                            "shuffle",
                            15.0,
                            if self.shuffle_on {
                                theme::accent_text()
                            } else {
                                theme::muted()
                            },
                        ))
                        .child(
                            div()
                                .text_size(theme::ts_meta())
                                .font_family(theme::font_body())
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(if self.shuffle_on {
                                    theme::accent_text()
                                } else {
                                    theme::ink()
                                })
                                .child(self.bi("Acak", "Shuffle")),
                        ),
                )
                .child(
                    div()
                        .id("pl-download")
                        .cursor_pointer()
                        .h(px(34.0))
                        .px_3()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(
                            if prog_unduh.status() == offline_manager::StatusPlaylist::Selesai {
                                theme::accent()
                            } else {
                                theme::line()
                            },
                        )
                        .when(
                            prog_unduh.status() == offline_manager::StatusPlaylist::Mengunduh,
                            |el| el.bg(theme::accent().opacity(0.15)),
                        )
                        .hover(|s| s.bg(theme::panel_2()))
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(theme::accent_text())
                        .on_click(cx.listener(|this, _, _w, cx| {
                            let ids: Vec<String> =
                                this.tracks.iter().map(|t| t.video_id.clone()).collect();
                            let prog = offline_manager::progres_playlist(
                                &ids,
                                &this.offline_snap.offline_ids,
                                &this.offline_snap.downloading_ids,
                                &this.offline_snap.queued_ids,
                            );
                            if prog.aktif > 0 {
                                this.batal_unduh_playlist(cx);
                            } else {
                                this.unduh_playlist(cx);
                            }
                        }))
                        .child(assets::icon("download", 13.0, theme::accent_text()))
                        .child(SharedString::from(
                            prog_unduh.label_lokal(self.bahasa_aktif()),
                        )),
                )
                .when(
                    self.view.is_playlist() && self.selected_playlist.is_some(),
                    |el| {
                        el.child(
                        div()
                            .id("pl-share-mixtape")
                            .cursor_pointer()
                            .h(px(34.0))
                            .px_3()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .rounded(theme::r_pill())
                            .bg(theme::panel_2())
                            .hover(|s| s.bg(theme::panel_3()).text_color(theme::ink()))
                            .text_size(theme::ts_meta())
                            .font_family(theme::font_body())
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme::accent_text())
                            .tooltip(ui::tip(
                                self.bi(
                                    "Salin link Mixtape C-60 (maks 12 lagu Side A/B)",
                                    "Copy shareable C-60 Mixtape link (up to 12 Side A/B tracks)",
                                ),
                                None,
                            ))
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.salin_link_mixtape_playlist(cx);
                            }))
                            .child(assets::icon("cassette", 14.0, theme::accent_text()))
                            .child(self.bi("Kirim Kaset", "Send Tape")),
                    )
                    },
                )
                .child({
                    let slot = self.sort_bounds.clone();
                    let sort_lbl = match self.track_sort {
                        TrackSort::Original => self.bi("Asli", "Original"),
                        TrackSort::Title => self.bi("Judul", "Title"),
                        TrackSort::Artist => self.bi("Artis", "Artist"),
                        TrackSort::Duration => self.bi("Durasi", "Duration"),
                    };
                    div()
                        .relative()
                        .on_children_prepainted(move |b, _w, _cx| {
                            if let Some(first) = b.first() {
                                slot.set(*first);
                            }
                        })
                        .child(
                            ui::pill(
                                "sort-menu-btn",
                                format!("{}: {sort_lbl}", self.bi("Urutkan", "Sort")),
                                self.sort_menu_open,
                            )
                            .h(px(34.0))
                            .px_3()
                            .gap_1()
                            .child(assets::icon(
                                if self.track_sort_desc {
                                    "arrow-down"
                                } else {
                                    "arrow-up"
                                },
                                12.0,
                                if self.sort_menu_open {
                                    theme::accent_ink()
                                } else {
                                    theme::muted()
                                },
                            ))
                            .child(assets::icon(
                                "chevron-down",
                                12.0,
                                if self.sort_menu_open {
                                    theme::accent_ink()
                                } else {
                                    theme::muted()
                                },
                            ))
                            .on_click(cx.listener(
                                |this, _, _w, cx| {
                                    this.profile_menu = false;
                                    this.create_menu = false;
                                    this.sort_menu_open = !this.sort_menu_open;
                                    cx.notify();
                                },
                            )),
                        )
                })
                .child({
                    let filter_focused =
                        self.track_filter_focus.is_focused(window) || self.track_filter_open;
                    div()
                        .id("track-filter")
                        .track_focus(&self.track_filter_focus)
                        .flex_1()
                        .min_w(px(190.0))
                        .h(px(34.0))
                        .cursor_text()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .rounded(theme::r_micro())
                        .bg(theme::panel_2())
                        .border_1()
                        .border_color(if filter_focused {
                            theme::accent()
                        } else {
                            theme::line()
                        })
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.track_filter_open = true;
                                this.track_filter_focus.focus(window);
                                this.track_filter_caret.koreksi(&this.track_filter);
                                cx.notify();
                            }),
                        )
                        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                            cx.stop_propagation();
                            use text_input::Aksi;
                            match text_input::kunci(
                                &mut this.track_filter,
                                &mut this.track_filter_caret,
                                &ev.keystroke,
                                120,
                            ) {
                                Aksi::Batal => {
                                    this.track_filter_open = false;
                                    this.track_filter.clear();
                                    this.track_filter_caret = text_input::Caret::default();
                                    this.root_focus.focus(window);
                                }
                                Aksi::Kirim => {
                                    this.track_filter_open = false;
                                    this.root_focus.focus(window);
                                }
                                Aksi::Salin(t) | Aksi::Potong(t) => {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                                }
                                Aksi::Tempel => {
                                    if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text())
                                    {
                                        text_input::sisip(
                                            &mut this.track_filter,
                                            &mut this.track_filter_caret,
                                            t.trim(),
                                            120,
                                        );
                                    }
                                }
                                Aksi::Berubah | Aksi::Diam => {}
                            }
                            cx.notify();
                        }))
                        .child(assets::icon("search", 14.0, theme::accent_text()))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .overflow_hidden()
                                .text_sm()
                                .font_family(theme::font_body())
                                .child(crate::bidang_teks::isi(
                                    cx.entity(),
                                    &self.track_filter,
                                    self.track_filter_caret,
                                    filter_focused,
                                    self.track_filter_tampil.clone(),
                                    self.bi("Cari di playlist ini…", "Filter in this playlist…"),
                                    |r| Some((&mut r.track_filter, &mut r.track_filter_caret)),
                                )),
                        )
                        .when(!self.track_filter.is_empty(), |el| {
                            el.child(
                                div()
                                    .id("track-filter-clear")
                                    .cursor_pointer()
                                    .px_1()
                                    .text_sm()
                                    .font_family(theme::font_mono())
                                    .text_color(theme::muted())
                                    .hover(|s| s.text_color(theme::ink()))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.track_filter.clear();
                                        this.track_filter_caret = text_input::Caret::default();
                                        cx.notify();
                                    }))
                                    .child("×"),
                            )
                        })
                });
            container = container.child(baris_aksi);
        }

        if self.view.is_playlist() && self.selected_playlist.is_some() {
            let jml_rusak = self
                .tracks
                .iter()
                .filter(|t| self.unavailable_ids.contains(&t.video_id))
                .count();
            if jml_rusak > 0 {
                container = container.child(
                    div()
                        .w_full()
                        .px_3()
                        .py_2()
                        .rounded(theme::r_md())
                        .bg(theme::panel_2())
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .text_size(theme::ts_meta())
                                .font_family(theme::font_body())
                                .text_color(theme::danger())
                                .child(SharedString::from(format!(
                                    "{jml_rusak} {}",
                                    self.bi(
                                        "lagu tidak tersedia di YouTube (videonya dihapus/privat)",
                                        "tracks unavailable on YouTube (deleted/private video)",
                                    )
                                ))),
                        )
                        .child(
                            div()
                                .id("pl-clean-unavail")
                                .cursor_pointer()
                                .px_3()
                                .py_1()
                                .rounded(theme::r_pill())
                                .bg(theme::panel_3())
                                .hover(|s| {
                                    s.bg(theme::accent_soft()).text_color(theme::accent_text())
                                })
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme::ink())
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.bersihkan_tidak_tersedia_playlist(cx);
                                }))
                                .child(self.bi("Bersihkan yang rusak", "Clean unavailable")),
                        ),
                );
            }
        }

        if let Some(err) = &self.tracks_error {
            return container.child(
                div()
                    .p_4()
                    .text_sm()
                    .text_color(theme::danger())
                    .child(SharedString::from(err.clone())),
            );
        }

        if self.tracks.is_empty() {
            let (t, h) = match self.view {
                ActiveView::Favorites => (
                    self.bi("Belum ada disukai", "No liked tracks yet"),
                    self.bi(
                        "Tekan ikon hati pada baris lagu untuk menyimpannya di sini.",
                        "Click the heart icon on any track to save it here.",
                    ),
                ),
                ActiveView::History => (
                    self.bi("Riwayat kosong", "History is empty"),
                    self.bi(
                        "Lagu yang diputar akan muncul di sini.",
                        "Tracks you play will appear here.",
                    ),
                ),
                ActiveView::Offline => (
                    self.bi("Belum ada unduhan", "No downloads yet"),
                    self.bi(
                        "Unduh lagu dari menu titik tiga agar bisa diputar tanpa internet.",
                        "Download tracks from the three-dot menu to listen offline.",
                    ),
                ),
                _ => (
                    self.bi("Belum ada lagu", "No tracks yet"),
                    self.bi(
                        "Playlist ini masih kosong. Cari lagu (Ctrl+K) lalu tambahkan.",
                        "This playlist is empty. Press Ctrl+K to search and add tracks.",
                    ),
                ),
            };
            return container.child(ui::empty_state(t, h));
        }

        self.daftar_lagu_bawah(container, window, cx)
    }

    /// Baris judul kolom + daftar lagu (`TrackList` ter-cache) di bawah `container`.
    ///
    /// Dipisah dari `render_library` supaya halaman artis (`artist_view.rs`)
    /// memakai daftar yang persis sama. Perilaku `render_library` tidak berubah.
    pub(crate) fn daftar_lagu_bawah(
        &mut self,
        mut container: Div,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        container = container.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .px_3()
                .py_1()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .gap_3()
                .child(div().w(px(32.0)).child("#"))
                .child(
                    div()
                        .flex_1()
                        .child(self.bi("Judul / Artis", "Title / Artist")),
                )
                .child(div().w(px(28.0)))
                .child(div().w(px(28.0)))
                .child(
                    div()
                        .w(px(56.0))
                        .text_right()
                        .child(self.bi("Durasi", "Duration")),
                ),
        );

        let tampil = self.track_indices();
        let item_count = tampil.len();

        // Daftar lagu = view ter-cache (POLISH-UIUX B9, lihat `track_list.rs`).
        let sig = self.sig_daftar();
        let track_list = match &self.track_list {
            Some(tl) => tl.clone(),
            None => {
                let root = cx.entity();
                let tl = cx.new(|cx| track_list::TrackList::new(&root, sig, cx));
                self.track_list = Some(tl.clone());
                tl
            }
        };
        // Jaring pengaman: bila observer melewatkan perubahan (notify di
        // tengah draw), segarkan daftar di frame berikutnya.
        if track_list.read(cx).sig() != sig {
            let tl = track_list.clone();
            window.defer(cx, move |_window, cx| {
                tl.update(cx, |t, cx| t.segarkan(sig, cx));
            });
        }
        let list = gpui::AnyView::from(track_list).cached(
            gpui::StyleRefinement::default()
                .flex_1()
                .min_h(px(0.0))
                .w_full(),
        );

        self.pl_scroll_model
            .atur_total(item_count, self.cover_window.0);

        container.child(
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify()))
                .child(list)
                .child(scrollbar::render(
                    &self.pl_scroll_model,
                    &self.pl_scroll,
                    cx,
                )),
        )
    }

    /// Bungkus hingga 12 lagu pertama playlist aktif jadi tautan **Kirim Kaset (C-60)**
    /// lalu salin ke clipboard agar siap ditempel ke Discord / chat teman.
    pub(crate) fn salin_link_mixtape_playlist(&mut self, cx: &mut Context<Self>) {
        let Some(pl) = self.selected_playlist.clone() else {
            return;
        };
        let pengirim = self
            .social
            .my_profile
            .as_ref()
            .map(|p| format!("@{}", p.handle))
            .filter(|s| s.len() > 1)
            .or_else(|| {
                let h = self.social.my_handle.trim();
                (!h.is_empty()).then(|| format!("@{h}"))
            })
            .or_else(|| self.profile_display_name.clone())
            .unwrap_or_else(|| "Kaset".to_string());
        let catatan = pl.description.clone().unwrap_or_default();
        let shell = kaset_core::mixtape::shell_for_accent_rgb(theme::accent_rgb());
        let lagu: Vec<Track> = self
            .tracks
            .iter()
            .filter(|t| !self.unavailable_ids.contains(&t.video_id))
            .take(kaset_core::mixtape::MAX_MIXTAPE_TRACKS)
            .map(|t| t.to_track())
            .collect();
        let Some(card) =
            kaset_core::mixtape::MixtapeCard::new(&pl.name, &pengirim, &catatan, shell, lagu)
        else {
            self.show_toast(
                self.bi(
                    "Playlist belum memiliki lagu untuk dikirim.",
                    "This playlist has no tracks to share yet.",
                ),
                crate::model::ToastKind::Danger,
            );
            cx.notify();
            return;
        };
        let Some(url) = kaset_core::mixtape::build_mixtape_url(&card) else {
            return;
        };
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(url));
        self.show_toast(
            format!(
                "{} ({} {})",
                self.bi(
                    "Link Mixtape C-60 tersalin! Tempel ke Discord atau Impor Tautan",
                    "C-60 Mixtape link copied! Paste to Discord or Import Link",
                ),
                card.tracks.len(),
                self.bi("lagu", "tracks"),
            ),
            crate::model::ToastKind::Ok,
        );
        cx.notify();
    }

    /// Sinkronkan status sembunyinya identitas playlist berdasarkan posisi scroll daftar lagu.
    /// Memakai histeresis + batas minimal jumlah lagu supaya tidak pernah berkedip.
    pub(crate) fn cek_collapse_header_playlist(&mut self) -> bool {
        let boleh = matches!(
            self.view,
            ActiveView::Playlist(_)
                | ActiveView::Favorites
                | ActiveView::History
                | ActiveView::Offline
        );
        if !boleh || self.track_indices().len() < 8 {
            if self.pl_header_collapsed {
                self.pl_header_collapsed = false;
                return true;
            }
            return false;
        }
        let scroll_y = {
            let st = self.pl_scroll.0.borrow();
            -f32::from(st.base_handle.offset().y)
        };
        let target = if self.pl_header_collapsed {
            scroll_y > 4.0
        } else {
            scroll_y > 28.0
        };
        if target != self.pl_header_collapsed {
            self.pl_header_collapsed = target;
            true
        } else {
            false
        }
    }

    /// Sidik murah semua data yang dibaca baris `TrackList` (POLISH-UIUX B9).
    ///
    /// Kalau nilainya sama, daftar lagu yang di-cache tidak perlu dirender
    /// ulang. WAJIB diperbarui bila baris di `track_list.rs` mulai membaca
    /// field `Root` lain.
    pub(crate) fn sig_daftar(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        fn xor_set(set: &HashSet<String>) -> u64 {
            set.iter().fold(set.len() as u64, |acc, s| {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                s.hash(&mut h);
                acc ^ h.finish()
            })
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        // Isi & urutan (sama dengan kunci cache `track_indices`).
        self.tracks_rev.hash(&mut h);
        self.tracks.len().hash(&mut h);
        self.track_filter.hash(&mut h);
        self.track_sort.label().hash(&mut h);
        self.track_sort_desc.hash(&mut h);
        self.view.list_key().hash(&mut h);
        self.selected_playlist.as_ref().map(|p| p.id).hash(&mut h);
        // Status baris.
        let aktif = self.selected_track.as_ref().map(|t| t.video_id.as_str());
        aktif.hash(&mut h);
        let bergerak =
            self.animations_enabled && matches!(self.audio_snap.status, PlaybackStatus::Playing);
        bergerak.hash(&mut h);
        self.resolving_track_id.hash(&mut h);
        xor_set(&self.fav_ids).hash(&mut h);
        xor_set(&self.offline_snap.offline_ids).hash(&mut h);
        xor_set(&self.offline_snap.downloading_ids).hash(&mut h);
        xor_set(&self.offline_snap.queued_ids).hash(&mut h);
        self.covers.versi().hash(&mut h);
        // Tampilan global.
        (theme::mode() == theme::Mode::Light).hash(&mut h);
        theme::accent_rgb().hash(&mut h);
        theme::wallpaper_active().hash(&mut h);
        theme::ui_opacity_pct().hash(&mut h);
        xor_set(&self.unavailable_ids).hash(&mut h);
        covers::ticks_on().hash(&mut h);
        // Scroll yang digerakkan dari luar daftar (drag scrollbar taktis).
        {
            let st = self.pl_scroll.0.borrow();
            f32::from(st.base_handle.offset().y).to_bits().hash(&mut h);
            st.deferred_scroll_to_item.is_some().hash(&mut h);
        }
        // Ekualizer baris aktif: hanya ikut bila barisnya terlihat & bergerak.
        if bergerak {
            if let Some(v) = aktif {
                let tampil = self.track_indices();
                let lo = self.cover_window.0.min(tampil.len());
                let hi = self.cover_window.1.min(tampil.len());
                let terlihat = tampil[lo..hi]
                    .iter()
                    .any(|&i| self.tracks.get(i).is_some_and(|t| t.video_id == v));
                if terlihat {
                    self.anim_phase.to_bits().hash(&mut h);
                }
            }
        }
        h.finish()
    }

    /// Indeks `tracks` dalam urutan tampilan aktif: filter teks lalu sort.
    ///
    /// Hasil di-cache; tick animasi 30 fps hanya meng-clone `Rc`, tidak
    /// menjalankan ulang lowercase+sort untuk 479 baris.
    pub(crate) fn track_indices(&self) -> Rc<Vec<usize>> {
        if let Some(c) = self.track_index_cache.borrow().as_ref() {
            if c.filter == self.track_filter
                && c.sort == self.track_sort
                && c.desc == self.track_sort_desc
                && c.rev == self.tracks_rev
                && c.len == self.tracks.len()
            {
                return Rc::clone(&c.ids);
            }
        }

        let filter = self.track_filter.to_lowercase();
        let mut out: Vec<usize> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                filter.is_empty()
                    || t.title.to_lowercase().contains(&filter)
                    || t.artist.to_lowercase().contains(&filter)
            })
            .map(|(i, _)| i)
            .collect();
        self.urutkan_indeks(&mut out);

        let ids = Rc::new(out);
        *self.track_index_cache.borrow_mut() = Some(TrackIndexCache {
            filter: self.track_filter.clone(),
            sort: self.track_sort,
            desc: self.track_sort_desc,
            rev: self.tracks_rev,
            len: self.tracks.len(),
            ids: Rc::clone(&ids),
        });
        ids
    }

    /// Urutkan indeks sesuai `track_sort` aktif (tanpa filter teks).
    fn urutkan_indeks(&self, out: &mut [usize]) {
        // Halaman artis selalu memakai urutan sumbernya (populer / paling sering
        // diputar); menu URUTKAN tidak ditampilkan di sana.
        if self.view == ActiveView::Artist {
            return;
        }
        match self.track_sort {
            TrackSort::Original => {}
            TrackSort::Title => out.sort_by(|&a, &b| {
                self.tracks[a]
                    .title
                    .to_lowercase()
                    .cmp(&self.tracks[b].title.to_lowercase())
            }),
            TrackSort::Artist => out.sort_by(|&a, &b| {
                let aa = self.tracks[a].artist.to_lowercase();
                let bb = self.tracks[b].artist.to_lowercase();
                aa.cmp(&bb).then_with(|| {
                    self.tracks[a]
                        .title
                        .to_lowercase()
                        .cmp(&self.tracks[b].title.to_lowercase())
                })
            }),
            TrackSort::Duration => out.sort_by_key(|&i| self.tracks[i].duration_ms.unwrap_or(0)),
        }
        if self.track_sort_desc && self.track_sort != TrackSort::Original {
            out.reverse();
        }
    }

    /// Urutan penuh playlist (sort saja, TANPA filter teks) — sumber antrean.
    ///
    /// Memutar dari hasil filter tidak boleh memangkas antrean jadi beberapa
    /// lagu saja: seluruh isi playlist tetap ikut, mulai dari baris yang diklik.
    pub(crate) fn full_sorted_indices(&self) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.tracks.len()).collect();
        self.urutkan_indeks(&mut out);
        out
    }

    fn set_track_sort(&mut self, sort: TrackSort, cx: &mut Context<Self>) {
        if self.track_sort == sort {
            self.track_sort_desc = !self.track_sort_desc;
        } else {
            self.track_sort = sort;
            self.track_sort_desc = false;
        }
        self.simpan_sort_lagu();
        cx.notify();
    }

    pub(crate) fn render_sort_menu(&self, cx: &mut Context<Self>) -> Div {
        let opsi = [
            (
                "sort-menu-asli",
                self.bi("Urutan Asli", "Original Order"),
                TrackSort::Original,
            ),
            (
                "sort-menu-judul",
                self.bi("Judul (A–Z)", "Title (A–Z)"),
                TrackSort::Title,
            ),
            (
                "sort-menu-artis",
                self.bi("Artis (A–Z)", "Artist (A–Z)"),
                TrackSort::Artist,
            ),
            (
                "sort-menu-durasi",
                self.bi("Durasi", "Duration"),
                TrackSort::Duration,
            ),
        ];
        let mut menu = div()
            .p_1()
            .flex()
            .flex_col()
            .gap_1()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .bg(theme::panel())
            .border_1()
            .border_color(theme::accent())
            .shadow_lg();
        for (id, label, sort) in opsi {
            menu = menu.child(sort_chip_menu(id, label, self.track_sort == sort, sort, cx));
        }
        menu.child(
            div()
                .flex()
                .flex_row()
                .gap_1()
                .p_1()
                .child(
                    div()
                        .id("sort-asc")
                        .flex_1()
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap_1()
                        .py_1()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .when(!self.track_sort_desc, |el| {
                            el.bg(theme::accent()).text_color(theme::accent_ink())
                        })
                        .when(self.track_sort_desc, |el| {
                            el.text_color(theme::muted())
                                .hover(|s| s.bg(theme::panel_2()))
                        })
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.track_sort_desc = false;
                            this.simpan_sort_lagu();
                            cx.notify();
                        }))
                        .child(self.bi("Naik", "Asc"))
                        .child(assets::icon(
                            "arrow-up",
                            11.0,
                            if !self.track_sort_desc {
                                theme::accent_ink()
                            } else {
                                theme::muted()
                            },
                        )),
                )
                .child(
                    div()
                        .id("sort-desc")
                        .flex_1()
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap_1()
                        .py_1()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .when(self.track_sort_desc, |el| {
                            el.bg(theme::accent()).text_color(theme::accent_ink())
                        })
                        .when(!self.track_sort_desc, |el| {
                            el.text_color(theme::muted())
                                .hover(|s| s.bg(theme::panel_2()))
                        })
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.track_sort_desc = true;
                            this.simpan_sort_lagu();
                            cx.notify();
                        }))
                        .child(self.bi("Turun", "Desc"))
                        .child(assets::icon(
                            "arrow-down",
                            11.0,
                            if self.track_sort_desc {
                                theme::accent_ink()
                            } else {
                                theme::muted()
                            },
                        )),
                ),
        )
    }

    /// Putar satu baris daftar playlist/favorit berdasarkan indeks aslinya.
    /// Antrean SELALU dibangun dari urutan penuh playlist — filter teks hanya
    /// memengaruhi tampilan, bukan isi antrean.
    pub(crate) fn play_view_track(&mut self, idx: usize, cx: &mut Context<Self>) {
        if self.klik_diblokir() {
            return;
        }
        let order = self.full_sorted_indices();
        self.play_order(order, idx, cx);
    }

    /// Pasang antrean dari `order` (indeks asli `tracks`) lalu mulai dari `idx`.
    pub(crate) fn play_order(&mut self, order: Vec<usize>, idx: usize, cx: &mut Context<Self>) {
        let Some(trk) = self.tracks.get(idx).cloned() else {
            return;
        };
        let pos = order.iter().position(|&i| i == idx).unwrap_or(0);
        self.playing_source = match self.view {
            ActiveView::Playlist(id) => Some(id),
            _ => None,
        };
        let tracks: Vec<Track> = order.iter().map(|&i| self.tracks[i].to_track()).collect();
        self.state.with_queue(|q| q.replace(tracks, pos));
        let snap = self.state.queue_snapshot();
        if let Err(e) = db::queue::save(&self.state.db, &snap) {
            tracing::warn!(error = %e, "gagal menyimpan antrean");
        }
        self.start_playback(trk, cx);
    }
}

fn sort_chip_menu(
    id: &'static str,
    label: &'static str,
    active: bool,
    sort: TrackSort,
    cx: &mut Context<Root>,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .occlude()
        .w_full()
        .px_3()
        .py_2()
        .text_xs()
        .font_family(theme::font_mono())
        .when(active, |el| {
            el.bg(theme::accent()).text_color(theme::accent_ink())
        })
        .when(!active, |el| {
            el.text_color(theme::muted())
                .hover(|s| s.bg(theme::panel_2()).text_color(theme::ink()))
        })
        .on_click(cx.listener(move |this, _, _w, cx| {
            cx.stop_propagation();
            this.set_track_sort(sort, cx);
            this.sort_menu_open = false;
            this.tahan_klik();
            cx.notify();
        }))
        .child(label)
}
