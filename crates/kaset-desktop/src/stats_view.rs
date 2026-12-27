//! Halaman Statistik (Clean Modern Analytics Dashboard):
//! 4 Hero KPI + delta periode nyata, bar chart aktivitas + Top Artis (ternormalisasi),
//! Kartu Insight Kuning Kaset dari data lokal, Heatmap Hari x Jam (7x24), Top Lagu,
//! serta Arsip Pita bulanan + ekspor PNG/JSON.

use chrono::Local;
use gpui::{div, prelude::*, px, Context, Div, FontWeight, Hsla, SharedString};
use kaset_core::db::stats::{Rentang, Statistik};

use crate::model::ToastKind;
use crate::{covers, theme, ui, Root};

/// Hari lokal pengguna dalam menit ke timur (dipakai core untuk bucket hari).
fn ofset_lokal() -> i32 {
    Local::now().offset().local_minus_utc() / 60
}

/// Offset zona waktu lokal dalam milidetik (dipakai rekap bulanan).
fn ofset_lokal_ms() -> i64 {
    i64::from(Local::now().offset().local_minus_utc()) * 1_000
}

fn parse_periode(periode: &str) -> Option<(i32, u32)> {
    let (y, m) = periode.split_once('-')?;
    let tahun = y.parse::<i32>().ok()?;
    let bulan = m.parse::<u32>().ok()?;
    (1..=12).contains(&bulan).then_some((tahun, bulan))
}

fn fmt_label_bulan(periode: &str, bahasa: kaset_core::i18n::Bahasa) -> String {
    const NAMA_BULAN_ID: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    const NAMA_BULAN_EN: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let nama_bulan = match bahasa {
        kaset_core::i18n::Bahasa::Id => &NAMA_BULAN_ID,
        kaset_core::i18n::Bahasa::En => &NAMA_BULAN_EN,
    };
    if let Some((y, m)) = parse_periode(periode) {
        let nama = nama_bulan[(m - 1) as usize];
        format!("{nama} {y}")
    } else {
        periode.to_string()
    }
}

fn fmt_nama_bulan_panjang(periode: &str, bahasa: kaset_core::i18n::Bahasa) -> String {
    const NAMA_PANJANG_ID: [&str; 12] = [
        "Januari",
        "Februari",
        "Maret",
        "April",
        "Mei",
        "Juni",
        "Juli",
        "Agustus",
        "September",
        "Oktober",
        "November",
        "Desember",
    ];
    const NAMA_PANJANG_EN: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let daftar = match bahasa {
        kaset_core::i18n::Bahasa::Id => &NAMA_PANJANG_ID,
        kaset_core::i18n::Bahasa::En => &NAMA_PANJANG_EN,
    };
    if let Some((y, m)) = parse_periode(periode) {
        format!("{} {y}", daftar[(m - 1) as usize])
    } else {
        periode.to_string()
    }
}

fn fmt_jam_puncak(jam: u8) -> String {
    format!("{jam:02}:00 – {:02}:00", (jam + 1) % 24)
}

/// Muat rekap untuk bulan yang sedang dipilih (`root.stats_bulan_aktif`).
pub fn muat_rekap_aktif(root: &mut Root) {
    let Some(periode) = root.stats_bulan_aktif.clone() else {
        root.stats_rekap = None;
        return;
    };
    let Some((tahun, bulan)) = parse_periode(&periode) else {
        root.stats_rekap = None;
        return;
    };
    let sekarang_ms = kaset_core::clock::trusted_now_ms(&root.state.db);
    root.stats_rekap = kaset_core::db::stats::hitung_rekap_bulanan(
        &root.state.db,
        tahun,
        bulan,
        ofset_lokal_ms(),
        sekarang_ms,
    )
    .ok();
}

/// Buka mode Arsip Pita untuk bulan tertentu (atau default featured/terbaru).
pub fn buka_arsip_bulan(root: &mut Root, periode: Option<String>) {
    root.stats_arsip_mode = true;
    if let Some(p) = periode {
        root.stats_bulan_aktif = Some(p);
    } else if root.stats_bulan_aktif.is_none() {
        root.stats_bulan_aktif = root.stats_bulan_arsip.first().cloned();
    }
    muat_rekap_aktif(root);
}

/// Muat ulang ringkasan statistik dari DB (dipanggil saat masuk halaman).
pub fn muat(root: &mut Root) {
    let sekarang_ms = kaset_core::clock::trusted_now_ms(&root.state.db);
    match kaset_core::db::stats::hitung(
        &root.state.db,
        root.stats_range,
        ofset_lokal(),
        sekarang_ms,
        8,
    ) {
        Ok(st) => {
            root.stats = Some(st);
            root.stats_err = None;
        }
        Err(e) => {
            root.stats = None;
            root.stats_err = Some(format!(
                "{}: {e}",
                root.bi("Gagal memuat statistik", "Failed to load statistics")
            ));
        }
    }

    let raw_cfg = kaset_core::remote_config::muat_recap_config(&root.state.db);
    root.stats_bulan_arsip =
        kaset_core::db::stats::daftar_bulan_arsip(&root.state.db, ofset_lokal_ms(), sekarang_ms)
            .unwrap_or_default();
    root.recap_remote_cfg = kaset_core::remote_config::resolve_recap_banner(
        &raw_cfg,
        &root.stats_bulan_arsip,
        ofset_lokal_ms(),
        sekarang_ms,
    )
    .unwrap_or_default();

    let pilihan_masih_ada = root
        .stats_bulan_aktif
        .as_ref()
        .is_some_and(|p| root.stats_bulan_arsip.contains(p));
    if !pilihan_masih_ada {
        let featured = root
            .recap_remote_cfg
            .featured_month
            .as_ref()
            .filter(|m| root.stats_bulan_arsip.contains(*m))
            .cloned();
        root.stats_bulan_aktif = featured.or_else(|| root.stats_bulan_arsip.first().cloned());
    }
    muat_rekap_aktif(root);
}

pub fn ekspor(root: &mut Root) {
    let hasil = kaset_core::db::listen::ekspor_event(&root.state.db, 2000)
        .map_err(|e| e.to_string())
        .and_then(|ev| serde_json::to_string_pretty(&ev).map_err(|e| e.to_string()));
    match hasil {
        Ok(teks) => crate::files::save_text(
            root.pick_queue.clone(),
            root.bi("Ekspor data mendengar", "Export listening data"),
            "kaset-events.json",
            teks,
        ),
        Err(e) => {
            root.show_toast(
                format!("{}: {e}", root.bi("Ekspor gagal", "Export failed")),
                ToastKind::Danger,
            );
        }
    }
}

/// Baca berkas event lalu impor. Dipanggil dari `handle_pick` setelah dialog.
pub fn impor(root: &mut Root, isi: &str) {
    let events: Vec<kaset_core::db::listen::ListenEventSync> = match serde_json::from_str(isi) {
        Ok(v) => v,
        Err(e) => {
            root.show_toast(
                format!(
                    "{}: {e}",
                    root.bi("File JSON-nya tidak valid", "Invalid JSON file")
                ),
                ToastKind::Danger,
            );
            return;
        }
    };
    match kaset_core::db::listen::impor_event(&root.state.db, &events) {
        Ok(n) => {
            muat(root);
            root.show_toast(
                format!(
                    "{n} {}",
                    root.bi("data mendengar diimpor", "listening events imported")
                ),
                ToastKind::Ok,
            );
        }
        Err(e) => root.show_toast(
            format!("{}: {e}", root.bi("Impor data gagal", "Data import failed")),
            ToastKind::Danger,
        ),
    }
}

