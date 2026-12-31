//! Sidebar kiri: daftar playlist, form buat/impor, dan pengiriman form-nya.

use std::sync::Arc;

use gpui::{div, prelude::*, px, Context, Div, KeyDownEvent, MouseButton, SharedString, Window};

use kaset_core::{db, import};

use crate::audio::PlaybackStatus;
use crate::model::{muat_playlist, ActiveView, FormOutcome, PlaylistRow, SidebarForm};
use crate::{anim, assets, covers, text_input, theme, ui, Root};

impl Root {
    pub(crate) fn open_form(&mut self, mode: SidebarForm, cx: &mut Context<Self>) {
        tracing::debug!(?mode, "form sidebar dibuka");
        self.form_mode = mode;
        self.form_input.clear();
        self.form_status = None;
        self.form_ok = true;
        self.form_loading = false;
        if let Ok(mut p) = self.form_progress.lock() {
            *p = (0, 0);
        }
        cx.notify();
    }

    fn submit_form(&mut self, cx: &mut Context<Self>) {
        match self.form_mode {
            SidebarForm::None => {}
            SidebarForm::NewPlaylist => {
                let name = self.form_input.trim().to_string();
                if name.is_empty() {
                    self.form_ok = false;
                    self.form_status = Some(
                        self.bi(
                            "Nama playlist belum diisi.",
                            "Please enter a playlist name.",
                        )
                        .into(),
                    );
                    cx.notify();
                    return;
                }
                match db::playlist::create(&self.state.db, &name) {
                    Ok(pl) => {
                        tracing::info!(playlist_id = pl.id, name = %pl.name, "playlist dibuat");
                        self.load = muat_playlist(&self.state);
                        self.saved_dirty = true;
                        self.jadwalkan_auto_sync();
                        let row = self.load.playlists.iter().find(|p| p.id == pl.id).cloned();
                        self.form_status = Some(format!(
                            "Playlist \"{}\" {}.",
                            pl.name,
                            self.bi("dibuat", "created")
                        ));
                        self.form_ok = true;
                        self.form_mode = SidebarForm::None;
                        self.form_input.clear();
                        if let Some(row) = row {
                            self.select_playlist(row, cx);
                        }
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "gagal membuat playlist");
                        self.form_ok = false;
                        self.form_status = Some(format!(
                            "{}: {e}",
                            self.bi("Gagal membuat playlist", "Failed to create playlist")
                        ));
                    }
                }
                cx.notify();
            }
            SidebarForm::ImportYt => {
                let input = self.form_input.trim().to_string();
                if input.is_empty() {
                    self.form_ok = false;
                    self.form_status = Some(
                        self.bi(
                            "Tempel tautan playlist YouTube atau link Mixtape Kaset dulu.",
                            "Paste a YouTube playlist or Kaset Mixtape link first.",
                        )
                        .into(),
                    );
                    cx.notify();
                    return;
                }

                // Cek dulu apakah ini tautan / kode Kirim Kaset (Mixtape C-60).
                if let Some(card) = kaset_core::mixtape::parse_mixtape_link(&input) {
                    let nama = format!("{} (C-60)", card.title);
                    match db::playlist::create(&self.state.db, &nama) {
                        Ok(pl) => {
                            let mut bio_parts = Vec::new();
                            if !card.from.is_empty() {
                                bio_parts.push(format!(
                                    "{} {}",
                                    self.bi("Dari", "From"),
                                    card.from
                                ));
                            }
                            if !card.note.is_empty() {
                                bio_parts.push(card.note.clone());
                            }
                            if !bio_parts.is_empty() {
                                let bio = bio_parts.join(" · ");
                                let _ = db::playlist::update_details(
                                    &self.state.db,
                                    pl.id,
                                    None,
                                    Some(Some(&bio)),
                                    None,
                                    None,
                                );
                            }
                            let tracks = card.to_tracks();
                            let jumlah = tracks.len();
                            for tr in &tracks {
                                let _ = db::playlist::add_track(&self.state.db, pl.id, tr);
                            }
                            self.load = muat_playlist(&self.state);
                            self.saved_dirty = true;
                            self.jadwalkan_auto_sync();
                            self.form_mode = SidebarForm::None;
                            self.form_input.clear();
                            self.form_caret = text_input::Caret::default();
                            if let Some(row) =
                                self.load.playlists.iter().find(|p| p.id == pl.id).cloned()
                            {
                                self.select_playlist(row, cx);
                            }
                            self.show_toast(
                                format!(
                                    "{} \"{}\" ({jumlah} {})",
                                    self.bi("Mixtape C-60 diimpor:", "C-60 Mixtape imported:"),
                                    card.title,
                                    self.bi("lagu", "tracks"),
                                ),
                                crate::model::ToastKind::Ok,
                            );
                        }
                        Err(e) => {
                            self.form_ok = false;
                            self.form_status = Some(format!(
                                "{}: {e}",
                                self.bi("Gagal impor mixtape", "Failed to import mixtape")
                            ));
                        }
                    }
                    cx.notify();
                    return;
                }

                // Validasi tautan sinkron: cepat, tanpa I/O, pesannya jelas.
                let tautan = match import::tautan::parse(&input) {
                    Ok(t) => t,
                    Err(e) => {
                        self.form_ok = false;
                        self.form_status = Some(format!("{e}"));
                        cx.notify();
                        return;
                    }
                };

                self.form_loading = true;
                self.form_ok = true;
                self.form_status = Some(
                    self.bi(
                        "Mengambil daftar lagu dari YouTube…",
                        "Fetching tracks from YouTube…",
                    )
                    .into(),
                );
                cx.notify();

                let state = Arc::clone(&self.state);
                let slot = Arc::clone(&self.form_result);
                let bahasa = self.bahasa_aktif();
                self.rt.spawn(async move {
                    let outcome = async {
                        let hasil = import::ytplaylist::ambil(&tautan.url).await?;
                        if hasil.lagu.is_empty() {
                            return Err(kaset_core::error::AppError::invalid(ui::bi(
                                bahasa,
                                "playlist itu tidak berisi lagu yang bisa diimpor",
                                "that playlist has no importable tracks",
                            )));
                        }
                        let nama = hasil.judul.trim();
                        let nama = if nama.is_empty() {
                            ui::bi(bahasa, "Playlist YouTube", "YouTube Playlist")
                        } else {
                            nama
                        };
                        // Pakai playlist yang namanya sudah ada (impor ulang = gabung,
                        // bukan bikin duplikat dengan nama sama).
                        let target = db::playlist::list(&state.db)
                            .ok()
                            .and_then(|v| v.into_iter().find(|p| p.name.eq_ignore_ascii_case(nama)))
                            .map(|p| p.id);
                        let simpan =
                            db::playlist::impor_lagu(&state.db, target, nama, &hasil.lagu)?;
                        Ok::<_, kaset_core::error::AppError>((
                            simpan.playlist_id,
                            match bahasa {
                                kaset_core::i18n::Bahasa::Id => format!(
                                    "\"{nama}\" diimpor: {} lagu ({} dobel, {} dilewati).",
                                    simpan.ditambahkan,
                                    simpan.dobel + hasil.dobel,
                                    hasil.dilewati
                                ),
                                kaset_core::i18n::Bahasa::En => format!(
                                    "Imported \"{nama}\": {} tracks ({} duplicates, {} skipped).",
                                    simpan.ditambahkan,
                                    simpan.dobel + hasil.dobel,
                                    hasil.dilewati
                                ),
                            },
                        ))
                    }
                    .await;

                    let out = match outcome {
                        Ok((id, message)) => {
                            tracing::info!(playlist_id = id, "impor playlist YouTube selesai");
                            FormOutcome {
                                ok: true,
                                message,
                                playlist_id: Some(id),
                            }
                        }
                        Err(e) => {
                            tracing::warn!(error = %e, "impor playlist YouTube gagal");
                            FormOutcome {
                                ok: false,
                                message: format!(
                                    "{}: {e}",
                                    ui::bi(bahasa, "Impor gagal", "Import failed")
                                ),
                                playlist_id: None,
                            }
                        }
                    };
                    if let Ok(mut g) = slot.lock() {
                        *g = Some(out);
                    }
                });
            }
        }
    }

    fn render_sidebar_form(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let placeholder = match self.form_mode {
            SidebarForm::ImportYt => self.bi(
                "Tempel tautan YouTube (Ctrl+V)",
                "Paste YouTube link (Ctrl+V)",
            ),
            _ => self.bi("Nama playlist baru", "New playlist name"),
        };
        let focused = self.form_focus.is_focused(window);
        let submit_label = match self.form_mode {
            SidebarForm::ImportYt => self.bi("Impor", "Import"),
            _ => self.bi("Buat", "Create"),
        };

        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .px_3()
            .py_2()
            .w_full()
            .min_w(px(0.0))
            .overflow_hidden()
            .child(
                div()
                    .id("sidebar-form-input")
                    .track_focus(&self.form_focus)
                    .w_full()
                    .h(px(34.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .px_2p5()
                    .gap_1()
                    .text_size(theme::ts_meta())
                    .cursor_text()
                    .rounded(theme::r_md())
                    .bg(theme::panel_2())
                    .when(focused, |el| el.border_1().border_color(theme::accent()))
                    .overflow_hidden()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.form_focus.focus(window);
                            this.form_caret.koreksi(&this.form_input);
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        cx.stop_propagation();
                        use text_input::Aksi;
                        let aksi = text_input::kunci(
                            &mut this.form_input,
                            &mut this.form_caret,
                            &ev.keystroke,
                            400,
                        );
                        match aksi {
                            Aksi::Kirim => this.submit_form(cx),
                            Aksi::Batal => {
                                this.form_mode = SidebarForm::None;
                                this.form_input.clear();
                                this.form_caret = text_input::Caret::default();
                                cx.notify();
                            }
                            Aksi::Salin(t) | Aksi::Potong(t) => {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                                this.form_ok = true;
                                cx.notify();
                            }
                            Aksi::Tempel => {
                                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                                    text_input::sisip(
                                        &mut this.form_input,
                                        &mut this.form_caret,
                                        t.trim(),
                                        2400,
                                    );
                                    this.form_ok = true;
                                }
                                cx.notify();
                            }
                            Aksi::Berubah => {
                                this.form_ok = true;
                                cx.notify();
                            }
                            Aksi::Diam => {
                                let _ = window;
                            }
                        }
                    }))
                    .child(crate::bidang_teks::isi(
                        cx.entity(),
                        &self.form_input,
                        self.form_caret,
                        focused,
                        self.form_tampil.clone(),
                        placeholder,
                        |r| Some((&mut r.form_input, &mut r.form_caret)),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_1p5()
                    .child(
                        div()
                            .id("sidebar-form-submit")
                            .cursor_pointer()
                            .flex_1()
                            .py_1p5()
                            .rounded(theme::r_pill())
                            .text_size(theme::ts_meta())
                            .font_family(theme::font_body())
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_center()
                            .bg(theme::accent())
                            .text_color(theme::accent_ink())
                            .hover(|s| s.opacity(0.88))
                            .on_click(cx.listener(|this, _, _window, cx| this.submit_form(cx)))
                            .child(submit_label),
                    )
                    .child(
                        div()
                            .id("sidebar-form-cancel")
                            .cursor_pointer()
                            .px_3()
                            .py_1p5()
                            .rounded(theme::r_pill())
                            .bg(theme::panel_2())
                            .text_size(theme::ts_meta())
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .hover(|s| s.bg(theme::panel_3()).text_color(theme::ink()))
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.form_mode = SidebarForm::None;
                                this.form_input.clear();
                                cx.notify();
                            }))
                            .child(self.bi("Batal", "Cancel")),
                    ),
            )
            .when(self.form_mode == SidebarForm::ImportYt, |el| {
                let busy = self.yt_liked_syncing;
                let mode = self.yt_liked_mode;
                el.child(
                    div()
                        .pt_1()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .id("sidebar-yt-liked-sync")
                                .cursor_pointer()
                                .w_full()
                                .py_1p5()
                                .px_2()
                                .rounded(theme::r_md())
                                .bg(theme::accent_soft())
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_center()
                                .text_color(theme::accent_text())
                                .hover(|s| s.opacity(0.88))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.mulai_sync_youtube_liked(cx);
                                }))
                                .child(if busy {
                                    self.bi(
                                        "Menyinkronkan YouTube Liked…",
                                        "Syncing YouTube Liked…",
                                    )
                                } else {
                                    self.bi("Sinkronkan YouTube Liked", "Sync YouTube Liked")
                                }),
                        )
                        .child(
                            div()
                                .id("sidebar-yt-liked-filter")
                                .cursor_pointer()
                                .w_full()
                                .px_2()
                                .py_1p5()
                                .rounded(theme::r_md())
                                .bg(if mode.aktif() {
                                    theme::accent_soft()
                                } else {
                                    theme::panel_2()
                                })
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .text_center()
                                .text_color(if mode.aktif() {
                                    theme::accent_text()
                                } else {
                                    theme::muted()
                                })
                                .hover(|s| s.bg(theme::panel_3()))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.siklus_filter_yt_liked(cx);
                                }))
                                .child(SharedString::from(format!(
                                    "Filter: {}",
                                    crate::liked_filter::label_mode_lokal(
                                        mode,
                                        self.bahasa_aktif()
                                    )
                                ))),
                        ),
                )
            })
    }

    pub(crate) fn render_sidebar(&self, _window: &Window, cx: &mut Context<Self>) -> Div {
        let collapsed = self.sidebar_collapsed;
        let width = if collapsed { 68.0 } else { self.sidebar_width };

        let nav_item = |id: &'static str,
                        ikon: &'static str,
                        label: &'static str,
                        aktif: bool,
                        badge: Option<String>,
                        target: ActiveView,
                        cx: &mut Context<Self>| {
            let aktif = aktif && !self.lyrics_open;
            if collapsed {
                div()
                    .id(id)
                    .cursor_pointer()
                    .mx_auto()
                    .relative()
                    .w(px(44.0))
                    .h(px(38.0))
                    .rounded(theme::r_md())
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(aktif, |el| el.bg(theme::panel_2()))
                    .when(!aktif, |el| el.hover(|s| s.bg(theme::panel_2())))
                    .when(aktif, |el| {
                        el.child(
                            div()
                                .absolute()
                                .left(px(0.0))
                                .top(px(8.0))
                                .bottom(px(8.0))
                                .w(px(3.0))
                                .rounded(theme::r_pill())
                                .bg(theme::accent()),
                        )
                    })
                    .tooltip(ui::tip(label, None))
                    .on_click(cx.listener(move |this, _, _w, cx| this.set_view(target, cx)))
                    .child(assets::icon(
                        ikon,
                        16.0,
                        if aktif {
                            theme::accent_text()
                        } else {
                            theme::muted()
                        },
                    ))
            } else {
                div()
                    .id(id)
                    .cursor_pointer()
                    .mx_2()
                    .relative()
                    .h(px(36.0))
                    .px_3()
                    .rounded(theme::r_md())
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2p5()
                    .when(aktif, |el| el.bg(theme::panel_2()))
                    .when(!aktif, |el| el.hover(|s| s.bg(theme::panel_2())))
                    .when(aktif, |el| {
                        el.child(
                            div()
                                .absolute()
                                .left(px(0.0))
                                .top(px(8.0))
                                .bottom(px(8.0))
                                .w(px(3.0))
                                .rounded(theme::r_pill())
                                .bg(theme::accent()),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _w, cx| this.set_view(target, cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2p5()
                            .child(assets::icon(
                                ikon,
                                15.0,
                                if aktif {
                                    theme::accent_text()
                                } else {
                                    theme::muted()
                                },
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_size(theme::ts_body())
                                    .font_family(theme::font_body())
                                    .font_weight(if aktif {
                                        gpui::FontWeight::SEMIBOLD
                                    } else {
                                        gpui::FontWeight::NORMAL
                                    })
                                    .text_color(if aktif { theme::ink() } else { theme::muted() })
                                    .child(label),
                            ),
                    )
                    .when_some(badge, |el, teks| {
                        el.child(
                            div()
                                .flex_none()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_mono())
                                .text_color(theme::dim())
                                .child(SharedString::from(teks)),
                        )
                    })
            }
        };

        let mut panel = div()
            .w(px(width))
            .flex_shrink_0()
            .min_w(px(0.0))
            .h_full()
            .rounded(theme::r_panel())
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(theme::panel());

        // Grup navigasi utama.
        let fav_badge = (!self.fav_ids.is_empty()).then(|| self.fav_ids.len().to_string());
        let off_count = self.offline_snap.tracks.len();
        let off_badge = (off_count > 0).then(|| off_count.to_string());

        panel = panel.child(
            div()
                .w_full()
                .pt_2p5()
                .pb_1p5()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(nav_item(
                    "nav-home",
                    "home",
                    self.bi("Beranda", "Home"),
                    self.view == ActiveView::Home,
                    None,
                    ActiveView::Home,
                    cx,
                ))
                .child(nav_item(
                    "nav-favorites",
                    "heart-filled",
                    self.bi("Disukai", "Liked"),
                    self.view.is_favorites(),
                    fav_badge,
                    ActiveView::Favorites,
                    cx,
                ))
                .child(nav_item(
                    "nav-history",
                    "history",
                    self.bi("Riwayat", "History"),
                    self.view == ActiveView::History,
                    None,
                    ActiveView::History,
                    cx,
                ))
                .child(nav_item(
                    "nav-offline",
                    "download",
                    self.bi("Unduhan", "Downloads"),
                    self.view == ActiveView::Offline,
                    off_badge,
                    ActiveView::Offline,
                    cx,
                ))
                .child(nav_item(
                    "nav-stats",
                    "stats",
                    self.bi("Statistik", "Statistics"),
                    self.view == ActiveView::Stats,
                    None,
                    ActiveView::Stats,
                    cx,
                ))
                .child(nav_item(
                    "nav-social",
                    "social",
                    self.bi("Sosial", "Social"),
                    matches!(self.view, ActiveView::Social | ActiveView::PublicProfile),
                    None,
                    ActiveView::Social,
                    cx,
                ))
                .child(nav_item(
                    "nav-kaset",
                    "cassette",
                    self.bi("Dek Kaset", "Tape Deck"),
                    self.view == ActiveView::Kaset,
                    None,
                    ActiveView::Kaset,
                    cx,
                ))
                .child(nav_item(
                    "nav-settings",
                    "settings",
                    self.bi("Setelan", "Settings"),
                    self.view == ActiveView::Settings,
                    None,
                    ActiveView::Settings,
                    cx,
                )),
        );

        panel = panel.child(div().px_3().py_1().child(ui::divider()));

        if !collapsed {
            // Header playlist + pill aksi ringkas (+ Baru, Impor, Mix).
            panel = panel.child(
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .px_3()
                    .pt_1p5()
                    .pb_2()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .w_full()
                            .min_w(px(0.0))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_body())
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::muted())
                                    .child(SharedString::from(format!(
                                        "{} · {}",
                                        self.bi("Playlist", "Playlists"),
                                        self.load.playlists.len()
                                    ))),
                            )
                            .child(
                                div()
                                    .relative()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id("pl-filter-btn")
                                            .w(px(26.0))
                                            .h(px(26.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded(theme::r_sm())
                                            .cursor_pointer()
                                            .when(self.pl_filter_open, |el| el.bg(theme::panel_2()))
                                            .hover(|s| s.bg(theme::panel_2()))
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation();
                                            })
                                            .on_click(cx.listener(|this, _, _w, cx| {
                                                this.pl_filter_open = !this.pl_filter_open;
                                                if !this.pl_filter_open {
                                                    this.pl_filter.clear();
                                                }
                                                cx.notify();
                                            }))
                                            .child(assets::icon(
                                                "search",
                                                14.0,
                                                if self.pl_filter_open {
                                                    theme::accent_text()
                                                } else {
                                                    theme::muted()
                                                },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .id("pl-sort-btn")
                                            .h(px(26.0))
                                            .px_2()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .gap_1()
                                            .rounded(theme::r_sm())
                                            .cursor_pointer()
                                            .hover(|s| s.bg(theme::panel_2()))
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation();
                                            })
                                            .on_click(cx.listener(|this, _, _w, cx| {
                                                this.sort_recent = !this.sort_recent;
                                                let _ = db::set_setting(
                                                    &this.state.db,
                                                    "ui.sidebar_sort_mode",
                                                    if this.sort_recent { "terbaru" } else { "az" },
                                                );
                                                this.simpan_preferensi_koleksi();
                                                cx.notify();
                                            }))
                                            .child(assets::icon(
                                                "sort",
                                                12.0,
                                                if self.sort_recent {
                                                    theme::accent_text()
                                                } else {
                                                    theme::muted()
                                                },
                                            ))
                                            .child(
                                                div()
                                                    .text_size(theme::ts_label())
                                                    .font_family(theme::font_body())
                                                    .text_color(if self.sort_recent {
                                                        theme::accent_text()
                                                    } else {
                                                        theme::muted()
                                                    })
                                                    .child(if self.sort_recent {
                                                        self.bi("Terbaru", "Recent")
                                                    } else {
                                                        "A–Z"
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("pl-plus-btn")
                                            .w(px(26.0))
                                            .h(px(26.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded(theme::r_sm())
                                            .cursor_pointer()
                                            .hover(|s| s.bg(theme::panel_2()))
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation();
                                            })
                                            .on_click(cx.listener(|this, _, _w, cx| {
                                                this.create_menu = !this.create_menu;
                                                cx.notify();
                                            }))
                                            .child(assets::icon(
                                                "plus",
                                                14.0,
                                                theme::accent_text(),
                                            )),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .child(
                                div()
                                    .id("sb-pill-baru")
                                    .cursor_pointer()
                                    .px_2p5()
                                    .h(px(26.0))
                                    .flex()
                                    .items_center()
                                    .rounded(theme::r_pill())
                                    .bg(theme::panel_2())
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_body())
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(theme::ink())
                                    .hover(|s| s.bg(theme::panel_3()))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.open_form(SidebarForm::NewPlaylist, cx);
                                    }))
                                    .child(self.bi("+ Baru", "+ New")),
                            )
                            .child(
                                div()
                                    .id("sb-pill-impor")
                                    .cursor_pointer()
                                    .px_2p5()
                                    .h(px(26.0))
                                    .flex()
                                    .items_center()
                                    .rounded(theme::r_pill())
                                    .bg(theme::panel_2())
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_body())
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(theme::muted())
                                    .hover(|s| s.bg(theme::panel_3()).text_color(theme::ink()))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.open_form(SidebarForm::ImportYt, cx);
                                    }))
                                    .child(self.bi("Impor", "Import")),
                            )
                            .child(
                                div()
                                    .id("sb-pill-mix")
                                    .cursor_pointer()
                                    .px_2p5()
                                    .h(px(26.0))
                                    .flex()
                                    .items_center()
                                    .rounded(theme::r_pill())
                                    .bg(theme::panel_2())
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_body())
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(theme::muted())
                                    .hover(|s| s.bg(theme::panel_3()).text_color(theme::ink()))
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        crate::mix_dialog::buka(this);
                                        cx.notify();
                                    }))
                                    .child("Mix"),
                            ),
                    )
                    .when(self.pl_filter_open, |el| {
                        el.child(
                            div()
                                .px_2p5()
                                .py_1p5()
                                .rounded(theme::r_md())
                                .flex()
                                .flex_row()
                                .items_center()
                                .overflow_hidden()
                                .cursor_text()
                                .bg(theme::panel_2())
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .text_size(theme::ts_meta())
                                .font_family(theme::font_body())
                                .text_color(if self.pl_filter.is_empty() {
                                    theme::muted()
                                } else {
                                    theme::ink()
                                })
                                .child(crate::bidang_teks::isi(
                                    cx.entity(),
                                    &self.pl_filter,
                                    self.pl_filter_caret,
                                    true,
                                    self.pl_filter_tampil.clone(),
                                    self.bi("Filter playlist…", "Filter playlists…"),
                                    |r| Some((&mut r.pl_filter, &mut r.pl_filter_caret)),
                                )),
                        )
                    }),
            );

            if self.form_mode != SidebarForm::None {
                panel = panel.child(self.render_sidebar_form(_window, cx));
            }

            if let Some(status) = &self.form_status {
                panel = panel.child(
                    div()
                        .px_3()
                        .pb_2()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(if self.form_ok {
                            theme::muted()
                        } else {
                            theme::danger()
                        })
                        .child(SharedString::from(status.clone())),
                );
            }

            if self.form_loading {
                panel = panel.child(
                    div()
                        .px_3()
                        .pb_2()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::accent_text())
                        .child(self.bi("Memproses…", "Processing…")),
                );
            }
        }

        match &self.load.error {
            Some(err) => panel.child(div().p_4().text_xs().text_color(theme::danger()).child(
                SharedString::from(format!(
                    "{}: {err}",
                    self.bi("Gagal membaca database", "Failed to read database")
                )),
            )),
            None => {
                if self.load.playlists.is_empty() {
                    if collapsed {
                        panel
                    } else {
                        panel.child(ui::empty_state(
                            self.bi("Belum ada playlist", "No playlists yet"),
                            self.bi(
                                "Buat playlist baru atau impor dari YouTube.",
                                "Create a new playlist or import from YouTube.",
                            ),
                        ))
                    }
                } else {
                    let selected_id = if self.view.is_playlist() && !self.lyrics_open {
                        self.selected_playlist.as_ref().map(|p| p.id)
                    } else {
                        None
                    };
                    let mut list = div()
                        .id("playlist-list")
                        .flex_1()
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .pb_2();

                    let mut daftar: Vec<PlaylistRow> = self
                        .load
                        .playlists
                        .iter()
                        .filter(|p| {
                            self.pl_filter.is_empty()
                                || p.name
                                    .to_lowercase()
                                    .contains(&self.pl_filter.to_lowercase())
                        })
                        .cloned()
                        .collect();
                    if self.sort_recent {
                        daftar.sort_by(|a, b| {
                            let la = self.last_played.get(&a.id).copied().unwrap_or(0);
                            let lb = self.last_played.get(&b.id).copied().unwrap_or(0);
                            lb.cmp(&la).then_with(|| b.id.cmp(&a.id))
                        });
                    } else {
                        daftar.sort_by_key(|a| a.name.to_lowercase());
                    }

                    for pl in &daftar {
                        let is_selected = selected_id == Some(pl.id);
                        let is_source = self.playing_source == Some(pl.id);
                        let source_playing =
                            is_source && matches!(self.audio_snap.status, PlaybackStatus::Playing);
                        let is_yt_liked = pl.source_id.as_deref() == Some("youtube:LL");
                        let pl_clone = pl.clone();
                        let pl_menu = pl.clone();
                        let pl_menu2 = pl.clone();

                        if collapsed {
                            list = list.child(
                                div()
                                    .id(SharedString::from(format!("pl-{}", pl.id)))
                                    .mx_auto()
                                    .relative()
                                    .w(px(44.0))
                                    .h(px(44.0))
                                    .rounded(theme::r_md())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .when(is_selected, |el| el.bg(theme::panel_2()))
                                    .when(!is_selected, |el| el.hover(|s| s.bg(theme::panel_2())))
                                    .when(is_selected || source_playing, |el| {
                                        el.child(
                                            div()
                                                .absolute()
                                                .left(px(0.0))
                                                .top(px(8.0))
                                                .bottom(px(8.0))
                                                .w(px(3.0))
                                                .rounded(theme::r_pill())
                                                .bg(theme::accent()),
                                        )
                                    })
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        this.select_playlist(pl_clone.clone(), cx);
                                    }))
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(
                                            move |this, ev: &gpui::MouseDownEvent, _window, cx| {
                                                let pos = (
                                                    f32::from(ev.position.x),
                                                    f32::from(ev.position.y),
                                                );
                                                this.open_playlist_menu_at(&pl_menu, pos, cx)
                                            },
                                        ),
                                    )
                                    .child(div().rounded(theme::r_sm()).overflow_hidden().child(
                                        covers::playlist_cover(
                                            36.0,
                                            pl.id,
                                            &pl.name,
                                            pl.cover_path.as_deref(),
                                            &pl.cover_ids,
                                            &pl.cover_mode,
                                            &self.covers,
                                        ),
                                    )),
                            );
                            continue;
                        }

                        list = list.child(
                            div()
                                .id(SharedString::from(format!("pl-{}", pl.id)))
                                .mx_2()
                                .relative()
                                .flex()
                                .flex_row()
                                .items_center()
                                .rounded(theme::r_md())
                                .when(is_selected, |el| el.bg(theme::panel_2()))
                                .when(!is_selected, |el| el.hover(|s| s.bg(theme::panel_2())))
                                .when(is_selected || source_playing, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .left(px(0.0))
                                            .top(px(8.0))
                                            .bottom(px(8.0))
                                            .w(px(3.0))
                                            .rounded(theme::r_pill())
                                            .bg(theme::accent()),
                                    )
                                })
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(
                                        move |this, ev: &gpui::MouseDownEvent, _window, cx| {
                                            let pos = (
                                                f32::from(ev.position.x),
                                                f32::from(ev.position.y),
                                            );
                                            this.open_playlist_menu_at(&pl_menu, pos, cx)
                                        },
                                    ),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("pl-open-{}", pl.id)))
                                        .cursor_pointer()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .pl_3()
                                        .pr_1p5()
                                        .py_1p5()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2p5()
                                        .on_click(cx.listener(move |this, _, _window, cx| {
                                            this.select_playlist(pl_clone.clone(), cx);
                                        }))
                                        .child(
                                            div()
                                                .flex_none()
                                                .rounded(theme::r_sm())
                                                .overflow_hidden()
                                                .child(covers::playlist_cover(
                                                    36.0,
                                                    pl.id,
                                                    &pl.name,
                                                    pl.cover_path.as_deref(),
                                                    &pl.cover_ids,
                                                    &pl.cover_mode,
                                                    &self.covers,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .line_clamp(1)
                                                .text_size(theme::ts_body())
                                                .font_family(theme::font_body())
                                                .font_weight(if is_selected {
                                                    gpui::FontWeight::SEMIBOLD
                                                } else {
                                                    gpui::FontWeight::NORMAL
                                                })
                                                .text_color(theme::ink())
                                                .child(SharedString::from(pl.name.clone())),
                                        )
                                        .when(is_yt_liked, |el| {
                                            el.child(
                                                div()
                                                    .flex_none()
                                                    .px_1p5()
                                                    .py(px(1.0))
                                                    .rounded(theme::r_pill())
                                                    .bg(theme::accent_soft())
                                                    .text_size(theme::ts_label())
                                                    .font_family(theme::font_body())
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(theme::accent_text())
                                                    .child("YT"),
                                            )
                                        })
                                        .when(is_source, |el| {
                                            el.child(anim::equalizer_bars(
                                                self.anim_phase,
                                                source_playing && self.animations_enabled,
                                                theme::accent(),
                                            ))
                                        })
                                        .child(
                                            div()
                                                .flex_none()
                                                .text_size(theme::ts_label())
                                                .font_family(theme::font_mono())
                                                .text_color(if is_selected || is_source {
                                                    theme::accent_text()
                                                } else {
                                                    theme::dim()
                                                })
                                                .child(SharedString::from(format!(
                                                    "{}",
                                                    pl.track_count
                                                ))),
                                        ),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("pl-menu-{}", pl.id)))
                                        .cursor_pointer()
                                        .flex_none()
                                        .w(px(24.0))
                                        .h(px(24.0))
                                        .mr_1()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(theme::r_sm())
                                        .hover(|s| s.bg(theme::panel_3()))
                                        .on_click(cx.listener(
                                            move |this, ev: &gpui::ClickEvent, _window, cx| {
                                                let pos = match ev {
                                                    gpui::ClickEvent::Mouse(m) => (
                                                        f32::from(m.down.position.x),
                                                        f32::from(m.down.position.y),
                                                    ),
                                                    gpui::ClickEvent::Keyboard(_) => (24.0, 96.0),
                                                };
                                                this.open_playlist_menu_at(&pl_menu2, pos, cx)
                                            },
                                        ))
                                        .child(assets::icon("more", 14.0, theme::muted())),
                                ),
                        );
                    }
                    panel.child(list)
                }
            }
        }
    }
}
