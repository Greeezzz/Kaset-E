//! Halaman `01 // STATISTIK`: KPI, heatmap aktivitas, top lagu/artis, dan
//! ekspor/impor/reset data mendengar. Semua angka berasal dari `kaset-core`.

use chrono::{Datelike, Duration, Local};
use gpui::{div, prelude::*, px, Context, Div, Hsla, SharedString};
use kaset_core::db::stats::Rentang;

use crate::{theme, ui, Root, ToastKind};

/// Hari lokal pengguna dalam menit ke timur (dipakai core untuk bucket hari).
fn ofset_lokal() -> i32 {
    Local::now().offset().local_minus_utc() / 60
}

/// Muat ulang ringkasan statistik dari DB (dipanggil saat masuk halaman).
pub fn muat(root: &mut Root) {
    match kaset_core::db::stats::hitung(
        &root.state.db,
        root.stats_range,
        ofset_lokal(),
        kaset_core::clock::trusted_now_ms(&root.state.db),
        8,
    ) {
        Ok(st) => {
            root.stats = Some(st);
            root.stats_err = None;
        }
        Err(e) => {
            root.stats = None;
            root.stats_err = Some(format!("gagal memuat statistik: {e}"));
        }
    }
}

pub fn ekspor(root: &mut Root) {
    let hasil = kaset_core::db::listen::ekspor_event(&root.state.db, 2000)
        .map_err(|e| e.to_string())
        .and_then(|ev| serde_json::to_string_pretty(&ev).map_err(|e| e.to_string()));
    match hasil {
        Ok(teks) => crate::files::save_text(
            root.pick_queue.clone(),
            "Ekspor event mendengar",
            "kaset-events.json",
            teks,
        ),
        Err(e) => {
            root.show_toast(format!("Ekspor gagal: {e}"), ToastKind::Danger);
        }
    }
}

/// Baca berkas event lalu impor. Dipanggil dari `handle_pick` setelah dialog.
pub fn impor(root: &mut Root, isi: &str) {
    let events: Vec<kaset_core::db::listen::ListenEventSync> = match serde_json::from_str(isi) {
        Ok(v) => v,
        Err(e) => {
            root.show_toast(format!("JSON event tidak valid: {e}"), ToastKind::Danger);
            return;
        }
    };
    match kaset_core::db::listen::impor_event(&root.state.db, &events) {
        Ok(n) => {
            muat(root);
            root.show_toast(format!("{n} event mendengar diimpor"), ToastKind::Ok);
        }
        Err(e) => root.show_toast(format!("Impor event gagal: {e}"), ToastKind::Danger),
    }
}

pub fn reset(root: &mut Root) {
    match kaset_core::db::listen::hapus_semua(&root.state.db) {
        Ok(n) => {
            muat(root);
            root.show_toast(format!("{n} event statistik dihapus"), ToastKind::Ok);
        }
        Err(e) => root.show_toast(format!("Reset gagal: {e}"), ToastKind::Danger),
    }
}

fn fmt_durasi(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    let (j, m) = (s / 3600, (s % 3600) / 60);
    if j > 0 {
        format!("{j}J {m:02}M")
    } else {
        format!("{m}M {:02}D", s % 60)
    }
}

fn kartu(kode: &str, nilai: String, satuan: &str) -> Div {
    ui::surface_card()
        .flex_none()
        .min_w(px(150.0))
        .gap_1()
        .p_3()
        .child(
            div()
                .text_size(px(9.0))
                .font_family(theme::font_mono())
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme::dim())
                .child(SharedString::from(kode.to_string())),
        )
        .child(
            div()
                .text_size(px(24.0))
                .line_height(px(28.0))
                .font_family(theme::font_display())
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme::ink())
                .child(SharedString::from(nilai)),
        )
        .child(
            div()
                .text_size(px(10.0))
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .child(SharedString::from(satuan.to_string())),
        )
}