pub fn ekspor_kartu_png(root: &mut Root) {
    let Some(rekap) = root.stats_rekap.clone() else {
        root.show_toast(
            root.bi(
                "Belum ada rekap bulanan untuk diekspor",
                "No monthly recap available to export",
            ),
            ToastKind::Danger,
        );
        return;
    };
    let nama_profil = Some(root.auth.nama().to_string());
    crate::files::save_recap_png(root.pick_queue.clone(), rekap, nama_profil);
}

/// Render gambar ringkasan statistik untuk rentang aktif lalu buka dialog
/// simpan PNG (lebar tetap 1080 px, bahasa mengikuti aplikasi).
pub fn unduh_gambar_png(root: &mut Root) {
    let bahasa = root.bahasa_aktif();
    let sekarang_ms = kaset_core::clock::trusted_now_ms(&root.state.db);
    match kaset_core::statistik_gambar::siapkan(
        &root.state.db,
        root.stats_range,
        bahasa,
        ofset_lokal(),
        sekarang_ms,
    ) {
        Ok(spek) => crate::files::export_stats_png(root.pick_queue.clone(), spek, bahasa),
        Err(e) => root.show_toast(
            format!(
                "{}: {e}",
                kaset_core::i18n::teks(bahasa, kaset_core::i18n::Kunci::GagalMemuat)
            ),
            ToastKind::Danger,
        ),
    }
}

pub fn reset(root: &mut Root) {
    match kaset_core::db::listen::hapus_semua(&root.state.db) {
        Ok(n) => {
            muat(root);
            root.show_toast(
                format!(
                    "{n} {}",
                    root.bi("data statistik dihapus", "statistics records deleted")
                ),
                ToastKind::Ok,
            );
        }
        Err(e) => root.show_toast(
            format!("{}: {e}", root.bi("Reset gagal", "Reset failed")),
            ToastKind::Danger,
        ),
    }
}

pub(crate) fn fmt_durasi(ms: i64, bahasa: kaset_core::i18n::Bahasa) -> String {
    let s = (ms / 1000).max(0);
    let (j, m) = (s / 3600, (s % 3600) / 60);
    match bahasa {
        kaset_core::i18n::Bahasa::Id => {
            if j > 0 {
                format!("{j}j {m:02}m")
            } else if m > 0 {
                format!("{m}m {:02}d", s % 60)
            } else {
                format!("{s} dtk")
            }
        }
        kaset_core::i18n::Bahasa::En => {
            if j > 0 {
                format!("{j}h {m:02}m")
            } else if m > 0 {
                format!("{m}m {:02}s", s % 60)
            } else {
                format!("{s}s")
            }
        }
    }
}

fn fmt_durasi_singkat(ms: i64, bahasa: kaset_core::i18n::Bahasa) -> String {
    let s = (ms / 1000).max(0);
    let j = s / 3600;
    let m = (s % 3600) / 60;
    match bahasa {
        kaset_core::i18n::Bahasa::Id => {
            if j > 0 {
                format!("{j}j {m}m")
            } else if m > 0 {
                format!("{m}m")
            } else {
                format!("{s}d")
            }
        }
        kaset_core::i18n::Bahasa::En => {
            if j > 0 {
                format!("{j}h {m}m")
            } else if m > 0 {
                format!("{m}m")
            } else {
                format!("{s}s")
            }
        }
    }
}

/// Ringkasan nyata dari matriks `per_hari_jam` (7 hari x 24 jam).
struct RingkasanHariJam {
    puncak_hari: usize,
    puncak_jam: usize,
    puncak_ms: i64,
    persen_hari_kerja: u32,
    persen_malam: u32,
}

fn ringkasan_hari_jam(mat: &[[i64; 24]; 7]) -> RingkasanHariJam {
    let mut total = 0i64;
    let mut kerja = 0i64;
    let mut malam = 0i64;
    let mut puncak_hari = 0usize;
    let mut puncak_jam = 0usize;
    let mut puncak_ms = 0i64;

    for (d, row) in mat.iter().enumerate() {
        for (h, &ms) in row.iter().enumerate() {
            total += ms;
            if d < 5 {
                kerja += ms;
            }
            if h >= 18 {
                malam += ms;
            }
            if ms > puncak_ms {
                puncak_ms = ms;
                puncak_hari = d;
                puncak_jam = h;
            }
        }
    }

    let persen_hari_kerja = if total > 0 {
        ((kerja as f64 / total as f64) * 100.0).round() as u32
    } else {
        0
    };
    let persen_malam = if total > 0 {
        ((malam as f64 / total as f64) * 100.0).round() as u32
    } else {
        0
    };

    RingkasanHariJam {
        puncak_hari,
        puncak_jam,
        puncak_ms,
        persen_hari_kerja,
        persen_malam,
    }
}

const HARI_PENDEK_ID: [&str; 7] = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];
const HARI_PENDEK_EN: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const HARI_PANJANG_ID: [&str; 7] = [
    "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu",
];
const HARI_PANJANG_EN: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

fn hari_pendek(bahasa: kaset_core::i18n::Bahasa) -> &'static [&'static str; 7] {
    match bahasa {
        kaset_core::i18n::Bahasa::Id => &HARI_PENDEK_ID,
        kaset_core::i18n::Bahasa::En => &HARI_PENDEK_EN,
    }
}

/// Bangun kalimat insight nyata dari data lokal `Statistik` (0 angka palsu).
fn bangun_insight(
    st: &Statistik,
    ring: &RingkasanHariJam,
    bahasa: kaset_core::i18n::Bahasa,
) -> (String, u32) {
    if st.total_ms <= 0 || ring.puncak_ms <= 0 {
        return (
            ui::bi(
                bahasa,
                "Putar beberapa lagu dulu. Kaset akan merangkum pola dengarmu secara otomatis dari data lokal.",
                "Play a few tracks first. Kaset will summarize your listening habits automatically from local data.",
            )
            .to_string(),
            0,
        );
    }
    let hari = match bahasa {
        kaset_core::i18n::Bahasa::Id => HARI_PANJANG_ID[ring.puncak_hari],
        kaset_core::i18n::Bahasa::En => HARI_PANJANG_EN[ring.puncak_hari],
    };
    let jam = format!("{:02}:00", ring.puncak_jam);
    if ring.persen_malam >= 40 {
        let teks = match bahasa {
            kaset_core::i18n::Bahasa::Id => format!(
                "Puncak dengarmu hari {hari} pukul {jam}. {}% waktu dengarmu terjadi setelah pukul 18:00.",
                ring.persen_malam
            ),
            kaset_core::i18n::Bahasa::En => format!(
                "Your peak listening is on {hari} at {jam}. {}% of your listening happens after 18:00.",
                ring.persen_malam
            ),
        };
        (teks, ring.persen_malam)
    } else if ring.persen_hari_kerja >= 60 {
        let teks = match bahasa {
            kaset_core::i18n::Bahasa::Id => format!(
                "Puncak dengarmu hari {hari} pukul {jam}. {}% sesi mendengarmu berlangsung di hari kerja.",
                ring.persen_hari_kerja
            ),
            kaset_core::i18n::Bahasa::En => format!(
                "Your peak listening is on {hari} at {jam}. {}% of your sessions happen on weekdays.",
                ring.persen_hari_kerja
            ),
        };
        (teks, ring.persen_hari_kerja)
    } else if let Some(top) = st.artis_teratas.first() {
        let porsi = ((top.total_ms as f64 / st.total_ms.max(1) as f64) * 100.0).round() as u32;
        let teks = match bahasa {
            kaset_core::i18n::Bahasa::Id => format!(
                "Puncak dengarmu hari {hari} pukul {jam}. {} menyumbang {}% dari total waktu dengarmu.",
                top.artis, porsi
            ),
            kaset_core::i18n::Bahasa::En => format!(
                "Your peak listening is on {hari} at {jam}. {} makes up {}% of your total listening time.",
                top.artis, porsi
            ),
        };
        (teks, porsi)
    } else {
        let teks = match bahasa {
            kaset_core::i18n::Bahasa::Id => format!(
                "Puncak dengarmu hari {hari} pukul {jam} dengan total {} didengarkan.",
                fmt_durasi(st.total_ms, bahasa)
            ),
            kaset_core::i18n::Bahasa::En => format!(
                "Your peak listening is on {hari} at {jam} with {} listened in total.",
                fmt_durasi(st.total_ms, bahasa)
            ),
        };
        (teks, ring.persen_hari_kerja)
    }
}

