//! Halaman PENGATURAN (Tahap 5D-1).
//!
//! Satu halaman penuh di area utama (`ActiveView::Settings`), bukan overlay:
//! pengguna bisa membaca diagnostik sambil mengganti tema tanpa kehilangan
//! konteks. Preferensi disimpan lewat `db::get_setting` / `db::set_setting`
//! dengan kunci stabil: `tema` dan `aksen_visual`.

use std::sync::Arc;

use gpui::{div, prelude::*, px, Context, Div, KeyDownEvent, MouseButton, SharedString, Window};

use kaset_core::db;

use crate::model::ToastKind;
use crate::theme;
use crate::ui;
use crate::{files, Root};

/// Angka aktual dari database untuk seksi DIAGNOSTIK.
#[derive(Clone, Default)]
pub struct Diag {
    pub playlists: usize,
    pub tracks: i64,
    pub favorites: usize,
    pub history: i64,
    pub db_path: String,
    pub data_dir: String,
    pub covers_dir: String,
}

pub const KEY_TEMA: &str = "tema";
#[allow(dead_code)]
pub const KEY_AKSEN: &str = "aksen_visual";
pub const KEY_ANIM: &str = "animasi_ui";
#[allow(dead_code)]
pub const KEY_GRID: &str = "latar_grid";
#[allow(dead_code)]
pub const KEY_GARIS: &str = "garis_aksen";
/// `DISCORD RICH PRESENCE`: tampilkan lagu aktif di profil Discord.
pub const KEY_RPC: &str = "discord_rpc";
/// Mode warna aksen: `default`, `event`, atau `custom`.
pub const KEY_ACCENT_MODE: &str = "ui.accent_mode";
/// Warna aksen kustom `#RRGGBB`.
pub const KEY_ACCENT_HEX: &str = "ui.accent_hex";
/// Path gambar latar belakang kustom Desktop.
pub const KEY_WALLPAPER_PATH: &str = "ui.wallpaper_path";
/// Opacity gambar latar belakang kustom (`0.10..=1.00`).
pub const KEY_WALLPAPER_OPACITY: &str = "ui.wallpaper_opacity";
/// Opacity panel UI Desktop (`0.25..=1.00`).
pub const KEY_UI_OPACITY: &str = "ui.panel_opacity";

fn mode_key(m: theme::Mode) -> &'static str {
    match m {
        theme::Mode::Dark => "dark",
        theme::Mode::Light => "light",
    }
}