/// Chip filter rentang waktu (`HARI … SEMUA`).
fn rentang_chip(
    id: &'static str,
    label: &'static str,
    aktif: bool,
    nilai: Rentang,
    cx: &mut Context<Root>,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .h(px(26.0))
        .px_2p5()
        .flex()
        .items_center()
        .rounded_full()
        .text_size(px(10.0))
        .font_family(theme::font_mono())
        .font_weight(gpui::FontWeight::BOLD)
        .bg(if aktif {
            theme::accent()
        } else {
            theme::panel()
        })
        .border_1()
        .border_color(if aktif {
            theme::accent()
        } else {
            theme::line()
        })
        .text_color(if aktif {
            theme::accent_ink()
        } else {
            theme::muted()
        })
        .hover(|s| {
            if aktif {
                s.opacity(0.88)
            } else {
                s.bg(theme::panel_2()).text_color(theme::ink())
            }
        })
        .on_click(cx.listener(move |this, _, _w, cx| {
            this.stats_range = nilai;
            muat(this);
            cx.notify();
        }))
        .child(label)
}

pub fn render(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let Some(st) = root.stats.clone() else {
        return div()
            .id("stats")
            .flex_1()
            .p_6()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::accent_text())
                    .child("01 // STATISTIK"),
            )
            .child(
                div()
                    .text_sm()
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child(SharedString::from(
                        root.stats_err
                            .clone()
                            .unwrap_or_else(|| "Belum ada data mendengar.".to_string()),
                    )),
            );
    };

    let head = div()
        .flex()
        .flex_col()
        .gap_3()
        .pb_1()
        .child(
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
                                .text_size(px(9.5))
                                .font_family(theme::font_mono())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::dim())
                                .child("01 // STATISTIK"),
                        )
                        .child(
                            div()
                                .text_size(px(22.0))
                                .line_height(px(26.0))
                                .font_family(theme::font_display())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::ink())
                                .child("JEJAK // MENDENGAR"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            ui::ghost("stat-expor", "EKSPOR EVENT").on_click(cx.listener(
                                |this, _, _w, cx| {
                                    ekspor(this);
                                    cx.notify();
                                },
                            )),
                        )
                        .child(ui::ghost("stat-impor", "IMPOR EVENT").on_click(cx.listener(
                            |this, _, _w, cx| {
                                crate::files::open_stats(this.pick_queue.clone());
                                cx.notify();
                            },
                        )))
                        .child(ui::danger_ghost("stat-reset", "RESET STATISTIK").on_click(
                            cx.listener(|this, _, _w, cx| {
                                this.stats_reset_open = true;
                                cx.notify();
                            }),
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .flex_wrap()
                .child(
                    div()
                        .text_size(px(9.0))
                        .font_family(theme::font_mono())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::dim())
                        .pr_1()
                        .child("RENTANG"),
                )
                .child(rentang_chip(
                    "stat-rentang-hari",
                    "HARI",
                    matches!(root.stats_range, Rentang::Hari),
                    Rentang::Hari,
                    cx,
                ))
                .child(rentang_chip(
                    "stat-rentang-minggu",
                    "MINGGU",
                    matches!(root.stats_range, Rentang::Minggu),
                    Rentang::Minggu,
                    cx,
                ))
                .child(rentang_chip(
                    "stat-rentang-bulan",
                    "BULAN",
                    matches!(root.stats_range, Rentang::Bulan),
                    Rentang::Bulan,
                    cx,
                ))
                .child(rentang_chip(
                    "stat-rentang-tahun",
                    "TAHUN",
                    matches!(root.stats_range, Rentang::Tahun),
                    Rentang::Tahun,
                    cx,
                ))
                .child(rentang_chip(
                    "stat-rentang-semua",
                    "SEMUA",
                    matches!(root.stats_range, Rentang::Semua),
                    Rentang::Semua,
                    cx,
                )),
        );

    let kpi = div()
        .flex()
        .flex_row()
        .gap_2()
        .flex_wrap()
        .child(kartu(
            "TOTAL WAKTU",
            fmt_durasi(st.total_ms),
            "waktu mendengar",
        ))
        .child(kartu(
            "TOTAL PUTAR",
            format!("{}", st.total_putaran),
            "sesi lagu",
        ))
        .child(kartu(
            "LAGU UNIK",
            format!("{}", st.total_lagu_unik),
            "lagu",
        ))
        .child(kartu(
            "ARTIS UNIK",
            format!("{}", st.total_artis_unik),
            "artis",
        ))
        .child(kartu(
            "STREAK",
            format!("{}", st.streak_hari),
            "hari berturut",
        ))
        .child(kartu("EVENT", format!("{}", st.event_rows), "baris mentah"));

    // ---- Heatmap 12 minggu × 7 hari ----
    let peta: std::collections::HashMap<&str, i64> = st
        .per_hari
        .iter()
        .map(|h| (h.tanggal.as_str(), h.total_ms))
        .collect();
    let maks = st
        .per_hari
        .iter()
        .map(|h| h.total_ms)
        .max()
        .unwrap_or(0)
        .max(1);
    let hari_ini = Local::now().date_naive();

    let mut heat = div().flex().flex_row().gap_1();
    let mut total_ms: i64 = 0;
    let mut hari_aktif: u32 = 0;
    let mut terbaik_ms: i64 = 0;
    let mut terbaik_tgl = String::new();
    for minggu in (0..12).rev() {
        let mut kolom = div().flex().flex_col().gap_1();
        for dow in 0..7 {
            let tanggal = hari_ini - Duration::days(minggu * 7 + (6 - dow));
            let kunci = format!(
                "{:04}-{:02}-{:02}",
                tanggal.year(),
                tanggal.month(),
                tanggal.day()
            );
            let ms = *peta.get(kunci.as_str()).unwrap_or(&0);
            total_ms += ms;
            if ms > 0 {
                hari_aktif += 1;
            }
            if ms > terbaik_ms {
                terbaik_ms = ms;
                terbaik_tgl = kunci.clone();
            }
            let rasio = ms as f32 / maks as f32;
            let isi = if ms == 0 {
                theme::seg_empty()
            } else {
                lerp(theme::seg_fill(), theme::accent(), rasio)
            };
            kolom = kolom.child(
                div()
                    .w(px(14.0))
                    .h(px(14.0))
                    .bg(isi)
                    .border_1()
                    .border_color(theme::line())
                    .id(SharedString::from(format!("hm-{kunci}"))),
            );
        }
        heat = heat.child(kolom);
    }

    let legenda = |warna: gpui::Hsla, teks: &'static str| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(div().w(px(10.0)).h(px(10.0)).bg(warna))
            .child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::muted())
                    .child(teks),
            )
    };
    let rata = fmt_durasi(total_ms / 84);
    let heat_card = ui::surface_card()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_size(px(9.5))
                        .font_family(theme::font_mono())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::dim())
                        .child("AKTIVITAS // 12 MINGGU"),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(legenda(theme::seg_empty(), "KOSONG"))
                        .child(legenda(theme::seg_fill(), "SEDANG"))
                        .child(legenda(theme::accent(), "PADAT")),
                ),
        )
        .child(ui::card_rule())
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap_4()
                .child(heat)
                .child(div().flex_1())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .min_w(px(170.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(9.0))
                                        .font_family(theme::font_mono())
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(theme::dim())
                                        .child("HARI TERAKTIF"),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_family(theme::font_display())
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(theme::ink())
                                        .child(SharedString::from(format!("{} hari", hari_aktif))),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(9.0))
                                        .font_family(theme::font_mono())
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(theme::dim())
                                        .child("RATA-RATA HARIAN"),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_family(theme::font_display())
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(theme::ink())
                                        .child(SharedString::from(rata)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(9.0))
                                        .font_family(theme::font_mono())
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(theme::dim())
                                        .child("HARI TERBAIK"),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_family(theme::font_display())
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(theme::accent_text())
                                        .child(SharedString::from(if terbaik_tgl.is_empty() {
                                            "—".to_string()
                                        } else {
                                            terbaik_tgl
                                        })),
                                ),
                        ),
                ),
        );

    // ---- Top lagu & artis ----
    let mut top_lagu = div().flex().flex_col().gap_1();
    for (i, l) in st.lagu_teratas.iter().enumerate() {
        let vid = l.video_id.clone();
        let judul = l.judul.clone();
        let artis = l.artis.clone();
        top_lagu = top_lagu.child(
            div()
                .id(SharedString::from(format!("top-lagu-{i}")))
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2()
                .py_1()
                .relative()
                .hover(|s| s.bg(theme::panel_2()))
                .on_click(cx.listener(move |this, _, _w, cx| {
                    this.putar_video_id(&vid, cx);
                }))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_1()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::accent_text())
                                .child(SharedString::from(format!("{:02}", i + 1))),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_family(theme::font_body())
                                        .text_color(theme::ink())
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .child(SharedString::from(judul)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme::font_body())
                                        .text_color(theme::muted())
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .child(SharedString::from(artis)),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex_shrink_0()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(SharedString::from(format!(
                            "{}× · {}",
                            l.putaran,
                            fmt_durasi(l.total_ms)
                        ))),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .bottom_0()
                        .w_full()
                        .h(px(2.0))
                        .bg(theme::accent().opacity(0.18)),
                ),
        );
    }

    let mut top_artis = div().flex().flex_col().gap_1();
    for (i, a) in st.artis_teratas.iter().enumerate() {
        top_artis = top_artis.child(
            div()
                .id(SharedString::from(format!("top-artis-{i}")))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2()
                .py_1()
                .relative()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_1()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::accent_text())
                                .child(SharedString::from(format!("{:02}", i + 1))),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme::font_body())
                                .text_color(theme::ink())
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(SharedString::from(a.artis.clone())),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex_shrink_0()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(SharedString::from(format!(
                            "{} lagu · {}",
                            a.jumlah_lagu,
                            fmt_durasi(a.total_ms)
                        ))),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .bottom_0()
                        .w_full()
                        .h(px(2.0))
                        .bg(theme::accent().opacity(0.18)),
                ),
        );
    }

    let kolom = div()
        .flex()
        .flex_row()
        .gap_3()
        .items_start()
        .child(
            ui::surface_card()
                .flex_1()
                .min_w(px(0.0))
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(9.5))
                                .font_family(theme::font_mono())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::dim())
                                .child("TOP // LAGU"),
                        )
                        .child(
                            div()
                                .text_size(px(9.0))
                                .font_family(theme::font_mono())
                                .text_color(theme::dim())
                                .child(SharedString::from(format!(
                                    "{} ENTRI",
                                    st.lagu_teratas.len()
                                ))),
                        ),
                )
                .child(ui::card_rule())
                .child(top_lagu),
        )
        .child(
            ui::surface_card()
                .flex_1()
                .min_w(px(0.0))
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(9.5))
                                .font_family(theme::font_mono())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::dim())
                                .child("TOP // ARTIS"),
                        )
                        .child(
                            div()
                                .text_size(px(9.0))
                                .font_family(theme::font_mono())
                                .text_color(theme::dim())
                                .child(SharedString::from(format!(
                                    "{} ENTRI",
                                    st.artis_teratas.len()
                                ))),
                        ),
                )
                .child(ui::card_rule())
                .child(top_artis),
        );

    let mut body = div()
        .id("stats")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p_6()
        .flex()
        .flex_col()
        .gap_3()
        .child(head)
        .child(kpi)
        .child(heat_card)
        .child(kolom);

    if root.stats_reset_open {
        body = body.child(
            div()
                .absolute()
                .inset_0()
                .bg(gpui::rgba(0x00000088))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(380.0))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_4()
                        .bg(theme::panel())
                        .border_1()
                        .border_color(theme::danger())
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme::font_display())
                                .text_color(theme::ink())
                                .child("HAPUS SEMUA STATISTIK?"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .child(
                                    "Seluruh event mendengar di perangkat ini dihapus permanen.",
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_2()
                                .justify_end()
                                .child(ui::ghost("stat-batal", "BATAL").on_click(cx.listener(
                                    |this, _, _w, cx| {
                                        this.stats_reset_open = false;
                                        cx.notify();
                                    },
                                )))
                                .child(ui::danger_ghost("stat-hapus", "HAPUS").on_click(
                                    cx.listener(|this, _, _w, cx| {
                                        this.stats_reset_open = false;
                                        reset(this);
                                        cx.notify();
                                    }),
                                )),
                        ),
                ),
        );
    }

    body
}

fn lerp(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0.0, 1.0);
    Hsla {
        h: a.h + (b.h - a.h) * t,
        s: a.s + (b.s - a.s) * t,
        l: a.l + (b.l - a.l) * t,
        a: 1.0,
    }
}