/// Siapkan batang grafik aktivitas (maks 14 batang harian, atau bulanan jika
/// rentang panjang mencakup minimal 4 bulan berbeda agar grafik tidak kosong).
fn siapkan_batang_aktivitas(
    st: &Statistik,
    rentang: Rentang,
    bahasa: kaset_core::i18n::Bahasa,
) -> Vec<(String, i64)> {
    const BULAN_PENDEK_ID: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    const BULAN_PENDEK_EN: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let bulan_pendek = match bahasa {
        kaset_core::i18n::Bahasa::Id => &BULAN_PENDEK_ID,
        kaset_core::i18n::Bahasa::En => &BULAN_PENDEK_EN,
    };
    let mut per_bulan: std::collections::BTreeMap<String, i64> = Default::default();
    for h in &st.per_hari {
        if h.tanggal.len() >= 7 {
            *per_bulan.entry(h.tanggal[..7].to_string()).or_default() += h.total_ms;
        }
    }
    let agregat_bulanan =
        matches!(rentang, Rentang::Tahun | Rentang::Semua) && per_bulan.len() >= 4;
    if agregat_bulanan {
        let mut items: Vec<(String, i64)> = per_bulan
            .into_iter()
            .map(|(ym, ms)| {
                let lbl = parse_periode(&ym)
                    .map(|(_, m)| bulan_pendek[(m - 1) as usize].to_string())
                    .unwrap_or(ym);
                (lbl, ms)
            })
            .collect();
        if items.len() > 12 {
            items = items.split_off(items.len() - 12);
        }
        items
    } else {
        let start = st.per_hari.len().saturating_sub(14);
        st.per_hari[start..]
            .iter()
            .map(|h| {
                let lbl = if h.tanggal.len() >= 10 {
                    format!("{}/{}", &h.tanggal[8..10], &h.tanggal[5..7])
                } else {
                    h.tanggal.clone()
                };
                (lbl, h.total_ms)
            })
            .collect()
    }
}

fn kpi_card(label: &str, nilai: String, sub: String, delta: Option<i32>) -> Div {
    let mut nilai_row = div()
        .flex()
        .flex_row()
        .items_baseline()
        .gap_2()
        .flex_wrap()
        .child(
            div()
                .text_size(px(26.0))
                .line_height(px(30.0))
                .font_family(theme::font_display())
                .font_weight(FontWeight::BOLD)
                .text_color(theme::ink())
                .child(SharedString::from(nilai)),
        );

    if let Some(pct) = delta {
        let naik = pct >= 0;
        let warna = if naik { theme::ok() } else { theme::danger() };
        nilai_row = nilai_row.child(
            div()
                .px_2()
                .py(px(2.0))
                .rounded(theme::r_pill())
                .bg(warna.opacity(0.16))
                .text_size(theme::ts_label())
                .font_family(theme::font_mono())
                .font_weight(FontWeight::BOLD)
                .text_color(warna)
                .child(SharedString::from(if naik {
                    format!("+{pct}%")
                } else {
                    format!("{pct}%")
                })),
        );
    }

    div()
        .flex_1()
        .min_w(px(165.0))
        .p_4()
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
        .flex()
        .flex_col()
        .gap_1p5()
        .child(
            div()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::muted())
                .child(SharedString::from(label.to_string())),
        )
        .child(nilai_row)
        .child(
            div()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .text_color(theme::dim())
                .child(SharedString::from(sub)),
        )
}

