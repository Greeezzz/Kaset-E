//! Komponen UI Seasonal Events, Daily Quest, TapeStamp (Collectible),
//! AvatarWithBorder, dan halaman Profil untuk Kaset Desktop (GPUI).
//!
//! Mengikuti arah visual Tactical / Industrial Kaset (`theme.rs`) serta skema
//! data `kaset_core::seasonal_event`.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{div, px, rgb, rgba, Context, Div, Hsla, IntoElement, SharedString};
use kaset_core::seasonal_event::{
    ActiveSeasonalEvent, MAX_FEATURED_COLLECTIBLES, MILESTONE_BORDER_POINTS,
    MILESTONE_COLLECTIBLE_POINTS,
};

use crate::model::ActiveView;
use crate::{border_draw, border_spec, theme, ui, Root};

/// Katalog 6 event utama untuk pratinjau border & collectible di halaman Profil.
/// `(kind, year, desc_id, desc_en)`
const CATALOG_REWARDS: &[(&str, &str, &str, &str)] = &[
    ("winter", "2026", "18 Des – 31 Des", "Dec 18 – Dec 31"),
    ("spring", "2026", "20 Mar – 2 Apr", "Mar 20 – Apr 2"),
    ("summer", "2026", "21 Jun – 4 Jul", "Jun 21 – Jul 4"),
    ("fall", "2026", "18 Okt – 31 Okt", "Oct 18 – Oct 31"),
    ("ramadhan", "2026", "14 Hari · Indo", "14 Days · ID"),
    ("lebaran", "2026", "14 Hari · Indo", "14 Days · ID"),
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

/// Urai ID seperti `"border_ramadhan_2026"` atau `"collectible_winter_2026"` -> `("ramadhan", "2026")`.
pub fn parse_reward_id(id: &str) -> (&str, &str) {
    let trimmed = id
        .strip_prefix("border_")
        .or_else(|| id.strip_prefix("collectible_"))
        .unwrap_or(id);
    // Hadiah Dev tidak bertahun (`dev_voyager`, `dev_kaori`, `dev_plate`): jenisnya
    // utuh, jangan dipotong di `_` terakhir (dulu Kaori terbaca sebagai `dev`).
    if trimmed.starts_with("dev_") {
        return (trimmed, "");
    }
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

/// Jam & mode animasi border. `t` = detik (berputar tiap 120 dtk), `on == false`
/// melukis pose diam (animasi dimatikan / Reduced Motion / tick tidak jalan).
#[derive(Clone, Copy, Debug, Default)]
pub struct BorderAnim {
    pub t: f32,
    pub on: bool,
}

impl BorderAnim {
    /// Pose diam, dipakai untuk kartu pratinjau di grid (hanya hero yang bergerak).
    pub const DIAM: Self = Self { t: 0.0, on: false };
}

/// Jam animasi border untuk layar yang sedang tampil. Bergerak hanya selama
/// tick animasi hidup (lagu diputar atau halaman Profil terbuka) dan pengguna
/// tidak mematikan animasi (setelan Kaset + preferensi OS).
pub fn border_anim(root: &Root) -> BorderAnim {
    BorderAnim {
        t: root.border_clock,
        on: root.animations_enabled && (root.anim_loop_alive || root.view == ActiveView::Profile),
    }
}

/// Avatar profil: foto (atau inisial) di dalam cakram, dikelilingi border
/// bergerak persis rancangan Android (`border_spec.rs` = `BorderSpec.kt`).
///
/// `size_px` = kotak total (cakram = 2/3-nya); dekorasi border meluap ±8% di
/// luar kotak tanpa mengubah tata letak. `locked` = abu-abu + gembok (pratinjau
/// border yang belum terbuka).
pub fn avatar_with_border(
    initials: &str,
    photo: Option<PathBuf>,
    equipped_border: Option<&str>,
    size_px: f32,
    anim: BorderAnim,
    locked: bool,
) -> Div {
    let disc = size_px * 2.0 / 3.0;
    let spec = equipped_border
        .filter(|s| !s.is_empty())
        .and_then(|id| border_spec::spec_for(parse_reward_id(id).0));
    let margin = size_px * border_draw::MARGIN / 120.0;
    let sisi = size_px * border_draw::SISI_KANVAS / 120.0;

    let isi = match photo {
        Some(path) => gpui::img(path)
            .w_full()
            .h_full()
            .rounded_full()
            .object_fit(gpui::ObjectFit::Cover)
            .into_any_element(),
        None => div()
            .font_family(theme::font_mono())
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(theme::ink())
            .text_size(px((disc * 0.38).max(11.0)))
            .child(initials.to_string())
            .into_any_element(),
    };

    let cakram = div()
        .w(px(disc))
        .h(px(disc))
        .flex_none()
        .rounded_full()
        .overflow_hidden()
        .bg(rgb(0x1A1E25))
        .border_1()
        .border_color(rgb(0x2B313A))
        .flex()
        .items_center()
        .justify_center()
        .child(isi);

    div()
        .relative()
        .w(px(size_px))
        .h(px(size_px))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(cakram)
        .when_some(spec, |el, s| {
            el.child(
                div()
                    .absolute()
                    .top(px(-margin))
                    .left(px(-margin))
                    .w(px(sisi))
                    .h(px(sisi))
                    .child(border_draw::border_canvas(s, anim.t, anim.on, locked)),
            )
        })
}

/// Collectible badge / TapeStamp bertahun Clean Modern (mis. `Winter '26`, `Ramadhan '26`).
pub fn tape_stamp(collectible_id: &str, unlocked: bool) -> impl IntoElement {
    let (kind, year) = parse_reward_id(collectible_id);
    let accent = event_accent_hsla(kind);
    let label = label_title_bersih(kind, year);

    div()
        .px(px(10.0))
        .py(px(5.0))
        .rounded(theme::r_pill())
        .bg(if unlocked {
            accent.opacity(0.14)
        } else {
            theme::panel_3()
        })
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
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(if unlocked { theme::ink() } else { theme::dim() })
                .child(label),
        )
}

fn judul_misi_lokal(
    q: &kaset_core::seasonal_event::DailyQuestStatus,
    bahasa: kaset_core::i18n::Bahasa,
) -> String {
    match q.id.as_str() {
        "listen_15m" => ui::bi(
            bahasa,
            "Dengerin musik 15 menit",
            "Listen to music for 15 minutes",
        )
        .to_string(),
        "play_3_tracks" => {
            ui::bi(bahasa, "Putar 3 lagu berbeda", "Play 3 different tracks").to_string()
        }
        "interact_1" => ui::bi(
            bahasa,
            "Like atau tambah 1 lagu ke playlist",
            "Like or add 1 track to a playlist",
        )
        .to_string(),
        _ => q.title.clone(),
    }
}

/// Kartu Event Aktif Clean Modern untuk layar Beranda Desktop.
pub fn seasonal_event_card(
    event: &ActiveSeasonalEvent,
    bahasa: kaset_core::i18n::Bahasa,
    cx: &mut Context<Root>,
) -> Div {
    let accent = event_accent_hsla(event.kind.slug());
    let pct = ((event.points.min(MILESTONE_BORDER_POINTS) as f32)
        / (MILESTONE_BORDER_POINTS as f32))
        .clamp(0.0, 1.0);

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
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(accent)
                                .child(ui::bi(
                                    bahasa,
                                    "Event musiman aktif",
                                    "Active seasonal event",
                                )),
                        )
                        .when(event.clock_unverified, |el| {
                            el.child(
                                div()
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .rounded(theme::r_pill())
                                    .bg(theme::panel_3())
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_body())
                                    .text_color(theme::muted())
                                    .child(ui::bi(
                                        bahasa,
                                        "Waktu perlu sinkron",
                                        "Clock needs sync",
                                    )),
                            )
                        }),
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
                                .child(event.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_mono())
                                .text_color(theme::muted())
                                .child(format!("{} – {}", event.start_date, event.end_date)),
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
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .child(ui::bi(bahasa, "Progres event", "Event progress")),
                        )
                        .child(
                            div()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_mono())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(accent)
                                .child(format!(
                                    "{} / {} pts",
                                    event.points, MILESTONE_BORDER_POINTS
                                )),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(6.0))
                        .rounded_full()
                        .bg(theme::panel_3())
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(gpui::relative(pct))
                                .rounded_full()
                                .bg(accent),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(theme::r_pill())
                                .bg(theme::panel_3())
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .text_color(if event.collectible_unlocked {
                                    accent
                                } else {
                                    theme::dim()
                                })
                                .child(if event.collectible_unlocked {
                                    format!("{MILESTONE_COLLECTIBLE_POINTS} pts · Collectible ✓")
                                } else {
                                    format!("{MILESTONE_COLLECTIBLE_POINTS} pts · Collectible")
                                }),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(theme::r_pill())
                                .bg(theme::panel_3())
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .text_color(if event.border_unlocked {
                                    accent
                                } else {
                                    theme::dim()
                                })
                                .child(if event.border_unlocked {
                                    format!("{MILESTONE_BORDER_POINTS} pts · Border ✓")
                                } else {
                                    format!("{MILESTONE_BORDER_POINTS} pts · Border")
                                }),
                        ),
                ),
        )
        .child(
            div()
                .id("home-open-profile-rewards")
                .cursor_pointer()
                .text_size(theme::ts_meta())
                .font_family(theme::font_body())
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(accent)
                .hover(|s| s.opacity(0.8))
                .on_click(cx.listener(|this, _, _w, cx| {
                    this.set_view(ActiveView::Profile, cx);
                }))
                .child(ui::bi(
                    bahasa,
                    "Lihat profil & hadiah →",
                    "View profile & rewards →",
                )),
        );

    let mut right_col = div()
        .flex_1()
        .min_w(px(260.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme::muted())
                .child(ui::bi(
                    bahasa,
                    "Misi harian hari ini",
                    "Today's daily quests",
                )),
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
                .py(px(8.0))
                .rounded(theme::r_md())
                .bg(theme::panel())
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
                                .w(px(16.0))
                                .h(px(16.0))
                                .flex_none()
                                .rounded(px(5.0))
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
                                .text_size(theme::ts_meta())
                                .font_family(theme::font_body())
                                .text_color(if q.completed {
                                    theme::ink()
                                } else {
                                    theme::muted()
                                })
                                .child(judul_misi_lokal(q, bahasa)),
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
                                .text_size(theme::ts_label())
                                .font_family(theme::font_mono())
                                .text_color(theme::dim())
                                .child(counter),
                        )
                        .child(
                            div()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded(theme::r_pill())
                                .bg(if q.completed {
                                    accent.opacity(0.16)
                                } else {
                                    theme::panel_3()
                                })
                                .text_size(theme::ts_label())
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
        .flex_none()
        .rounded(theme::r_panel())
        .bg(theme::panel_2())
        .overflow_hidden()
        .flex()
        .flex_row()
        .child(div().w(px(4.0)).flex_none().bg(accent))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .p(px(16.0))
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(18.0))
                .child(left_col)
                .child(right_col),
        )
}

