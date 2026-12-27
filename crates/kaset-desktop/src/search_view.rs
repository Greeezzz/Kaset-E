//! Pencarian katalog: eksekusi, saran, riwayat, dan tampilan hasil/skeleton.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use gpui::{div, prelude::*, px, Context, Div, KeyDownEvent, MouseButton, SharedString, Window};

use kaset_core::db;

use crate::model::{format_duration, ActiveView, SearchState, TrackRow};
use crate::{assets, covers, text_input, theme, ui, Root};

impl Root {
    /// Jalankan pencarian katalog di runtime tokio; hasilnya di-poll loop UI.
    pub(crate) fn run_search(&mut self, cx: &mut Context<Self>) {
        let query = self.search_query.trim().to_string();
        self.search_note = None;
        if query.is_empty() {
            self.search_state = SearchState::Idle;
            cx.notify();
            return;
        }

        // Hasil cari harus terlihat: tutup lirik, dan keluar dari halaman yang
        // tidak pernah menampilkan hasil (dek kaset, statistik, pengaturan).
        self.keluar_lirik_bersih();
        if matches!(
            self.view,
            ActiveView::Kaset
                | ActiveView::Stats
                | ActiveView::Profile
                | ActiveView::Settings
                | ActiveView::Social
                | ActiveView::PublicProfile
        ) {
            self.view = ActiveView::Home;
        }

        if let Err(e) = db::search_history::catat(&self.state.db, &query) {
            tracing::warn!(error = %e, "gagal menyimpan riwayat pencarian");
        }
        let _ = db::search_history::pangkas(&self.state.db, 200);
        self.muat_riwayat_cari();

        let gen = self.search_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.search_state = SearchState::Loading;
        self.hasil_untuk = query.clone();
        // Juga cari akun pengguna paralel agar tab "Pengguna" langsung siap.
        self.search_social_users(query.clone(), true, cx);
        cx.notify();

        let state = Arc::clone(&self.state);
        let slot = Arc::clone(&self.search_result);
        self.rt.spawn(async move {
            // Katalog live biasanya sudah siap dari startup; jaga kalau user
            // mengetik lebih cepat dari upgrade_catalog selesai.
            if !state.catalog_is_live() {
                state.upgrade_catalog().await;
            }
            let res = state
                .catalog()
                .search(&query)
                .await
                .map_err(|e| e.to_string());
            tracing::info!(query = %query, ok = res.is_ok(), "pencarian katalog selesai");
            if let Ok(mut g) = slot.lock() {
                *g = Some((gen, res));
            }
        });
    }

    /// Putar hasil pencarian: masukkan ke antrean (add_and_play) lalu mulai audio.
    pub(crate) fn play_search_track(&mut self, trk: TrackRow, cx: &mut Context<Self>) {
        let track = trk.to_track();
        self.state.with_queue(|q| q.add_and_play(track));
        self.start_playback(trk, cx);
    }