/// Chip segmented pill filter rentang waktu (`Hari ini` .. `Semua`).
fn rentang_chip(
    id: &'static str,
    label: &'static str,
    aktif: bool,
    nilai: Rentang,
    cx: &mut Context<Root>,
) -> gpui::Stateful<Div> {
    let aktif_bg = if theme::mode() == theme::Mode::Dark {
        theme::panel_3()
    } else {
        theme::panel()
    };
    div()
        .id(id)
        .cursor_pointer()
        .h(px(28.0))
        .px_3()
        .flex()
        .items_center()
        .rounded(theme::r_pill())
        .text_size(theme::ts_meta())
        .font_family(theme::font_body())
        .font_weight(if aktif {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .when(aktif, |el| el.bg(aktif_bg).text_color(theme::ink()))
        .when(!aktif, |el| {
            el.text_color(theme::muted())
                .hover(|s| s.text_color(theme::ink()))
        })
        .on_click(cx.listener(move |this, _, _w, cx| {
            this.stats_arsip_mode = false;
            this.stats_range = nilai;
            muat(this);
            cx.notify();
        }))
        .child(label)
}

fn warna_sel_heatmap(ms: i64, maks: i64) -> Hsla {
    if ms <= 0 || maks <= 0 {
        return theme::panel_3();
    }
    let rasio = (ms as f32 / maks as f32).clamp(0.0, 1.0);
    let basis = if theme::mode() == theme::Mode::Dark {
        theme::accent()
    } else {
        gpui::rgb(0xC99700).into()
    };
    let alpha = if rasio < 0.25 {
        0.26
    } else if rasio < 0.55 {
        0.52
    } else if rasio < 0.80 {
        0.78
    } else {
        1.0
    };
    basis.opacity(alpha)
}

pub fn render(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let bahasa = root.bahasa_aktif();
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
                    .text_size(theme::ts_head())
                    .font_family(theme::font_display())
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::ink())
                    .child(root.bi("Statistik", "Statistics")),
            )
            .child(
                div()
                    .text_size(theme::ts_body())
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child(SharedString::from(root.stats_err.clone().unwrap_or_else(
                        || {
                            root.bi("Belum ada data mendengar.", "No listening data yet.")
                                .to_string()
                        },
                    ))),
            );
    };

    let head = div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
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
                                .text_size(px(24.0))
                                .line_height(px(28.0))
                                .font_family(theme::font_display())
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::ink())
                                .child(root.bi("Statistik", "Statistics")),
                        )
                        .child(
                            div()
                                .text_size(theme::ts_meta())
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .child(root.bi(
                                    "Ringkasan aktivitas & pola mendengarmu",
                                    "Summary of your listening activity and habits",
                                )),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .when(!root.stats_arsip_mode, |el| {
                            el.child(
                                ui::primary(
                                    "stat-unduh-gambar",
                                    ui::sentence_case(kaset_core::i18n::teks(
                                        bahasa,
                                        kaset_core::i18n::Kunci::UnduhGambar,
                                    )),
                                )
                                .on_click(cx.listener(
                                    |this, _, _w, cx| {
                                        unduh_gambar_png(this);
                                        cx.notify();
                                    },
                                )),
                            )
                        })
                        .child(
                            ui::ghost("stat-expor", root.bi("Ekspor JSON", "Export JSON"))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    ekspor(this);
                                    cx.notify();
                                })),
                        )
                        .child(
                            ui::ghost("stat-impor", root.bi("Impor JSON", "Import JSON")).on_click(
                                cx.listener(|this, _, _w, cx| {
                                    crate::files::open_stats(this.pick_queue.clone());
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            ui::danger_ghost("stat-reset", root.bi("Hapus", "Clear")).on_click(
                                cx.listener(|this, _, _w, cx| {
                                    this.stats_reset_open = true;
                                    cx.notify();
                                }),
                            ),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .flex_wrap()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .flex_wrap()
                        .gap_0p5()
                        .p(px(3.0))
                        .rounded(theme::r_pill())
                        .bg(theme::panel_2())
                        .child(rentang_chip(
                            "stat-rentang-hari",
                            root.bi("Hari ini", "Today"),
                            !root.stats_arsip_mode && matches!(root.stats_range, Rentang::Hari),
                            Rentang::Hari,
                            cx,
                        ))
                        .child(rentang_chip(
                            "stat-rentang-minggu",
                            root.bi("7 Hari", "7 Days"),
                            !root.stats_arsip_mode && matches!(root.stats_range, Rentang::Minggu),
                            Rentang::Minggu,
                            cx,
                        ))
                        .child(rentang_chip(
                            "stat-rentang-bulan",
                            root.bi("30 Hari", "30 Days"),
                            !root.stats_arsip_mode && matches!(root.stats_range, Rentang::Bulan),
                            Rentang::Bulan,
                            cx,
                        ))
                        .child(rentang_chip(
                            "stat-rentang-tahun",
                            root.bi("1 Tahun", "1 Year"),
                            !root.stats_arsip_mode && matches!(root.stats_range, Rentang::Tahun),
                            Rentang::Tahun,
                            cx,
                        ))
                        .child(rentang_chip(
                            "stat-rentang-semua",
                            root.bi("Semua", "All time"),
                            !root.stats_arsip_mode && matches!(root.stats_range, Rentang::Semua),
                            Rentang::Semua,
                            cx,
                        )),
                )
                .child(
                    ui::pill(
                        "stat-mode-arsip",
                        root.bi("Arsip Pita", "Tape Archive"),
                        root.stats_arsip_mode,
                    )
                    .on_click(cx.listener(|this, _, _w, cx| {
                        buka_arsip_bulan(this, None);
                        cx.notify();
                    })),
                ),
        );

    // ---- Row 1: 4 Hero KPI Cards ----
    let delta_pct = st.prev_total_ms.and_then(|prev| {
        if prev > 0 {
            Some((((st.total_ms - prev) as f64 / prev as f64) * 100.0).round() as i32)
        } else {
            None
        }
    });
    let rata_hari_aktif = if !st.per_hari.is_empty() {
        let rata = fmt_durasi_singkat(st.total_ms / st.per_hari.len() as i64, bahasa);
        match bahasa {
            kaset_core::i18n::Bahasa::Id => format!("Rata-rata {rata}/hari aktif"),
            kaset_core::i18n::Bahasa::En => format!("Avg {rata}/active day"),
        }
    } else {
        root.bi("Belum ada hari aktif", "No active days yet")
            .to_string()
    };

    let kpi_row = div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_3()
        .child(kpi_card(
            root.bi("Total waktu dengar", "Total listening time"),
            fmt_durasi(st.total_ms, bahasa),
            if delta_pct.is_some() {
                root.bi("dibanding periode sebelumnya", "vs previous period")
                    .to_string()
            } else {
                format!(
                    "{} {}",
                    st.per_hari.len(),
                    root.bi("hari aktif", "active days")
                )
            },
            delta_pct,
        ))
        .child(kpi_card(
            root.bi("Total putar", "Total plays"),
            format!("{}", st.total_putaran),
            root.bi("sesi lagu lengkap", "completed track sessions")
                .to_string(),
            None,
        ))
        .child(kpi_card(
            root.bi("Lagu & artis unik", "Unique tracks & artists"),
            format!("{} {}", st.total_lagu_unik, root.bi("lagu", "tracks")),
            format!(
                "{} {}",
                st.total_artis_unik,
                root.bi("artis utama", "primary artists")
            ),
            None,
        ))
        .child(kpi_card(
            root.bi("Streak aktif", "Active streak"),
            format!("{} {}", st.streak_hari, root.bi("hari", "days")),
            rata_hari_aktif,
            None,
        ));

    // ---- Row 2: Split Analytics (Bar Chart ~60% + Top Artis ~40%) ----
    let batang = siapkan_batang_aktivitas(&st, root.stats_range, bahasa);
    let maks_batang = batang.iter().map(|(_, ms)| *ms).max().unwrap_or(0);
    let idx_puncak = batang
        .iter()
        .enumerate()
        .max_by_key(|(_, (_, ms))| *ms)
        .filter(|(_, (_, ms))| *ms > 0)
        .map(|(i, _)| i);

    let bar_chart_body = if batang.is_empty() {
        ui::empty_state(
            root.bi("Belum ada grafik aktivitas", "No activity chart yet"),
            root.bi(
                "Putar lagu di rentang ini untuk melihat tren harianmu.",
                "Play tracks in this range to see your daily trend.",
            ),
        )
    } else {
        let mut bars = div()
            .w_full()
            .h(px(176.0))
            .pt_1()
            .flex()
            .flex_row()
            .items_end()
            .gap_1p5();
        for (i, (lbl, ms)) in batang.iter().enumerate() {
            let is_peak = idx_puncak == Some(i);
            let h_px = if maks_batang > 0 && *ms > 0 {
                ((*ms as f32 / maks_batang as f32) * 124.0).max(10.0)
            } else {
                0.0
            };
            let badge_slot = div()
                .h(px(22.0))
                .flex()
                .items_center()
                .justify_center()
                .when(is_peak, |el| {
                    el.child(
                        div()
                            .px_1p5()
                            .py(px(1.5))
                            .rounded(theme::r_pill())
                            .bg(theme::accent())
                            .text_size(px(10.0))
                            .font_family(theme::font_mono())
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::accent_ink())
                            .whitespace_nowrap()
                            .child(SharedString::from(fmt_durasi_singkat(*ms, bahasa))),
                    )
                });
            let mut track_slot = div()
                .w_full()
                .max_w(px(30.0))
                .h(px(124.0))
                .rounded(px(6.0))
                .bg(theme::panel_3().opacity(0.32))
                .overflow_hidden()
                .flex()
                .flex_col()
                .justify_end();
            if h_px > 0.0 {
                let isi_bar = if is_peak {
                    div()
                        .w_full()
                        .h(px(h_px))
                        .rounded(px(6.0))
                        .bg(theme::accent())
                } else {
                    div()
                        .w_full()
                        .h(px(h_px))
                        .rounded(px(6.0))
                        .bg(theme::panel_3())
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(div().w_full().h(px(3.0)).bg(theme::accent().opacity(0.70)))
                };
                track_slot = track_slot.child(isi_bar);
            }
            let col = div()
                .flex_1()
                .min_w(px(16.0))
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_end()
                .gap_1p5()
                .child(badge_slot)
                .child(track_slot)
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_family(theme::font_mono())
                        .text_color(if is_peak {
                            theme::accent_text()
                        } else {
                            theme::dim()
                        })
                        .whitespace_nowrap()
                        .child(SharedString::from(lbl.clone())),
                );
            bars = bars.child(col);
        }
        bars
    };

    let chart_card = div()
        .flex_grow()
        .flex_basis(px(420.0))
        .min_w(px(280.0))
        .p_4()
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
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
                .child(
                    div()
                        .text_size(theme::ts_title())
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .child(root.bi("Aktivitas mendengar", "Listening activity")),
                )
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(SharedString::from(format!(
                            "Total {}",
                            fmt_durasi(st.total_ms, bahasa)
                        ))),
                ),
        )
        .child(bar_chart_body);

    let max_artis_ms = st
        .artis_teratas
        .first()
        .map(|a| a.total_ms.max(1))
        .unwrap_or(1);
    let mut daftar_artis = div().flex().flex_col().gap_2p5();
    if st.artis_teratas.is_empty() {
        daftar_artis = daftar_artis.child(
            div()
                .py_6()
                .text_size(theme::ts_meta())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(root.bi(
                    "Belum ada data artis di rentang ini.",
                    "No artist data in this range yet.",
                )),
        );
    } else {
        for (i, a) in st.artis_teratas.iter().take(6).enumerate() {
            let porsi = (a.total_ms as f32 / max_artis_ms as f32).clamp(0.06, 1.0);
            let nama_klik = a.artis.clone();
            daftar_artis = daftar_artis.child(
                div()
                    .id(SharedString::from(format!("top-artis-{i}")))
                    .cursor_pointer()
                    .p_1p5()
                    .rounded(theme::r_md())
                    .hover(|s| s.bg(theme::panel_3()))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.buka_artis(&nama_klik, cx);
                    }))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .w(px(18.0))
                                            .text_size(theme::ts_label())
                                            .font_family(theme::font_mono())
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if i == 0 {
                                                theme::accent_text()
                                            } else {
                                                theme::dim()
                                            })
                                            .child(SharedString::from(format!("{}", i + 1))),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .text_size(theme::ts_body())
                                            .font_family(theme::font_body())
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::ink())
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .line_clamp(1)
                                            .child(SharedString::from(a.artis.clone())),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_mono())
                                    .text_color(theme::muted())
                                    .child(SharedString::from(format!(
                                        "{} {} · {}",
                                        a.jumlah_lagu,
                                        root.bi("lagu", "tracks"),
                                        fmt_durasi_singkat(a.total_ms, bahasa)
                                    ))),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(4.0))
                            .rounded_full()
                            .overflow_hidden()
                            .bg(theme::seg_empty())
                            .child(div().h_full().w(gpui::relative(porsi)).rounded_full().bg(
                                if i == 0 {
                                    theme::accent()
                                } else {
                                    theme::seg_fill().opacity(0.65)
                                },
                            )),
                    ),
            );
        }
    }

    let artis_card = div()
        .flex_grow()
        .flex_basis(px(300.0))
        .min_w(px(260.0))
        .p_4()
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_size(theme::ts_title())
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .child(root.bi("Artis teratas", "Top artists")),
                )
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::dim())
                        .child(root.bi(
                            "Kolaborasi otomatis digabung ke artis utama",
                            "Collaborations auto-merged to primary artist",
                        )),
                ),
        )
        .child(daftar_artis);

    let row2 = div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_3()
        .child(chart_card)
        .child(artis_card);

    // ---- Row 3: 2-Column Pattern Row (Yellow Insight + 7x24 Heatmap) ----
    let ring = ringkasan_hari_jam(&st.per_hari_jam);
    let (insight_teks, insight_persen) = bangun_insight(&st, &ring, bahasa);
    let seg_aktif = (((insight_persen.min(100) as f32) / 10.0).round() as usize).min(10);
    let mut meter = div().flex().flex_row().gap_1();
    for s in 0..10usize {
        meter = meter.child(
            div()
                .flex_1()
                .h(px(6.0))
                .rounded_full()
                .bg(if s < seg_aktif {
                    theme::accent_ink()
                } else {
                    theme::accent_ink().opacity(0.22)
                }),
        );
    }

    let insight_card = div()
        .flex_grow()
        .flex_basis(px(260.0))
        .min_w(px(230.0))
        .p_4()
        .rounded(theme::r_lg())
        .bg(theme::accent())
        .text_color(theme::accent_ink())
        .flex()
        .flex_col()
        .justify_between()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div().flex().flex_row().child(
                        div()
                            .px_2p5()
                            .py_1()
                            .rounded(theme::r_pill())
                            .bg(theme::accent_ink().opacity(0.14))
                            .text_size(theme::ts_label())
                            .font_family(theme::font_body())
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::accent_ink())
                            .child(root.bi("Insight Kaset", "Kaset Insight")),
                    ),
                )
                .child(
                    div()
                        .text_size(px(16.0))
                        .line_height(px(23.0))
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme::accent_ink())
                        .child(SharedString::from(insight_teks)),
                ),
        )
        .child(meter);

    // Heatmap 7 hari x 24 jam
    let maks_sel = st
        .per_hari_jam
        .iter()
        .flat_map(|r| r.iter())
        .copied()
        .max()
        .unwrap_or(0);
    let hari_lbl = hari_pendek(bahasa);
    let mut grid_hm = div().flex().flex_col().gap(px(3.0));
    for (d, row) in st.per_hari_jam.iter().enumerate() {
        let mut baris = div().flex().flex_row().items_center().gap(px(3.0)).child(
            div()
                .w(px(28.0))
                .flex_none()
                .text_size(px(10.0))
                .font_family(theme::font_mono())
                .text_color(theme::dim())
                .child(hari_lbl[d]),
        );
        for &ms in row {
            baris = baris.child(
                div()
                    .flex_1()
                    .h(px(12.0))
                    .rounded(px(3.0))
                    .bg(warna_sel_heatmap(ms, maks_sel)),
            );
        }
        grid_hm = grid_hm.child(baris);
    }

    let skala_hm = div()
        .pl(px(31.0))
        .flex()
        .flex_row()
        .justify_between()
        .text_size(px(10.0))
        .font_family(theme::font_mono())
        .text_color(theme::dim())
        .child("00")
        .child("06")
        .child("12")
        .child("18")
        .child("23");

    let ringkas_item = |lbl: &'static str, val: String| {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(
                div()
                    .text_size(theme::ts_label())
                    .font_family(theme::font_body())
                    .text_color(theme::dim())
                    .child(lbl),
            )
            .child(
                div()
                    .text_size(theme::ts_body())
                    .font_family(theme::font_display())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::ink())
                    .child(SharedString::from(val)),
            )
    };

    let heatmap_card = div()
        .flex_grow()
        .flex_basis(px(460.0))
        .min_w(px(320.0))
        .p_4()
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
        .flex()
        .flex_col()
        .justify_between()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_size(theme::ts_title())
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .child(root.bi("Pola hari & jam", "Day & hour pattern")),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(10.0))
                                .font_family(theme::font_body())
                                .text_color(theme::dim())
                                .child(root.bi("Sepi", "Low")),
                        )
                        .children([0i64, 25, 55, 100].map(|v| {
                            div()
                                .w(px(10.0))
                                .h(px(10.0))
                                .rounded(px(2.0))
                                .bg(warna_sel_heatmap(v, 100))
                        }))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .font_family(theme::font_body())
                                .text_color(theme::dim())
                                .child(root.bi("Padat", "High")),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(grid_hm)
                .child(skala_hm),
        )
        .child(
            div()
                .pt_2()
                .border_t_1()
                .border_color(theme::line())
                .flex()
                .flex_row()
                .gap_3()
                .child(ringkas_item(
                    root.bi("Jam puncak", "Peak hour"),
                    if ring.puncak_ms > 0 {
                        format!("{} {:02}:00", hari_lbl[ring.puncak_hari], ring.puncak_jam)
                    } else {
                        "—".to_string()
                    },
                ))
                .child(ringkas_item(
                    root.bi("Hari kerja", "Weekdays"),
                    if st.total_ms > 0 {
                        format!("{}%", ring.persen_hari_kerja)
                    } else {
                        "—".to_string()
                    },
                ))
                .child(ringkas_item(
                    root.bi("Setelah 18:00", "After 18:00"),
                    if st.total_ms > 0 {
                        format!("{}%", ring.persen_malam)
                    } else {
                        "—".to_string()
                    },
                )),
        );

    // ---- Row 4: Full-Width Top Lagu (2-column grid with cover art) ----
    let mut top_lagu = div().w_full().flex().flex_row().flex_wrap().gap_2();
    if st.lagu_teratas.is_empty() {
        top_lagu = top_lagu.child(
            div()
                .py_6()
                .text_size(theme::ts_meta())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(root.bi("Belum ada lagu diputar.", "No tracks played yet.")),
        );
    } else {
        for (i, l) in st.lagu_teratas.iter().take(8).enumerate() {
            let vid = l.video_id.clone();
            let sampul = div()
                .flex_none()
                .w(px(38.0))
                .h(px(38.0))
                .rounded(theme::r_sm())
                .overflow_hidden()
                .child(covers::art(38.0, &l.video_id, &l.judul, &root.covers));
            top_lagu = top_lagu.child(
                div()
                    .id(SharedString::from(format!("top-lagu-{i}")))
                    .flex_grow()
                    .flex_basis(px(340.0))
                    .min_w(px(260.0))
                    .cursor_pointer()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2p5()
                    .px_2p5()
                    .py_2()
                    .rounded(theme::r_md())
                    .bg(theme::panel().opacity(0.42))
                    .hover(|s| s.bg(theme::panel_3()))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.putar_video_id(&vid, cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .items_center()
                            .gap_2p5()
                            .min_w_0()
                            .child(
                                div()
                                    .w(px(18.0))
                                    .flex_none()
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_mono())
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if i == 0 {
                                        theme::accent_text()
                                    } else {
                                        theme::dim()
                                    })
                                    .child(SharedString::from(format!("{}", i + 1))),
                            )
                            .child(sampul)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(theme::ts_meta())
                                            .font_family(theme::font_body())
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::ink())
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .line_clamp(1)
                                            .child(SharedString::from(l.judul.clone())),
                                    )
                                    .child(
                                        div()
                                            .text_size(theme::ts_label())
                                            .font_family(theme::font_body())
                                            .text_color(theme::muted())
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .line_clamp(1)
                                            .child(SharedString::from(l.artis.clone())),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(theme::ts_label())
                            .font_family(theme::font_mono())
                            .text_color(theme::dim())
                            .child(SharedString::from(format!(
                                "{}x · {}",
                                l.putaran,
                                fmt_durasi_singkat(l.total_ms, bahasa)
                            ))),
                    ),
            );
        }
    }

    let lagu_card = div()
        .w_full()
        .p_4()
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(theme::ts_title())
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .child(root.bi("Lagu teratas", "Top tracks")),
                )
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_mono())
                        .text_color(theme::dim())
                        .child(SharedString::from(format!(
                            "{} {}",
                            st.lagu_teratas.len().min(8),
                            root.bi("lagu", "tracks")
                        ))),
                ),
        )
        .child(top_lagu);

    let row3 = div()
        .w_full()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_3()
        .child(insight_card)
        .child(heatmap_card);

    let tampil_banner = root.recap_remote_cfg.banner_enabled
        && (!root.stats_bulan_arsip.is_empty() || root.recap_remote_cfg.featured_month.is_some());

    let mut body = div()
        .id("stats")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p_2()
        .pb_6()
        .flex()
        .flex_col()
        .gap_4();

    if tampil_banner {
        body = body.child(render_recap_banner(root, cx));
    }

    body = body.child(head);

    if root.stats_arsip_mode {
        body = body.child(render_arsip_pita(root, cx));
    } else {
        body = body.child(kpi_row).child(row2).child(row3).child(lagu_card);
    }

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
                        .p_5()
                        .rounded(theme::r_panel())
                        .bg(theme::panel_2())
                        .border_1()
                        .border_color(theme::line())
                        .shadow_lg()
                        .child(
                            div()
                                .text_size(theme::ts_title())
                                .font_family(theme::font_display())
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::ink())
                                .child(root.bi("Hapus semua statistik?", "Clear all statistics?")),
                        )
                        .child(
                            div()
                                .text_size(theme::ts_body())
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .child(root.bi(
                                    "Seluruh data mendengar di perangkat ini akan dihapus permanen.",
                                    "All listening data on this device will be permanently deleted.",
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_2()
                                .justify_end()
                                .child(
                                    ui::ghost("stat-batal", root.bi("Batal", "Cancel")).on_click(
                                        cx.listener(|this, _, _w, cx| {
                                            this.stats_reset_open = false;
                                            cx.notify();
                                        }),
                                    ),
                                )
                                .child(
                                    ui::danger_ghost("stat-hapus", root.bi("Hapus", "Delete"))
                                        .on_click(cx.listener(|this, _, _w, cx| {
                                            this.stats_reset_open = false;
                                            reset(this);
                                            cx.notify();
                                        })),
                                ),
                        ),
                ),
        );
    }

    body
}