/// Isi halaman, dipanggil dari `render` area utama.
pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let diag = root.settings_diag.clone().unwrap_or_default();

    let mut page = div()
        .flex_1()
        .min_h(px(0.0))
        .flex()
        .flex_col()
        .gap_4()
        .p_2()
        .pb_8();

    // Header halaman Clean Modern.
    page = page.child(
        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(
                div()
                    .text_size(px(24.0))
                    .line_height(px(28.0))
                    .font_family(theme::font_display())
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(theme::ink())
                    .child(match root.bahasa {
                        kaset_core::i18n::Bahasa::Id => "Setelan",
                        kaset_core::i18n::Bahasa::En => "Settings",
                    }),
            )
            .child(
                div()
                    .text_size(theme::ts_meta())
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child(root.bi(
                        "Tema, tampilan lirik, suara, cadangan, dan diagnostik lokal",
                        "Theme, lyrics display, audio, backups, and local diagnostics",
                    )),
            ),
    );

    // ---- TAMPILAN
    page = page.child(group_label(
        root.bi("Tampilan", "Appearance"),
        root.bi(
            "Tema, bahasa, dan perilaku antarmuka",
            "Theme, language, and interface behavior",
        ),
    ));
    page = page.child(
        ui::surface_card()
            .gap_0()
            .p_0()
            .child(pref_row(
                root.bi("Tema", "Theme"),
                root.bi(
                    "Clean Dark untuk gelap, Kertas untuk tampilan terang yang hangat.",
                    "Clean Dark for dark mode, Paper for a warm light look.",
                ),
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        ui::toggle(
                            "set-dark",
                            "Clean Dark",
                            root.theme_mode == theme::Mode::Dark,
                        )
                        .on_click(
                            cx.listener(|this, _, _window, cx| {
                                this.set_theme(theme::Mode::Dark, cx)
                            }),
                        ),
                    )
                    .child(
                        ui::toggle(
                            "set-light",
                            root.bi("Kertas", "Paper"),
                            root.theme_mode == theme::Mode::Light,
                        )
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.set_theme(theme::Mode::Light, cx)
                        })),
                    ),
            ))
            .child(ui::card_rule())
            .child(render_accent_picker(root, window, cx))
            .child(ui::card_rule())
            .child(render_wallpaper_setting(root, cx))
            .child(ui::card_rule())
            .child(render_ui_opacity_setting(root, cx))
            .child(ui::card_rule())
            .child(pref_row(
                root.bi("Autoplay rekomendasi", "Autoplay recommendations"),
                root.bi(
                    "Putar lagu rekomendasi acak secara otomatis saat playlist habis (Repeat mati).",
                    "Automatically play recommended tracks when your playlist ends (Repeat off).",
                ),
                ui::switch("set-autoplay", root.autoplay_enabled)
                    .on_click(cx.listener(|this, _, _window, cx| this.toggle_autoplay(cx))),
            ))
            .child(ui::card_rule())
            .child(pref_row(
                &ui::sentence_case(root.t(kaset_core::i18n::Kunci::Bahasa)),
                root.bi(
                    "Bahasa label antarmuka. Tidak mengubah judul lagu.",
                    "Interface label language. Does not alter track titles.",
                ),
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        ui::toggle(
                            "set-bahasa-id",
                            "Indonesia",
                            root.bahasa_aktif() == kaset_core::i18n::Bahasa::Id,
                        )
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.set_bahasa(kaset_core::i18n::Bahasa::Id, cx)
                        })),
                    )
                    .child(
                        ui::toggle(
                            "set-bahasa-en",
                            "English",
                            root.bahasa_aktif() == kaset_core::i18n::Bahasa::En,
                        )
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.set_bahasa(kaset_core::i18n::Bahasa::En, cx)
                        })),
                    ),
            ))
            .child(ui::card_rule())
            .child(pref_row(
                root.bi(
                    "Sembunyikan panel kanan saat Lirik",
                    "Hide right panel during Lyrics",
                ),
                root.bi(
                    "Berikan ruang baca lirik penuh secara otomatis ketika membuka tampilan Lirik.",
                    "Automatically maximize lyrics reading space when opening Lyrics view.",
                ),
                ui::switch("set-lyrics-autohide", root.lyrics_autohide_right).on_click(
                    cx.listener(|this, _, _window, cx| this.toggle_lyrics_autohide_right(cx)),
                ),
            ))
            .child(ui::card_rule())
            .child(pref_row(
                root.bi("Animasi antarmuka", "Interface animations"),
                root.bi(
                    "Equalizer, border profil, dan transisi halus. Matikan untuk UI statis.",
                    "Equalizer, profile borders, and smooth transitions. Turn off for static UI.",
                ),
                ui::switch("set-anim", root.animations_enabled)
                    .on_click(cx.listener(|this, _, _window, cx| this.toggle_animations(cx))),
            ))
            .child(ui::card_rule())
            .child(pref_row(
                "Discord Rich Presence",
                root.bi(
                    "Tampilkan lagu yang diputar di profil Discord (Listening to Kaset).",
                    "Show the currently playing track on your Discord profile (Listening to Kaset).",
                ),
                ui::switch("set-rpc", root.rpc_enabled)
                    .on_click(cx.listener(|this, _, _window, cx| this.toggle_discord_rpc(cx))),
            )),
    );

    // ---- SEASONAL EVENTS & HADIAH PROFIL
    let seasonal_cfg = kaset_core::seasonal_event::load_seasonal_settings(&root.state.db);
    let id_mode_label = match seasonal_cfg.include_id_events {
        kaset_core::seasonal_event::RegionalEventMode::Auto => root.bi("Auto (Indo)", "Auto (ID)"),
        kaset_core::seasonal_event::RegionalEventMode::Always => {
            root.bi("Selalu aktif", "Always on")
        }
        kaset_core::seasonal_event::RegionalEventMode::Off => root.bi("Nonaktif", "Off"),
    };

    page = page.child(group_label(
        root.bi("Seasonal events & profil", "Seasonal events & profile"),
        root.bi(
            "Daily quest & event musiman. Foto, border, dan badge diatur di halaman Profil",
            "Daily quests & seasonal events. Manage photo, borders, and badges on Profile",
        ),
    ));
    page = page.child(
        ui::surface_card()
            .gap_0()
            .p_0()
            .child(
                div()
                    .p_3()
                    .child(crate::seasonal_ui::profile_summary_card(root, cx)),
            )
            .child(ui::card_rule())
            .child(pref_row(
                root.bi("Aktifkan seasonal events", "Enable seasonal events"),
                root.bi(
                    "Munculkan event musiman & daily quest otomatis sesuai tanggal.",
                    "Show seasonal events & daily quests automatically by date.",
                ),
                ui::switch("set-seasonal-enabled", seasonal_cfg.enabled).on_click(cx.listener(
                    |this, _, w, cx| {
                        let mut cfg =
                            kaset_core::seasonal_event::load_seasonal_settings(&this.state.db);
                        cfg.enabled = !cfg.enabled;
                        let _ = kaset_core::seasonal_event::save_seasonal_settings(
                            &this.state.db,
                            &cfg,
                        );
                        crate::seasonal_ui::invalidasi_cache_seasonal();
                        this.aktifkan_icon_musiman_window(w);
                        cx.notify();
                    },
                )),
            ))
            .child(ui::card_rule())
            .child(pref_row(
                root.bi("Event Ramadhan & Lebaran", "Ramadan & Eid events"),
                root.bi(
                    "Mode deteksi event regional Indonesia (Auto / Selalu / Mati).",
                    "Regional Indonesia event detection mode (Auto / Always / Off).",
                ),
                div()
                    .id("set-seasonal-id-mode")
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(theme::r_pill())
                    .cursor_pointer()
                    .bg(theme::panel_3())
                    .text_xs()
                    .text_color(theme::ink())
                    .on_click(cx.listener(|this, _, w, cx| {
                        let mut cfg =
                            kaset_core::seasonal_event::load_seasonal_settings(&this.state.db);
                        cfg.include_id_events = match cfg.include_id_events {
                            kaset_core::seasonal_event::RegionalEventMode::Auto => {
                                kaset_core::seasonal_event::RegionalEventMode::Always
                            }
                            kaset_core::seasonal_event::RegionalEventMode::Always => {
                                kaset_core::seasonal_event::RegionalEventMode::Off
                            }
                            kaset_core::seasonal_event::RegionalEventMode::Off => {
                                kaset_core::seasonal_event::RegionalEventMode::Auto
                            }
                        };
                        let _ = kaset_core::seasonal_event::save_seasonal_settings(
                            &this.state.db,
                            &cfg,
                        );
                        crate::seasonal_ui::invalidasi_cache_seasonal();
                        this.aktifkan_icon_musiman_window(w);
                        cx.notify();
                    }))
                    .child(id_mode_label),
            )),
    );

    // ---- AUDIO ENGINE
    let eq_lbl = if root.audio_cfg.eq.enabled {
        kaset_core::audio_dsp::preset(&root.audio_cfg.eq.preset)
            .map_or("Custom", |p| p.label)
            .to_string()
    } else {
        root.bi("Nonaktif", "Off").to_string()
    };
    let trans_lbl = match root.audio_cfg.transisi {
        kaset_core::audio_transisi::ModeTransisi::Crossfade => format!(
            "Crossfade {} {}",
            root.audio_cfg.crossfade_dtk,
            root.bi("dtk", "s")
        ),
        kaset_core::audio_transisi::ModeTransisi::Gapless => "Gapless".to_string(),
        kaset_core::audio_transisi::ModeTransisi::Mati => root.bi("Mati", "Off").to_string(),
    };
    let sfx_lbl = if root.audio_cfg.deck_sfx {
        root.bi("Nyala", "On")
    } else {
        root.bi("Mati", "Off")
    };
    page = page.child(group_label(
        root.bi("Suara", "Audio"),
        root.bi(
            "Volume, EQ, transisi, & suara dek",
            "Volume, EQ, transitions, & deck SFX",
        ),
    ));
    page = page.child(ui::surface_card().gap_0().p_0().child(pref_row(
        root.bi(
            "Volume rata · EQ · Transisi · Suara dek",
            "Normalization · EQ · Transitions · Deck SFX",
        ),
        &format!(
            "{} {} · EQ {} · {} {} · {} {}.",
            root.bi("Normalisasi", "Normalization"),
            root.info_normalisasi(),
            eq_lbl,
            root.bi("Transisi", "Transition"),
            trans_lbl,
            root.bi("Suara dek", "Deck SFX"),
            sfx_lbl,
        ),
        ui::tombol_kb(
            ui::ghost(
                "set-audio",
                root.bi("Buka Pengaturan Suara", "Open Audio Settings"),
            ),
            root,
            ui::Lapisan::Dasar,
            ui::Ukur::GHOST,
            cx,
            |this, _w, cx| this.buka_panel_audio(cx),
        ),
    )));

    // ---- DATA & BACKUP
    page = page.child(group_label(
        root.bi("Data & cadangan", "Data & backup"),
        root.bi(
            "Favorit, playlist, & YouTube Liked",
            "Liked tracks, playlists, & YouTube Liked",
        ),
    ));
    page = page.child(
        ui::surface_card()
            .gap_0()
            .p_0()
            .child(pref_row_bawah(
                "Backup JSON",
                root.bi(
                    "Ekspor seluruh koleksi, impor kembali dari berkas .json.",
                    "Export your full library or restore from a .json backup file.",
                ),
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        ui::ghost(
                            "set-export",
                            root.bi("Ekspor Backup (.JSON)", "Export Backup (.JSON)"),
                        )
                        .on_click(cx.listener(|this, _, _window, cx| this.ekspor_backup(cx))),
                    )
                    .child(
                        ui::ghost(
                            "set-import",
                            root.bi("Impor Backup (.JSON)", "Import Backup (.JSON)"),
                        )
                        .on_click(cx.listener(|this, _, _window, cx| this.impor_backup(cx))),
                    ),
            ))
            .child(ui::card_rule())
            .child(pref_row_bawah(
                root.bi("Sinkron YouTube Liked", "Sync YouTube Liked"),
                root.bi(
                    "Tarik video yang kamu Like di YouTube ke playlist khusus \"YouTube Liked\". Filter: klik untuk memutar Mati / Seimbang / Ketat; Bersihkan non-musik memindai ulang entri yang tersimpan.",
                    "Pull videos you liked on YouTube into a dedicated \"YouTube Liked\" playlist. Click Filter to cycle Off / Balanced / Strict; Clean non-music rescans existing entries.",
                ),
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        ui::toggle(
                            "set-yt-liked-music",
                            format!(
                                "Filter: {}",
                                crate::liked_filter::label_mode_lokal(
                                    root.yt_liked_mode,
                                    root.bahasa_aktif()
                                )
                            ),
                            root.yt_liked_mode.aktif(),
                        )
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.siklus_filter_yt_liked(cx)
                        })),
                    )
                    .child(
                        ui::ghost(
                            "set-yt-liked-bersih",
                            root.bi("Bersihkan non-musik", "Clean non-music"),
                        )
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.pindai_non_musik_liked(None, cx)
                        })),
                    )
                    .child(
                        ui::primary(
                            "set-yt-liked-sync",
                            if root.yt_liked_syncing {
                                root.bi("Menyinkronkan…", "Syncing…")
                            } else {
                                root.bi("Sinkronkan sekarang", "Sync now")
                            },
                        )
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.mulai_sync_youtube_liked(cx)
                        })),
                    ),
            ))
            .when_some(root.yt_liked_status.as_ref(), |el, st| {
                el.child(ui::card_rule()).child(
                    div()
                        .px_4()
                        .py_2()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::accent_text())
                        .child(SharedString::from(st.clone())),
                )
            })
            .when_some(root.yt_liked_error.as_ref(), |el, err| {
                el.child(ui::card_rule()).child(
                    div()
                        .px_4()
                        .py_2()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::danger())
                        .child(SharedString::from(err.clone())),
                )
            }),
    );

    // ---- PEMBARUAN
    page = page.child(group_label(
        root.t(kaset_core::i18n::Kunci::Pembaruan),
        root.bi(
            "Rilis GitHub resmi + verifikasi SHA-256",
            "Official GitHub releases + SHA-256 verification",
        ),
    ));
    page = page.child(
        ui::surface_card().gap_0().p_0().child(pref_row_bawah(
            &format!(
                "{} {}",
                root.bi("Versi", "Version"),
                env!("CARGO_PKG_VERSION")
            ),
            root.bi(
                "Pemeriksaan pembaruan hanya dari repo resmi.",
                "Update checks only contact the official repository.",
            ),
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(
                    ui::ghost(
                        "set-cek-update",
                        ui::sentence_case(root.t(kaset_core::i18n::Kunci::CekPembaruan)),
                    )
                    .on_click(cx.listener(|this, _, _window, cx| this.cek_pembaruan(cx))),
                )
                .child(
                    ui::ghost(
                        "set-buka-rilis",
                        ui::sentence_case(root.t(kaset_core::i18n::Kunci::BukaRilis)),
                    )
                    .on_click(cx.listener(|this, _, _window, cx| this.buka_halaman_rilis(cx))),
                ),
        )),
    );
    if root.update_busy || root.update_status.is_some() || root.update_info.is_some() {
        page = page.child(update_card(root, cx));
    }

    // ---- PENYIMPANAN OFFLINE
    page = page.child(group_label(
        root.bi("Penyimpanan offline", "Offline storage"),
        root.bi("Bisa diputar tanpa internet", "Playable without internet"),
    ));
    page = page.child(
        ui::surface_card().gap_0().p_0().child(pref_row(
            &format!(
                "{} {} · {}",
                root.offline_snap_ref().jumlah(),
                root.bi("lagu", "tracks"),
                crate::offline_manager::format_ukuran(root.offline_snap_ref().total_bytes)
            ),
            root.bi(
                "Hapus semua menghapus file audio + baris database sekaligus.",
                "Delete all removes both audio files and database entries.",
            ),
            ui::ghost(
                "set-offline-clear",
                root.bi("Hapus semua unduhan", "Delete all downloads"),
            )
            .on_click(cx.listener(|this, _, _window, cx| this.hapus_semua_unduhan_konfirmasi(cx))),
        )),
    );

    // ---- DIAGNOSTIK
    page = page.child(group_label(
        root.bi("Diagnostik", "Diagnostics"),
        root.bi(
            "Angka aktual dari database lokal",
            "Live counts from your local database",
        ),
    ));
    page = page.child(
        ui::surface_card()
            .gap_0()
            .p_0()
            .child(diag_line(
                root.bi("Playlist", "Playlists"),
                format!("{}", diag.playlists),
            ))
            .child(ui::card_rule())
            .child(diag_line(
                root.bi("Total lagu tersimpan", "Total saved tracks"),
                format!("{}", diag.tracks),
            ))
            .child(ui::card_rule())
            .child(diag_line(
                root.bi("Disukai", "Liked"),
                format!("{}", diag.favorites),
            ))
            .child(ui::card_rule())
            .child(diag_line(
                root.bi("Riwayat putar", "Play history"),
                format!("{}", diag.history),
            ))
            .child(ui::card_rule())
            .child(diag_line("Database", diag.db_path))
            .child(ui::card_rule())
            .child(diag_line(
                root.bi("Folder data", "Data folder"),
                diag.data_dir,
            ))
            .child(ui::card_rule())
            .child(diag_line(
                root.bi("Cache cover", "Cover cache"),
                diag.covers_dir,
            ))
            .child(ui::card_rule())
            .child(diag_line(
                "Resolver",
                root.bi(
                    "yt-dlp eksternal + circuit breaker",
                    "external yt-dlp + circuit breaker",
                )
                .into(),
            )),
    );

    div()
        .id("settings-scroll")
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .child(page)
}