/// Nama tampilan dari cache `Root` (0 query SQLite per frame).
fn nama_tampil_cached(root: &Root) -> String {
    root.profile_display_name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .or_else(|| root.auth.masuk().then(|| root.auth.nama().to_string()))
        .unwrap_or_else(|| "Kaset Listener".to_string())
}

/// Muat seluruh cache Halaman Profil ke `Root` sekali saat masuk view Profil
/// atau saat pengguna mengubah hadiah/title/pin — sehingga `render_profile_page`
/// mengeksekusi 0 query SQLite per frame.
pub fn muat_profil_cache(root: &mut Root) {
    let db = &root.state.db;
    root.profile_rewards = kaset_core::seasonal_event::get_profile_rewards(db);
    root.profile_display_name = kaset_core::db::get_setting(db, "profile.display_name")
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty());
    root.profile_bio = kaset_core::db::get_setting(db, "profile.bio")
        .ok()
        .flatten()
        .unwrap_or_default();
    root.profile_equipped_title = kaset_core::db::get_setting(db, "profile.equipped_title")
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty());
    root.profile_pinned_playlists = kaset_core::db::get_setting(db, "profile.pinned_playlists")
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str::<Vec<i64>>(&s).ok())
        .unwrap_or_default();

    let sekarang_ms = kaset_core::clock::trusted_now_ms(db);
    let tz_min = chrono::Local::now().offset().local_minus_utc() / 60;
    root.profile_stats = kaset_core::db::stats::hitung(
        db,
        kaset_core::db::stats::Rentang::Semua,
        tz_min,
        sekarang_ms,
        5,
    )
    .ok();
}

