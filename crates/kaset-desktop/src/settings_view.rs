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
pub const KEY_AKSEN: &str = "aksen_visual";
pub const KEY_ANIM: &str = "animasi_ui";
pub const KEY_GRID: &str = "latar_grid";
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
        .p_6()
        .pb_8();

    // Header halaman.
    page = page.child(
        div()
            .flex()
            .flex_row()
            .items_end()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .when(root.accent_lines, |el| el.child(ui::hairline()))
                    .child(
                        div()
                            .text_size(theme::ts_label())
                            .font_family(theme::font_mono())
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme::muted())
                            .child("03 // SISTEM"),
                    )
                    .child(
                        div()
                            .text_size(px(22.0))
                            .line_height(px(26.0))
                            .font_family(theme::font_display())
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme::ink())
                            .child(match root.bahasa {
                                kaset_core::i18n::Bahasa::Id => "PENGATURAN",
                                kaset_core::i18n::Bahasa::En => "SETTINGS",
                            }),
                    ),
            )
            .child(
                div()
                    .text_size(theme::ts_label())
                    .font_family(theme::font_mono())
                    .text_color(theme::muted())
                    .child("ENDFIELD // CONTROL ROOM"),
            ),
    );

    // ---- TAMPILAN
    page = page.child(group_label("TAMPILAN", "Tema, bahasa, & aksen antarmuka"));
    page = page.child(
        ui::surface_card()
            .gap_0()
            .p_0()
            .child(pref_row(
                "TEMA",
                "Terminal Malam untuk gelap, Terminal Kertas untuk terang.",
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        ui::toggle(
                            "set-dark",
                            "TERMINAL MALAM",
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
                            "TERMINAL KERTAS",
                            root.theme_mode == theme::Mode::Light,
                        )
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.set_theme(theme::Mode::Light, cx)
                        })),
                    ),
            ))
            .child(ui::card_rule())
            .child(pref_row(
                root.t(kaset_core::i18n::Kunci::Bahasa),
                "Bahasa label antarmuka. Tidak mengubah judul lagu.",
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        ui::toggle(
                            "set-bahasa-id",
                            "INDONESIA",
                            root.bahasa_aktif() == kaset_core::i18n::Bahasa::Id,
                        )
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.set_bahasa(kaset_core::i18n::Bahasa::Id, cx)
                        })),
                    )
                    .child(
                        ui::toggle(
                            "set-bahasa-en",
                            "ENGLISH",
                            root.bahasa_aktif() == kaset_core::i18n::Bahasa::En,
                        )
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.set_bahasa(kaset_core::i18n::Bahasa::En, cx)
                        })),
                    ),
            ))
            .child(ui::card_rule())
            .child(pref_row(
                root.t(kaset_core::i18n::Kunci::LatarGrid),
                "Pola garis 32 px di latar aplikasi. Aman di dua tema.",
                ui::switch("set-grid", root.grid_bg_aktif())
                    .on_click(cx.listener(|this, _, _window, cx| this.toggle_grid(cx))),
            ))
            .child(ui::card_rule())
            .child(pref_row(
                "GARIS AKSEN",
                "Garis tipis warna aksen di atas judul halaman & penanda aktif.",
                ui::switch("set-garis", root.accent_lines)
                    .on_click(cx.listener(|this, _, _window, cx| this.toggle_accent_lines(cx))),
            ))
            .child(ui::card_rule())
            .child(pref_row(
                "ANIMASI TAKTIS",
                "Equalizer, scanner, dan transisi halus. Matikan untuk UI statis.",
                ui::switch("set-anim", root.animations_enabled)
                    .on_click(cx.listener(|this, _, _window, cx| this.toggle_animations(cx))),
            ))
            .child(ui::card_rule())
            .child(pref_row(
                "GARIS SUDUT COVER",
                "Corner brackets pada cover & panel mode kaset.",
                ui::switch("set-aksen", root.accent_visual)
                    .on_click(cx.listener(|this, _, _window, cx| this.toggle_accent_visual(cx))),
            ))
            .child(ui::card_rule())
            .child(pref_row(
                "DISCORD RICH PRESENCE",
                "Tampilkan lagu yang diputar di profil Discord (Listening to Kaset).",
                ui::switch("set-rpc", root.rpc_enabled)
                    .on_click(cx.listener(|this, _, _window, cx| this.toggle_discord_rpc(cx))),
            )),
    );

    // ---- SEASONAL EVENTS & HADIAH PROFIL
    let seasonal_cfg = kaset_core::seasonal_event::load_seasonal_settings(&root.state.db);
    let rewards = kaset_core::seasonal_event::get_profile_rewards(&root.state.db);
    let mut border_picker = div().flex().flex_row().flex_wrap().gap_2().px_4().py_2();
    border_picker = border_picker.child(
        div()
            .id("border-none")
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(4.0))
            .cursor_pointer()
            .border_1()
            .border_color(if rewards.equipped_border.is_none() {
                theme::accent()
            } else {
                theme::line()
            })
            .text_xs()
            .text_color(theme::ink())
            .on_click(cx.listener(|this, _, _w, cx| {
                let _ = kaset_core::seasonal_event::set_equipped_border(&this.state.db, None);
                cx.notify();
            }))
            .child("TANPA BORDER"),
    );
    for bid in &rewards.unlocked_borders {
        let bid_click = bid.clone();
        let active = rewards.equipped_border.as_deref() == Some(bid.as_str());
        let (kind, year) = crate::seasonal_ui::parse_reward_id(bid);
        let accent = crate::seasonal_ui::event_accent_hsla(kind);
        border_picker = border_picker.child(
            div()
                .id(SharedString::from(format!("pick-{bid}")))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(4.0))
                .cursor_pointer()
                .border_1()
                .border_color(if active { accent } else { theme::line() })
                .text_xs()
                .text_color(if active { accent } else { theme::ink() })
                .on_click(cx.listener(move |this, _, _w, cx| {
                    let _ = kaset_core::seasonal_event::set_equipped_border(
                        &this.state.db,
                        Some(&bid_click),
                    );
                    cx.notify();
                }))
                .child(format!("{} {year}", kind.to_ascii_uppercase())),
        );
    }

    let mut collectible_picker = div().flex().flex_row().flex_wrap().gap_2().px_4().pb_3();
    for cid in &rewards.unlocked_collectibles {
        let cid_click = cid.clone();
        let featured = rewards.featured_collectibles.iter().any(|f| f == cid);
        collectible_picker = collectible_picker.child(
            div()
                .id(SharedString::from(format!("feat-{cid}")))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _w, cx| {
                    let mut cur = kaset_core::seasonal_event::get_profile_rewards(&this.state.db)
                        .featured_collectibles;
                    if let Some(pos) = cur.iter().position(|x| x == &cid_click) {
                        cur.remove(pos);
                    } else if cur.len() < kaset_core::seasonal_event::MAX_FEATURED_COLLECTIBLES {
                        cur.push(cid_click.clone());
                    }
                    let _ =
                        kaset_core::seasonal_event::set_featured_collectibles(&this.state.db, &cur);
                    cx.notify();
                }))
                .child(crate::seasonal_ui::tape_stamp(cid, true))
                .when(featured, |el| el.border_b_2().border_color(theme::accent())),
        );
    }

    let id_mode_label = match seasonal_cfg.include_id_events {
        kaset_core::seasonal_event::RegionalEventMode::Auto => "AUTO (INDO)",
        kaset_core::seasonal_event::RegionalEventMode::Always => "SELALU AKTIF",
        kaset_core::seasonal_event::RegionalEventMode::Off => "NONAKTIF",
    };

    page = page.child(group_label(
        "SEASONAL EVENTS & PROFIL",
        "Daily quest otomatis, collectible bertahun, & profile border",
    ));
    page = page.child(
        ui::surface_card()
            .gap_0()
            .p_0()
            .child(
                div()
                    .p_3()
                    .child(crate::seasonal_ui::profile_rewards_showcase("K", &rewards)),
            )
            .child(ui::card_rule())
            .child(border_picker)
            .when(!rewards.unlocked_collectibles.is_empty(), |el| {
                el.child(collectible_picker)
            })
            .child(ui::card_rule())
            .child(pref_row(
                "AKTIFKAN SEASONAL EVENTS",
                "Munculkan event musiman & daily quest otomatis sesuai tanggal.",
                ui::switch("set-seasonal-enabled", seasonal_cfg.enabled).on_click(cx.listener(
                    |this, _, _w, cx| {
                        let mut cfg =
                            kaset_core::seasonal_event::load_seasonal_settings(&this.state.db);
                        cfg.enabled = !cfg.enabled;
                        let _ = kaset_core::seasonal_event::save_seasonal_settings(
                            &this.state.db,
                            &cfg,
                        );
                        cx.notify();
                    },
                )),
            ))
            .child(ui::card_rule())
            .child(pref_row(
                "EVENT RAMADHAN & LEBARAN",
                "Mode deteksi event regional Indonesia (Auto / Selalu / Mati).",
                div()
                    .id("set-seasonal-id-mode")
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .border_1()
                    .border_color(theme::line())
                    .text_xs()
                    .text_color(theme::ink())
                    .on_click(cx.listener(|this, _, _w, cx| {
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
                        cx.notify();
                    }))
                    .child(id_mode_label),
            )),
    );

    // ---- AUDIO ENGINE
    page = page.child(group_label("SUARA", "Volume, EQ, transisi, & suara dek"));
    page = page.child(ui::surface_card().gap_0().p_0().child(pref_row(
        "VOLUME RATA · EQ · TRANSISI · SUARA DEK",
        &format!(
            "Normalisasi {} · EQ {} · Transisi {} · Suara mekanik dek {}.",
            root.info_normalisasi(),
            if root.audio_cfg.eq.enabled {
                kaset_core::audio_dsp::preset(&root.audio_cfg.eq.preset)
                    .map_or("CUSTOM", |p| p.label)
            } else {
                "NONAKTIF"
            },
            match root.audio_cfg.transisi {
                kaset_core::audio_transisi::ModeTransisi::Crossfade => {
                    format!("CROSSFADE {} DTK", root.audio_cfg.crossfade_dtk)
                }
                m => m.label().to_string(),
            },
            if root.audio_cfg.deck_sfx {
                "NYALA"
            } else {
                "MATI"
            },
        ),
        ui::tombol_kb(
            ui::ghost("set-audio", "BUKA PENGATURAN SUARA"),
            root,
            ui::Lapisan::Dasar,
            ui::Ukur::GHOST,
            cx,
            |this, _w, cx| this.buka_panel_audio(cx),
        ),
    )));

    // ---- DATA & BACKUP
    page = page.child(group_label(
        "DATA & BACKUP",
        "Favorit, playlist, & YouTube Liked",
    ));
    page = page.child(
        ui::surface_card()
            .gap_0()
            .p_0()
            .child(pref_row_bawah(
                "BACKUP JSON",
                "Ekspor seluruh library, impor kembali dari berkas .json.",
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        ui::ghost("set-export", "EKSPOR BACKUP (.JSON)")
                            .on_click(cx.listener(|this, _, _window, cx| this.ekspor_backup(cx))),
                    )
                    .child(
                        ui::ghost("set-import", "IMPOR BACKUP (.JSON)")
                            .on_click(cx.listener(|this, _, _window, cx| this.impor_backup(cx))),
                    ),
            ))
            .child(ui::card_rule())
            .child(pref_row_bawah(
                "SINKRON YOUTUBE LIKED",
                "Tarik video yang kamu Like di YouTube ke playlist khusus \"YouTube Liked\". Filter: klik untuk memutar MATI / SEIMBANG / KETAT; BERSIHKAN NON-MUSIK memindai ulang entri yang sudah tersimpan.",
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        ui::toggle(
                            "set-yt-liked-music",
                            format!("FILTER: {}", root.yt_liked_mode.label()),
                            root.yt_liked_mode.aktif(),
                        )
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.siklus_filter_yt_liked(cx)
                        })),
                    )
                    .child(
                        ui::ghost("set-yt-liked-bersih", "BERSIHKAN NON-MUSIK").on_click(
                            cx.listener(|this, _, _window, cx| {
                                this.pindai_non_musik_liked(None, cx)
                            }),
                        ),
                    )
                    .child(
                        ui::primary(
                            "set-yt-liked-sync",
                            if root.yt_liked_syncing {
                                "MENYINKRONKAN…"
                            } else {
                                "SINKRONKAN SEKARANG"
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
        "Rilis GitHub resmi + verifikasi SHA-256",
    ));
    page = page.child(
        ui::surface_card().gap_0().p_0().child(pref_row_bawah(
            &format!("VERSI {}", env!("CARGO_PKG_VERSION")),
            "Pemeriksaan pembaruan hanya dari repo resmi.",
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(
                    ui::ghost(
                        "set-cek-update",
                        root.t(kaset_core::i18n::Kunci::CekPembaruan),
                    )
                    .on_click(cx.listener(|this, _, _window, cx| this.cek_pembaruan(cx))),
                )
                .child(
                    ui::ghost("set-buka-rilis", root.t(kaset_core::i18n::Kunci::BukaRilis))
                        .on_click(cx.listener(|this, _, _window, cx| this.buka_halaman_rilis(cx))),
                ),
        )),
    );
    if root.update_busy || root.update_status.is_some() || root.update_info.is_some() {
        page = page.child(update_card(root, cx));
    }

    // ---- PENYIMPANAN OFFLINE
    page = page.child(group_label(
        "PENYIMPANAN OFFLINE",
        "Bisa diputar tanpa internet",
    ));
    page =
        page.child(ui::surface_card().gap_0().p_0().child(pref_row(
            &format!(
                "{} LAGU · {}",
                root.offline_snap_ref().jumlah(),
                crate::offline_manager::format_ukuran(root.offline_snap_ref().total_bytes)
            ),
            "Hapus semua menghapus file audio + baris database sekaligus.",
            ui::ghost("set-offline-clear", "HAPUS SEMUA UNDUHAN").on_click(
                cx.listener(|this, _, _window, cx| this.hapus_semua_unduhan_konfirmasi(cx)),
            ),
        )));

    // ---- DIAGNOSTIK
    page = page.child(group_label(
        "DIAGNOSTIK",
        "Angka aktual dari database lokal",
    ));
    page = page.child(
        ui::surface_card()
            .gap_0()
            .p_0()
            .child(diag_line("PLAYLIST", format!("{}", diag.playlists)))
            .child(ui::card_rule())
            .child(diag_line(
                "TOTAL LAGU TERSIMPAN",
                format!("{}", diag.tracks),
            ))
            .child(ui::card_rule())
            .child(diag_line("FAVORIT", format!("{}", diag.favorites)))
            .child(ui::card_rule())
            .child(diag_line("RIWAYAT PUTAR", format!("{}", diag.history)))
            .child(ui::card_rule())
            .child(diag_line("DATABASE", diag.db_path))
            .child(ui::card_rule())
            .child(diag_line("FOLDER DATA", diag.data_dir))
            .child(ui::card_rule())
            .child(diag_line("CACHE COVER", diag.covers_dir))
            .child(ui::card_rule())
            .child(diag_line(
                "RESOLVER",
                "yt-dlp eksternal + circuit breaker".into(),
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
                    ui::ghost("update-unduh", root.t(kaset_core::i18n::Kunci::UnduhPasang))
                        .on_click(cx.listener(|this, _, _window, cx| this.unduh_pembaruan(cx))),
                )
                .child(
                    ui::ghost("update-rilis", root.t(kaset_core::i18n::Kunci::BukaRilis))
                        .on_click(cx.listener(|this, _, _window, cx| this.buka_halaman_rilis(cx))),
                ),
        );
        if i.checksum.is_none() {
            c = c.child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::danger())
                    .child("Checksum SHA-256 tidak tersedia — unduhan dinonaktifkan."),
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
        .items_center()
        .gap_3()
        .pt_1()
        .child(
            div()
                .flex_none()
                .text_size(theme::ts_label())
                .font_family(theme::font_mono())
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme::accent_text())
                .child(SharedString::from(title.to_string())),
        )
        .child(div().flex_1().min_w(px(24.0)).h(px(1.0)).bg(theme::line()))
        .child(
            div()
                .min_w(px(0.0))
                .text_right()
                .text_size(theme::ts_label())
                .font_family(theme::font_mono())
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

    pub(crate) fn grid_bg_aktif(&self) -> bool {
        self.grid_bg
    }

    /// Ganti tema + simpan pilihan ke DB (tidak reset saat app dibuka lagi).
    pub(crate) fn set_theme(&mut self, m: theme::Mode, cx: &mut Context<Self>) {
        theme::set_mode(m);
        self.theme_mode = m;
        crate::covers::set_ticks(self.accent_visual);
        self.simpan_pref(KEY_TEMA, mode_key(m));
        cx.notify();
    }

    pub(crate) fn toggle_accent_visual(&mut self, cx: &mut Context<Self>) {
        self.accent_visual = !self.accent_visual;
        crate::covers::set_ticks(self.accent_visual);
        let v = if self.accent_visual { "1" } else { "0" };
        self.simpan_pref(KEY_AKSEN, v);
        cx.notify();
    }

    /// `GARIS AKSEN`: hairline kuning + penanda aktif di judul halaman.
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
