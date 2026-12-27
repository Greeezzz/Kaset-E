# Kaset Desktop Clean Modern Redesign (Tahap 1) — Design Specification

Date: 2026-12-27
Status: Approved (Executing Layer 1)
Target: `crates/kaset-desktop` (GPUI) + `crates/kaset-core` (stats aggregation & profile settings)
Visual References:
- Interactive Desktop Prototype: `docs/kaset_desktop_clean_mockup.html`
- Android 10-Screen Clean Modern Reference (user-provided)
- Analytics Dashboard Reference for Stats View (user-provided)

---

## 1. Intent & Why

Kaset Desktop (`crates/kaset-desktop`) currently uses the Endfield tactical aesthetic: 2px sharp corners (`r_micro`), 1px solid dividers everywhere, corner brackets (`ui::bracketed`), background grid lines, `Barlow Condensed` + `IBM Plex Mono`, and pervasive ALL-CAPS labels. While distinctive in screenshots, across a wide desktop monitor it feels rigid, noisy, and fatiguing for multi-hour daily listening.

This project transforms Kaset Desktop into a **Clean Modern** desktop music player that:
1. Eliminates harsh borders, chamfers, brackets, grid noise, and forced ALL-CAPS in favor of calm **floating tonal panels** (`16px` radius, `10px` gaps) and clean sans-serif typography (`Plus Jakarta Sans` + `Inter`).
2. Preserves Kaset's unmistakable soul: warm yellow accent (`#F2C900` dark / `#7A5C00` light text), warm paper Light mode (**Kertas** `#E9E7E0` / `#FFFFFF`), modern sleek **Dek Kaset**, 3-level synced lyrics with a 3px yellow active bar, seasonal events, and **Profile Borders**.
3. Fixes real daily-use pain points identified by the owner:
   - Non-fullscreen lyrics (`lyrics_view.rs`) previously looked boxed-in with wide empty left/right margins; now they fill the floating stage panel edge-to-edge (aligned cleanly with the cover header, zero wasted side gutters).
   - Collaborating artists (especially game OSTs like *"Wuthering Waves & Fleet Snowfluff"* or *"Rex Orange County & Daniel Caesar"*) fragmented artist stats into dozens of entries; now `kaset-core` aggregates stats by primary artist while keeping raw track metadata intact.
   - The Statistik screen upgrades to a modern analytics dashboard inspired by the owner's reference (4 large KPIs, vertical bar chart + top artists, yellow Kaset Insight card from real local data, Weekday x Hour heatmap, and Top Tracks).
   - The Profile page evolves from a bare border-switcher into a real listener profile (Avatar + Border, Bio, selectable Event Title, stats summary, pinned playlists, and Border/Collectible gallery) ready to plug into Supabase social features in Stage 2.

---

## 2. Goals, Non-Goals & Anti-Goals