fn render_recap_banner(root: &Root, cx: &mut Context<Root>) -> Div {
    let cfg = &root.recap_remote_cfg;
    let judul = if cfg.banner_title.trim().is_empty() {
        root.bi(
            "Arsip Pita Bulanan Tersedia",
            "Monthly Tape Archive Available",
        )
        .to_string()
    } else {
        ui::sentence_case(&cfg.banner_title)
    };
    let sub = if cfg.banner_subtitle.trim().is_empty() {
        root.bi(
            "Lihat rangkuman lagu, artis, dan jam puncak mendengarmu.",
            "Explore your top tracks, artists, and peak listening hours.",
        )
        .to_string()
    } else {
        cfg.banner_subtitle.clone()
    };
    let target_bulan = cfg
        .featured_month
        .as_ref()
        .filter(|m| root.stats_bulan_arsip.contains(*m))
        .cloned()
        .or_else(|| root.stats_bulan_arsip.first().cloned());

    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .px_4()
        .py_3p5()
        .rounded(theme::r_lg())
        .bg(theme::accent_soft())
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .min_w_0()
                .child(
                    div()
                        .text_size(theme::ts_title())
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme::ink())
                        .child(SharedString::from(judul)),
                )
                .child(
                    div()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(SharedString::from(sub)),
                ),
        )
        .child(
            ui::primary("recap-banner-open", root.bi("Buka Arsip", "Open Archive")).on_click(
                cx.listener(move |this, _, _w, cx| {
                    buka_arsip_bulan(this, target_bulan.clone());
                    cx.notify();
                }),
            ),
        )
}

