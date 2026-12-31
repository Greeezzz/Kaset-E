//! Halaman **Sosial** (`ActiveView::Social`) dan **Profil Publik Pengguna Lain**
//! (`ActiveView::PublicProfile`) dengan bahasa desain Clean Modern Kaset.
//!
//! Aturan wajib:
//! - 0 `.text_ellipsis(` (gunakan `.overflow_hidden().whitespace_nowrap()` atau wrap).
//! - 0 query SQLite / network di dalam `render()`.
//! - 100% ID & EN lewat `Root::bi` / `ui::bi`.

use gpui::{
    div, img, prelude::*, px, Context, Div, KeyDownEvent, MouseButton, ObjectFit, SharedString,
    Stateful, Window,
};

use kaset_core::social::{self, PinnedPlaylistSummary, PublicProfile, SocialPost};

use crate::model::{format_duration, ActiveView};
use crate::social_state::{FeedTab, ProfileTab};
use crate::{assets, bidang_teks, covers, seasonal_ui, text_input, theme, ui, Root};

/// Format waktu relatif dari timestamp ISO-8601 Supabase (`created_at`).
pub(crate) fn format_waktu_relatif(iso: &str, bahasa: kaset_core::i18n::Bahasa) -> String {
    let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(iso) else {
        return iso.chars().take(10).collect();
    };
    let diff = chrono::Utc::now().signed_duration_since(parsed.with_timezone(&chrono::Utc));
    let secs = diff.num_seconds().max(0);
    if secs < 60 {
        ui::bi(bahasa, "Baru saja", "Just now").to_string()
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else if secs < 86_400 {
        let h = secs / 3600;
        match bahasa {
            kaset_core::i18n::Bahasa::Id => format!("{h}j"),
            kaset_core::i18n::Bahasa::En => format!("{h}h"),
        }
    } else if secs < 86_400 * 30 {
        let d = secs / 86_400;
        match bahasa {
            kaset_core::i18n::Bahasa::Id => format!("{d}h lalu"),
            kaset_core::i18n::Bahasa::En => format!("{d}d ago"),
        }
    } else {
        parsed.format("%d %b %Y").to_string()
    }
}

/// Kartu ringkas pengguna (dipakai di hasil pencarian Sosial, tab Pengguna Cari, dan modal Follow).
pub(crate) fn render_user_row_card(
    id_prefix: &str,
    idx: usize,
    user: &PublicProfile,
    root: &Root,
    cx: &mut Context<Root>,
) -> Stateful<Div> {
    let uid = user.user_id.clone();
    let initials = seasonal_ui::inisial(&user.display_name);
    let anim = seasonal_ui::border_anim(root);
    let border = (user.equipped_border != "default" && !user.equipped_border.trim().is_empty())
        .then_some(user.equipped_border.as_str());
    let avatar_path = root.resolve_social_avatar(&user.user_id, user.avatar_url.as_deref());
    let hours_label = match root.bahasa_aktif() {
        kaset_core::i18n::Bahasa::Id => format!("{}j", user.listening_hours.max(0)),
        kaset_core::i18n::Bahasa::En => format!("{}h", user.listening_hours.max(0)),
    };

    div()
        .id(SharedString::from(format!("{id_prefix}-{idx}")))
        .cursor_pointer()
        .w_full()
        .p_3()
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
        .hover(|s| s.bg(theme::panel_3()))
        .on_click(cx.listener(move |this, _, _w, cx| {
            this.close_overlay(cx);
            this.open_public_profile_by_id(uid.clone(), cx);
        }))
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(seasonal_ui::avatar_with_border(
            &initials,
            avatar_path,
            border,
            46.0,
            anim,
            false,
        ))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(
                            div()
                                .text_size(theme::ts_body())
                                .font_family(theme::font_display())
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme::ink())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(SharedString::from(user.display_name.clone())),
                        )
                        .when(user.is_dev, |el| {
                            el.child(ui::badge(
                                SharedString::from(format!("{id_prefix}-dev-{idx}")),
                                "DEV",
                            ))
                        })
                        .when_some(user.equipped_title.clone(), |el, t| {
                            el.child(
                                div()
                                    .px_2()
                                    .py(px(1.0))
                                    .rounded(theme::r_pill())
                                    .bg(theme::panel_3())
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_body())
                                    .text_color(theme::muted())
                                    .child(SharedString::from(t)),
                            )
                        }),
                )
                .child(
                    div()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .text_color(theme::accent_text())
                        .child(SharedString::from(format!("@{}", user.handle))),
                )
                .when(!user.bio.trim().is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(theme::ts_meta())
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(SharedString::from(user.bio.clone())),
                    )
                }),
        )
        .child(
            div()
                .flex_none()
                .text_size(theme::ts_label())
                .font_family(theme::font_mono())
                .text_color(theme::dim())
                .child(SharedString::from(hours_label)),
        )
}