    pub(crate) fn render_search(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let focused = self.search_focus.is_focused(window);
        let placeholder = self.bi(
            "Cari lagu, artis, atau album… (Ctrl+K)",
            "Search tracks, artists, or albums… (Ctrl+K)",
        );

        let mut isi = div()
            .flex()
            .flex_row()
            .items_center()
            .flex_1()
            .min_w(px(0.0))
            .overflow_hidden();
        isi = isi.child(crate::bidang_teks::isi(
            cx.entity(),
            &self.search_query,
            self.search_caret,
            focused,
            self.search_tampil.clone(),
            placeholder,
            |r| Some((&mut r.search_query, &mut r.search_caret)),
        ));

        let input = div()
            .id("search-input")
            .track_focus(&self.search_focus)
            .flex_1()
            .min_w(px(0.0))
            .h(px(36.0))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_3p5()
            .text_size(theme::ts_body())
            .font_family(theme::font_body())
            .cursor_text()
            .rounded(theme::r_pill())
            .bg(theme::panel_2())
            .when(focused, |el| el.border_1().border_color(theme::accent()))
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.search_force_closed = false;
                    this.track_filter_open = false;
                    this.pl_filter_open = false;
                    this.search_focus.focus(window);
                    this.search_caret.koreksi(&this.search_query);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                cx.stop_propagation();
                use text_input::Aksi;
                let prev_query = this.search_query.clone();
                match text_input::kunci(
                    &mut this.search_query,
                    &mut this.search_caret,
                    &ev.keystroke,
                    160,
                ) {
                    Aksi::Berubah => {
                        if this.search_query != prev_query {
                            // Biarkan debounce 280 ms di `init.rs` memicu saran
                            // agar ketikan cepat tidak mengirim request ganda.
                            this.suggest_items.clear();
                        }
                        cx.notify();
                    }
                    Aksi::Kirim => {
                        this.run_search(cx);
                        // Lepas fokus supaya Space/panah global langsung aktif.
                        this.root_focus.focus(window);
                        cx.notify();
                    }
                    Aksi::Batal => {
                        this.search_state = SearchState::Idle;
                        this.search_note = None;
                        this.search_force_closed = true;
                        this.root_focus.focus(window);
                        cx.notify();
                    }
                    Aksi::Salin(t) => {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                    }
                    Aksi::Potong(t) => {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                        cx.notify();
                    }
                    Aksi::Tempel => {
                        if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                            text_input::sisip(
                                &mut this.search_query,
                                &mut this.search_caret,
                                t.trim(),
                                160,
                            );
                            this.suggest_items.clear();
                        }
                        cx.notify();
                    }
                    Aksi::Diam => {}
                }
            }))
            .child(assets::icon("search", 14.0, theme::dim()))
            .child(isi)
            .when(!self.search_query.is_empty(), |row| {
                row.child(
                    div()
                        .id("search-clear")
                        .flex_none()
                        .w(px(18.0))
                        .h(px(18.0))
                        .rounded(theme::r_micro())
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(theme::panel_3())
                        .cursor_pointer()
                        .text_size(theme::ts_label())
                        .text_color(theme::muted())
                        .hover(|s| s.text_color(theme::ink()))
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.search_query.clear();
                            this.search_caret = text_input::Caret::default();
                            this.search_state = SearchState::Idle;
                            this.search_note = None;
                            cx.notify();
                        }))
                        .child("×"),
                )
            });

        let bar = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(input)
            .child(
                ui::ghost("search-submit", self.bi("Cari", "Search"))
                    .h(px(36.0))
                    .px_4()
                    .py_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(theme::r_pill())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.run_search(cx);
                        this.root_focus.focus(window);
                    })),
            );

        let slot = self.search_bounds.clone();
        div()
            .w_full()
            .relative()
            .on_children_prepainted(move |b, _w, _cx| {
                if let Some(first) = b.first() {
                    slot.set(*first);
                }
            })
            .child(bar)
    }

    fn render_search_skeleton(&self) -> Div {
        let alpha = if self.pulse_tick % 2 == 0 { 0.55 } else { 0.9 };
        let mut list = div().w_full().flex().flex_col().gap_1();
        for i in 0..6 {
            list = list.child(
                div()
                    .id(SharedString::from(format!("search-skeleton-{i}")))
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_2()
                    .border_b_1()
                    .border_color(theme::line())
                    .opacity(alpha)
                    .child(
                        div()
                            .size(px(36.0))
                            .flex_none()
                            .rounded(theme::r_micro())
                            .bg(theme::panel_2()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .h(px(10.0))
                                    .w(gpui::relative(0.62))
                                    .rounded(theme::r_micro())
                                    .bg(theme::panel_2()),
                            )
                            .child(
                                div()
                                    .h(px(8.0))
                                    .w(gpui::relative(0.38))
                                    .rounded(theme::r_micro())
                                    .bg(theme::panel_2()),
                            ),
                    )
                    .child(
                        div()
                            .w(px(34.0))
                            .h(px(8.0))
                            .rounded(theme::r_micro())
                            .bg(theme::panel_2()),
                    ),
            );
        }
        list
    }

    pub(crate) fn render_search_results(&self, cx: &mut Context<Self>) -> Div {
        let mut list = div().w_full().flex().flex_col().gap_1();

        let tab_bar = div()
            .px_3()
            .pb_2()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                ui::pill(
                    "search-tab-tracks",
                    self.bi("Lagu", "Tracks"),
                    self.social.global_search_tab == crate::social_state::SearchResultTab::Tracks,
                )
                .on_click(cx.listener(|this, _, _w, cx| {
                    this.social.global_search_tab = crate::social_state::SearchResultTab::Tracks;
                    cx.notify();
                })),
            )
            .child(
                ui::pill(
                    "search-tab-users",
                    SharedString::from(format!(
                        "{} ({})",
                        self.bi("Pengguna", "Users"),
                        self.social.global_user_results.len()
                    )),
                    self.social.global_search_tab == crate::social_state::SearchResultTab::Users,
                )
                .on_click(cx.listener(|this, _, _w, cx| {
                    this.social.global_search_tab = crate::social_state::SearchResultTab::Users;
                    if !this.hasil_untuk.is_empty()
                        && this.social.global_user_query != this.hasil_untuk
                    {
                        let q = this.hasil_untuk.clone();
                        this.search_social_users(q, true, cx);
                    }
                    cx.notify();
                })),
            );

        if self.social.global_search_tab == crate::social_state::SearchResultTab::Users
            && !matches!(self.search_state, SearchState::Idle)
        {
            list = list.child(tab_bar);
            if self.social.global_user_loading {
                return list.child(
                    div()
                        .px_3()
                        .py_4()
                        .text_size(theme::ts_meta())
                        .text_color(theme::muted())
                        .child(self.bi("Mencari pengguna…", "Searching users…")),
                );
            }
            if self.social.global_user_results.is_empty() {
                return list.child(ui::empty_state(
                    self.bi("Pengguna tidak ditemukan", "No users found"),
                    self.bi(
                        "Coba cari dengan @handle atau nama tampilan lain.",
                        "Try searching with a different @handle or display name.",
                    ),
                ));
            }
            let mut users_col = div().px_3().flex().flex_col().gap_2();
            for (idx, u) in self.social.global_user_results.iter().enumerate() {
                users_col = users_col.child(crate::social_view::render_user_row_card(
                    "global-user",
                    idx,
                    u,
                    self,
                    cx,
                ));
            }
            return list.child(users_col);
        }

        match &self.search_state {
            SearchState::Idle => {
                return list.child(div().text_xs().text_color(theme::muted()).child(self.bi(
                    "Ketik judul/artis lalu tekan Enter untuk mencari.",
                    "Type a title or artist and press Enter to search.",
                )));
            }
            SearchState::Loading => {
                return list.child(tab_bar).child(self.render_search_skeleton());
            }
            SearchState::Error(err) => {
                return list.child(tab_bar).child(
                    div()
                        .text_sm()
                        .text_color(theme::danger())
                        .child(SharedString::from(format!(
                            "{}: {err}",
                            self.bi("Pencarian gagal", "Search failed")
                        ))),
                );
            }
            SearchState::Ready(items) if items.is_empty() => {
                return list.child(tab_bar).child(ui::empty_state(
                    self.bi("Tidak ada hasil", "No results found"),
                    self.bi("Coba kata kunci lain.", "Try a different keyword."),
                ));
            }
            SearchState::Ready(items) => {
                list = list.child(tab_bar).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .px_3()
                        .pt_1()
                        .pb_2()
                        .mb_1()
                        .border_b_1()
                        .border_color(theme::line())
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_body())
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme::accent_text())
                                .child(self.bi("Hasil pencarian", "Search results")),
                        )
                        .child(
                            div()
                                .text_size(theme::ts_title())
                                .font_family(theme::font_display())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::ink())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .child(SharedString::from(format!(
                                    "“{}” · {} {}",
                                    self.hasil_untuk,
                                    items.len(),
                                    self.bi("lagu", "tracks")
                                ))),
                        ),
                );
                for (idx, trk) in items.iter().enumerate() {
                    let play_row = trk.clone();
                    let pick_row = trk.clone();
                    let menu_row = trk.clone();
                    let fav_row = trk.clone();
                    let artis_row = trk.artist.clone();
                    let is_fav = self.fav_ids.contains(&trk.video_id);
                    let is_resolving =
                        self.resolving_track_id.as_deref() == Some(trk.video_id.as_str());

                    list = list.child(
                        div()
                            .id(SharedString::from(format!("res-{idx}-{}", trk.video_id)))
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .mx_1()
                            .px_2()
                            .py_1()
                            .rounded(theme::r_micro())
                            .hover(|s| s.bg(theme::panel_2()))
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener({
                                    let menu_row = trk.clone();
                                    move |this, ev: &gpui::MouseDownEvent, _window, cx| {
                                        let pos =
                                            (f32::from(ev.position.x), f32::from(ev.position.y));
                                        this.open_track_menu_at(&menu_row, None, pos, cx);
                                    }
                                }),
                            )
                            .child(covers::art(36.0, &trk.video_id, &trk.title, &self.covers))
                            .child(
                                div()
                                    .id(SharedString::from(format!(
                                        "res-body-{idx}-{}",
                                        trk.video_id
                                    )))
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .overflow_hidden()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        this.play_search_track(play_row.clone(), cx);
                                    }))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_family(theme::font_body())
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .line_clamp(1)
                                            .text_color(if is_resolving {
                                                theme::accent_text()
                                            } else {
                                                theme::ink()
                                            })
                                            .child(SharedString::from(trk.title.clone())),
                                    )
                                    .child(
                                        // Nama artis = tautan ke halaman artis; baris induk
                                        // (`res-body`) juga clickable untuk memutar lagu.
                                        div().flex().flex_row().child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "res-artis-{idx}-{}",
                                                    trk.video_id
                                                )))
                                                .cursor_pointer()
                                                .text_xs()
                                                .font_family(theme::font_body())
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .line_clamp(1)
                                                .text_color(theme::muted())
                                                .hover(|s| s.text_color(theme::accent_text()))
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation()
                                                })
                                                .on_click(cx.listener(
                                                    move |this, _, _window, cx| {
                                                        cx.stop_propagation();
                                                        if this.klik_diblokir() {
                                                            return;
                                                        }
                                                        this.buka_artis(&artis_row, cx);
                                                    },
                                                ))
                                                .child(SharedString::from(trk.artist.clone())),
                                        ),
                                    ),
                            )
                            .child(
                                div()
                                    .w(px(56.0))
                                    .text_right()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .text_color(theme::muted())
                                    .child(SharedString::from(format_duration(trk.duration_ms))),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!(
                                        "res-fav-{idx}-{}",
                                        trk.video_id
                                    )))
                                    .cursor_pointer()
                                    .flex_none()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(theme::r_micro())
                                    .hover(|s| s.bg(theme::panel_2()))
                                    .on_click(cx.listener(move |this, _, _window, cx| {
                                        this.toggle_favorite(&fav_row, cx)
                                    }))
                                    .child(assets::icon(
                                        if is_fav { "heart-filled" } else { "heart" },
                                        15.0,
                                        if is_fav {
                                            theme::heart()
                                        } else {
                                            theme::muted()
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("add-{idx}-{}", trk.video_id)))
                                    .cursor_pointer()
                                    .px_2()
                                    .py_1()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .border_1()
                                    .border_color(theme::line())
                                    .text_color(theme::ink())
                                    .hover(|s| {
                                        s.bg(theme::accent()).text_color(theme::accent_ink())
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_picker(pick_row.clone(), window, cx)
                                    }))
                                    .child("+ Playlist"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!(
                                        "res-more-{idx}-{}",
                                        trk.video_id
                                    )))
                                    .cursor_pointer()
                                    .flex_none()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(theme::r_micro())
                                    .hover(|s| s.bg(theme::panel_2()))
                                    .on_click(cx.listener(
                                        move |this, ev: &gpui::ClickEvent, _window, cx| {
                                            let pos = match ev {
                                                gpui::ClickEvent::Mouse(m) => (
                                                    f32::from(m.down.position.x),
                                                    f32::from(m.down.position.y),
                                                ),
                                                gpui::ClickEvent::Keyboard(_) => (24.0, 96.0),
                                            };
                                            this.open_track_menu_at(&menu_row, None, pos, cx)
                                        },
                                    ))
                                    .child(assets::icon("more", 15.0, theme::muted())),
                            ),
                    );
                }
            }
        }

        list
    }

    pub(crate) fn muat_riwayat_cari(&mut self) {
        match db::search_history::daftar(&self.state.db, 8) {
            Ok(items) => self.search_hist = items.into_iter().map(|i| i.query).collect(),
            Err(e) => tracing::warn!(error = %e, "gagal membaca riwayat pencarian"),
        }
    }

    /// Ambil saran katalog di background untuk query saat ini (debounce sudah
    /// dilakukan pemanggil lewat `suggest_due`).
    pub(crate) fn mulai_saran_cari(&mut self) {
        let query = self.search_query.trim().to_string();
        if query.is_empty() {
            return;
        }
        let gen = self.suggest_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let state = Arc::clone(&self.state);
        let slot = Arc::clone(&self.suggest_slot);
        self.rt.spawn(async move {
            if !state.catalog_is_live() {
                state.upgrade_catalog().await;
            }
            let res = state
                .catalog()
                .suggestions(&query)
                .await
                .map_err(|e| e.to_string());
            if let Ok(mut g) = slot.lock() {
                *g = Some((gen, res));
            }
        });
    }
}