/// Kartu notifikasi pembaruan gaya Endfield: versi, catatan rilis, status.
fn update_card(root: &Root, cx: &mut Context<Root>) -> Div {
    let mut c = div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .bg(theme::panel())
        .border_1()
        .border_color(theme::accent_text())
        .child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::accent_text())
                .child(SharedString::from(
                    root.update_info
                        .as_ref()
                        .map(|i| {
                            format!(
                                "{} {} -> {}",
                                root.t(kaset_core::i18n::Kunci::VersiTerbaru),
                                i.versi_sekarang,
                                i.versi_terbaru
                            )
                        })
                        .unwrap_or_else(|| {
                            root.t(kaset_core::i18n::Kunci::CekPembaruan).to_string()
                        }),
                )),
        );
    if let Some(i) = root.update_info.as_ref().filter(|i| i.tersedia) {
        let ringkas: String = i.catatan.lines().take(6).collect::<Vec<_>>().join(
            "
",
        );
        if !ringkas.trim().is_empty() {
            c = c.child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::muted())
                    .child(SharedString::from(ringkas)),
            );
        }
        c = c.child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(
                    ui::ghost(
                        "update-unduh",
                        ui::sentence_case(root.t(kaset_core::i18n::Kunci::UnduhPasang)),
                    )
                    .on_click(cx.listener(|this, _, _window, cx| this.unduh_pembaruan(cx))),
                )
                .child(
                    ui::ghost(
                        "update-rilis",
                        ui::sentence_case(root.t(kaset_core::i18n::Kunci::BukaRilis)),
                    )
                    .on_click(cx.listener(|this, _, _window, cx| this.buka_halaman_rilis(cx))),
                ),
        );
        if i.checksum.is_none() {
            c = c.child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::danger())
                    .child(root.bi(
                        "Checksum SHA-256 tidak tersedia — unduhan dinonaktifkan.",
                        "SHA-256 checksum unavailable — download disabled.",
                    )),
            );
        }
    }
    if let Some(st) = root.update_status.as_ref() {
        c = c.child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .child(SharedString::from(st.clone())),
        );
    }
    c
}