/// Kartu postingan Clean Modern — dipakai ulang di Feed Sosial, Profil Pribadi, & Profil Publik.
pub(crate) fn render_post_card(
    id_prefix: &str,
    idx: usize,
    post: &SocialPost,
    root: &Root,
    cx: &mut Context<Root>,
) -> Stateful<Div> {
    let bahasa = root.bahasa_aktif();
    let is_mine = root
        .auth
        .session
        .as_ref()
        .is_some_and(|s| s.user_id == post.user_id);

    let (author_name, author_handle, author_avatar, author_border, author_dev) = match &post.author
    {
        Some(a) => (
            a.display_name.clone(),
            format!("@{}", a.handle),
            a.avatar_url.clone(),
            (a.equipped_border != "default" && !a.equipped_border.trim().is_empty())
                .then_some(a.equipped_border.as_str()),
            a.is_dev,
        ),
        None => (
            "Kaset Listener".to_string(),
            "@listener".to_string(),
            None,
            None,
            false,
        ),
    };
    let initials = seasonal_ui::inisial(&author_name);
    let author_avatar_path = root.resolve_social_avatar(&post.user_id, author_avatar.as_deref());
    let anim = seasonal_ui::border_anim(root);
    let author_uid = post.user_id.clone();
    let post_id_like = post.id.clone();
    let post_id_del = post.id.clone();
    let liked = post.liked_by_me;
    let time_label = format_waktu_relatif(&post.created_at, bahasa);

    let mut card = div()
        .id(SharedString::from(format!("{id_prefix}-post-{idx}")))
        .w_full()
        .p_4()
        .rounded(theme::r_panel())
        .bg(theme::panel_2())
        .flex()
        .flex_col()
        .gap_3();

    // Header: avatar + nama + @handle + waktu + tombol hapus (bila milik sendiri)
    card = card.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .id(SharedString::from(format!("{id_prefix}-author-{idx}")))
                    .cursor_pointer()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2p5()
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.open_public_profile_by_id(author_uid.clone(), cx);
                    }))
                    .child(seasonal_ui::avatar_with_border(
                        &initials,
                        author_avatar_path,
                        author_border,
                        38.0,
                        anim,
                        false,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .text_size(theme::ts_body())
                                            .font_family(theme::font_display())
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(theme::ink())
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .child(SharedString::from(author_name)),
                                    )
                                    .when(author_dev, |el| {
                                        el.child(ui::badge(
                                            SharedString::from(format!("{id_prefix}-pdev-{idx}")),
                                            "DEV",
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_1p5()
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_body())
                                    .text_color(theme::muted())
                                    .child(SharedString::from(author_handle))
                                    .child("·")
                                    .child(SharedString::from(time_label)),
                            ),
                    ),
            )
            .when(is_mine, |el| {
                el.child(
                    div()
                        .id(SharedString::from(format!("{id_prefix}-del-{idx}")))
                        .cursor_pointer()
                        .px_2p5()
                        .py_1()
                        .rounded(theme::r_pill())
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::dim())
                        .hover(|s| s.bg(theme::panel_3()).text_color(theme::danger()))
                        .on_click(cx.listener(move |this, _, _w, cx| {
                            this.delete_social_post(post_id_del.clone(), cx);
                        }))
                        .child(root.bi("Hapus", "Delete")),
                )
            }),
    );

    // Body teks postingan (wrap aman, tanpa .text_ellipsis()).
    card = card.child(
        div()
            .w_full()
            .min_w(px(0.0))
            .text_size(theme::ts_body())
            .line_height(px(21.0))
            .font_family(theme::font_body())
            .text_color(theme::ink())
            .child(SharedString::from(post.body.clone())),
    );

    // Blok kutipan lirik opsional
    if let Some(quote) = post
        .quote_text
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        card = card.child(
            div()
                .w_full()
                .px_3()
                .py_2()
                .rounded(theme::r_md())
                .bg(theme::panel())
                .border_l_2()
                .border_color(theme::accent())
                .text_size(theme::ts_meta())
                .line_height(px(19.0))
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(SharedString::from(format!("“{quote}”"))),
        );
    }

    // Kartu lampiran lagu — klik langsung memutar di Kaset!
    if let (Some(vid), Some(title)) = (post.video_id.as_deref(), post.track_title.as_deref()) {
        let vid_play = vid.to_string();
        let title_play = title.to_string();
        let artist_play = post
            .track_artist
            .clone()
            .unwrap_or_else(|| "YouTube Music".to_string());

        card = card.child(
            div()
                .id(SharedString::from(format!("{id_prefix}-trk-{idx}")))
                .cursor_pointer()
                .w_full()
                .p_2p5()
                .rounded(theme::r_lg())
                .bg(theme::panel())
                .hover(|s| s.bg(theme::panel_3()))
                .on_click(cx.listener(move |this, _, _w, cx| {
                    this.play_social_track(
                        vid_play.clone(),
                        title_play.clone(),
                        artist_play.clone(),
                        None,
                        cx,
                    );
                }))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .size(px(44.0))
                        .flex_none()
                        .rounded(theme::r_md())
                        .overflow_hidden()
                        .bg(theme::panel_3())
                        .child(covers::art(44.0, vid, title, &root.covers)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(theme::ts_body())
                                .font_family(theme::font_display())
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme::ink())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(SharedString::from(title.to_string())),
                        )
                        .child(
                            div()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(SharedString::from(
                                    post.track_artist.clone().unwrap_or_default(),
                                )),
                        ),
                )
                .child(
                    div()
                        .size(px(32.0))
                        .flex_none()
                        .rounded_full()
                        .bg(theme::accent())
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(assets::icon("play", 13.0, theme::accent_ink())),
                ),
        );
    }

    // Footer: tombol Suka + jumlah suka
    card = card.child(
        div().flex().flex_row().items_center().gap_3().child(
            div()
                .id(SharedString::from(format!("{id_prefix}-like-{idx}")))
                .cursor_pointer()
                .px_3()
                .py_1()
                .rounded(theme::r_pill())
                .bg(if liked {
                    theme::accent_soft()
                } else {
                    theme::panel()
                })
                .hover(|s| s.bg(theme::panel_3()))
                .on_click(cx.listener(move |this, _, _w, cx| {
                    this.toggle_post_like_ui(post_id_like.clone(), liked, cx);
                }))
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(assets::icon(
                    if liked { "heart-filled" } else { "heart" },
                    14.0,
                    if liked {
                        theme::accent_text()
                    } else {
                        theme::muted()
                    },
                ))
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(if liked {
                            theme::accent_text()
                        } else {
                            theme::muted()
                        })
                        .child(SharedString::from(post.like_count.to_string())),
                ),
        ),
    );

    card
}