/// Hitung rentang jendela slice `(lo, hi)` yang selalu valid (`lo <= hi <= len`)
/// saat daftar hasil berubah ukuran drastis atau jendela terbalik.
pub(crate) fn rentang_jendela_aman(
    window: (usize, usize),
    pad: usize,
    len: usize,
) -> (usize, usize) {
    let lo = window.0.min(len);
    let hi = window.1.saturating_add(pad).min(len).max(lo);
    (lo, hi)
}

#[cfg(test)]
mod tests {
    use super::rentang_jendela_aman;

    #[test]
    fn rentang_jendela_aman_saat_hasil_menyusut_drastis_atau_kosong() {
        // Daftar menyusut dari 100 ke 3 saat scroll masih di 50..80.
        assert_eq!(rentang_jendela_aman((50, 80), 8, 3), (3, 3));
        // Daftar menjadi kosong sama sekali.
        assert_eq!(rentang_jendela_aman((10, 40), 8, 0), (0, 0));
        // Jendela terbalik (lo > hi) tidak boleh membuat slice panic.
        assert_eq!(rentang_jendela_aman((40, 5), 8, 100), (40, 40));
        // Normal dengan overflow padding usize::MAX.
        assert_eq!(rentang_jendela_aman((2, usize::MAX), 8, 25), (2, 25));
    }
}