fn group_label(title: &str, hint: &str) -> Div {
    div()
        .flex()
        .flex_row()
        .items_baseline()
        .justify_between()
        .gap_3()
        .pt_2()
        .child(
            div()
                .flex_none()
                .text_size(theme::ts_title())
                .font_family(theme::font_display())
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme::ink())
                .child(SharedString::from(ui::sentence_case(title))),
        )
        .child(
            div()
                .min_w(px(0.0))
                .text_right()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(SharedString::from(hint.to_string())),
        )
}

/// Satu baris preferensi di dalam `.surface-card`: judul + deskripsi, kontrol kanan.
/// Seperti `pref_row`, tetapi kontrolnya di baris sendiri di bawah deskripsi;
/// dipakai bila tombolnya terlalu banyak untuk berdampingan dengan teks.
fn pref_row_bawah(judul: &str, desc: &str, kontrol: impl IntoElement) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .px_4()
        .py_3()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(theme::ts_body())
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .child(SharedString::from(judul.to_string())),
                )
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(SharedString::from(desc.to_string())),
                ),
        )
        .child(kontrol)
}

fn pref_row(judul: &str, desc: &str, kontrol: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_4()
        .px_4()
        .py_3()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .min_w(px(240.0))
                .flex_1()
                .child(
                    div()
                        .text_size(theme::ts_body())
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .child(SharedString::from(judul.to_string())),
                )
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(SharedString::from(desc.to_string())),
                ),
        )
        .child(div().flex_none().child(kontrol))
}

fn diag_line(key: &str, value: String) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_2p5()
        .child(
            div()
                .flex_none()
                .text_size(theme::ts_label())
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .child(SharedString::from(key.to_string())),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_right()
                .text_size(theme::ts_label())
                .font_family(theme::font_mono())
                .text_color(theme::ink())
                .child(SharedString::from(value)),
        )
}

/// Siapkan data halaman saat navigasi ke Settings.
pub fn siapkan(root: &mut Root, cx: &mut Context<Root>) {
    root.settings_diag = Some(hitung_diag(root));
    cx.notify();
}

pub(crate) fn hitung_diag_pub(root: &Root) -> Diag {
    hitung_diag(root)
}

fn hitung_diag(root: &Root) -> Diag {
    let db = &root.state.db;
    Diag {
        playlists: db::playlist::list(db).map(|v| v.len()).unwrap_or(0),
        tracks: db::tracks::track_count(db).unwrap_or(0),
        favorites: db::library::list_favorites(db)
            .map(|v| v.len())
            .unwrap_or(0),
        history: db::library::history_count(db).unwrap_or(0),
        db_path: root.load.db_path.clone(),
        data_dir: root.state.data_dir.display().to_string(),
        covers_dir: kaset_core::paths::covers_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "-".into()),
    }
}

impl Root {
    pub(crate) fn bahasa_aktif(&self) -> kaset_core::i18n::Bahasa {
        self.bahasa
    }