#[inline(never)]
fn render_jcard_header(
    rekap: &kaset_core::db::stats::RekapBulanan,
    bahasa: kaset_core::i18n::Bahasa,
) -> Div {
    let status_badge = if rekap.sedang_berjalan {
        div()
            .px_2p5()
            .py_0p5()
            .rounded(theme::r_pill())
            .bg(theme::danger().opacity(0.16))
            .text_size(theme::ts_label())
            .font_family(theme::font_body())
            .font_weight(FontWeight::SEMIBOLD)
            .flex()
            .flex_row()
            .items_center()
            .gap_1p5()
            .text_color(theme::danger())
            .child(
                div()
                    .w(px(6.0))
                    .h(px(6.0))
                    .rounded_full()
                    .bg(theme::danger()),
            )
            .child(ui::bi(bahasa, "Sedang berjalan", "In progress"))
    } else {
        div()
            .px_2p5()
            .py_0p5()
            .rounded(theme::r_pill())
            .bg(theme::panel_3())
            .text_size(theme::ts_label())
            .font_family(theme::font_body())
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::muted())
            .child(ui::bi(bahasa, "Diarsipkan", "Archived"))
    };

    let tier_badge = ui::badge(
        "arsip-tier",
        format!("{} · {}", rekap.tier_pita_kode, rekap.tier_pita_label),
    );

    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .flex_wrap()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_mono())
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme::accent_text())
                        .child(SharedString::from(rekap.kode_pita.clone())),
                )
                .child(status_badge),
        )
        .child(tier_badge)
}

