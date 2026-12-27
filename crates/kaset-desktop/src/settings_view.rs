//! Halaman PENGATURAN (Tahap 5D-1).
//!
//! Satu halaman penuh di area utama (`ActiveView::Settings`), bukan overlay:
//! pengguna bisa membaca diagnostik sambil mengganti tema tanpa kehilangan
//! konteks. Preferensi disimpan lewat `db::get_setting` / `db::set_setting`
//! dengan kunci stabil: `tema` dan `aksen_visual`.

use std::sync::Arc;

use gpui::{div, prelude::*, px, Context, Div, SharedString};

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

fn mode_key(m: theme::Mode) -> &'static str {
    match m {
        theme::Mode::Dark => "dark",
        theme::Mode::Light => "light",
    }
}

/// Isi halaman, dipanggil dari `render` area utama.
pub fn render(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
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