/// Halaman utama **Sosial** (`ActiveView::Social`).
pub fn render_social_page(root: &Root, window: &Window, cx: &mut Context<Root>) -> Stateful<Div> {
    let signed_in = root.auth.masuk();
    let search_focused = root.social.search_focus.is_focused(window);
    let comp_focused = root.social.composer_focus.is_focused(window);
    let quote_focused = root.social.composer_quote_focus.is_focused(window);

    let mut page = div()
        .id("social-page-scroll")
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_4()
        .pb_8();

    // Header judul halaman Sosial
    page = page.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(theme::ts_head())
                            .font_family(theme::font_display())
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme::ink())
                            .child(root.bi("Sosial", "Social")),
                    )
                    .child(
                        div()
                            .text_size(theme::ts_meta())
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .child(root.bi(
                                "Temukan pendengar lain, bagikan lagu favorit, dan jelajahi profil.",
                                "Discover listeners, share favorite tracks, and explore profiles.",
                            )),
                    ),
            )
            .when(signed_in, |el| {
                el.child(
                    ui::ghost("social-open-qr", root.bi("Kartu QR Saya", "My QR Card"))
                        .on_click(cx.listener(|this, _, _w, cx| this.open_my_qr_dialog(cx))),
                )
            }),
    );

    // Banner tenang bila belum login Google
    if !signed_in {
        page = page.child(
            div()
                .w_full()
                .p_4()
                .rounded(theme::r_panel())
                .bg(theme::panel_2())
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(220.0))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(theme::ts_body())
                                .font_family(theme::font_display())
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme::ink())
                                .child(root.bi(
                                    "Masuk untuk ikut bergabung di Kaset Sosial",
                                    "Sign in to join Kaset Social",
                                )),
                        )
                        .child(
                            div()
                                .text_size(theme::ts_meta())
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .child(root.bi(
                                    "Masuk dengan Google untuk membuat postingan, mengikuti teman, dan memiliki Kartu QR profilmu sendiri.",
                                    "Sign in with Google to post notes, follow friends, and share your own Profile QR Card.",
                                )),
                        ),
                )
                .child(
                    ui::primary(
                        "social-signin-btn",
                        root.bi("Masuk dengan Google", "Sign in with Google"),
                    )
                    .on_click(cx.listener(|this, _, _w, cx| {
                        this.mulai_login_google(cx);
                    })),
                ),
        );
    }

    // Bar Cari pengguna (@handle, nama, atau tempel tautan profil https://.../u/... / kaset://u/...)
    let parsed_direct = social::parse_profile_target(&root.social.search_input);
    let lower_search = root.social.search_input.trim().to_ascii_lowercase();
    let is_link_input = lower_search.starts_with("kaset://") || lower_search.contains("/u/");

    let search_bar = div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            div()
                .id("social-search-input")
                .track_focus(&root.social.search_focus)
                .flex_1()
                .min_w(px(0.0))
                .h(px(38.0))
                .px_3p5()
                .rounded(theme::r_pill())
                .bg(theme::panel_2())
                .when(search_focused, |el| {
                    el.border_1().border_color(theme::accent())
                })
                .cursor_text()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .text_size(theme::ts_body())
                .font_family(theme::font_body())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.social.search_focus.focus(window);
                        this.social.search_caret.koreksi(&this.social.search_input);
                        cx.notify();
                    }),
                )
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _w, cx| {
                    cx.stop_propagation();
                    use text_input::Aksi;
                    match text_input::kunci(
                        &mut this.social.search_input,
                        &mut this.social.search_caret,
                        &ev.keystroke,
                        80,
                    ) {
                        Aksi::Kirim => {
                            let q = this.social.search_input.clone();
                            this.search_social_users(q, false, cx);
                        }
                        Aksi::Salin(t) | Aksi::Potong(t) => {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                            cx.notify();
                        }
                        Aksi::Tempel => {
                            if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                                text_input::sisip(
                                    &mut this.social.search_input,
                                    &mut this.social.search_caret,
                                    t.trim(),
                                    80,
                                );
                            }
                            cx.notify();
                        }
                        _ => cx.notify(),
                    }
                }))
                .child(assets::icon("search", 14.0, theme::muted()))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .child(bidang_teks::isi(
                        cx.entity(),
                        &root.social.search_input,
                        root.social.search_caret,
                        search_focused,
                        root.social.search_tampil.clone(),
                        root.bi(
                            "Cari @handle, nama, atau tempel tautan kaset.cheloarchive.my.id/u/…",
                            "Search @handle, name, or paste kaset.cheloarchive.my.id/u/…",
                        ),
                        |r| Some((&mut r.social.search_input, &mut r.social.search_caret)),
                    )),
                ),
        )
        .when_some(
            (is_link_input && parsed_direct.is_some())
                .then(|| parsed_direct.clone())
                .flatten(),
            |el, h| {
                el.child(
                    ui::primary(
                        "social-jump-handle",
                        SharedString::from(format!("{} @{h}", root.bi("Buka", "Open"))),
                    )
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.open_public_profile_by_handle(h.clone(), cx);
                    })),
                )
            },
        )
        .child(
            ui::ghost(
                "social-search-go",
                if root.social.search_loading {
                    root.bi("Mencari…", "Searching…")
                } else {
                    root.bi("Cari", "Search")
                },
            )
            .on_click(cx.listener(|this, _, _w, cx| {
                let q = this.social.search_input.clone();
                this.search_social_users(q, false, cx);
            })),
        );

    page = page.child(search_bar);

    // Hasil pencarian pengguna inline
    if root.social.search_done || !root.social.search_results.is_empty() {
        let mut results_box = div().w_full().flex().flex_col().gap_2().child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::muted())
                        .child(root.bi("Hasil pengguna", "Matching users")),
                )
                .child(
                    div()
                        .id("social-search-clear")
                        .cursor_pointer()
                        .text_size(theme::ts_label())
                        .text_color(theme::dim())
                        .hover(|s| s.text_color(theme::ink()))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.social.search_input.clear();
                            this.social.search_results.clear();
                            this.social.search_done = false;
                            cx.notify();
                        }))
                        .child(root.bi("Tutup", "Clear")),
                ),
        );
        if root.social.search_results.is_empty() {
            results_box = results_box.child(
                div()
                    .p_3()
                    .rounded(theme::r_lg())
                    .bg(theme::panel_2())
                    .text_size(theme::ts_meta())
                    .text_color(theme::muted())
                    .child(root.bi("Tidak ada pengguna yang cocok.", "No matching users found.")),
            );
        } else {
            for (idx, u) in root.social.search_results.iter().enumerate() {
                results_box =
                    results_box.child(render_user_row_card("social-user-res", idx, u, root, cx));
            }
        }
        page = page.child(results_box);
    }

    // Composer Postingan Ringkas (hanya saat login)
    if signed_in {
        let char_count = root.social.composer_input.chars().count();
        let over_limit = char_count > social::MAX_POST_LEN;
        let composer = div()
            .w_full()
            .p_4()
            .rounded(theme::r_panel())
            .bg(theme::panel_2())
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .id("social-composer-input")
                    .track_focus(&root.social.composer_focus)
                    .w_full()
                    .min_h(px(58.0))
                    .p_3()
                    .rounded(theme::r_lg())
                    .bg(theme::panel())
                    .when(comp_focused, |el| {
                        el.border_1().border_color(theme::accent())
                    })
                    .cursor_text()
                    .text_size(theme::ts_body())
                    .font_family(theme::font_body())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.social.composer_focus.focus(window);
                            this.social
                                .composer_caret
                                .koreksi(&this.social.composer_input);
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _w, cx| {
                        cx.stop_propagation();
                        use text_input::Aksi;
                        match text_input::kunci(
                            &mut this.social.composer_input,
                            &mut this.social.composer_caret,
                            &ev.keystroke,
                            social::MAX_POST_LEN,
                        ) {
                            Aksi::Kirim => this.submit_social_post(cx),
                            Aksi::Salin(t) | Aksi::Potong(t) => {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                                cx.notify();
                            }
                            Aksi::Tempel => {
                                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                                    text_input::sisip(
                                        &mut this.social.composer_input,
                                        &mut this.social.composer_caret,
                                        t.trim(),
                                        social::MAX_POST_LEN,
                                    );
                                }
                                cx.notify();
                            }
                            _ => cx.notify(),
                        }
                    }))
                    .child(bidang_teks::isi(
                        cx.entity(),
                        &root.social.composer_input,
                        root.social.composer_caret,
                        comp_focused,
                        root.social.composer_tampil.clone(),
                        root.bi(
                            "Lagi dengerin apa hari ini? Bagikan catatan singkat…",
                            "What are you listening to today? Share a short note…",
                        ),
                        |r| Some((&mut r.social.composer_input, &mut r.social.composer_caret)),
                    )),
            )
            // Input kutipan lirik opsional
            .when(root.social.composer_quote_open, |el| {
                el.child(
                    div()
                        .id("social-composer-quote")
                        .track_focus(&root.social.composer_quote_focus)
                        .w_full()
                        .px_3()
                        .py_2()
                        .rounded(theme::r_md())
                        .bg(theme::panel())
                        .border_l_2()
                        .border_color(if quote_focused {
                            theme::accent()
                        } else {
                            theme::line_strong()
                        })
                        .cursor_text()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.social.composer_quote_focus.focus(window);
                                this.social
                                    .composer_quote_caret
                                    .koreksi(&this.social.composer_quote);
                                cx.notify();
                            }),
                        )
                        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _w, cx| {
                            cx.stop_propagation();
                            use text_input::Aksi;
                            match text_input::kunci(
                                &mut this.social.composer_quote,
                                &mut this.social.composer_quote_caret,
                                &ev.keystroke,
                                social::MAX_QUOTE_LEN,
                            ) {
                                Aksi::Salin(t) | Aksi::Potong(t) => {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                                    cx.notify();
                                }
                                Aksi::Tempel => {
                                    if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text())
                                    {
                                        text_input::sisip(
                                            &mut this.social.composer_quote,
                                            &mut this.social.composer_quote_caret,
                                            t.trim(),
                                            social::MAX_QUOTE_LEN,
                                        );
                                    }
                                    cx.notify();
                                }
                                _ => cx.notify(),
                            }
                        }))
                        .child(bidang_teks::isi(
                            cx.entity(),
                            &root.social.composer_quote,
                            root.social.composer_quote_caret,
                            quote_focused,
                            root.social.composer_quote_tampil.clone(),
                            root.bi(
                                "Tempel kutipan lirik (opsional, maks 240 karakter)…",
                                "Add a lyric quote (optional, max 240 chars)…",
                            ),
                            |r| {
                                Some((
                                    &mut r.social.composer_quote,
                                    &mut r.social.composer_quote_caret,
                                ))
                            },
                        )),
                )
            })
            // Chip lagu terlampir (pakai `covers::art` dari CoverCache lokal GPUI)
            .when_some(root.social.composer_attach.clone(), |el, att| {
                el.child(
                    div()
                        .w_full()
                        .p_2()
                        .rounded(theme::r_md())
                        .bg(theme::panel())
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2p5()
                        .child(
                            div()
                                .size(px(36.0))
                                .flex_none()
                                .rounded(theme::r_micro())
                                .overflow_hidden()
                                .bg(theme::panel_3())
                                .child(covers::art(36.0, &att.video_id, &att.title, &root.covers)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(theme::ts_meta())
                                        .font_family(theme::font_display())
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(theme::ink())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .child(SharedString::from(att.title)),
                                )
                                .child(
                                    div()
                                        .text_size(theme::ts_label())
                                        .text_color(theme::muted())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .child(SharedString::from(att.artist)),
                                ),
                        )
                        .child(
                            div()
                                .id("composer-remove-attach")
                                .cursor_pointer()
                                .px_2()
                                .py_1()
                                .rounded(theme::r_pill())
                                .text_size(theme::ts_label())
                                .text_color(theme::muted())
                                .hover(|s| s.bg(theme::panel_3()).text_color(theme::ink()))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.social.composer_attach = None;
                                    cx.notify();
                                }))
                                .child("×"),
                        ),
                )
            })
            // Bar tombol composer
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::ghost(
                                    "composer-attach-track",
                                    root.bi("Lampirkan lagu saat ini", "Attach current track"),
                                )
                                .on_click(cx.listener(
                                    |this, _, _w, cx| {
                                        this.attach_current_track_to_composer(cx);
                                    },
                                )),
                            )
                            .child(
                                ui::toggle(
                                    "composer-toggle-quote",
                                    root.bi("+ Kutipan", "+ Quote"),
                                    root.social.composer_quote_open,
                                )
                                .on_click(cx.listener(
                                    |this, _, _w, cx| {
                                        this.social.composer_quote_open =
                                            !this.social.composer_quote_open;
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2p5()
                            .child(
                                div()
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_mono())
                                    .text_color(if over_limit {
                                        theme::danger()
                                    } else {
                                        theme::dim()
                                    })
                                    .child(SharedString::from(format!(
                                        "{char_count}/{}",
                                        social::MAX_POST_LEN
                                    ))),
                            )
                            .child(
                                ui::primary(
                                    "composer-submit",
                                    if root.social.composer_busy {
                                        root.bi("Mengirim…", "Posting…")
                                    } else {
                                        root.bi("Posting", "Post")
                                    },
                                )
                                .on_click(cx.listener(
                                    |this, _, _w, cx| {
                                        this.submit_social_post(cx);
                                    },
                                )),
                            ),
                    ),
            );
        page = page.child(composer);
    }

    // Tab Feed: Mengikuti | Jelajah + Segarkan
    let feed_header = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    ui::pill(
                        "social-tab-following",
                        root.bi("Mengikuti", "Following"),
                        root.social.feed_tab == FeedTab::Following,
                    )
                    .on_click(cx.listener(|this, _, _w, cx| {
                        this.load_social_feed(FeedTab::Following, cx);
                    })),
                )
                .child(
                    ui::pill(
                        "social-tab-explore",
                        root.bi("Jelajah", "Explore"),
                        root.social.feed_tab == FeedTab::Explore,
                    )
                    .on_click(cx.listener(|this, _, _w, cx| {
                        this.load_social_feed(FeedTab::Explore, cx);
                    })),
                ),
        )
        .child(
            ui::ghost(
                "social-feed-refresh",
                if root.social.feed_loading {
                    root.bi("Memuat…", "Loading…")
                } else {
                    root.bi("Segarkan", "Refresh")
                },
            )
            .on_click(cx.listener(|this, _, _w, cx| {
                let tab = this.social.feed_tab;
                this.load_social_feed(tab, cx);
            })),
        );
    page = page.child(feed_header);

    // Isi feed
    if root.social.feed_tab == FeedTab::Following && !signed_in {
        page = page.child(
            div()
                .w_full()
                .p_6()
                .rounded(theme::r_panel())
                .bg(theme::panel_2())
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .child(assets::icon("social", 28.0, theme::accent_text()))
                .child(
                    div()
                        .text_size(theme::ts_title())
                        .font_family(theme::font_display())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::ink())
                        .child(root.bi(
                            "Masuk untuk melihat feed Mengikuti",
                            "Sign in to see your Following feed",
                        )),
                )
                .child(
                    div()
                        .max_w(px(420.0))
                        .text_center()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(root.bi(
                            "Ikuti teman, simpan postingan, dan bagikan lagu favoritmu. Kamu tetap bisa membuka tab Jelajah tanpa login.",
                            "Follow friends, like posts, and share favorite tracks. You can still browse the Explore tab without signing in.",
                        )),
                )
                .child(
                    div()
                        .pt_1()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .child(
                            ui::primary(
                                "social-empty-signin",
                                root.bi("Masuk dengan Google", "Sign in with Google"),
                            )
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.mulai_login_google(cx);
                            })),
                        )
                        .child(
                            ui::ghost(
                                "social-empty-explore",
                                root.bi("Buka Jelajah", "Browse Explore"),
                            )
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.load_social_feed(FeedTab::Explore, cx);
                            })),
                        ),
                ),
        );
    } else if root.social.feed_loading && root.social.feed_posts.is_empty() {
        page = page.child(
            div()
                .p_6()
                .rounded(theme::r_panel())
                .bg(theme::panel_2())
                .text_size(theme::ts_meta())
                .text_color(theme::muted())
                .child(root.bi("Memuat linimasa…", "Loading feed…")),
        );
    } else if let Some(err) = &root.social.feed_error {
        page = page.child(
            div()
                .w_full()
                .p_5()
                .rounded(theme::r_panel())
                .bg(theme::panel_2())
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .text_size(theme::ts_body())
                        .font_family(theme::font_display())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .child(root.bi("Gagal memuat linimasa", "Couldn't load feed")),
                )
                .child(
                    div()
                        .max_w(px(420.0))
                        .text_center()
                        .text_size(theme::ts_meta())
                        .text_color(theme::muted())
                        .child(SharedString::from(err.clone())),
                )
                .child(
                    ui::ghost("social-feed-retry", root.bi("Coba lagi", "Try again")).on_click(
                        cx.listener(|this, _, _w, cx| {
                            let tab = this.social.feed_tab;
                            this.load_social_feed(tab, cx);
                        }),
                    ),
                ),
        );
    } else if root.social.feed_posts.is_empty() {
        let (title, body) = if root.social.feed_tab == FeedTab::Following {
            (
                root.bi("Linimasa masih sepi", "Your Following feed is quiet"),
                root.bi(
                    "Ikuti pendengar lain lewat tab Jelajah atau bagikan lagu yang sedang kamu putar sekarang.",
                    "Follow listeners from the Explore tab or share what you're listening to right now.",
                ),
            )
        } else {
            (
                root.bi("Belum ada postingan", "No posts yet"),
                root.bi(
                    "Jadilah yang pertama membagikan catatan musikmu di Kaset.",
                    "Be the first to share a music note on Kaset.",
                ),
            )
        };
        page = page.child(ui::empty_state(title, body));
    } else {
        for (idx, post) in root.social.feed_posts.iter().enumerate() {
            page = page.child(render_post_card("feed", idx, post, root, cx));
        }
    }

    page
}