#[inline(never)]
fn render_hourly_rhythm(
    rekap: &kaset_core::db::stats::RekapBulanan,
    bahasa: kaset_core::i18n::Bahasa,
) -> Div {
    let maks_jam = rekap
        .distribusi_jam
        .iter()
        .copied()
        .max()
        .unwrap_or(0)
        .max(1);
    let mut grafik_jam = div()
        .flex()
        .flex_row()
        .items_end()
        .gap_1()
        .h(px(52.0))
        .pt_1();
    for j in 0..24usize {
        let ms = rekap.distribusi_jam.get(j).copied().unwrap_or(0);
        let h_px = if ms == 0 {
            4.0
        } else {
            ((ms as f32 / maks_jam as f32) * 44.0).max(6.0)
        };
        let is_puncak = rekap.jam_puncak == Some(j as u8) && ms > 0;
        let warna = if ms == 0 {
            theme::seg_empty()
        } else if is_puncak {
            theme::accent()
        } else {
            theme::panel_3()
        };
        grafik_jam = grafik_jam.child(div().flex_1().h(px(h_px)).rounded_t(px(4.0)).bg(warna));
    }
    let skala_jam = div()
        .flex()
        .flex_row()
        .justify_between()
        .text_size(theme::ts_label())
        .font_family(theme::font_mono())
        .text_color(theme::dim())
        .child("00")
        .child("06")
        .child("12")
        .child("18")
        .child("23");

    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::muted())
                .child(ui::bi(bahasa, "Ritme 24 jam", "24-hour rhythm")),
        )
        .child(grafik_jam)
        .child(skala_jam)
}

#[inline(never)]
fn render_arsip_top_lists(
    rekap: &kaset_core::db::stats::RekapBulanan,
    bahasa: kaset_core::i18n::Bahasa,
    cx: &mut Context<Root>,
) -> Div {
    let mut daftar_lagu = div().flex().flex_col().gap_1();
    if rekap.top_lagu.is_empty() {
        daftar_lagu = daftar_lagu.child(
            div()
                .text_size(theme::ts_meta())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .py_2()
                .child(ui::bi(
                    bahasa,
                    "Belum ada data lagu untuk bulan ini.",
                    "No track data for this month yet.",
                )),
        );
    } else {
        for (i, l) in rekap.top_lagu.iter().take(5).enumerate() {
            let vid = l.video_id.clone();
            daftar_lagu = daftar_lagu.child(
                div()
                    .id(SharedString::from(format!("arsip-top-lagu-{i}")))
                    .cursor_pointer()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_2()
                    .py_1p5()
                    .rounded(theme::r_md())
                    .hover(|s| s.bg(theme::panel_3()))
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
                                    .w(px(18.0))
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_mono())
                                    .text_color(theme::accent_text())
                                    .child(SharedString::from(format!("{}", i + 1))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(theme::ts_body())
                                            .font_family(theme::font_body())
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::ink())
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .line_clamp(1)
                                            .child(SharedString::from(l.judul.clone())),
                                    )
                                    .child(
                                        div()
                                            .text_size(theme::ts_label())
                                            .font_family(theme::font_body())
                                            .text_color(theme::muted())
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .line_clamp(1)
                                            .child(SharedString::from(l.artis.clone())),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(theme::ts_label())
                            .font_family(theme::font_mono())
                            .text_color(theme::dim())
                            .child(SharedString::from(format!(
                                "{}x · {}",
                                l.putaran,
                                fmt_durasi_singkat(l.total_ms, bahasa)
                            ))),
                    ),
            );
        }
    }

    let mut daftar_artis = div().flex().flex_col().gap_1();
    if rekap.top_artis.is_empty() {
        daftar_artis = daftar_artis.child(
            div()
                .text_size(theme::ts_meta())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .py_2()
                .child(ui::bi(
                    bahasa,
                    "Belum ada data artis untuk bulan ini.",
                    "No artist data for this month yet.",
                )),
        );
    } else {
        for (i, a) in rekap.top_artis.iter().enumerate() {
            let nama_klik = a.artis.clone();
            daftar_artis = daftar_artis.child(
                div()
                    .id(SharedString::from(format!("arsip-top-artis-{i}")))
                    .cursor_pointer()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_2()
                    .py_1p5()
                    .rounded(theme::r_md())
                    .hover(|s| s.bg(theme::panel_3()))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.buka_artis(&nama_klik, cx);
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
                                    .w(px(18.0))
                                    .text_size(theme::ts_label())
                                    .font_family(theme::font_mono())
                                    .text_color(theme::accent_text())
                                    .child(SharedString::from(format!("{}", i + 1))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(theme::ts_body())
                                            .font_family(theme::font_body())
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::ink())
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .line_clamp(1)
                                            .child(SharedString::from(a.artis.clone())),
                                    )
                                    .child(
                                        div()
                                            .text_size(theme::ts_label())
                                            .font_family(theme::font_body())
                                            .text_color(theme::muted())
                                            .child(SharedString::from(format!(
                                                "{} {}",
                                                a.jumlah_lagu,
                                                ui::bi(bahasa, "lagu", "tracks")
                                            ))),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(theme::ts_label())
                            .font_family(theme::font_mono())
                            .text_color(theme::dim())
                            .child(SharedString::from(format!(
                                "{}x · {}",
                                a.putaran,
                                fmt_durasi_singkat(a.total_ms, bahasa)
                            ))),
                    ),
            );
        }
    }

    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_3()
        .child(
            ui::surface_card()
                .flex_1()
                .min_w(px(260.0))
                .gap_2()
                .child(
                    div()
                        .text_size(theme::ts_title())
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .child(ui::bi(bahasa, "Lagu teratas", "Top tracks")),
                )
                .child(daftar_lagu),
        )
        .child(
            ui::surface_card()
                .flex_1()
                .min_w(px(260.0))
                .gap_2()
                .child(
                    div()
                        .text_size(theme::ts_title())
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .child(ui::bi(bahasa, "Artis teratas", "Top artists")),
                )
                .child(daftar_artis),
        )
}