fn label_title_bersih(kind: &str, year: &str) -> String {
    match kind {
        "dev" | "dev_voyager" | "dev_plate" => "Dev Voyager".to_string(),
        "dev_kaori" => "Dev Kaori".to_string(),
        other => {
            let mut chars = other.chars();
            let cap = match chars.next() {
                Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
                None => String::new(),
            };
            if year.is_empty() {
                cap
            } else {
                format!("{cap} {}", short_year(year))
            }
        }
    }
}

fn simpan_pinned_playlists(root: &mut Root) {
    if let Ok(json) = serde_json::to_string(&root.profile_pinned_playlists) {
        let _ = kaset_core::db::set_setting(&root.state.db, "profile.pinned_playlists", &json);
    }
}

type SlotEvent = OnceLock<Mutex<Option<(Instant, Option<ActiveSeasonalEvent>)>>>;

static CACHE_BORDER: OnceLock<Mutex<Option<Option<String>>>> = OnceLock::new();
static CACHE_EVENT: SlotEvent = OnceLock::new();

/// Bersihkan cache in-memory border & event aktif (dipanggil saat border/setelan/quest berubah).
pub fn invalidasi_cache_seasonal() {
    if let Ok(mut g) = CACHE_BORDER.get_or_init(|| Mutex::new(None)).lock() {
        *g = None;
    }
    if let Ok(mut g) = CACHE_EVENT.get_or_init(|| Mutex::new(None)).lock() {
        *g = None;
    }
}

/// Border yang sedang dipasang (di-cache di memori agar tidak query SQLite di setiap frame).
pub fn border_terpasang(root: &Root) -> Option<String> {
    let slot = CACHE_BORDER.get_or_init(|| Mutex::new(None));
    if let Ok(g) = slot.lock() {
        if let Some(cached) = g.as_ref() {
            return cached.clone();
        }
    }
    let val = kaset_core::db::get_setting(
        &root.state.db,
        kaset_core::seasonal_event::SETTINGS_KEY_EQUIPPED_BORDER,
    )
    .ok()
    .flatten()
    .filter(|s| !s.trim().is_empty());
    if let Ok(mut g) = slot.lock() {
        *g = Some(val.clone());
    }
    val
}

/// Evaluasi event musiman aktif dengan TTL cache 5 detik agar render Beranda 20fps tidak
/// menembak SQLite ratusan kali per detik.
pub fn event_aktif_cached(db: &kaset_core::db::Db) -> Option<ActiveSeasonalEvent> {
    let slot = CACHE_EVENT.get_or_init(|| Mutex::new(None));
    if let Ok(g) = slot.lock() {
        if let Some((ts, ev)) = g.as_ref() {
            if ts.elapsed() < Duration::from_secs(5) {
                return ev.clone();
            }
        }
    }
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let tz_min = chrono::Local::now().offset().local_minus_utc() / 60;
    let ev = kaset_core::seasonal_event::evaluate_seasonal_events(db, now_ms, tz_min, "id")
        .ok()
        .and_then(|res| res.active_events.into_iter().next());
    if let Ok(mut g) = slot.lock() {
        *g = Some((Instant::now(), ev.clone()));
    }
    ev
}

pub fn inisial(nama: &str) -> String {
    let i: String = nama
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    if i.is_empty() {
        "K".to_string()
    } else {
        i
    }
}

/// Nama tampil sebuah border, mis. `WINTER '26` atau `VOYAGER` (badge `DEV` terpisah).
fn nama_border(bid: &str) -> String {
    let (kind, year) = parse_reward_id(bid);
    match kind {
        "dev" | "dev_voyager" | "dev_plate" => "VOYAGER".to_string(),
        "dev_kaori" => "KAORI".to_string(),
        _ => format!("{} {}", kind.to_ascii_uppercase(), short_year(year)),
    }
}

fn is_dev_border(bid: &str) -> bool {
    matches!(
        parse_reward_id(bid).0,
        "dev" | "dev_voyager" | "dev_plate" | "dev_kaori"
    )
}

/// Buka hadiah Dev bila akun yang masuk adalah Dev. Dipanggil sekali saat
/// halaman Profil dibuka (bukan tiap render — tulis DB tiap frame boros).
pub fn sinkron_hadiah_dev(root: &Root) {
    if let Some(email) = root.auth.session.as_ref().and_then(|s| s.email.as_deref()) {
        let _ = kaset_core::seasonal_event::sync_dev_founder_rewards(&root.state.db, Some(email));
    }
}

