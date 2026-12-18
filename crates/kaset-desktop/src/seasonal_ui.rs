//! Komponen UI Seasonal Events, Daily Quest, TapeStamp (Collectible),
//! AvatarWithBorder, dan halaman Profil untuk Kaset Desktop (GPUI).
//!
//! Mengikuti arah visual Tactical / Industrial Kaset (`theme.rs`) serta skema
//! data `kaset_core::seasonal_event`.

use gpui::prelude::*;
use gpui::{div, px, rgb, rgba, Context, Div, Hsla, IntoElement, SharedString};
use kaset_core::seasonal_event::{
    ActiveSeasonalEvent, ProfileRewards, MAX_FEATURED_COLLECTIBLES, MILESTONE_BORDER_POINTS,
    MILESTONE_COLLECTIBLE_POINTS,
};

use crate::model::ActiveView;
use crate::{theme, Root};

/// Katalog 6 event utama untuk pratinjau border & collectible di halaman Profil.
const CATALOG_REWARDS: &[(&str, &str, &str)] = &[
    ("winter", "2026", "Winter '26 · 1 Des – 28 Feb"),
    ("spring", "2026", "Spring '26 · 1 Mar – 31 Mei"),
    ("summer", "2026", "Summer '26 · 1 Jun – 31 Agu"),
    ("fall", "2026", "Fall '26 · 1 Sep – 30 Nov"),
    ("ramadhan", "2026", "Ramadhan '26 · Event Indo"),
    ("lebaran", "2026", "Lebaran '26 · Event Indo"),
];

/// Warna aksen per jenis event (sesuai `SeasonalEventKind::accent_hex`).
pub fn event_accent_hsla(kind_slug: &str) -> Hsla {
    match kind_slug {
        "winter" => rgb(0x7DD3FC).into(),
        "spring" => rgb(0x86EFAC).into(),
        "summer" => rgb(0xF59E0B).into(),
        "fall" => rgb(0xEA580C).into(),
        "ramadhan" => rgb(0x10B981).into(),
        "lebaran" => rgb(0xEAB308).into(),
        "dev" | "dev_voyager" | "dev_plate" => rgb(0x7C82D6).into(),
        "dev_kaori" => rgb(0xF0A94F).into(),
        _ => theme::accent(),
    }
}

/// Warna sekunder untuk double-ring border (mis. gold trim pada Ramadhan).
fn event_secondary_hsla(kind_slug: &str) -> Hsla {
    match kind_slug {
        "winter" => rgb(0xE0F2FE).into(),
        "spring" => rgb(0xF9A8D4).into(),
        "summer" => rgb(0xFDE68A).into(),
        "fall" => rgb(0x9A3412).into(),
        "ramadhan" => rgb(0xFBBF24).into(),
        "lebaran" => rgb(0xFEF08A).into(),
        "dev" | "dev_voyager" | "dev_plate" => rgb(0xE8B84A).into(),
        "dev_kaori" => rgb(0xF5C451).into(),
        _ => theme::line(),
    }
}

/// Urai ID seperti `"border_ramadhan_2026"` atau `"collectible_winter_2026"` -> `("ramadhan", "2026")`.
pub fn parse_reward_id(id: &str) -> (&str, &str) {
    let trimmed = id
        .strip_prefix("border_")
        .or_else(|| id.strip_prefix("collectible_"))
        .unwrap_or(id);
    match trimmed.rsplit_once('_') {
        Some((kind, year)) => (kind, year),
        None => (trimmed, ""),
    }
}

fn short_year(year: &str) -> String {
    if year.len() == 4 {
        format!("'{}", &year[2..])
    } else {
        year.to_string()
    }
}

fn format_quest_counter(id: &str, current: i64, target: i64) -> String {
    if id == "listen_15m" {
        format!("{} / {}m", current / 60_000, target / 60_000)
    } else {
        format!("{current} / {target}")
    }
}

/// Avatar lingkaran dengan border prosedural (ring luar + trim aksen) sesuai
/// `equipped_border`. Jika `None`, tampil dengan border netral tipis.
pub fn avatar_with_border(
    initials: &str,
    equipped_border: Option<&str>,
    size_px: f32,
) -> impl IntoElement {
    let initials_str = initials.to_string();
    let (outer_color, inner_color, has_border) = match equipped_border.filter(|s| !s.is_empty()) {
        Some(id) => {
            let (kind, _) = parse_reward_id(id);
            (event_accent_hsla(kind), event_secondary_hsla(kind), true)
        }
        None => (theme::line_strong(), theme::panel_3(), false),
    };

    let outer_size = size_px + if has_border { 10.0 } else { 2.0 };
    let inner_ring_size = size_px + if has_border { 4.0 } else { 0.0 };

    div()
        .w(px(outer_size))
        .h(px(outer_size))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .border_2()
        .border_color(outer_color)
        .bg(if has_border {
            rgba(0x0D0F12FF)
        } else {
            rgba(0x00000000)
        })
        .child(
            div()
                .w(px(inner_ring_size))
                .h(px(inner_ring_size))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_color(inner_color)
                .child(
                    div()
                        .w(px(size_px))
                        .h(px(size_px))
                        .rounded_full()
                        .bg(theme::panel_2())
                        .flex()
                        .items_center()
                        .justify_center()
                        .font_family(theme::font_mono())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::ink())
                        .text_size(px((size_px * 0.34).max(11.0)))
                        .child(initials_str),
                ),
        )
}