#[inline(never)]
fn render_arsip_pita(root: &Root, cx: &mut Context<Root>) -> Div {
    let bahasa = root.bahasa_aktif();
    let mut wrap = div().flex().flex_col().gap_3();

    if root.stats_bulan_arsip.is_empty() {
        return wrap.child(ui::surface_card().child(ui::empty_state(
            root.bi("Belum ada arsip pita", "No tape archives yet"),
            root.bi(
                "Putar lagu untuk mulai merekam rangkuman bulananmu.",
                "Play tracks to start recording your monthly recaps.",
            ),
        )));
    }

    let mut bar_bulan = div().flex().flex_row().items_center().gap_1p5().flex_wrap();
    for (idx, periode) in root.stats_bulan_arsip.iter().enumerate() {
        let aktif = root.stats_bulan_aktif.as_deref() == Some(periode.as_str());
        let p_click = periode.clone();
        bar_bulan = bar_bulan.child(
            ui::pill(
                SharedString::from(format!("arsip-bulan-{idx}")),
                fmt_label_bulan(periode, bahasa),
                aktif,
            )
            .on_click(cx.listener(move |this, _, _w, cx| {
                this.stats_bulan_aktif = Some(p_click.clone());
                muat_rekap_aktif(this);
                cx.notify();
            })),
        );
    }
    wrap = wrap.child(bar_bulan);

    let Some(rekap) = root.stats_rekap.as_ref() else {
        return wrap.child(
            ui::surface_card().child(
                div()
                    .text_size(theme::ts_body())
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child("Pilih bulan untuk melihat arsip pita."),
            ),
        );
    };

    let mut header_durasi = div()
        .flex()
        .flex_row()
        .items_baseline()
        .gap_3()
        .flex_wrap()
        .child(
            div()
                .text_size(px(30.0))
                .line_height(px(34.0))
                .font_family(theme::font_display())
                .font_weight(FontWeight::BOLD)
                .text_color(theme::ink())
                .child(SharedString::from(fmt_durasi(rekap.total_ms, bahasa))),
        );

    if let Some(delta) = rekap.delta_total_ms_persen {
        let naik = delta >= 0.0;
        let warna = if naik { theme::ok() } else { theme::danger() };
        let vs_bulan = root.bi("vs bulan lalu", "vs last month");
        let teks_delta = if naik {
            format!("+{delta:.0}% {vs_bulan}")
        } else {
            format!("{delta:.0}% {vs_bulan}")
        };
        header_durasi = header_durasi.child(
            div()
                .px_2p5()
                .py_0p5()
                .rounded(theme::r_pill())
                .bg(warna.opacity(0.16))
                .text_size(theme::ts_label())
                .font_family(theme::font_mono())
                .font_weight(FontWeight::BOLD)
                .text_color(warna)
                .child(SharedString::from(teks_delta)),
        );
    }

    let hari_teraktif_teks = match &rekap.hari_teraktif {
        Some(tgl) => format!(
            "{tgl} · {}",
            fmt_durasi_singkat(rekap.hari_teraktif_ms, bahasa)
        ),
        None => "—".to_string(),
    };
    let jam_puncak_teks = rekap
        .jam_puncak
        .map(fmt_jam_puncak)
        .unwrap_or_else(|| "—".to_string());

    let nama_playlist = format!(
        "{} {}",
        root.bi("Arsip", "Archive"),
        fmt_nama_bulan_panjang(&rekap.periode, bahasa)
    );
    let ada_top_lagu = !rekap.top_lagu.is_empty();

    let kartu_pita = ui::surface_card()
        .gap_3()
        .child(render_jcard_header(rekap, bahasa))
        .child(header_durasi)
        .child(
            div()
                .px_3p5()
                .py_2p5()
                .rounded(theme::r_md())
                .bg(theme::panel_3())
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_size(theme::ts_body())
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme::accent_text())
                        .child(SharedString::from(format!(
                            "{} · {}",
                            ui::sentence_case(&rekap.persona_kode),
                            ui::sentence_case(&rekap.persona_judul)
                        ))),
                )
                .child(
                    div()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(SharedString::from(rekap.persona_subjudul.clone())),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .flex_wrap()
                .child(kpi_card(
                    root.bi("Putar", "Plays"),
                    format!("{}", rekap.jumlah_putar),
                    root.bi("sesi lagu", "track sessions").into(),
                    None,
                ))
                .child(kpi_card(
                    root.bi("Lagu unik", "Unique tracks"),
                    format!("{}", rekap.lagu_unik),
                    root.bi("judul", "tracks").into(),
                    None,
                ))
                .child(kpi_card(
                    root.bi("Artis utama", "Primary artists"),
                    format!("{}", rekap.artis_unik),
                    root.bi("artis", "artists").into(),
                    None,
                ))
                .child(kpi_card(
                    root.bi("Hari aktif", "Active days"),
                    format!("{}", rekap.hari_aktif),
                    format!(
                        "{} {jam_puncak_teks} · {hari_teraktif_teks}",
                        root.bi("Puncak", "Peak")
                    ),
                    None,
                )),
        )
        .child(render_hourly_rhythm(rekap, bahasa))
        .child({
            let nama_pl = nama_playlist.clone();
            let mut aksi = div().flex().flex_row().gap_2().flex_wrap().pt_1();
            if ada_top_lagu {
                aksi = aksi
                    .child(
                        ui::primary(
                            "arsip-putar-top",
                            root.bi("Putar lagu teratas", "Play top tracks"),
                        )
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.putar_top_arsip(cx);
                        })),
                    )
                    .child(
                        ui::ghost(
                            "arsip-simpan-pl",
                            root.bi("Simpan playlist", "Save playlist"),
                        )
                        .on_click(cx.listener(move |this, _, _w, cx| {
                            this.simpan_playlist_arsip(nama_pl.clone(), cx);
                        })),
                    );
            }
            aksi.child(
                ui::ghost("arsip-export-png", root.bi("Ekspor PNG", "Export PNG")).on_click(
                    cx.listener(|this, _, _w, cx| {
                        ekspor_kartu_png(this);
                        cx.notify();
                    }),
                ),
            )
        });

    wrap = wrap.child(kartu_pita);
    wrap.child(render_arsip_top_lists(rekap, bahasa, cx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ringkasan_hari_jam_dan_insight_dari_data_nyata() {
        let mut mat = [[0i64; 24]; 7];
        // Rabu (2) pukul 21:00 = 120 menit; Sabtu (5) pukul 10:00 = 30 menit.
        mat[2][21] = 120 * 60_000;
        mat[5][10] = 30 * 60_000;

        let ring = ringkasan_hari_jam(&mat);
        assert_eq!(ring.puncak_hari, 2);
        assert_eq!(ring.puncak_jam, 21);
        assert_eq!(ring.persen_hari_kerja, 80);
        assert_eq!(ring.persen_malam, 80);

        let st = Statistik {
            total_ms: 150 * 60_000,
            total_putaran: 40,
            total_lagu_unik: 20,
            total_artis_unik: 5,
            streak_hari: 3,
            lagu_teratas: Vec::new(),
            artis_teratas: Vec::new(),
            per_jam: Vec::new(),
            per_hari: Vec::new(),
            per_hari_jam: mat,
            prev_total_ms: Some(100 * 60_000),
            event_rows: 100,
        };
        let (teks_id, pct) = bangun_insight(&st, &ring, kaset_core::i18n::Bahasa::Id);
        assert!(teks_id.contains("Rabu"));
        assert!(teks_id.contains("21:00"));
        assert_eq!(pct, 80);

        let (teks_en, pct_en) = bangun_insight(&st, &ring, kaset_core::i18n::Bahasa::En);
        assert!(teks_en.contains("Wednesday"));
        assert!(teks_en.contains("21:00"));
        assert_eq!(pct_en, 80);
        assert_eq!(
            fmt_durasi(53 * 3_600_000 + 56 * 60_000, kaset_core::i18n::Bahasa::En),
            "53h 56m"
        );
    }

    #[test]
    fn batang_aktivitas_tetap_harian_bila_hanya_dua_bulan() {
        use kaset_core::db::stats::HariSibuk;
        let mut per_hari = Vec::new();
        for d in 15..=30 {
            per_hari.push(HariSibuk {
                tanggal: format!("2026-11-{d:02}"),
                total_ms: 60_000 * d as i64,
            });
        }
        for d in 1..=10 {
            per_hari.push(HariSibuk {
                tanggal: format!("2026-12-{d:02}"),
                total_ms: 120_000 * d as i64,
            });
        }
        let st = Statistik {
            total_ms: 1_000_000,
            total_putaran: 10,
            total_lagu_unik: 5,
            total_artis_unik: 3,
            streak_hari: 4,
            lagu_teratas: Vec::new(),
            artis_teratas: Vec::new(),
            per_jam: Vec::new(),
            per_hari,
            per_hari_jam: [[0; 24]; 7],
            prev_total_ms: None,
            event_rows: 10,
        };
        let batang = siapkan_batang_aktivitas(&st, Rentang::Semua, kaset_core::i18n::Bahasa::En);
        assert_eq!(batang.len(), 14);
        assert_eq!(batang.last().unwrap().0, "10/12");
    }
}