fn judul_seksi(judul: &str, ket: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .text_size(theme::ts_title())
                .font_family(theme::font_display())
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme::ink())
                .child(judul.to_string()),
        )
        .child(
            div()
                .text_size(theme::ts_meta())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(ket.to_string()),
        )
}

/// Kartu ringkas profil untuk Setelan: avatar + border bergerak, nama, dan
/// satu tombol menuju halaman Profil.
pub fn profile_summary_card(root: &Root, cx: &mut Context<Root>) -> Div {
    let equipped = border_terpasang(root);
    let nama = root.auth.nama().to_string();
    let border = equipped
        .as_deref()
        .map(nama_border)
        .unwrap_or_else(|| "Default".to_string());
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_4()
        .child(avatar_with_border(
            &inisial(&nama),
            root.auth.avatar(),
            equipped.as_deref(),
            84.0,
            border_anim(root),
            false,
        ))
        .child(
            div()
                .flex_1()
                .min_w(px(160.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(theme::ts_head())
                        .font_family(theme::font_display())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::ink())
                        .child(nama),
                )
                .child(
                    div()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(format!(
                            "{}: {border}",
                            root.bi("Border aktif", "Active border")
                        )),
                ),
        )
        .child(
            ui::cta("set-atur-profil", root.bi("Buka Profil", "Open Profile"))
                .on_click(cx.listener(|this, _, _w, cx| this.set_view(ActiveView::Profile, cx))),
        )
}