/// Halaman **Profil Publik Pengguna Lain** (`ActiveView::PublicProfile`).
pub fn render_public_profile_page(root: &Root, cx: &mut Context<Root>) -> Stateful<Div> {
    let mut page = div()
        .id("pub-profile-scroll")
        .w_full()
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_4()
        .pb_8();

    // Tombol kembali
    let prev = root.social.prev_view;
    page = page.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                ui::ghost("pub-prof-back", root.bi("← Kembali", "← Back")).on_click(cx.listener(
                    move |this, _, _w, cx| {
                        let target = if prev == ActiveView::PublicProfile {
                            ActiveView::Social
                        } else {
                            prev
                        };
                        this.set_view(target, cx);
                    },
                )),
            ),
    );

    if root.social.viewing_loading {
        return page.child(
            div()
                .p_6()
                .rounded(theme::r_panel())
                .bg(theme::panel_2())
                .text_size(theme::ts_meta())
                .text_color(theme::muted())
                .child(root.bi("Memuat profil…", "Loading profile…")),
        );
    }

    if let Some(err) = &root.social.viewing_error {
        return page.child(ui::empty_state(
            root.bi("Profil tidak tersedia", "Profile unavailable"),
            err,
        ));
    }

    let Some(prof) = root.social.viewing_profile.clone() else {
        return page.child(ui::empty_state(
            root.bi("Profil tidak ditemukan", "Profile not found"),
            root.bi(
                "Coba periksa kembali @handle atau tautan profilnya.",
                "Double-check the @handle or profile link.",
            ),
        ));
    };

    let initials = seasonal_ui::inisial(&prof.display_name);
    let prof_avatar_path = root.resolve_social_avatar(&prof.user_id, prof.avatar_url.as_deref());
    let anim = seasonal_ui::border_anim(root);
    let border = (prof.equipped_border != "default" && !prof.equipped_border.trim().is_empty())
        .then_some(prof.equipped_border.as_str());
    let follows = &root.social.viewing_follows;
    let is_following = follows.is_following;
    let followers_list = follows.followers.clone();
    let following_list = follows.following.clone();
    let prof_for_qr = prof.clone();

    // Hero Card Profil Publik
    let mut featured_row = div().flex().flex_row().flex_wrap().gap(px(6.0));
    for cid in &prof.featured_collectibles {
        featured_row = featured_row.child(seasonal_ui::tape_stamp(cid, true));
    }

    let hero = div()
        .w_full()
        .p_5()
        .rounded(theme::r_panel())
        .bg(theme::panel_2())
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_6()
        .child(seasonal_ui::avatar_with_border(
            &initials,
            prof_avatar_path,
            border,
            116.0,
            anim,
            false,
        ))
        .child(
            div()
                .flex_1()
                .min_w(px(220.0))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(24.0))
                                .line_height(px(28.0))
                                .font_family(theme::font_display())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::ink())
                                .child(SharedString::from(prof.display_name.clone())),
                        )
                        .when(prof.is_dev, |el| el.child(ui::badge("pub-dev", "DEV")))
                        .when_some(prof.equipped_title.clone(), |el, t| {
                            el.child(ui::badge("pub-title", t))
                        }),
                )
                .child(
                    div()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::accent_text())
                        .child(SharedString::from(format!("@{}", prof.handle))),
                )
                .when(!prof.bio.trim().is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(theme::ts_body())
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .child(SharedString::from(prof.bio.clone())),
                    )
                })
                // Counter Pengikut / Mengikuti
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_4()
                        .child(
                            div()
                                .id("pub-followers-btn")
                                .cursor_pointer()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .hover(|s| s.opacity(0.85))
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    this.open_follow_list_modal(true, followers_list.clone(), cx);
                                }))
                                .child(
                                    div()
                                        .text_size(theme::ts_body())
                                        .font_family(theme::font_display())
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(theme::ink())
                                        .child(SharedString::from(
                                            follows.followers_count.to_string(),
                                        )),
                                )
                                .child(
                                    div()
                                        .text_size(theme::ts_meta())
                                        .text_color(theme::muted())
                                        .child(root.bi("Pengikut", "Followers")),
                                ),
                        )
                        .child(
                            div()
                                .id("pub-following-btn")
                                .cursor_pointer()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .hover(|s| s.opacity(0.85))
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    this.open_follow_list_modal(false, following_list.clone(), cx);
                                }))
                                .child(
                                    div()
                                        .text_size(theme::ts_body())
                                        .font_family(theme::font_display())
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(theme::ink())
                                        .child(SharedString::from(
                                            follows.following_count.to_string(),
                                        )),
                                )
                                .child(
                                    div()
                                        .text_size(theme::ts_meta())
                                        .text_color(theme::muted())
                                        .child(root.bi("Mengikuti", "Following")),
                                ),
                        ),
                )
                .when(!prof.featured_collectibles.is_empty(), |el| {
                    el.child(featured_row)
                })
                .child(
                    div()
                        .pt_1()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(if is_following {
                            ui::ghost("pub-follow-btn", root.bi("Mengikuti ✓", "Following ✓"))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.toggle_follow_viewing(cx);
                                }))
                        } else {
                            ui::primary("pub-follow-btn", root.bi("Ikuti", "Follow")).on_click(
                                cx.listener(|this, _, _w, cx| {
                                    this.toggle_follow_viewing(cx);
                                }),
                            )
                        })
                        .child(
                            ui::ghost("pub-qr-btn", root.bi("Kartu QR", "QR Card")).on_click(
                                cx.listener(move |this, _, _w, cx| {
                                    this.open_public_qr_dialog(&prof_for_qr, cx);
                                }),
                            ),
                        ),
                ),
        );
    page = page.child(hero);

    // Snapshot dengar
    let snap = div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_3()
        .child(stat_tile(
            root.bi("Waktu dengar", "Listening time"),
            format!("{} {}", prof.listening_hours.max(0), root.bi("jam", "hrs")),
        ))
        .child(stat_tile(
            root.bi("Streak aktif", "Active streak"),
            format!("{} {}", prof.active_streak.max(0), root.bi("hari", "days")),
        ))
        .child(stat_tile(
            root.bi("Artis teratas", "Top artist"),
            prof.top_artist
                .clone()
                .unwrap_or_else(|| root.bi("Belum ada", "None yet").to_string()),
        ));
    page = page.child(snap);

    // Kartu Kecocokan Selera (Taste Match) & Mix Berdua (Blend) — tampil untuk profil orang lain.
    if let Some(tm) = root.social.viewing_taste_match.as_ref() {
        if tm.score > 0 {
            let vibe = match root.bahasa_aktif() {
                kaset_core::i18n::Bahasa::Id => tm.label_id,
                kaset_core::i18n::Bahasa::En => tm.label_en,
            };
            let pct = tm.score.min(100) as f32 / 100.0;
            let mut blend_card = ui::surface_card()
                .p_4()
                .gap_3()
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_size(theme::ts_label())
                                        .font_family(theme::font_body())
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(theme::muted())
                                        .child(root.bi("Kecocokan selera", "Taste match")),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_baseline()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_size(px(28.0))
                                                .font_family(theme::font_display())
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(theme::accent_text())
                                                .child(SharedString::from(format!(
                                                    "{}%",
                                                    tm.score
                                                ))),
                                        )
                                        .child(
                                            div()
                                                .text_size(theme::ts_body())
                                                .font_family(theme::font_body())
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(theme::ink())
                                                .child(vibe),
                                        ),
                                ),
                        )
                        .when(!tm.blend_tracks.is_empty(), |el| {
                            el.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        ui::primary(
                                            "pub-blend-play",
                                            root.bi("Putar Mix Berdua", "Play Blend"),
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _w, cx| {
                                                this.putar_mix_berdua(cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        ui::ghost(
                                            "pub-blend-save",
                                            root.bi("Simpan Blend", "Save Blend"),
                                        )
                                        .on_click(
                                            cx.listener(|this, _, _w, cx| {
                                                this.simpan_mix_berdua(cx);
                                            }),
                                        ),
                                    ),
                            )
                        }),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(6.0))
                        .rounded_full()
                        .overflow_hidden()
                        .bg(theme::seg_empty())
                        .child(
                            div()
                                .h_full()
                                .w(gpui::relative(pct))
                                .rounded_full()
                                .bg(theme::accent()),
                        ),
                );

            if !tm.shared_artists.is_empty() {
                let mut chips = div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .child(
                        div()
                            .text_size(theme::ts_label())
                            .font_family(theme::font_body())
                            .text_color(theme::muted())
                            .child(root.bi("Artis bersama:", "Shared artists:")),
                    );
                for (i, artist) in tm.shared_artists.iter().enumerate() {
                    let nama_klik = artist.clone();
                    chips = chips.child(
                        div()
                            .id(SharedString::from(format!("pub-shared-art-{i}")))
                            .cursor_pointer()
                            .px_2p5()
                            .py_0p5()
                            .rounded(theme::r_pill())
                            .bg(theme::accent_soft())
                            .hover(|s| s.opacity(0.85))
                            .text_size(theme::ts_label())
                            .font_family(theme::font_body())
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme::accent_text())
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                this.buka_artis(&nama_klik, cx);
                            }))
                            .child(SharedString::from(artist.clone())),
                    );
                }
                blend_card = blend_card.child(chips);
            }

            page = page.child(blend_card);
        }
    }

    // Tab Ringkasan | Postingan
    let tab_bar = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            ui::pill(
                "pub-tab-overview",
                root.bi("Playlist Pilihan", "Featured Playlists"),
                root.social.viewing_tab == ProfileTab::Overview,
            )
            .on_click(cx.listener(|this, _, _w, cx| {
                this.social.viewing_tab = ProfileTab::Overview;
                cx.notify();
            })),
        )
        .child(
            ui::pill(
                "pub-tab-posts",
                SharedString::from(format!(
                    "{} ({})",
                    root.bi("Postingan", "Posts"),
                    root.social.viewing_posts.len()
                )),
                root.social.viewing_tab == ProfileTab::Posts,
            )
            .on_click(cx.listener(|this, _, _w, cx| {
                this.social.viewing_tab = ProfileTab::Posts;
                cx.notify();
            })),
        );
    page = page.child(tab_bar);

    match root.social.viewing_tab {
        ProfileTab::Overview => {
            if prof.pinned_playlists.is_empty() {
                page = page.child(ui::empty_state(
                    root.bi("Belum ada playlist pilihan", "No featured playlists yet"),
                    root.bi(
                        "Pengguna ini belum menyematkan playlist di profilnya.",
                        "This user hasn't pinned any playlists yet.",
                    ),
                ));
            } else {
                for (pidx, pl) in prof.pinned_playlists.iter().enumerate() {
                    page = page.child(render_public_pinned_playlist(pidx, pl, root, cx));
                }
            }
        }
        ProfileTab::Posts => {
            if root.social.viewing_posts.is_empty() {
                page = page.child(ui::empty_state(
                    root.bi("Belum ada postingan", "No posts yet"),
                    root.bi(
                        "Pengguna ini belum menerbitkan catatan apa pun.",
                        "This user hasn't published any posts yet.",
                    ),
                ));
            } else {
                for (idx, post) in root.social.viewing_posts.iter().enumerate() {
                    page = page.child(render_post_card("pub", idx, post, root, cx));
                }
            }
        }
    }

    page
}