/// Collectible badge / TapeStamp bertahun (mis. `WINTER '26`, `RAMADHAN '26`).
pub fn tape_stamp(collectible_id: &str, unlocked: bool) -> impl IntoElement {
    let (kind, year) = parse_reward_id(collectible_id);
    let accent = event_accent_hsla(kind);
    let label = format!("{} {}", kind.to_ascii_uppercase(), short_year(year));

    div()
        .px(px(9.0))
        .py(px(4.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(if unlocked { accent } else { theme::line() })
        .bg(theme::panel_2())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(if unlocked {
            accent
        } else {
            theme::dim()
        }))
        .child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(if unlocked { theme::ink() } else { theme::dim() })
                .child(label),
        )
}

/// Kartu Event Aktif Tactical/Industrial untuk layar Home Desktop:
/// - Bar aksen kiri 3px (tanpa outline penuh yang mencolok)
/// - Layout 2 kolom: kiri (Event + Progress + Milestone), kanan (3 Daily Quest)
/// - Tombol cepat ke halaman Profil & Hadiah.
pub fn seasonal_event_card(event: &ActiveSeasonalEvent, cx: &mut Context<Root>) -> Div {
    let accent = event_accent_hsla(event.kind.slug());
    let pct = ((event.points.min(MILESTONE_BORDER_POINTS) as f32)
        / (MILESTONE_BORDER_POINTS as f32))
        .clamp(0.0, 1.0);

    // Kolom kiri: Header + Progress + Milestone pills
    let left_col = div()
        .flex_1()
        .min_w(px(240.0))
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(accent))
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(accent)
                                .child("EVENT AKTIF // SEASONAL"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(theme::ts_title())
                                .font_family(theme::font_display())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::ink())
                                .child(event.title.to_ascii_uppercase()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::muted())
                                .child(format!("{} — {}", event.start_date, event.end_date)),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::muted())
                                .child("PROGRES EVENT"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(accent)
                                .child(format!(
                                    "{} / {} PTS",
                                    event.points, MILESTONE_BORDER_POINTS
                                )),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(6.0))
                        .rounded(px(3.0))
                        .bg(theme::panel_3())
                        .overflow_hidden()
                        .child(div().h_full().w(gpui::relative(pct)).bg(accent)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(3.0))
                                .bg(theme::panel_2())
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(if event.collectible_unlocked {
                                    accent
                                } else {
                                    theme::dim()
                                })
                                .child(if event.collectible_unlocked {
                                    format!("{MILESTONE_COLLECTIBLE_POINTS} PTS · COLLECTIBLE ✓")
                                } else {
                                    format!("{MILESTONE_COLLECTIBLE_POINTS} PTS · COLLECTIBLE")
                                }),
                        )
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(3.0))
                                .bg(theme::panel_2())
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(if event.border_unlocked {
                                    accent
                                } else {
                                    theme::dim()
                                })
                                .child(if event.border_unlocked {
                                    format!("{MILESTONE_BORDER_POINTS} PTS · BORDER ✓")
                                } else {
                                    format!("{MILESTONE_BORDER_POINTS} PTS · BORDER")
                                }),
                        ),
                ),
        )
        .child(
            div()
                .id("home-open-profile-rewards")
                .cursor_pointer()
                .text_xs()
                .font_family(theme::font_mono())
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(accent)
                .hover(|s| s.text_color(theme::ink()))
                .on_click(cx.listener(|this, _, _w, cx| {
                    this.set_view(ActiveView::Profile, cx);
                }))
                .child("BUKA PROFIL & CUSTOM BORDER →"),
        );

    // Kolom kanan: 3 Daily Quest dengan checkbox geometris + counter progres
    let mut right_col = div()
        .flex_1()
        .min_w(px(260.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .child("DAILY QUEST HARI INI"),
        );

    for q in &event.daily_quests {
        let counter = format_quest_counter(&q.id, q.current, q.target);
        right_col = right_col.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(if q.completed { accent } else { theme::line() })
                .bg(theme::panel_2())
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .min_w(px(0.0))
                        .flex_1()
                        .child(
                            div()
                                .w(px(14.0))
                                .h(px(14.0))
                                .flex_none()
                                .rounded(px(3.0))
                                .border_1()
                                .border_color(if q.completed {
                                    accent
                                } else {
                                    theme::line_strong()
                                })
                                .bg(if q.completed {
                                    accent
                                } else {
                                    rgba(0x00000000).into()
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .text_color(rgb(0x0D0F12))
                                .child(if q.completed { "✓" } else { "" }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_body())
                                .text_color(if q.completed {
                                    theme::ink()
                                } else {
                                    theme::muted()
                                })
                                .child(q.title.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .flex_none()
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::dim())
                                .child(counter),
                        )
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(3.0))
                                .bg(theme::panel_3())
                                .text_xs()
                                .font_family(theme::font_mono())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(if q.completed { accent } else { theme::muted() })
                                .child(format!("+{}", q.points)),
                        ),
                ),
        );
    }

    div()
        .w_full()
        .rounded(px(6.0))
        .border_1()
        .border_color(theme::line())
        .bg(theme::panel())
        .overflow_hidden()
        .flex()
        .flex_row()
        .child(div().w(px(3.0)).flex_none().bg(accent))
        .child(
            div()
                .flex_1()
                .p(px(14.0))
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(18.0))
                .child(left_col)
                .child(right_col),
        )
}