/// Halaman **Profil Pendengar** (`ActiveView::Profile`) Clean Modern:
/// - Header Card (Avatar + Border, Display Name, Equipped Event Title, Bio, Edit Profil)
/// - Listening Snapshot Strip (4 KPI dari cache `Root::profile_stats` — 0 query SQLite/frame)
/// - Playlist Pilihan (hingga 4 playlist pin dengan kurator klik langsung)
/// - Title Event, Profile Borders, & Collectibles.
pub fn render_profile_page(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let bahasa = root.bahasa_aktif();
    let rewards = &root.profile_rewards;
    let nama = nama_tampil_cached(root);
    let initials = inisial(&nama);
    let foto = root.auth.avatar();
    let anim = border_anim(root);
    let equipped = rewards.equipped_border.clone();
    let bio_teks = root.profile_bio.trim();

    let mut featured_row = div().flex().flex_row().flex_wrap().gap(px(6.0));
    for cid in &rewards.featured_collectibles {
        featured_row = featured_row.child(tape_stamp(cid, true));
    }

    let handle_str = root.effective_handle();
    let follows = &root.social.my_follows;
    let followers_list = follows.followers.clone();
    let following_list = follows.following.clone();
    let nama_edit = nama.clone();
    let nama_edit_bio = nama.clone();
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
        .child(
            div()
                .id("prof-avatar-edit")
                .relative()
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _w, cx| {
                    this.open_profile_photo_menu(cx);
                }))
                .child(avatar_with_border(
                    &initials,
                    foto.clone(),
                    equipped.as_deref(),
                    124.0,
                    anim,
                    false,
                ))
                .child(
                    div()
                        .absolute()
                        .right(px(2.0))
                        .bottom(px(2.0))
                        .w(px(30.0))
                        .h(px(30.0))
                        .rounded_full()
                        .bg(theme::panel())
                        .border_1()
                        .border_color(theme::line_strong())
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(|s| s.bg(theme::panel_3()))
                        .child(crate::assets::icon("edit", 13.0, theme::ink())),
                ),
        )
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
                                .child(nama.clone()),
                        )
                        .when_some(root.profile_equipped_title.clone(), |el, title| {
                            el.child(ui::badge("prof-equipped-title", title))
                        }),
                )
                .child(
                    div()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::accent_text())
                        .child(SharedString::from(format!("@{handle_str}"))),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_4()
                        .child(
                            div()
                                .id("my-followers-btn")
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
                                .id("my-following-btn")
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
                .child(
                    div()
                        .id("prof-bio-line")
                        .cursor_pointer()
                        .text_size(theme::ts_body())
                        .font_family(theme::font_body())
                        .text_color(if bio_teks.is_empty() {
                            theme::dim()
                        } else {
                            theme::muted()
                        })
                        .hover(|s| s.text_color(theme::ink()))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_edit_profile_name(nama_edit_bio.clone(), window, cx);
                        }))
                        .child(if bio_teks.is_empty() {
                            root.bi(
                                "Tambahkan bio singkat tentang selera musikmu…",
                                "Add a short bio about your music taste…",
                            )
                            .to_string()
                        } else {
                            bio_teks.to_string()
                        }),
                )
                .when(!rewards.featured_collectibles.is_empty(), |el| {
                    el.child(featured_row)
                })
                .child(
                    div()
                        .pt_1()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            ui::primary("prof-edit-btn", root.bi("Edit Profil", "Edit Profile"))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_edit_profile_name(nama_edit.clone(), window, cx);
                                })),
                        )
                        .child(
                            ui::ghost("prof-photo-btn", root.bi("Ganti Foto", "Change Photo"))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.open_profile_photo_menu(cx);
                                })),
                        )
                        .child(
                            ui::ghost("prof-qr-btn", root.bi("Kartu QR", "QR Card")).on_click(
                                cx.listener(|this, _, _w, cx| {
                                    this.open_my_qr_dialog(cx);
                                }),
                            ),
                        ),
                ),
        );

    // ---- Listening Snapshot Strip (100% dari cache `root.profile_stats`) ----
    let (jam_dengar, streak_teks, top_artis_teks) = match &root.profile_stats {
        Some(st) => (
            crate::stats_view::fmt_durasi(st.total_ms, bahasa),
            format!("{} {}", st.streak_hari, root.bi("hari", "days")),
            st.artis_teratas
                .first()
                .map(|a| a.artis.clone())
                .unwrap_or_else(|| root.bi("Belum ada", "None yet").to_string()),
        ),
        None => (
            crate::stats_view::fmt_durasi(0, bahasa),
            format!("0 {}", root.bi("hari", "days")),
            root.bi("Belum ada", "None yet").to_string(),
        ),
    };
    let hadiah_teks = format!(
        "{} {} · {} {}",
        rewards.unlocked_borders.len(),
        root.bi("Border", "Borders"),
        rewards.unlocked_collectibles.len(),
        root.bi("Stempel", "Stamps")
    );

    let snap_tile = |lbl: &'static str, val: String| {
        div()
            .flex_1()
            .min_w(px(150.0))
            .p_3p5()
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
                    .child(lbl),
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
                    .child(SharedString::from(val)),
            )
    };

    let snapshot_strip = div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_3()
        .child(snap_tile(
            root.bi("Total dengar", "Listening time"),
            jam_dengar,
        ))
        .child(snap_tile(
            root.bi("Streak aktif", "Active streak"),
            streak_teks,
        ))
        .child(snap_tile(
            root.bi("Artis teratas", "Top artist"),
            top_artis_teks,
        ))
        .child(snap_tile(root.bi("Koleksi hadiah", "Rewards"), hadiah_teks));

    // ---- Playlist Pilihan (Pinned Playlists) ----
    let pinned_rows: Vec<_> = if !root.profile_pinned_playlists.is_empty() {
        root.profile_pinned_playlists
            .iter()
            .filter_map(|pid| root.load.playlists.iter().find(|p| p.id == *pid).cloned())
            .take(4)
            .collect()
    } else {
        let mut urut = root.load.playlists.clone();
        if !root.last_played.is_empty() {
            urut.sort_by(|a, b| {
                let la = root.last_played.get(&a.id).copied().unwrap_or(0);
                let lb = root.last_played.get(&b.id).copied().unwrap_or(0);
                lb.cmp(&la).then_with(|| b.id.cmp(&a.id))
            });
        }
        urut.truncate(4);
        urut
    };

    let mut pinned_grid = div().w_full().flex().flex_row().flex_wrap().gap_3();
    if pinned_rows.is_empty() {
        pinned_grid = pinned_grid.child(
            div()
                .w_full()
                .p_4()
                .rounded(theme::r_lg())
                .bg(theme::panel_2())
                .text_size(theme::ts_meta())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(root.bi(
                    "Belum ada playlist. Buat playlist di sidebar untuk ditampilkan di sini.",
                    "No playlists yet. Create one in the sidebar to feature it here.",
                )),
        );
    } else {
        for pl in pinned_rows {
            let pl_open = pl.clone();
            pinned_grid = pinned_grid.child(
                div()
                    .id(SharedString::from(format!("prof-pin-pl-{}", pl.id)))
                    .cursor_pointer()
                    .flex_1()
                    .min_w(px(190.0))
                    .max_w(px(280.0))
                    .p_3()
                    .rounded(theme::r_lg())
                    .bg(theme::panel_2())
                    .hover(|s| s.bg(theme::panel_3()))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.select_playlist(pl_open.clone(), cx);
                    }))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_none()
                            .rounded(theme::r_md())
                            .overflow_hidden()
                            .child(crate::covers::playlist_cover(
                                48.0,
                                pl.id,
                                &pl.name,
                                pl.cover_path.as_deref(),
                                &pl.cover_ids,
                                &pl.cover_mode,
                                &root.covers,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_size(theme::ts_body())
                                    .font_family(theme::font_display())
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::ink())
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .line_clamp(1)
                                    .child(SharedString::from(pl.name.clone())),
                            )
                            .child(
                                div()
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_body())
                                    .text_color(theme::muted())
                                    .child(SharedString::from(format!(
                                        "{} {}",
                                        pl.track_count,
                                        root.bi("lagu", "tracks")
                                    ))),
                            ),
                    ),
            );
        }
    }

    let pin_curator = root.profile_pin_picker_open.then(|| {
        let mut chips = div()
            .w_full()
            .p_3()
            .rounded(theme::r_lg())
            .bg(theme::panel_2())
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_1p5();
        for pl in &root.load.playlists {
            let pid = pl.id;
            let on = root.profile_pinned_playlists.contains(&pid);
            let lbl = if on {
                format!("✓ {}", pl.name)
            } else {
                pl.name.clone()
            };
            chips = chips.child(
                ui::pill(
                    SharedString::from(format!("prof-pin-toggle-{pid}")),
                    lbl,
                    on,
                )
                .on_click(cx.listener(move |this, _, _w, cx| {
                    if let Some(pos) = this.profile_pinned_playlists.iter().position(|x| *x == pid)
                    {
                        this.profile_pinned_playlists.remove(pos);
                    } else if this.profile_pinned_playlists.len() < 4 {
                        this.profile_pinned_playlists.push(pid);
                    } else {
                        this.show_toast(
                            this.bi(
                                "Maksimal 4 playlist pilihan di profil",
                                "Up to 4 featured playlists on your profile",
                            ),
                            crate::model::ToastKind::Info,
                        );
                    }
                    simpan_pinned_playlists(this);
                    this.push_public_profile_async();
                    cx.notify();
                })),
            );
        }
        chips
    });

    // ---- Title Event (selectable chips dari collectible/border yang terbuka) ----
    let mut title_opsi: Vec<String> = Vec::new();
    for id in rewards
        .unlocked_collectibles
        .iter()
        .chain(rewards.unlocked_borders.iter())
    {
        let (kind, year) = parse_reward_id(id);
        let label = label_title_bersih(kind, year);
        if !title_opsi.contains(&label) {
            title_opsi.push(label);
        }
    }

    let mut title_row = div().flex().flex_row().flex_wrap().gap_2().child(
        ui::pill(
            "prof-title-none",
            root.bi("Tanpa Title", "No Title"),
            root.profile_equipped_title.is_none(),
        )
        .on_click(cx.listener(|this, _, _w, cx| {
            this.profile_equipped_title = None;
            let _ = kaset_core::db::set_setting(&this.state.db, "profile.equipped_title", "");
            this.push_public_profile_async();
            cx.notify();
        })),
    );
    for (idx, title_lbl) in title_opsi.iter().enumerate() {
        let on = root.profile_equipped_title.as_deref() == Some(title_lbl.as_str());
        let val = title_lbl.clone();
        title_row = title_row.child(
            ui::pill(
                SharedString::from(format!("prof-title-{idx}")),
                title_lbl.clone(),
                on,
            )
            .on_click(cx.listener(move |this, _, _w, cx| {
                this.profile_equipped_title = Some(val.clone());
                let _ = kaset_core::db::set_setting(&this.state.db, "profile.equipped_title", &val);
                this.push_public_profile_async();
                cx.notify();
            })),
        );
    }

    // ---- Profile Borders ----
    let mut katalog: Vec<(String, String)> = CATALOG_REWARDS
        .iter()
        .map(|&(kind, year, desc_id, desc_en)| {
            (
                format!("border_{kind}_{year}"),
                ui::bi(bahasa, desc_id, desc_en).to_string(),
            )
        })
        .collect();
    let dev_desc = root.bi("Border eksklusif Dev", "Dev exclusive border");
    for (bid, desc) in [
        (kaset_core::seasonal_event::BORDER_DEV_VOYAGER, dev_desc),
        (kaset_core::seasonal_event::BORDER_DEV_KAORI, dev_desc),
    ] {
        if rewards.unlocked_borders.iter().any(|b| b == bid) {
            katalog.push((bid.to_string(), desc.to_string()));
        }
    }

    let mut borders_grid = div().flex().flex_row().flex_wrap().gap(px(12.0));
    let tanpa_aktif = equipped.is_none();
    let status_none: String = if tanpa_aktif {
        root.bi("Terpasang", "Equipped")
    } else {
        root.bi("Tanpa border", "No border")
    }
    .to_string();
    borders_grid = borders_grid.child(
        kartu_border(
            "prof-border-none".into(),
            avatar_with_border(&initials, foto.clone(), None, 92.0, BorderAnim::DIAM, false),
            "Default".into(),
            status_none,
            root.bi("Cakram polos", "Plain disc").into(),
            tanpa_aktif,
            true,
            false,
            theme::accent(),
        )
        .when(!tanpa_aktif, |el| {
            el.on_click(cx.listener(|this, _, _w, cx| {
                let _ = kaset_core::seasonal_event::set_equipped_border(&this.state.db, None);
                invalidasi_cache_seasonal();
                this.profile_rewards =
                    kaset_core::seasonal_event::get_profile_rewards(&this.state.db);
                this.push_public_profile_async();
                cx.notify();
            }))
        }),
    );
    for (bid, desc) in katalog {
        let unlocked = rewards.unlocked_borders.iter().any(|b| b == &bid);
        let active = equipped.as_deref() == Some(bid.as_str());
        let (kind, year) = parse_reward_id(&bid);
        let accent = event_accent_hsla(kind);
        let status = if active {
            root.bi("Terpasang", "Equipped")
        } else if unlocked {
            root.bi("Pasang", "Equip")
        } else {
            root.bi("Terkunci · 100 pts", "Locked · 100 pts")
        };
        let bid_click = bid.clone();
        let kartu = kartu_border(
            format!("prof-{bid}"),
            avatar_with_border(
                &initials,
                foto.clone(),
                Some(&bid),
                92.0,
                BorderAnim::DIAM,
                !unlocked,
            ),
            label_title_bersih(kind, year),
            status.into(),
            desc,
            active,
            unlocked,
            is_dev_border(&bid),
            accent,
        );
        borders_grid = borders_grid.child(if unlocked && !active {
            kartu
                .on_click(cx.listener(move |this, _, _w, cx| {
                    let _ = kaset_core::seasonal_event::set_equipped_border(
                        &this.state.db,
                        Some(&bid_click),
                    );
                    invalidasi_cache_seasonal();
                    this.profile_rewards =
                        kaset_core::seasonal_event::get_profile_rewards(&this.state.db);
                    this.push_public_profile_async();
                    cx.notify();
                }))
                .into_any_element()
        } else {
            kartu.into_any_element()
        });
    }

    // ---- Collectible Showcase ----
    let mut koleksi: Vec<String> = CATALOG_REWARDS
        .iter()
        .map(|&(kind, year, _, _)| format!("collectible_{kind}_{year}"))
        .collect();
    for cid in [
        kaset_core::seasonal_event::COLLECTIBLE_DEV_PLATE,
        kaset_core::seasonal_event::COLLECTIBLE_DEV_KAORI,
    ] {
        if rewards.unlocked_collectibles.iter().any(|c| c == cid) {
            koleksi.push(cid.to_string());
        }
    }
    let mut collectibles_grid = div().flex().flex_row().flex_wrap().gap(px(10.0));
    for cid in koleksi {
        let unlocked = rewards.unlocked_collectibles.iter().any(|c| c == &cid);
        let featured = rewards.featured_collectibles.iter().any(|f| f == &cid);
        let (kind, _) = parse_reward_id(&cid);
        let accent = event_accent_hsla(kind);
        let cid_click = cid.clone();

        let mut item = div()
            .id(SharedString::from(format!("prof-{cid}")))
            .p_3()
            .min_h(px(48.0))
            .rounded(theme::r_lg())
            .bg(theme::panel_2())
            .when(featured, |el| el.border_2().border_color(accent))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .opacity(if unlocked { 1.0 } else { 0.65 })
            .child(tape_stamp(&cid, unlocked))
            .child(
                div()
                    .text_size(theme::ts_label())
                    .font_family(theme::font_body())
                    .text_color(if featured {
                        accent
                    } else if unlocked {
                        theme::muted()
                    } else {
                        theme::dim()
                    })
                    .child(if featured {
                        root.bi("Dipajang ✓", "Featured ✓")
                    } else if unlocked {
                        root.bi("Klik untuk pajang", "Click to feature")
                    } else {
                        root.bi("Terkunci · 40 pts", "Locked · 40 pts")
                    }),
            );

        if unlocked {
            item = item
                .cursor_pointer()
                .hover(|s| s.bg(theme::panel_3()))
                .on_click(cx.listener(move |this, _, _w, cx| {
                    let mut cur = this.profile_rewards.featured_collectibles.clone();
                    if let Some(pos) = cur.iter().position(|x| x == &cid_click) {
                        cur.remove(pos);
                    } else if cur.len() < MAX_FEATURED_COLLECTIBLES {
                        cur.push(cid_click.clone());
                    }
                    let _ =
                        kaset_core::seasonal_event::set_featured_collectibles(&this.state.db, &cur);
                    this.profile_rewards =
                        kaset_core::seasonal_event::get_profile_rewards(&this.state.db);
                    this.push_public_profile_async();
                    cx.notify();
                }));
        }

        collectibles_grid = collectibles_grid.child(item);
    }

    let profile_tabs = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            ui::pill(
                "my-prof-tab-overview",
                root.bi("Ringkasan", "Overview"),
                root.social.my_profile_tab == crate::social_state::ProfileTab::Overview,
            )
            .on_click(cx.listener(|this, _, _w, cx| {
                this.social.my_profile_tab = crate::social_state::ProfileTab::Overview;
                cx.notify();
            })),
        )
        .child(
            ui::pill(
                "my-prof-tab-posts",
                SharedString::from(format!(
                    "{} ({})",
                    root.bi("Postingan", "Posts"),
                    root.social.my_posts.len()
                )),
                root.social.my_profile_tab == crate::social_state::ProfileTab::Posts,
            )
            .on_click(cx.listener(|this, _, _w, cx| {
                this.social.my_profile_tab = crate::social_state::ProfileTab::Posts;
                this.refresh_my_social_async();
                cx.notify();
            })),
        );

    let mut page = div()
        .id("profile-scroll")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .p_2()
        .pb_8()
        .flex()
        .flex_col()
        .gap_6()
        .child(hero)
        .child(snapshot_strip)
        .child(profile_tabs);

    if root.social.my_profile_tab == crate::social_state::ProfileTab::Posts {
        if !root.auth.masuk() {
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
                    .child(
                        div()
                            .text_size(theme::ts_title())
                            .font_family(theme::font_display())
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme::ink())
                            .child(root.bi(
                                "Masuk untuk melihat postinganmu",
                                "Sign in to view your posts",
                            )),
                    )
                    .child(
                        div()
                            .max_w(px(400.0))
                            .text_center()
                            .text_size(theme::ts_meta())
                            .text_color(theme::muted())
                            .child(root.bi(
                                "Masuk dengan Google agar postingan Sosial tampil di halaman profilmu.",
                                "Sign in with Google so your Social posts appear on your profile.",
                            )),
                    )
                    .child(
                        ui::primary(
                            "my-prof-posts-signin",
                            root.bi("Masuk dengan Google", "Sign in with Google"),
                        )
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.mulai_login_google(cx);
                        })),
                    ),
            );
        } else if root.social.my_posts.is_empty() {
            page = page.child(ui::empty_state(
                root.bi("Belum ada postingan", "No posts yet"),
                root.bi(
                    "Buka tab Sosial di sidebar untuk membagikan lagu atau catatan singkat.",
                    "Open Social in the sidebar to share a track or short note.",
                ),
            ));
        } else {
            let mut posts_col = div().flex().flex_col().gap_3();
            for (idx, post) in root.social.my_posts.iter().enumerate() {
                posts_col = posts_col.child(crate::social_view::render_post_card(
                    "my-prof", idx, post, root, cx,
                ));
            }
            page = page.child(posts_col);
        }
        return page;
    }

    page.child(
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(judul_seksi(
                        root.bi("Playlist pilihan", "Featured playlists"),
                        root.bi(
                            "Hingga 4 playlist yang dipajang di profilmu",
                            "Up to 4 playlists showcased on your profile",
                        ),
                    ))
                    .when(!root.load.playlists.is_empty(), |el| {
                        el.child(
                            ui::pill(
                                "prof-pin-curate",
                                if root.profile_pin_picker_open {
                                    root.bi("Selesai", "Done")
                                } else {
                                    root.bi("Pilih playlist", "Pick playlists")
                                },
                                root.profile_pin_picker_open,
                            )
                            .on_click(cx.listener(
                                |this, _, _w, cx| {
                                    this.profile_pin_picker_open = !this.profile_pin_picker_open;
                                    cx.notify();
                                },
                            )),
                        )
                    }),
            )
            .children(pin_curator)
            .child(pinned_grid),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(judul_seksi(
                root.bi("Title event", "Event titles"),
                root.bi(
                    "Pilih gelar dari event musiman atau hadiah Dev yang sudah terbuka",
                    "Choose a title from your unlocked seasonal or Dev rewards",
                ),
            ))
            .child(title_row),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(judul_seksi(
                root.bi("Atur border", "Profile borders"),
                root.bi(
                    "Pilih bingkai avatar — pratinjau langsung memakai fotomu",
                    "Choose an avatar frame — live preview using your photo",
                ),
            ))
            .child(borders_grid),
    )
    .child(
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(judul_seksi(
                root.bi("Koleksi stempel pita", "Tape stamp collection"),
                root.bi(
                    "Pajang hingga 3 stempel event di kartu profilmu",
                    "Feature up to 3 event stamps on your profile card",
                ),
            ))
            .child(collectibles_grid),
    )
}