fn stat_tile(label: &str, value: String) -> Div {
    div()
        .flex_1()
        .min_w(px(160.0))
        .p_4()
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(SharedString::from(label.to_string())),
        )
        .child(
            div()
                .text_size(theme::ts_head())
                .font_family(theme::font_display())
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme::ink())
                .overflow_hidden()
                .whitespace_nowrap()
                .child(SharedString::from(value)),
        )
}

fn render_public_pinned_playlist(
    pidx: usize,
    pl: &PinnedPlaylistSummary,
    root: &Root,
    cx: &mut Context<Root>,
) -> Div {
    let mut card = div()
        .w_full()
        .p_4()
        .rounded(theme::r_panel())
        .bg(theme::panel_2())
        .flex()
        .flex_col()
        .gap_3();

    let cover_el = if let Some(path) = root.resolve_cached_remote_image(pl.cover_url.as_deref()) {
        img(path)
            .size_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element()
    } else if let Some(first) = pl.preview_tracks.first() {
        covers::art(48.0, &first.video_id, &first.title, &root.covers).into_any_element()
    } else {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(theme::ts_body())
            .font_family(theme::font_display())
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(theme::accent_text())
            .child(seasonal_ui::inisial(&pl.name))
            .into_any_element()
    };

    card = card.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .child(
                div()
                    .size(px(48.0))
                    .flex_none()
                    .rounded(theme::r_md())
                    .overflow_hidden()
                    .bg(theme::panel_3())
                    .child(cover_el),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(theme::ts_title())
                            .font_family(theme::font_display())
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme::ink())
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(SharedString::from(pl.name.clone())),
                    )
                    .child(
                        div()
                            .text_size(theme::ts_label())
                            .text_color(theme::muted())
                            .child(SharedString::from(format!(
                                "{} {}",
                                pl.track_count,
                                root.bi("lagu", "tracks")
                            ))),
                    ),
            ),
    );

    if !pl.preview_tracks.is_empty() {
        let mut list = div().w_full().flex().flex_col().gap_1();
        for (tidx, trk) in pl.preview_tracks.iter().enumerate() {
            let vid = trk.video_id.clone();
            let title = trk.title.clone();
            let artist = trk.artist.clone();
            let dur = trk.duration_ms;
            list = list.child(
                div()
                    .id(SharedString::from(format!("pub-pl-{pidx}-trk-{tidx}")))
                    .cursor_pointer()
                    .w_full()
                    .px_3()
                    .py_2()
                    .rounded(theme::r_md())
                    .bg(theme::panel())
                    .hover(|s| s.bg(theme::panel_3()))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.play_social_track(vid.clone(), title.clone(), artist.clone(), dur, cx);
                    }))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(assets::icon("play", 12.0, theme::accent_text()))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(theme::ts_body())
                                    .font_family(theme::font_body())
                                    .text_color(theme::ink())
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(SharedString::from(trk.title.clone())),
                            )
                            .child(
                                div()
                                    .text_size(theme::ts_label())
                                    .text_color(theme::muted())
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(SharedString::from(trk.artist.clone())),
                            ),
                    )
                    .when_some(trk.duration_ms, |el, ms| {
                        el.child(
                            div()
                                .flex_none()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_mono())
                                .text_color(theme::dim())
                                .child(SharedString::from(format_duration(Some(ms)))),
                        )
                    }),
            );
        }
        card = card.child(list);
    }

    card
}