    /// Pilih teks Indonesia atau Inggris mengikuti bahasa aplikasi aktif.
    #[inline]
    pub(crate) fn bi(&self, id: &'static str, en: &'static str) -> &'static str {
        crate::ui::bi(self.bahasa_aktif(), id, en)
    }

    #[allow(dead_code)]
    pub(crate) fn grid_bg_aktif(&self) -> bool {
        self.grid_bg
    }

    /// Ganti tema + simpan pilihan ke DB (tidak reset saat app dibuka lagi).
    pub(crate) fn set_theme(&mut self, m: theme::Mode, cx: &mut Context<Self>) {
        theme::set_mode(m);
        self.theme_mode = m;
        crate::covers::set_ticks(false);
        self.simpan_pref(KEY_TEMA, mode_key(m));
        cx.notify();
    }

    /// Hitung ulang warna aksen aktif sesuai `accent_mode` (Default / Event / Custom).
    pub(crate) fn sinkron_warna_aksen(&mut self) {
        let rgb = match self.accent_mode {
            theme::AccentMode::Default => theme::DEFAULT_ACCENT_RGB,
            theme::AccentMode::Event => crate::seasonal_ui::event_aktif_cached(&self.state.db)
                .and_then(|ev| theme::parse_hex_rgb(ev.kind.accent_hex()))
                .unwrap_or(theme::DEFAULT_ACCENT_RGB),
            theme::AccentMode::Custom => self.accent_custom_rgb,
        };
        theme::set_accent_rgb(rgb);
    }

    pub(crate) fn set_accent_mode(&mut self, mode: theme::AccentMode, cx: &mut Context<Self>) {
        self.accent_mode = mode;
        self.sinkron_warna_aksen();
        self.simpan_pref(KEY_ACCENT_MODE, mode.as_str());
        cx.notify();
    }

    pub(crate) fn set_accent_custom_rgb(
        &mut self,
        rgb: u32,
        sync_hex_text: bool,
        simpan: bool,
        cx: &mut Context<Self>,
    ) {
        let clean = rgb & 0x00FF_FFFF;
        self.accent_mode = theme::AccentMode::Custom;
        self.accent_custom_rgb = clean;
        let (h, s, v) = theme::rgb_to_hsv(clean);
        self.accent_hue = h;
        self.accent_sat = s;
        self.accent_val = v;
        if sync_hex_text {
            self.accent_hex_input = theme::format_hex_rgb(clean);
            self.accent_hex_caret = crate::text_input::Caret::di_akhir(&self.accent_hex_input);
        }
        theme::set_accent_rgb(clean);
        if simpan {
            self.simpan_pref(KEY_ACCENT_MODE, theme::AccentMode::Custom.as_str());
            self.simpan_pref(KEY_ACCENT_HEX, &theme::format_hex_rgb(clean));
        }
        cx.notify();
    }

    pub(crate) fn set_accent_hsv(&mut self, h: f32, s: f32, v: f32, cx: &mut Context<Self>) {
        self.accent_mode = theme::AccentMode::Custom;
        self.accent_hue = h.rem_euclid(360.0);
        self.accent_sat = s.clamp(0.0, 1.0);
        self.accent_val = v.clamp(0.0, 1.0);
        let rgb = theme::hsv_to_rgb(self.accent_hue, self.accent_sat, self.accent_val);
        self.accent_custom_rgb = rgb;
        self.accent_hex_input = theme::format_hex_rgb(rgb);
        self.accent_hex_caret = crate::text_input::Caret::di_akhir(&self.accent_hex_input);
        theme::set_accent_rgb(rgb);
        cx.notify();
    }

    pub(crate) fn simpan_accent_custom(&self) {
        self.simpan_pref(KEY_ACCENT_MODE, self.accent_mode.as_str());
        self.simpan_pref(
            KEY_ACCENT_HEX,
            &theme::format_hex_rgb(self.accent_custom_rgb),
        );
    }

    pub(crate) fn pilih_wallpaper(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = crate::appdata::data_dir() else {
            self.show_toast(
                self.bi(
                    "Direktori data tidak tersedia",
                    "App data directory unavailable",
                ),
                ToastKind::Danger,
            );
            cx.notify();
            return;
        };
        files::pick_wallpaper(Arc::clone(&self.pick_queue), dir);
        cx.notify();
    }

    pub(crate) fn terapkan_wallpaper(
        &mut self,
        path: Option<std::path::PathBuf>,
        cx: &mut Context<Self>,
    ) {
        match path {
            Some(p) => {
                let s = p.to_string_lossy().to_string();
                self.wallpaper_path = Some(p);
                theme::set_wallpaper_active(true);
                if self.ui_opacity >= 0.99 {
                    self.ui_opacity = theme::UI_OPACITY_WALLPAPER_DEFAULT;
                    theme::set_ui_opacity(self.ui_opacity);
                    self.simpan_ui_opacity();
                }
                self.simpan_pref(KEY_WALLPAPER_PATH, &s);
                self.show_toast(
                    self.bi("Latar belakang diperbarui", "Background updated"),
                    ToastKind::Ok,
                );
            }
            None => {
                if let Some(old) = self.wallpaper_path.take() {
                    let _ = std::fs::remove_file(old);
                }
                theme::set_wallpaper_active(false);
                self.simpan_pref(KEY_WALLPAPER_PATH, "");
                self.show_toast(
                    self.bi(
                        "Latar belakang dikembalikan ke bawaan",
                        "Background reset to default",
                    ),
                    ToastKind::Info,
                );
            }
        }
        cx.notify();
    }

    pub(crate) fn set_wallpaper_opacity(&mut self, opacity: f32, cx: &mut Context<Self>) {
        self.wallpaper_opacity = opacity.clamp(0.10, 1.00);
        cx.notify();
    }

    pub(crate) fn simpan_wallpaper_opacity(&self) {
        self.simpan_pref(
            KEY_WALLPAPER_OPACITY,
            &format!("{:.2}", self.wallpaper_opacity),
        );
    }

    pub(crate) fn set_ui_opacity(&mut self, opacity: f32, cx: &mut Context<Self>) {
        self.ui_opacity = opacity.clamp(theme::UI_OPACITY_MIN, theme::UI_OPACITY_MAX);
        theme::set_ui_opacity(self.ui_opacity);
        cx.notify();
    }

    pub(crate) fn simpan_ui_opacity(&self) {
        self.simpan_pref(KEY_UI_OPACITY, &format!("{:.2}", self.ui_opacity));
    }

    #[allow(dead_code)]
    pub(crate) fn toggle_accent_visual(&mut self, cx: &mut Context<Self>) {
        self.accent_visual = !self.accent_visual;
        crate::covers::set_ticks(self.accent_visual);
        let v = if self.accent_visual { "1" } else { "0" };
        self.simpan_pref(KEY_AKSEN, v);
        cx.notify();
    }

    #[allow(dead_code)]
    pub(crate) fn toggle_accent_lines(&mut self, cx: &mut Context<Self>) {
        self.accent_lines = !self.accent_lines;
        let v = if self.accent_lines { "1" } else { "0" };
        self.simpan_pref(KEY_GARIS, v);
        cx.notify();
    }

    /// `DISCORD RICH PRESENCE`: langsung nyalakan/bersihkan tanpa restart.
    pub(crate) fn toggle_discord_rpc(&mut self, cx: &mut Context<Self>) {
        self.rpc_enabled = !self.rpc_enabled;
        let v = if self.rpc_enabled { "1" } else { "0" };
        self.simpan_pref(KEY_RPC, v);
        self.rpc.set_enabled(self.rpc_enabled);
        if !self.rpc_enabled {
            self.rpc.clear();
        }
        cx.notify();
    }

    pub(crate) fn toggle_animations(&mut self, cx: &mut Context<Self>) {
        self.animations_enabled = !self.animations_enabled;
        let v = if self.animations_enabled { "1" } else { "0" };
        self.simpan_pref(KEY_ANIM, v);
        if self.animations_enabled {
            self.ensure_anim_loop(cx);
        }
        cx.notify();
    }

    /// Buka halaman rilis resmi; URL divalidasi dulu (host + repo).
    pub(crate) fn buka_halaman_rilis(&mut self, cx: &mut Context<Self>) {
        let url = self
            .update_info
            .as_ref()
            .map(|i| i.halaman_rilis.clone())
            .unwrap_or_else(|| {
                format!(
                    "https://github.com/{}/{}/releases",
                    kaset_core::pembaruan_rilis::REPO_OWNER,
                    kaset_core::pembaruan_rilis::REPO_NAME
                )
            });
        if kaset_core::pembaruan_rilis::url_rilis_sah(&url) {
            let _ = open::that(&url);
        } else {
            self.show_toast("URL rilis tidak aman; dibatalkan.", ToastKind::Danger);
        }
        cx.notify();
    }

    fn simpan_pref(&self, key: &str, value: &str) {
        if let Err(e) = db::set_setting(&self.state.db, key, value) {
            tracing::warn!(error = %e, key, "gagal menyimpan pengaturan");
        }
    }

    /// Ekspor seluruh library ke JSON lewat dialog simpan native.
    pub(crate) fn ekspor_backup(&mut self, cx: &mut Context<Self>) {
        match db::export::export_json(&self.state.db) {
            Ok(json) => {
                let detik = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let nama = format!("kaset-backup-{detik}.json");
                files::save_text(
                    Arc::clone(&self.pick_queue),
                    "Simpan backup Kaset",
                    &nama,
                    json,
                );
                self.show_toast("Tulis lokasi backup…", ToastKind::Info);
            }
            Err(e) => self.show_toast(format!("Ekspor gagal: {e}"), ToastKind::Danger),
        }
        cx.notify();
    }

    pub(crate) fn impor_backup(&mut self, cx: &mut Context<Self>) {
        files::open_backup(Arc::clone(&self.pick_queue));
        self.show_toast("Pilih berkas backup…", ToastKind::Info);
        cx.notify();
    }

    /// Dipanggil setelah dialog backup selesai.
    pub(crate) fn terapkan_backup(
        &mut self,
        path: std::path::PathBuf,
        content: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        let raw = match content {
            Ok(t) => t,
            Err(e) => {
                self.show_toast(format!("Backup tidak terbaca: {e}"), ToastKind::Danger);
                cx.notify();
                return;
            }
        };
        match db::export::import_json(&self.state.db, &raw) {
            Ok(rep) => {
                self.load = crate::model::muat_playlist(&self.state);
                self.fav_ids = db::library::list_favorites(&self.state.db)
                    .map(|v| v.into_iter().map(|t| t.video_id).collect())
                    .unwrap_or_default();
                self.settings_diag = Some(hitung_diag(self));
                self.show_toast(
                    format!(
                        "Backup {}: +{} favorit, +{} playlist, +{} lagu",
                        path.file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("dipulihkan"),
                        rep.favorites_added,
                        rep.playlists_created,
                        rep.tracks_added
                    ),
                    ToastKind::Ok,
                );
            }
            Err(e) => self.show_toast(format!("Impor backup gagal: {e}"), ToastKind::Danger),
        }
        cx.notify();
    }
}