/// Kartu pilih border Clean Modern: pratinjau avatar di atas, nama + status + keterangan.
#[allow(clippy::too_many_arguments)]
fn kartu_border(
    id: String,
    avatar: Div,
    nama: String,
    status: String,
    ket: String,
    active: bool,
    unlocked: bool,
    is_dev: bool,
    accent: Hsla,
) -> gpui::Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .relative()
        .w(px(168.0))
        .p(px(14.0))
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
        .when(active, |el| el.border_2().border_color(accent))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(8.0))
        .when(unlocked && !active, |el| {
            el.cursor_pointer().hover(|s| s.bg(theme::panel_3()))
        })
        .when(is_dev, |el| {
            el.child(
                div()
                    .absolute()
                    .top(px(8.0))
                    .right(px(8.0))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(theme::r_pill())
                    .bg(accent.opacity(0.18))
                    .text_size(px(9.5))
                    .font_family(theme::font_body())
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(accent)
                    .child("DEV"),
            )
        })
        .child(div().py(px(8.0)).child(avatar))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(3.0))
                .child(
                    div()
                        .w_full()
                        .text_center()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_display())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::ink())
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(nama),
                )
                .child(
                    div()
                        .w_full()
                        .text_center()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(if active || unlocked {
                            accent
                        } else {
                            theme::muted()
                        })
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(status),
                )
                .child(
                    div()
                        .w_full()
                        .text_center()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::dim())
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(ket),
                ),
        )
}