/// Ringkasan Showcase Profil (AvatarWithBorder + maksimal 3 TapeStamp) untuk Settings.
pub fn profile_rewards_showcase(initials: &str, rewards: &ProfileRewards) -> impl IntoElement {
    let mut stamps = div().flex().flex_row().flex_wrap().gap(px(6.0));
    for id in &rewards.featured_collectibles {
        stamps = stamps.child(tape_stamp(id, true));
    }

    div()
        .p(px(12.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(theme::line())
        .bg(theme::panel())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .child(avatar_with_border(
            initials,
            rewards.equipped_border.as_deref(),
            44.0,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(format!(
                            "{} BORDER · {} COLLECTIBLE TERBUKA",
                            rewards.unlocked_borders.len(),
                            rewards.unlocked_collectibles.len()
                        )),
                )
                .child(stamps),
        )
}

/// Halaman khusus **Profil & Customisasi** (`ActiveView::Profile`) untuk Desktop GPUI:
/// - Preview Kartu Profil (siap tampil di Mabar)
/// - Grid Pemilih Profile Border (Terpasang / Terbuka / Terkunci)
/// - Grid Collectible Showcase (maks 3 badge dipajang).
pub fn render_profile_page(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    if let Some(email) = root.auth.session.as_ref().and_then(|s| s.email.as_deref()) {
        let _ = kaset_core::seasonal_event::sync_dev_founder_rewards(&root.state.db, Some(email));
    }
    let rewards = kaset_core::seasonal_event::get_profile_rewards(&root.state.db);
    let display_name = kaset_core::db::get_setting(&root.state.db, "profile.display_name")
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "KASET LISTENER".to_string());
    let initials: String = display_name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_ascii_uppercase();
    let initials = if initials.is_empty() {
        "K".to_string()
    } else {
        initials
    };

    // Hero Profile Preview Card
    let mut featured_row = div().flex().flex_row().flex_wrap().gap(px(6.0));
    if rewards.featured_collectibles.is_empty() {
        featured_row = featured_row.child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::dim())
                .child("BELUM ADA COLLECTIBLE DIPAJANG (PILIH HINGGA 3 DI BAWAH)"),
        );
    } else {
        for cid in &rewards.featured_collectibles {
            featured_row = featured_row.child(tape_stamp(cid, true));
        }
    }

    let equipped_label = match rewards.equipped_border.as_deref() {
        Some(bid) => {
            let (kind, year) = parse_reward_id(bid);
            format!(
                "BORDER AKTIF: {} {}",
                kind.to_ascii_uppercase(),
                short_year(year)
            )
        }
        None => "BORDER AKTIF: DEFAULT".to_string(),
    };

    let hero = div()
        .w_full()
        .p(px(20.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(theme::line())
        .bg(theme::panel())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(20.0))
        .child(avatar_with_border(
            &initials,
            rewards.equipped_border.as_deref(),
            68.0,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(theme::ts_head())
                        .font_family(theme::font_display())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::ink())
                        .child(display_name),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(format!(
                            "{equipped_label}  ·  {} BORDER  ·  {} COLLECTIBLE",
                            rewards.unlocked_borders.len(),
                            rewards.unlocked_collectibles.len()
                        )),
                )
                .child(featured_row),
        );

    // 01 // PROFILE BORDERS GRID
    let mut borders_grid = div().flex().flex_row().flex_wrap().gap(px(10.0));
    let none_active = rewards.equipped_border.is_none();
    borders_grid = borders_grid.child(
        div()
            .id("prof-border-none")
            .w(px(180.0))
            .p(px(12.0))
            .rounded(px(6.0))
            .cursor_pointer()
            .border_1()
            .border_color(if none_active {
                theme::accent()
            } else {
                theme::line()
            })
            .bg(theme::panel())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .on_click(cx.listener(|this, _, _w, cx| {
                let _ = kaset_core::seasonal_event::set_equipped_border(&this.state.db, None);
                cx.notify();
            }))
            .child(avatar_with_border(&initials, None, 32.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme::font_mono())
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme::ink())
                            .child("DEFAULT"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme::font_mono())
                            .text_color(if none_active {
                                theme::accent_text()
                            } else {
                                theme::dim()
                            })
                            .child(if none_active {
                                "TERPASANG"
                            } else {
                                "TANPA BORDER"
                            }),
                    ),
            ),
    );

    for &(kind, year, desc) in CATALOG_REWARDS {
        let bid = format!("border_{kind}_{year}");
        let unlocked = rewards.unlocked_borders.iter().any(|b| b == &bid);
        let active = rewards.equipped_border.as_deref() == Some(bid.as_str());
        let accent = event_accent_hsla(kind);
        let bid_click = bid.clone();

        let status_text = if active {
            "TERPASANG"
        } else if unlocked {
            "KLIK PASANG"
        } else {
            "TERKUNCI · 100 PTS"
        };

        let mut card = div()
            .id(SharedString::from(format!("prof-{bid}")))
            .w(px(210.0))
            .p(px(12.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(if active { accent } else { theme::line() })
            .bg(theme::panel())
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .opacity(if unlocked { 1.0 } else { 0.55 })
            .child(avatar_with_border(&initials, Some(&bid), 32.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme::font_mono())
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme::ink())
                            .child(format!(
                                "{} {}",
                                kind.to_ascii_uppercase(),
                                short_year(year)
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme::font_mono())
                            .text_color(if active || unlocked {
                                accent
                            } else {
                                theme::dim()
                            })
                            .child(status_text),
                    )
                    .child(div().text_xs().text_color(theme::dim()).child(desc)),
            );

        if unlocked {
            card = card
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _w, cx| {
                    let _ = kaset_core::seasonal_event::set_equipped_border(
                        &this.state.db,
                        Some(&bid_click),
                    );
                    cx.notify();
                }));
        }

        borders_grid = borders_grid.child(card);
    }

    // 02 // COLLECTIBLE SHOWCASE GRID
    let mut collectibles_grid = div().flex().flex_row().flex_wrap().gap(px(10.0));
    for &(kind, year, _) in CATALOG_REWARDS {
        let cid = format!("collectible_{kind}_{year}");
        let unlocked = rewards.unlocked_collectibles.iter().any(|c| c == &cid);
        let featured = rewards.featured_collectibles.iter().any(|f| f == &cid);
        let accent = event_accent_hsla(kind);
        let cid_click = cid.clone();

        let mut item = div()
            .id(SharedString::from(format!("prof-{cid}")))
            .p(px(10.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(if featured { accent } else { theme::line() })
            .bg(theme::panel())
            .flex()
            .flex_col()
            .gap(px(6.0))
            .opacity(if unlocked { 1.0 } else { 0.55 })
            .child(tape_stamp(&cid, unlocked))
            .child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(if featured {
                        accent
                    } else if unlocked {
                        theme::muted()
                    } else {
                        theme::dim()
                    })
                    .child(if featured {
                        "DIPAJANG ✓"
                    } else if unlocked {
                        "KLIK PAJANG"
                    } else {
                        "TERKUNCI · 40 PTS"
                    }),
            );

        if unlocked {
            item = item
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _w, cx| {
                    let mut cur = kaset_core::seasonal_event::get_profile_rewards(&this.state.db)
                        .featured_collectibles;
                    if let Some(pos) = cur.iter().position(|x| x == &cid_click) {
                        cur.remove(pos);
                    } else if cur.len() < MAX_FEATURED_COLLECTIBLES {
                        cur.push(cid_click.clone());
                    }
                    let _ =
                        kaset_core::seasonal_event::set_featured_collectibles(&this.state.db, &cur);
                    cx.notify();
                }));
        }

        collectibles_grid = collectibles_grid.child(item);
    }

    div()
        .id("profile-scroll")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .p_6()
        .flex()
        .flex_col()
        .gap_6()
        .child(hero)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::accent_text())
                                .child("01 // PROFILE BORDERS"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::muted())
                                .child("Pilih border yang tampil di profil & saat Mabar"),
                        ),
                )
                .child(borders_grid),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::accent_text())
                                .child("02 // COLLECTIBLE SHOWCASE"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme::muted())
                                .child("Pajang hingga 3 TapeStamp bertahun di kartu profilmu"),
                        ),
                )
                .child(collectibles_grid),
        )
}