/// Baris pengaturan warna aksen dinamis: Default / Ikuti Event Musiman / Custom
/// (preset cepat + spektrum Hue + bidang Saturasi/Kecerahan + input kode Hex `#RRGGBB`).
fn render_accent_picker(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    let active_event = crate::seasonal_ui::event_aktif_cached(&root.state.db);
    let event_label = match &active_event {
        Some(ev) => format!("{} ({})", root.bi("Event", "Event"), ev.kind.display_name()),
        None => root.bi("Ikuti Event", "Match Event").to_string(),
    };
    let event_dot_rgb = active_event
        .as_ref()
        .and_then(|ev| theme::parse_hex_rgb(ev.kind.accent_hex()))
        .unwrap_or(theme::DEFAULT_ACCENT_RGB);
    let event_aktif = root.accent_mode == theme::AccentMode::Event;

    let mut box_el = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(pref_row(
            root.bi("Warna aksen", "Accent color"),
            root.bi(
                "Bawaan kuning Kaset, berubah otomatis ikut event musiman, atau atur warna sendiri.",
                "Default Kaset yellow, automatically match the active seasonal event, or pick a custom color.",
            ),
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    ui::toggle(
                        "set-accent-default",
                        root.bi("Bawaan", "Default"),
                        root.accent_mode == theme::AccentMode::Default,
                    )
                    .whitespace_nowrap()
                    .on_click(cx.listener(|this, _, _w, cx| {
                        this.set_accent_mode(theme::AccentMode::Default, cx)
                    })),
                )
                .child(
                    div()
                        .id("set-accent-event")
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .px_3()
                        .py(px(6.0))
                        .rounded(theme::r_md())
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .whitespace_nowrap()
                        .bg(if event_aktif {
                            theme::accent_soft()
                        } else {
                            theme::panel_2()
                        })
                        .text_color(if event_aktif {
                            theme::accent_text()
                        } else {
                            theme::muted()
                        })
                        .hover(|s| {
                            if event_aktif {
                                s.opacity(0.88)
                            } else {
                                s.bg(theme::panel_3()).text_color(theme::ink())
                            }
                        })
                        .child(
                            div()
                                .flex_none()
                                .w(px(8.0))
                                .h(px(8.0))
                                .rounded_full()
                                .bg(gpui::rgb(event_dot_rgb)),
                        )
                        .child(SharedString::from(event_label))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.set_accent_mode(theme::AccentMode::Event, cx)
                        })),
                )
                .child(
                    ui::toggle(
                        "set-accent-custom",
                        "Custom",
                        root.accent_mode == theme::AccentMode::Custom,
                    )
                    .whitespace_nowrap()
                    .on_click(cx.listener(|this, _, _w, cx| {
                        this.set_accent_mode(theme::AccentMode::Custom, cx)
                    })),
                ),
        ));

    if root.accent_mode == theme::AccentMode::Custom {
        // 1) Baris swatch preset cepat.
        let mut swatches = div().flex().flex_row().flex_wrap().items_center().gap_2();
        for (idx, (nama, rgb_val)) in theme::ACCENT_PRESETS.iter().enumerate() {
            let rgb_val = *rgb_val;
            let aktif = root.accent_custom_rgb == rgb_val;
            swatches = swatches.child(
                div()
                    .id(SharedString::from(format!("accent-preset-{idx}")))
                    .cursor_pointer()
                    .w(px(26.0))
                    .h(px(26.0))
                    .rounded_full()
                    .bg(gpui::rgb(rgb_val))
                    .border_2()
                    .border_color(if aktif {
                        theme::ink()
                    } else {
                        theme::line_strong()
                    })
                    .tooltip(ui::tip(nama, None))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.set_accent_custom_rgb(rgb_val, true, true, cx);
                    })),
            );
        }

        // 2) Bidang 2D Saturasi (X) × Kecerahan/Value (Y) untuk Hue aktif (12×7 sel halus).
        let sv_bounds = root.sv_bounds.clone();
        let sv_w = 240.0_f32;
        let sv_h = 112.0_f32;
        let mut sv_grid = div()
            .relative()
            .w(px(sv_w))
            .h(px(sv_h))
            .rounded(theme::r_md())
            .overflow_hidden()
            .border_1()
            .border_color(theme::line_strong())
            .cursor_pointer()
            .flex()
            .flex_col()
            .on_children_prepainted({
                let slot = sv_bounds.clone();
                move |b, _w, _cx| {
                    if let (Some(first), Some(last)) = (b.first(), b.last()) {
                        let origin = first.origin;
                        let right = f32::from(last.origin.x) + f32::from(last.size.width);
                        let bottom = f32::from(last.origin.y) + f32::from(last.size.height);
                        slot.set(gpui::Bounds::new(
                            origin,
                            gpui::size(
                                px((right - f32::from(origin.x)).max(1.0)),
                                px((bottom - f32::from(origin.y)).max(1.0)),
                            ),
                        ));
                    }
                }
            })
            .id("accent-sv-picker")
            .on_mouse_down(
                MouseButton::Left,
                cx.listener({
                    let slot = sv_bounds.clone();
                    move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                        let b = slot.get();
                        let w = f32::from(b.size.width).max(1.0);
                        let h = f32::from(b.size.height).max(1.0);
                        let s = ((f32::from(ev.position.x) - f32::from(b.origin.x)) / w)
                            .clamp(0.0, 1.0);
                        let v = (1.0 - (f32::from(ev.position.y) - f32::from(b.origin.y)) / h)
                            .clamp(0.0, 1.0);
                        this.sv_drag = true;
                        this.set_accent_hsv(this.accent_hue, s, v, cx);
                    }
                }),
            );
        const ROWS: usize = 8;
        const COLS: usize = 16;
        for row in 0..ROWS {
            let v = 1.0 - (row as f32 / (ROWS - 1) as f32);
            let mut line = div().flex_1().w_full().flex().flex_row();
            for col in 0..COLS {
                let s = col as f32 / (COLS - 1) as f32;
                let c = theme::hsv_to_rgb(root.accent_hue, s, v);
                line = line.child(div().flex_1().h_full().bg(gpui::rgb(c)));
            }
            sv_grid = sv_grid.child(line);
        }
        let dot_x = (root.accent_sat.clamp(0.0, 1.0) * sv_w - 6.0).clamp(0.0, sv_w - 12.0);
        let dot_y = ((1.0 - root.accent_val.clamp(0.0, 1.0)) * sv_h - 6.0).clamp(0.0, sv_h - 12.0);
        sv_grid = sv_grid.child(
            div()
                .absolute()
                .left(px(dot_x))
                .top(px(dot_y))
                .w(px(12.0))
                .h(px(12.0))
                .rounded_full()
                .border_2()
                .border_color(gpui::rgb(0xFFFFFF))
                .bg(gpui::rgb(root.accent_custom_rgb))
                .shadow_sm(),
        );

        // 3) Spektrum Hue (0°..360°), draggable.
        let hue_bounds = root.hue_bounds.clone();
        let mut hue_bar = div()
            .relative()
            .w(px(sv_w))
            .h(px(16.0))
            .rounded_full()
            .overflow_hidden()
            .border_1()
            .border_color(theme::line_strong())
            .cursor_pointer()
            .flex()
            .flex_row()
            .on_children_prepainted({
                let slot = hue_bounds.clone();
                move |b, _w, _cx| {
                    if let (Some(first), Some(last)) = (b.first(), b.last()) {
                        let origin = first.origin;
                        let right = f32::from(last.origin.x) + f32::from(last.size.width);
                        slot.set(gpui::Bounds::new(
                            origin,
                            gpui::size(
                                px((right - f32::from(origin.x)).max(1.0)),
                                first.size.height,
                            ),
                        ));
                    }
                }
            })
            .id("accent-hue-bar")
            .on_mouse_down(
                MouseButton::Left,
                cx.listener({
                    let slot = hue_bounds.clone();
                    move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                        let f = crate::player_bar::frac_di(slot.get(), ev.position) as f32;
                        this.hue_drag = true;
                        this.set_accent_hsv(
                            f * 360.0,
                            this.accent_sat.max(0.15),
                            this.accent_val.max(0.25),
                            cx,
                        );
                    }
                }),
            );
        const HUE_STEPS: usize = 36;
        for step in 0..HUE_STEPS {
            let h = (step as f32 / HUE_STEPS as f32) * 360.0;
            hue_bar = hue_bar.child(
                div()
                    .flex_1()
                    .h_full()
                    .bg(gpui::rgb(theme::hsv_to_rgb(h, 1.0, 1.0))),
            );
        }
        let hue_x =
            ((root.accent_hue / 360.0).clamp(0.0, 1.0) * sv_w - 6.0).clamp(0.0, sv_w - 12.0);
        hue_bar = hue_bar.child(
            div()
                .absolute()
                .left(px(hue_x))
                .top(px(2.0))
                .w(px(12.0))
                .h(px(12.0))
                .rounded_full()
                .border_2()
                .border_color(gpui::rgb(0xFFFFFF))
                .bg(gpui::rgb(theme::hsv_to_rgb(root.accent_hue, 1.0, 1.0))),
        );

        // 4) Input kode Hex `#RRGGBB` + preview warna aktif.
        let hex_focused = root.accent_hex_focus.is_focused(window);
        let hex_valid = theme::parse_hex_rgb(&root.accent_hex_input).is_some();
        let hex_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded(theme::r_sm())
                    .bg(gpui::rgb(root.accent_custom_rgb))
                    .border_1()
                    .border_color(theme::line_strong()),
            )
            .child(
                div()
                    .id("accent-hex-input")
                    .track_focus(&root.accent_hex_focus)
                    .w(px(124.0))
                    .h(px(30.0))
                    .px_2p5()
                    .rounded(theme::r_sm())
                    .bg(theme::panel_2())
                    .border_1()
                    .border_color(if !hex_valid && !root.accent_hex_input.is_empty() {
                        theme::danger()
                    } else if hex_focused {
                        theme::accent()
                    } else {
                        theme::line()
                    })
                    .cursor_text()
                    .flex()
                    .items_center()
                    .text_size(theme::ts_meta())
                    .font_family(theme::font_mono())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.accent_hex_focus.focus(window);
                            this.accent_hex_caret.koreksi(&this.accent_hex_input);
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        cx.stop_propagation();
                        use crate::text_input::{self, Aksi};
                        match text_input::kunci(
                            &mut this.accent_hex_input,
                            &mut this.accent_hex_caret,
                            &ev.keystroke,
                            9,
                        ) {
                            Aksi::Batal => {
                                this.accent_hex_input =
                                    theme::format_hex_rgb(this.accent_custom_rgb);
                                this.accent_hex_caret =
                                    text_input::Caret::di_akhir(&this.accent_hex_input);
                                this.root_focus.focus(window);
                            }
                            Aksi::Kirim => {
                                if let Some(rgb) = theme::parse_hex_rgb(&this.accent_hex_input) {
                                    this.set_accent_custom_rgb(rgb, true, true, cx);
                                }
                                this.root_focus.focus(window);
                            }
                            Aksi::Salin(t) | Aksi::Potong(t) => {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                            }
                            Aksi::Tempel => {
                                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                                    text_input::sisip(
                                        &mut this.accent_hex_input,
                                        &mut this.accent_hex_caret,
                                        t.trim(),
                                        9,
                                    );
                                }
                            }
                            Aksi::Berubah | Aksi::Diam => {}
                        }
                        if let Some(rgb) = theme::parse_hex_rgb(&this.accent_hex_input) {
                            this.set_accent_custom_rgb(rgb, false, true, cx);
                        } else {
                            cx.notify();
                        }
                    }))
                    .child(crate::bidang_teks::isi(
                        cx.entity(),
                        &root.accent_hex_input,
                        root.accent_hex_caret,
                        hex_focused,
                        root.accent_hex_tampil.clone(),
                        "#F2C900",
                        |r| Some((&mut r.accent_hex_input, &mut r.accent_hex_caret)),
                    )),
            )
            .child(
                div()
                    .text_size(theme::ts_label())
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child(root.bi("Kode warna Hex", "Hex color code")),
            );

        box_el = box_el.child(
            div()
                .px_4()
                .pb_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(swatches)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_start()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(sv_grid)
                                .child(hue_bar),
                        )
                        .child(div().flex().flex_col().gap_2().child(hex_row)),
                ),
        );
    }

    box_el
}