/// Catat interaksi harian (like / tambah lagu ke playlist) untuk Daily Quest #3.
pub fn catat_interaksi_harian(db: &kaset_core::db::Db) {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let tz_min = chrono::Local::now().offset().local_minus_utc() / 60;
    let _ = kaset_core::seasonal_event::record_daily_interaction(db, now_ms, tz_min);
    invalidasi_cache_seasonal();
}

/// Ambil slug musim aktif untuk ikon/tema jendela (`None` bila nonaktif).
pub fn aktif_season_slug(db: &kaset_core::db::Db) -> Option<String> {
    let cfg = kaset_core::seasonal_event::load_seasonal_settings(db);
    if !cfg.enabled || !cfg.theme_override {
        return None;
    }
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let tz_min = chrono::Local::now().offset().local_minus_utc() / 60;
    kaset_core::seasonal_event::evaluate_seasonal_events(db, now_ms, tz_min, "id")
        .ok()
        .and_then(|res| res.active_events.into_iter().next())
        .map(|ev| ev.kind.slug().to_string())
}

impl Root {
    /// Terapkan ikon jendela/taskbar musiman pada HWND utama (Windows).
    #[cfg(target_os = "windows")]
    pub(crate) fn aktifkan_icon_musiman_window(&self, window: &gpui::Window) {
        let slug = aktif_season_slug(&self.state.db);
        crate::platform::pasang_icon_musiman(window, slug.as_deref());
    }