### Goals
- Complete Clean Modern visual overhaul across all Desktop GPUI surfaces in both **Dark (Clean)** and **Light (Kertas)** themes, meeting WCAG 2.2 AA contrast (>= 4.5:1 normal text, >= 3:1 large text & focus indicators).
- Floating 3-column shell (Top Bar, Left Sidebar, Main Stage, Right Panel) + detached floating Bottom Player Bar (`16px` radius, `10px` gaps on neutral canvas).
- Full-bleed, full-width non-fullscreen Stage Lyrics (`lyrics_view.rs`) with zero empty left/right gutters, ambient cover gradient, smooth top/bottom fade, and optional auto-hide of Right Panel.
- Clean Modern styling for all recent PR features: Desktop Mini-Player compact & expanded lyrics modes (`mini_player.rs` from PR #45), Statistik PNG export trigger (`stats_view.rs` from PR #46), and zero breakage to `quote_card.rs` / `statistik_gambar.rs` PNG output.
- Primary-artist normalization (`artis_utama`) in `crates/kaset-core/src/db/stats.rs` + Weekday x Hour matrix (`per_hari_jam`) for the upgraded Statistik dashboard.
- Full local Profile page (`seasonal_ui.rs`) with Bio, selectable Event Title, stats snapshot, Pinned Playlists (stored in SQLite settings), and Border/Collectible gallery.

### Non-Goals (Deferred to Later Stages)
- **Android Clean Modern redesign** (Stage 3; zero visual changes to `android-native/` in this project).
- **Supabase social schema / public profiles / QR profile sharing / Follow / Search users / Posts** (Stage 2, using `/supabase` skill). No Supabase migrations or `auth_sync.rs` cloud schema changes in Stage 1.
- **Redesigning PNG export renderers** (`quote_card.rs`, `statistik_gambar.rs`): keep existing embedded font files (`BarlowCondensed-Bold.ttf`, `IBMPlexSans-Variable.ttf`, `IBMPlexMono-Medium.ttf`) untouched so PNG outputs and all existing tests remain 100% green.
- **Changing `kaset-core::i18n` canonical strings destructively**: Android and unit tests (`i18n::tests::terjemahan_utama_berbeda`) currently assert uppercase `"BERANDA"` / `"HOME"`. Desktop applies presentation casing locally without breaking Android or `kaset-core` tests.

### Anti-Goals
- Do NOT break keyboard navigation (`ui::tombol_kb`, `Tab`/`Shift+Tab`, `Enter`/`Space`, `Escape`, focus rings).
- Do NOT degrade GPUI scroll/render performance (keep `Entity<TrackList>`, `uniform_list`, and zero SQLite queries per frame).
- Do NOT fabricate statistics, deltas, or insights — every number and insight sentence in Statistik & Profile must derive from real local SQLite `Statistik` data (or show a calm empty state when zero listening data exists).
- Do NOT strip Kaset's identity into a generic clone: keep `#F2C900`, Kertas warm paper theme, sleek Cassette Deck, and Profile Borders prominent.

---

## 3. Technical Constraints

1. **GPUI 0.2.2 capabilities & mandatory guardrails:**
   - Supports `rounded(px(...))`, `rounded_full()`, `linear_gradient`, `opacity()`, `shadow(...)` / `BoxShadow`, `border_l(px(3.0))`, `overflow_hidden()`.
   - Does NOT support CSS `backdrop-filter`, `clip-path`, or CSS `mask-image`. Top/bottom fade on lyrics uses overlaid absolute `linear_gradient` fade strips (already proven in `mini_player.rs` and `lyrics_fullscreen.rs`).
   - **FORBIDDEN: `.text_ellipsis()` anywhere in `crates/kaset-desktop`** (known char-boundary panic bug in `gpui-0.2.2` on Windows with multi-byte UTF-8 / CJK / emoji). Always use `.overflow_hidden()` + `.whitespace_nowrap()` or `.line_clamp(1)` instead.
   - **Lyrics wrap safety:** Preserve `.flex_shrink_0()` and `.min_w(px(0.0))` on all wrapped lyric rows so lines never overlap vertically.
   - Focus rings (`ui::tombol_kb`) use `border_2()` with border-compensated padding (preserve this mechanism for new rounded/pill button dimensions!).
   - **DirectWrite fonts + CJK/Emoji fallback:** DirectWrite on Windows can silently fail to resolve variable font family names (`theme.rs` validates via `cx.text_system().all_font_names()`). Embed static TTF weights for `Plus Jakarta Sans` (Regular, Medium, SemiBold, Bold) and `Inter` (Regular, Medium, SemiBold, Bold) in `crates/kaset-desktop/assets/fonts/` with clean fallback to `IBM Plex Sans` / `Segoe UI`, AND verify DirectWrite fallback for CJK (JP/CN/KR) and Emoji glyphs (no `□□□` tofu boxes).
   - **Disk-safe build commands:** Always run `cargo clippy` / `cargo test` with `CARGO_INCREMENTAL=0` and `-j 4` to protect Drive C disk space.
   - **Zero SQLite queries per frame:** Listening Snapshot data for the Profile page (`seasonal_ui.rs`) MUST be cached on `Root` state (loaded on view enter / refresh, NEVER queried inside `render_profile_page`).
   - **Cassette Deck geometry safety:** Transitional `r_micro() = 8px` MUST NOT distort internal mechanical parts/reels/windows of `kaset_deck.rs` (explicitly pin mechanical micro-radii in `kaset_deck.rs` where needed).
   - **Legacy Endfield toggles removed:** Remove `Latar Grid`, `Garis Aksen`, and `Garis Sudut Cover` from Desktop Settings and rendering (ignoring any previously persisted `"1"` values in SQLite so upgrading users immediately get Clean Modern without tactical grid/brackets).
2. **Existing font dependencies in `kaset-core`:**
   - `crates/kaset-core/src/quote_card.rs` and `statistik_gambar.rs` use `include_bytes!("../../kaset-desktop/assets/fonts/...")` for `BarlowCondensed-Bold.ttf`, `IBMPlexSans-Variable.ttf`, and `IBMPlexMono-Medium.ttf`. Those files MUST remain in place.
3. **Persistence without SQLite schema migration:**
   - New profile fields (`profile.bio`, `profile.equipped_title`, `profile.pinned_playlists`) and UI preference (`ui.lyrics_autohide_right`) store via existing `db::get_setting` / `db::set_setting` key-value table.
4. **Backward compatibility with `kaset-android-ffi`:**
   - Any new fields added to `kaset_core::db::stats::Statistik` must keep existing fields intact and update `kaset-android-ffi` struct mapping only if needed (ideally additive fields with `#[serde(default)]` or mapped cleanly so `kaset-android-ffi` tests keep passing).

---

## 4. Approaches Considered

| Approach | Summary | Trade-offs | Decision |
|---|---|---|---|
| **A. Layered In-Place Migration** | Upgrade tokens/fonts/UI primitives + `kaset-core` stats first, then floating shell & full-width lyrics, then new Stats dashboard, full Profile page & remaining screens. | Zero code duplication; every layer compiles, passes tests, and is visually inspectable incrementally; low regression risk. | **Selected** |
| **B. Lightweight Token + Shell Restyle Only** | Restyle colors/radius/shell while keeping old Stats and Profile layouts. | Faster, but skips the requested analytics Stats dashboard, collab artist normalization, and full Profile page. | Rejected |
| **C. Parallel V2 UI Module (`src/v2/`)** | Build a second UI tree alongside v1 with a runtime toggle. | Duplicates massive GPUI state/playback/keyboard/drag-drop wiring; high maintenance and sync bugs. | Rejected |

---

## 5. Detailed Design (3 Layers)

### Layer 1: Design Tokens, Typography, Shared UI Primitives & Core Data

#### 1A. Color Tokens (`crates/kaset-desktop/src/theme.rs`)
Keep existing accessor names (`bg()`, `panel()`, `panel_2()`, `panel_3()`, `ink()`, `muted()`, `dim()`, `accent()`, `accent_soft()`, `accent_ink()`, `accent_text()`, `danger()`, `ok()`, `focus_ring()`) and add `canvas()` (outer frame behind floating panels) plus `lyric_near()` / `lyric_far()`.

All token pairs verified WCAG 2.2 AA (>= 4.5:1 normal text):
- **Dark (Clean):**
  - `canvas`: `#08090C` (outer background behind floating panels)
  - `bg` / `panel`: `#14161C` (floating Sidebar, Main Stage, Right Panel)
  - `panel_2` (elevated): `#1D2029` (floating Player Bar, raised cards, KPI cards, dialogs)
  - `panel_3` (hover): `#252936`
  - `ink`: `#F4F5F8` (16.59:1 on `#14161C`)
  - `muted`: `#9DA4B4` (7.24:1 on `#14161C`, 6.51:1 on `#1D2029`)
  - `dim`: `#8B92A3` (5.80:1 on `#14161C`, 5.22:1 on `#1D2029`)
  - `accent`: `#F2C900`, `accent_ink`: `#121317` (11.61:1), `accent_text`: `#F2C900` (11.31:1), `accent_soft`: `rgba(242, 201, 0, 0.16)`
  - `line`: `rgba(244, 245, 248, 0.08)` (hairline only where structurally needed, e.g. subtle table dividers or focus/input boundary — NEVER heavy 1px panel frames)
  - `danger`: `#FCA5A5`, `ok`: `#4ADE80`, `heart`: `#F2C900`
  - `LirikPalette` Dark: `bg #0E1016`, `ink #F4F5F8`, `ink_near #C3C8D4` (11.35:1), `ink_far #8B92A3` (6.10:1), `accent #F2C900`
  - `LirikPalette` Dim Room: `bg #07080C`, `ink #E8EBF0`, `ink_near #A4ACBE` (8.79:1), `ink_far #7F879A` (5.56:1)
- **Light (Kertas Clean):**
  - `canvas`: `#E9E7E0` (warm paper canvas behind floating white panels)
  - `bg` / `panel`: `#FFFFFF`
  - `panel_2` (elevated): `#EFECE4`
  - `panel_3` (hover): `#E5E1D6`
  - `ink`: `#14161A` (18.11:1 on `#FFFFFF`)
  - `muted`: `#525866` (7.13:1 on `#FFFFFF`, 6.04:1 on `#EFECE4`)
  - `dim`: `#5C6270` (6.11:1 on `#FFFFFF`, 5.18:1 on `#EFECE4`)
  - `accent`: `#F2C900`, `accent_ink`: `#14161A` (11.32:1), `accent_text`: `#7A5C00` (6.25:1 on `#FFFFFF`, 5.30:1 on `#EFECE4`), `accent_soft`: `rgba(201, 151, 0, 0.16)`
  - `line`: `rgba(20, 22, 26, 0.08)`
  - `danger`: `#B91C1C`, `ok`: `#15803D`, `heart`: `#D93838`
  - `LirikPalette` Light: `bg #F5F4F0`, `ink #14161A`, `ink_near #383D49` (9.88:1), `ink_far #59606E` (5.74:1), `accent #F2C900`, `accent_text #7A5C00`

#### 1B. Radius & Typography Scale (`theme.rs`)
- **Radius helpers** (replacing uniform `r_micro() = 2px`):
  - `r_sm()` = `8px` (thumbnails, compact pills, badges)
  - `r_md()` = `10px` (buttons, nav items, inputs, list rows)
  - `r_lg()` = `14px` (nested cards, KPI tiles, cover art)
  - `r_panel()` = `16px` (floating shell panels: Top Bar, Sidebar, Main Stage, Right Panel, Player Bar, modals)
  - `r_pill()` = `999px` (primary CTAs, search bar, circular play button, segmented toggles)
  - Keep `r_micro()` returning `8px` as a transitional alias until all call sites are migrated cleanly.
- **Typography:**
  - Embed static TTF weights for `Plus Jakarta Sans` (display/headings/UI) and `Inter` (body/dense tables) in `crates/kaset-desktop/assets/fonts/`.
  - `font_display()` -> `"Plus Jakarta Sans"`, `font_body()` -> `"Inter"`, `font_mono()` -> `"IBM Plex Mono"` (reserved strictly for timestamps/tabular numeric readouts where monospace alignment helps, never decorative labels).
  - Update `ts_label`..`ts_display` (`11.5 / 12.5 / 13.5 / 16 / 22 / 28` px) with comfortable line-heights.
  - Add Desktop helper `ui::sentence_case(s: &str) -> String` that **protects technical acronyms** (`EQ`, `LUFS`, `PNG`, `JSON`, `LRCLIB`, `CSV`, `ID`, `EN`, `OST`, `DEV`, `C-60`, `OTP`, `URL`, `KST`) from blind lowercasing (and prefer explicit clean Desktop labels where natural) so `i18n.rs` strings render cleanly on Desktop while keeping `i18n.rs` 100% backward-compatible with Android and existing unit tests.

#### 1C. Shared UI Primitives (`crates/kaset-desktop/src/ui.rs`)
- Remove tactical `bracketed()` corner brackets (make `bracketed(el)` a no-op pass-through during migration, then delete unused calls).
- Redesign `ui::primary` / `ui::cta` -> pill-shaped (`r_pill()`), `accent()` fill + `accent_ink()` bold text.
- Redesign `ui::ghost` / `ui::toggle` -> tonal rounded (`r_md()`), `panel_2()` fill with hover `panel_3()`, zero 1px outline border at rest; active state uses `accent_soft()` + `accent_text()` (or `accent()` + `accent_ink()` for primary toggles).
- Redesign `ui::section` / `ui::badge` -> clean sentence-case section titles without numbered tactical prefixes (`01 // ...`) and soft tonal pill badges.
- Update `Ukur` focus-ring padding constants so `tombol_kb` focus rings never shift layout with borderless tonal buttons (`border: 0.0`).
- Disable background grid by default (`grid_bg = false` default, remove tactical grid visual clutter from `main.rs`).

#### 1D. Primary Artist Normalization & Enhanced Stats Data (`crates/kaset-core/src/db/stats.rs`)
- Add pure function `pub fn artis_utama(raw: &str) -> &str` (unified across `stats::hitung` and `stats::hitung_rekap_bulanan`, automatically benefiting Desktop, Android FFI, and PNG exports; `catalog::artist::artis_cocok` retains full multi-artist matching so clicking a featured artist still finds collab tracks):
  - Trims whitespace; if empty returns `""`.
  - Checks curated case-insensitive single-entity exception prefixes (`Tyler, The Creator`, `Simon & Garfunkel`, `Earth, Wind & Fire`, `Florence + The Machine`, `Florence and the Machine`, `Mumford & Sons`, `Above & Beyond`, `Hall & Oates`, `Of Monsters and Men`, `Brooks & Dunn`, `Crosby, Stills & Nash`, `Peter, Paul and Mary`, `Foster the People`, `Iron & Wine`, `Tegan and Sara`, `Angus & Julia Stone`) so genuine band names containing `&`/`,`/`and` are NOT split (unless followed by a further collab separator like `feat.`).
  - Splits on the earliest collab separator (case-insensitive where alphabetic): `" feat. "`, `" ft. "`, `" featuring "`, `" feat "`, `" ft "`, `" & "`, `", "`, `" x "`, `" × "`, `" / "`, `" with "`, `"、"`. **Explicitly DO NOT split on `"・"`** (Katakana middle dot inside single names like `テイラー・スウィフト` / `ブルーノ・マーズ`) and **DO NOT split on `" and "`** (too many false-positive band names like `Florence and the Machine`, `Tegan and Sara`, `Of Monsters and Men`).
  - Returns trimmed primary artist slice (falling back to original `raw.trim()` if splitting yields empty).
- In `stats::hitung` and `stats::hitung_rekap_bulanan`:
  - Group `per_artis` by `artis_utama(artis).to_lowercase()` (case-insensitive key) while preserving the highest-frequency / cleanest display casing for `ArtisTeratas.artis`.
  - `total_artis_unik` automatically reflects the deduplicated primary-artist count (staying consistent with `artis_teratas`).
  - Raw `tracks.artist` in SQLite and `LaguTeratas.artis` remain completely untouched (songs still show full collab credits!).
- Add `per_hari_jam: [[i64; 24]; 7]` (Monday=0..Sunday=6 x 0..23 local hour) + `prev_total_ms: Option<i64>` (previous equivalent window total ms for `Hari`/`Minggu`/`Bulan`/`Tahun`, `None` for `Semua`) to `Statistik` so Desktop's new analytics dashboard has real Weekday x Hour heatmap data and real period-over-period delta without extra queries.
- Unit tests in `stats.rs` covering:
  - Game OST collabs (`"Wuthering Waves & Fleet Snowfluff"`, `"HOYO-MiX, Yu-Peng Chen & X"`).
  - Standard collabs (`"Rex Orange County & Daniel Caesar"`, `"Artist A feat. Artist B"`, `"Artist A, Artist B"`).
  - Katakana middle dot preserved (`"テイラー・スウィフト"`, `"ブルーノ・マーズ"` NOT split!).
  - Single-entity exceptions (`"Tyler, The Creator"`, `"Simon & Garfunkel"`, `"Earth, Wind & Fire"`, `"Florence and the Machine"`, `"Mumford & Sons"`).
  - Case-insensitive merging (`"rex orange county"` + `"Rex Orange County"`).
  - `per_hari_jam` weekday/hour bucketing with timezone offset (`tz_offset_min = 420`) and `prev_total_ms` window delta.

---

### Layer 2: Floating Shell, Full-Width Stage Lyrics & Clean Mini-Player

#### 2A. Floating Shell Layout (`main.rs`, `top_bar.rs`, `sidebar.rs`, `right_panel.rs`, `player_bar.rs`)
- **Outer Frame (`main.rs`):** Background `theme::canvas()`, outer padding `10px`, vertical flex with `gap(px(10.0))`:
  1. **Floating Top Bar (`top_bar.rs`):** `h(px(54.0))`, `rounded(r_panel())`, `bg(panel())`, zero `border_b_1`.
     - Left: Sidebar collapse toggle, Brand mark (`26px` rounded `8px` yellow `K` + `Kaset`), Back/Forward history buttons.
     - Center: Pill search field (`r_pill()`, `bg(panel_2())`, `h(px(36.0))`, max-width `460px`).
     - Right: Right Panel toggle, Theme toggle (sun/moon), Profile pill (avatar with live **Profile Border** + display name) that opens a modernized right-anchored Account dropdown (`Buka Profil`, sync status, `Sinkron Sekarang`, `Masuk Google / Email OTP`, `Keluar Akun`), mirrored in `Setelan -> Akun`.
  2. **Floating 3-Column Row (`main.rs`):** `flex_1()`, `min_h(0)`, `gap(px(10.0))`:
     - **Floating Left Sidebar (`sidebar.rs`):** `rounded(r_panel())`, `bg(panel())`, resizable (or collapsible to `68px` icon rail) with a subtle hover-only resize gutter instead of a permanent 1px vertical line.
       - Navigation group (`Beranda`, `Disukai`, `Riwayat`, `Unduhan`, `Statistik`, `Dek Kaset`, `Setelan`): rounded `10px` rows, active row uses `panel_2()` fill + thin `3px` yellow left pill indicator.
       - Playlist group: compact tonal pills (`+ Baru`, `Impor`, `Mix`) + playlist list with `rounded(8px)` mosaic/custom covers.
     - **Floating Main Stage (`main.rs`):** `flex_1()`, `min_w(0)`, `rounded(r_panel())`, `bg(panel())`, `overflow_hidden()`. No forced outer padding when `lyrics_open` is true!
     - **Floating Right Panel (`right_panel.rs` + `queue_panel.rs`):** `w(px(304.0))`, `rounded(r_panel())`, `bg(panel())`.
       - Header uses a soft tonal **segmented pill switcher** (`Diputar` | `Antrean N`) — active tab uses `panel_3()` / `panel()` tonal contrast, NOT a loud full-yellow block.
       - `Diputar` tab: rounded `14px` cover art, track title/artist, quick actions (`Lirik Penuh`, `Kaset`), clickable mini lyrics preview card, and next-up card.
       - `Antrean` tab: clean borderless queue rows, pill controls (`Acak`, `Ulangi`, `Bersihkan`).
  3. **Detached Floating Bottom Player Bar (`player_bar.rs`):** `rounded(r_panel())`, `bg(panel_2())`, `px(16px) py(10px)` — visibly detached from the 3-column workspace above by the `10px` canvas gap.
     - Left: `48px` rounded `10px` cover art, title/artist, Like heart button.
     - Center: Shuffle, Prev, **solid circular Play/Pause button (`40px` `rounded_full`)**, Next, Repeat + clean smooth seekbar (`4px` rounded track, circular thumb on hover) + `tabular` timestamps.
     - Right: Clean icon-only buttons with tooltips (NO `9px` mono sub-labels cluttering the bar!): Lyrics, Fullscreen Lyrics, Queue, Equalizer, Sleep Timer (shows compact pill badge when active), Mode Mini, Mute + smooth Volume slider.

#### 2B. Full-Bleed, Full-Width Non-Fullscreen Stage Lyrics (`lyrics_view.rs`, `lyrics.rs`, `lyrics_fullscreen.rs`)
- When `root.lyrics_open` is true:
  - **Left Sidebar stays visible** (and collapsible to icon rail) so users can jump out of lyrics via sidebar navigation or Back/Forward history cleanly, matching the Desktop prototype.
  - Main Stage renders `lyrics_view::render` **edge-to-edge** (zero outer `px_4 pt_3 pb_2` wrapper clipping).
  - Full ambient cover gradient fills 100% of the rounded stage panel.
  - Right Panel auto-hides on entering lyrics (controllable via `ui.lyrics_autohide_right`, default `true`) and restores its prior state when exiting lyrics; a clean `Antrean` peek button in the lyrics header lets the user toggle the Queue tab anytime.
  - **Zero empty left gutter:** Remove `mx_auto()` in `lyrics_view.rs` so lyrics align flush-left with the cover thumbnail (`20px` horizontal padding) and stretch naturally across normal desktop widths, with a comfortable left-aligned cap (`max_w(px(1100.0))`) for ultrawide monitors. Preserve `.flex_shrink_0()` and `.min_w(px(0.0))` on every wrapped lyric row and NEVER use `.text_ellipsis()`.
  - Top/bottom soft gradient fade overlays (`28px`) so lines never clip abruptly.
  - Typography: 3-level hierarchy using AA-verified colors (`ink`, `ink_near`, `ink_far`) + `3px` yellow left bar on active line; clean pill controls (`Terjemah`, `Aksara`/`Latin`, `Kalibrasi`, `Stiker C-60`, `Antrean`, `Layar Penuh`, `Tutup`).
- Fullscreen Lyrics (`lyrics_fullscreen.rs`): Aligned to the exact same Clean Modern tokens, pill dock, and `Mode Redup` contrast guarantees.

#### 2C. Clean Modern Mini-Player (`mini_player.rs`)
- Preserve both **Compact (420x128)** and **Expanded (420x340, up to 7 lines)** modes from PR #45 + cache-only behavior.
- Upgrade styling to Clean Modern: rounded cover (`10px`), circular Play/Pause, clean tonal hover states, soft accent active band with `3px` left bar, `Plus Jakarta Sans` / `Inter` typography, and remove the harsh top 2px border/1px cover frame.

---

### Layer 3: Clean Analytics Statistik Dashboard, Full Profile Page & Remaining Views

#### 3A. Clean Analytics Statistik Dashboard (`stats_view.rs`)
Inspired by the owner's dark analytics dashboard reference, adapted cleanly to Kaset's `#F2C900` yellow accent and both Dark/Kertas themes:
1. **Top Header Row:** Title `Statistik` + segmented pill range switcher (`Hari ini`, `7 Hari`, `30 Hari`, `1 Tahun`, `Semua`) + clean action buttons (`Arsip Pita`, `Unduh Gambar PNG`, `Impor / Ekspor JSON` menu/row).
2. **Row 1 — 4 Hero KPI Cards (`grid` 4 equal columns, `rounded(14px)`, `bg(panel_2())`):**
   - **Total Waktu Dengar** (large `26px` bold + real period delta pill vs `prev_total_ms` when available, e.g. `+14%` in ok/danger soft pill, omitted on `Semua` or when previous period is 0).
   - **Total Putar** (session plays count).
   - **Lagu & Artis Unik** (e.g. `451 lagu` + subtitle `184 artis utama`).
   - **Streak Aktif** (days + average per active day).
3. **Row 2 — Split Analytics (Left ~60% / Right ~40%):**
   - **Left: Aktivitas Harian / Bulanan Bar Chart** — vertical rounded-top bars (`panel_3()` / subtle tint), peak bar highlighted in solid `#F2C900` with a compact floating pill showing the peak duration above it.
   - **Right: Top Artis (Normalized Collab!)** — clean ranked list with proportional horizontal accent bars showing each primary artist's share of total listening time + play count & track count.
4. **Row 3 — 3-Column Bottom Grid (adapted from reference):**
   - **Left: Kartu Insight Kuning Kaset** (solid `#F2C900` background + `#121317` crisp high-contrast ink in both themes!) — auto-generated purely from real local `Statistik` data (e.g. peak weekday & hour share: *"Puncak dengarmu hari Rabu jam 21:00. 42% waktu dengarmu terjadi di malam hari."*, with a calm onboarding insight if data is empty) + compact visual bar indicator at bottom.
   - **Middle: Heatmap Hari x Jam (Sen..Min x 00..23)** — 7x24 compact rounded cell matrix colored by intensity (`panel_3` -> 4 levels of `#F2C900` / amber in Kertas), plus summary footer (`Jam puncak`, `Hari kerja`, `Setelah 18:00` — all real calculations from `per_hari_jam`).
   - **Right: Lagu Teratas** — clean borderless top 5–8 tracks with rank, title, artist, play count, and duration (replacing the reference's "Ask about this data" AI box with actionable Kaset data).
5. **Arsip Pita Mode:** Keep existing Monthly Recap archive flow, restyled with Clean Modern cards and pills.

#### 3B. Full Listener Profile Page (`seasonal_ui.rs`, ready for Stage 2 Social/DEBAR)
Upgrade `render_profile_page` from a simple border grid into a complete personal profile page:
1. **Profile Header Card (`rounded(16px)`, `bg(panel_2())`):**
   - Large Avatar (`96px`) with live animated **Profile Border** + click/button to edit photo.
   - Display name + **Equipped Event Title** pill (e.g., `Dev Voyager`, `Winter '26`, `Ramadhan '26`, selectable from unlocked collectibles/dev plates; stored in `profile.equipped_title`) + editable **Bio** (single-line or short 120-char bio stored in `profile.bio`).
   - Action buttons: `Edit Profil` (inline/modal edit display name + bio + title selector), `Atur Border`.
2. **Listening Snapshot Strip (3–4 compact tonal stats pills):**
   - Cached on `Root` state (loaded on entering Profile / stats refresh, **0 SQLite queries per frame** inside `render_profile_page`): Total listening hours, Active streak, Top primary artist (`artis_utama`), and Unlocked rewards count (`X Border · Y Collectible`).
3. **Playlist Pilihan (Pinned Playlists):**
   - Horizontal row / 2x2 grid of up to 4 user-pinned playlists (stored as JSON `client_uuid` list in `profile.pinned_playlists`; defaults to top 4 recent playlists if unset, with `+ Pilih Playlist` toggle modal so user can curate what appears on their profile). Clicking opens the playlist directly.
4. **Koleksi & Kustomisasi (Clean Tabs or Sections):**
   - **Title Event:** Selectable chips derived from unlocked seasonal collectibles & dev plates (`Tanpa Title` option included).
   - **Profile Borders:** Clean 3–4 column rounded cards with subtle `2px` yellow border on the equipped border, clear locked/unlocked state.
   - **Collectibles (Stempel Pita):** Clean grid with featured toggle (up to 3 featured).
5. **Social-Ready Extension Point (No dead buttons!):**
   - Do NOT add dead/non-functional "Follow" or "Postingan" buttons in Stage 1. Structure the page into clean modular sections so Stage 2 (Social + QR + Follow) and DEBAR can add `Kartu QR`, `Pengikut`, and `Postingan` cleanly without restructuring the layout.

#### 3C. Remaining Desktop Views & Overlays
- **Home (`home_view.rs`):** Warm greeting, refined Winter/Seasonal card (soft gradient, rounded `16px`, no tactical header bars), quick playlist grid, recent/recommended borderless track rows.
- **Library / Playlist / Favorites / History / Offline (`library_view.rs`):** Soft cover-derived top ambient gradient, `164px` rounded cover, pill `Putar Semua` (yellow) + `Acak` (tonal), pill search/sort controls, borderless track list with tonal hover (`track_list.rs`).
- **Search (`search_view.rs` & `search_dropdown.rs`), Artist (`artist_view.rs`), Cassette Deck (`kaset_deck.rs` + `kaset_mode.rs`), Settings (`settings_view.rs`), Audio EQ (`audio_panel.rs`), Dialogs/Overlays (`overlay.rs`, `dialogs.rs`, `import_dialog.rs`, `mix_dialog.rs`, `quote_dialog.rs`, `otp_dialog.rs`, `toasts.rs`):** All migrated to `r_panel()` / `r_lg()` / `r_md()`, tonal elevation, zero corner brackets, zero 1px hard chrome borders, and clean sentence-case labels.

---

## 6. What's Left to the Builder

- Exact font TTF download/bundling source (Google Fonts SIL OFL `Plus Jakarta Sans` + `Inter` static TTF weights) and DirectWrite family-name verification in `theme::register_fonts`.
- Exact pixel dimensions for responsive width breakpoints in `player_bar.rs` and `stats_view.rs` (handling narrow windows down to ~800px gracefully without clipping).
- Exact wording of auto-generated Insight card edge cases (e.g. tie-breaking when two hours have equal ms, or short-range `< 1h` phrasing in ID/EN).
- Exact decomposition into sequential commits/PRs across Layers 1, 2, and 3 so every step builds and passes `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`.

---

## 7. Verification Criteria

- `cargo fmt --all -- --check` passes cleanly.
- `cargo clippy -p kaset-core -p kaset-desktop -p kaset-android-ffi --all-targets -- -D warnings` passes with 0 warnings.
- `cargo test -p kaset-core --lib` passes (including new `artis_utama` and `per_hari_jam` unit tests + all existing `i18n`, `quote_card`, `statistik_gambar`, `menu_lagu` tests).
- `cargo test -p kaset-desktop` passes.
- `cargo test -p kaset-android-ffi -- --test-threads=1` passes (confirming zero FFI/Android regression).
- Visual smoke test of Desktop app in both **Dark (Clean)** and **Light (Kertas)** modes across Home, Playlist, Full-Width Stage Lyrics, Fullscreen Lyrics, Mini-Player (compact & expanded), Statistik Dashboard, Profile Page, Dek Kaset, and Setelan.