/// Baris pengaturan latar belakang kustom (wallpaper) Desktop + slider opacity.
fn render_wallpaper_setting(root: &Root, cx: &mut Context<Root>) -> Div {
    let aktif = root.wallpaper_path.is_some();
    let mut box_el = div().w_full().flex().flex_col().child(pref_row(
        root.bi("Latar belakang kustom", "Custom background"),
        root.bi(
            "Pasang gambar wallpaper di belakang panel Kaset Desktop (otomatis dioptimalkan).",
            "Display a custom wallpaper behind Kaset Desktop panels (auto-optimized).",
        ),
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                ui::ghost("set-wp-pick", root.bi("Pilih gambar…", "Choose image…"))
                    .on_click(cx.listener(|this, _, _w, cx| this.pilih_wallpaper(cx))),
            )
            .when(aktif, |el| {
                el.child(
                    ui::ghost("set-wp-clear", root.bi("Hapus", "Remove"))
                        .on_click(cx.listener(|this, _, _w, cx| this.terapkan_wallpaper(None, cx))),
                )
            }),
    ));

    if aktif {
        let wp_bounds = root.wp_opacity_bounds.clone();
        let frac = ((root.wallpaper_opacity - 0.10) / 0.90).clamp(0.0, 1.0);
        let pct = (root.wallpaper_opacity * 100.0).round() as u32;
        box_el = box_el.child(
            div()
                .px_4()
                .pb_4()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(root.bi("Kecerahan latar", "Background opacity")),
                )
                .child(
                    div()
                        .relative()
                        .w(px(180.0))
                        .h(px(18.0))
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .on_children_prepainted({
                            let slot = wp_bounds.clone();
                            move |b, _w, _cx| {
                                if let Some(first) = b.first() {
                                    slot.set(*first);
                                }
                            }
                        })
                        .id("set-wp-opacity")
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener({
                                let slot = wp_bounds.clone();
                                move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                                    let f =
                                        crate::player_bar::frac_di(slot.get(), ev.position) as f32;
                                    this.wp_opacity_drag = true;
                                    this.set_wallpaper_opacity(0.10 + f * 0.90, cx);
                                }
                            }),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(5.0))
                                .rounded_full()
                                .overflow_hidden()
                                .bg(theme::seg_empty())
                                .child(
                                    div()
                                        .h_full()
                                        .w(gpui::relative(frac))
                                        .rounded_full()
                                        .bg(theme::accent()),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(theme::ink())
                        .child(SharedString::from(format!("{pct}%"))),
                ),
        );
    }

    box_el
}