    #[cfg(not(target_os = "windows"))]
    pub(crate) fn aktifkan_icon_musiman_window(&self, _window: &gpui::Window) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_event_biasa_terurai_jadi_jenis_dan_tahun() {
        assert_eq!(parse_reward_id("border_winter_2026"), ("winter", "2026"));
        assert_eq!(
            parse_reward_id("collectible_ramadhan_2026"),
            ("ramadhan", "2026")
        );
    }

    #[test]
    fn id_dev_tetap_utuh_dan_tidak_bertabrakan() {
        assert_eq!(parse_reward_id("border_dev_voyager"), ("dev_voyager", ""));
        assert_eq!(parse_reward_id("border_dev_kaori"), ("dev_kaori", ""));
        assert_eq!(parse_reward_id("collectible_dev_plate"), ("dev_plate", ""));
        assert_eq!(parse_reward_id("collectible_dev_kaori"), ("dev_kaori", ""));
    }

    #[test]
    fn border_dev_punya_spek_sendiri() {
        let v = crate::border_spec::spec_for(parse_reward_id("border_dev_voyager").0).unwrap();
        let k = crate::border_spec::spec_for(parse_reward_id("border_dev_kaori").0).unwrap();
        assert_eq!(v.id, "dev_voyager");
        assert_eq!(k.id, "dev_kaori");
    }

    #[test]
    fn nama_border_dan_inisial() {
        assert_eq!(nama_border("border_winter_2026"), "WINTER '26");
        assert_eq!(nama_border("border_dev_voyager"), "VOYAGER");
        assert_eq!(nama_border("border_dev_kaori"), "KAORI");
        assert!(is_dev_border("border_dev_voyager"));
        assert!(is_dev_border("border_dev_kaori"));
        assert!(!is_dev_border("border_winter_2026"));
        assert_eq!(inisial("kaset listener"), "KL");
        assert_eq!(inisial("   "), "K");
    }
}