/// Baris pengaturan opacity panel UI Desktop (25%–100%) + preset cepat.
fn render_ui_opacity_setting(root: &Root, cx: &mut Context<Root>) -> Div {
    let span = theme::UI_OPACITY_MAX - theme::UI_OPACITY_MIN;
    let frac = ((root.ui_opacity - theme::UI_OPACITY_MIN) / span).clamp(0.0, 1.0);
    let pct = theme::ui_opacity_pct();
    let ui_bounds = root.ui_opacity_bounds.clone();

    let presets: &[(u8, f32)] = &[(40, 0.40), (65, 0.65), (85, 0.85), (100, 1.00)];
    let mut preset_row = div().flex().flex_row().items_center().gap_1p5();
    for &(label_pct, val) in presets {
        let aktif = pct.abs_diff(label_pct) <= 2;
        preset_row = preset_row.child(
            ui::toggle(
                SharedString::from(format!("set-ui-op-{label_pct}")),
                format!("{label_pct}%"),
                aktif,
            )
            .on_click(cx.listener(move |this, _, _w, cx| {
                this.set_ui_opacity(val, cx);
                this.simpan_ui_opacity();
            })),
        );
    }

    div()
        .w_full()
        .flex()
        .flex_col()
        .child(pref_row(
            root.bi("Opacity panel UI", "UI panel opacity"),
            root.bi(
                "Kurangi kepekatan panel, sidebar, dan kartu UI supaya wallpaper lebih tembus pandang.",
                "Lower panel, sidebar, and card opacity so your background shines through.",
            ),
            preset_row,
        ))
        .child(
            div()
                .px_4()
                .pb_4()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(root.bi("Transparansi", "Opacity")),
                )
                .child(
                    div()
                        .relative()
                        .w(px(210.0))
                        .h(px(18.0))
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .on_children_prepainted({
                            let slot = ui_bounds.clone();
                            move |b, _w, _cx| {
                                if let Some(first) = b.first() {
                                    slot.set(*first);
                                }
                            }
                        })
                        .id("set-ui-opacity")
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener({
                                let slot = ui_bounds.clone();
                                move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                                    let f =
                                        crate::player_bar::frac_di(slot.get(), ev.position) as f32;
                                    this.ui_opacity_drag = true;
                                    this.set_ui_opacity(theme::UI_OPACITY_MIN + f * span, cx);
                                }
                            }),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(5.0))
                                .rounded_full()
                                .overflow_hidden()
                                .bg(theme::seg_empty())
                                .child(
                                    div()
                                        .h_full()
                                        .w(gpui::relative(frac))
                                        .rounded_full()
                                        .bg(theme::accent()),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(theme::ink())
                        .child(SharedString::from(format!("{pct}%"))),
                ),
        )
}
