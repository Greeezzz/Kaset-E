//! Layar review impor CSV/JSON (Tahap 5D-1).
//!
//! Empat tahap: RINGKASAN → MENCOCOK → REVIEW → SELESAI. Pencocokan berjalan
//! di runtime tokio dan menulis progres ke `Arc<Mutex<Progress>>`; UI hanya
//! membaca lewat loop poll 250 ms milik `Root`. Abort memakai `AtomicBool`
//! sehingga tombol BATAL benar-benar menghentikan job, bukan hanya menyembunyikan
//! dialog.
//!
//! Semua keputusan pencocokan berasal dari `kaset_core::import::cocok`
//! (`pilih_terbaik`, `Keputusan`, skor, alasan) — modul ini tidak menebak sendiri.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gpui::{div, prelude::*, px, Context, Div, MouseButton, SharedString};

use kaset_core::db;
use kaset_core::import;
use kaset_core::import::cocok::{pilih_terbaik, Kandidat, Keputusan};
use kaset_core::models::Track;

use crate::model::{ActiveView, ToastKind};
use crate::theme;
use crate::ui;
use crate::{files, Root};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Ringkasan,
    Mencocok,
    Review,
    Selesai,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Semua,
    Review,
    Tidak,
}

pub struct Row {
    pub lagu: import::LaguImport,
    pub track: Option<Track>,
    pub skor: f32,
    pub keputusan: Keputusan,
    pub alasan: String,
    pub dipilih: bool,
}

pub struct Progress {
    pub done: usize,
    pub current: String,
    pub rows: Vec<Row>,
    pub selesai: bool,
}

pub struct ImportJob {
    pub path: PathBuf,
    pub nama: String,
    pub nama_caret: crate::text_input::Caret,
    pub stage: Stage,
    pub lagu: Vec<import::LaguImport>,
    pub rows: Vec<Row>,
    pub done: usize,
    pub total: usize,
    pub current: String,
    pub filter: Filter,
    pub message: Option<String>,
    pub saved: Option<(i64, usize, usize)>,
    pub progress: Arc<Mutex<Progress>>,
    pub abort: Arc<AtomicBool>,
}

impl ImportJob {
    fn hitung(&self, pred: impl Fn(&Row) -> bool) -> (usize, usize) {
        let mut ya = 0;
        let mut tidak = 0;
        for r in self.rows.iter().filter(|r| pred(r)) {
            if r.dipilih {
                ya += 1;
            } else {
                tidak += 1;
            }
        }
        (ya, tidak)
    }

    fn jumlah_otomatis(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.keputusan == Keputusan::Otomatis)
            .count()
    }

    fn jumlah_review(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.keputusan == Keputusan::Review)
            .count()
    }

    fn jumlah_tidak(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.keputusan == Keputusan::TidakAda)
            .count()
    }
}

/// Buka dialog review untuk berkas yang sudah dipilih lewat `rfd`.
pub fn buka(root: &mut Root, path: PathBuf, cx: &mut Context<Root>) {
    let isi = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            root.show_toast(
                format!(
                    "{}: {e}",
                    root.bi("Tidak bisa membaca berkas", "Cannot read file")
                ),
                ToastKind::Danger,
            );
            cx.notify();
            return;
        }
    };
    let lagu = match import::parse_otomatis(&isi) {
        Ok(l) => import::dedupe(l),
        Err(e) => {
            root.show_toast(
                format!("{}: {e}", root.bi("CSV tidak dikenali", "Unrecognized CSV")),
                ToastKind::Danger,
            );
            cx.notify();
            return;
        }
    };
    if lagu.is_empty() {
        let msg = root.bi(
            "Tidak ada lagu di berkas itu.",
            "No tracks found in that file.",
        );
        root.show_toast(msg, ToastKind::Danger);
        cx.notify();
        return;
    }
    let nama = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Impor Spotify")
        .chars()
        .take(80)
        .collect::<String>();
    let total = lagu.len();
    root.import = Some(ImportJob {
        path,
        nama_caret: crate::text_input::Caret::di_akhir(&nama),
        nama,
        stage: Stage::Ringkasan,
        lagu,
        rows: Vec::new(),
        done: 0,
        total,
        current: String::new(),
        filter: Filter::Semua,
        message: None,
        saved: None,
        progress: Arc::new(Mutex::new(Progress {
            done: 0,
            current: String::new(),
            rows: Vec::new(),
            selesai: false,
        })),
        abort: Arc::new(AtomicBool::new(false)),
    });
    root.search_state = crate::model::SearchState::Idle;
    root.search_query.clear();
    root.search_caret = crate::text_input::Caret::default();
    cx.notify();
}

/// Baca progres job dari tick 250 ms. `true` = ada perubahan.
pub fn poll(root: &mut Root) -> bool {
    let Some(job) = &mut root.import else {
        return false;
    };
    if job.stage != Stage::Mencocok {
        return false;
    }
    let snap = match job.progress.lock() {
        Ok(mut g) => {
            let done = g.done;
            let current = g.current.clone();
            let selesai = g.selesai;
            let rows = if selesai {
                std::mem::take(&mut g.rows)
            } else {
                Vec::new()
            };
            (done, current, selesai, rows)
        }
        Err(_) => return false,
    };
    let (done, current, selesai, rows) = snap;
    if done != job.done {
        job.done = done;
    }
    if current != job.current {
        job.current = current;
    }
    if selesai {
        job.rows = rows;
        job.done = job.total;
        job.stage = Stage::Review;
    }
    true
}

impl Root {
    /// Tahap 1 → 2: mulai pencocokan katalog di background.
    pub(crate) fn import_mulai(&mut self, cx: &mut Context<Self>) {
        let Some(job) = &self.import else { return };
        let lagu = job.lagu.clone();
        let nama = job.nama.trim().to_string();
        let progress = Arc::clone(&job.progress);
        let abort = Arc::clone(&job.abort);
        let state = Arc::clone(&self.state);

        let bahasa = self.bahasa_aktif();
        if let Some(job) = &mut self.import {
            job.stage = Stage::Mencocok;
            job.nama = if nama.is_empty() {
                ui::bi(bahasa, "Hasil impor", "Imported playlist").to_string()
            } else {
                nama
            };
            job.done = 0;
            job.current = ui::bi(bahasa, "Menyiapkan pencarian…", "Preparing search…").to_string();
            job.message = None;
        }
        if let Ok(mut p) = progress.lock() {
            *p = Progress {
                done: 0,
                current: String::new(),
                rows: Vec::new(),
                selesai: false,
            };
        }
        cx.notify();

        self.rt.spawn(async move {
            for (i, l) in lagu.iter().enumerate() {
                if abort.load(Ordering::SeqCst) {
                    break;
                }
                if let Ok(mut p) = progress.lock() {
                    p.current = format!("{} — {}", l.judul, l.artis);
                }

                let kueri = format!("{} {}", l.judul, l.artis);
                let kueri: String = kueri.chars().take(120).collect();
                let hasil = tokio::time::timeout(
                    std::time::Duration::from_secs(15),
                    state.catalog().search(&kueri),
                )
                .await
                .ok()
                .and_then(|r| r.ok());

                let kandidat: Vec<Kandidat> = hasil
                    .as_ref()
                    .map(|r| {
                        r.tracks
                            .iter()
                            .take(8)
                            .map(|t| Kandidat {
                                video_id: t.video_id.clone(),
                                judul: t.title.clone(),
                                artis: t.artist.clone(),
                                durasi_ms: t.duration_ms.map(|d| d as i64),
                            })
                            .collect()
                    })
                    .unwrap_or_default();

                let row = match pilih_terbaik(
                    &l.judul,
                    &l.artis,
                    &l.artis_lengkap,
                    l.durasi_ms,
                    &kandidat,
                ) {
                    Some((k, p)) => {
                        let track = Track {
                            cover_key: Track::cover_key_for(&k.video_id),
                            video_id: k.video_id,
                            title: k.judul,
                            artist: k.artis,
                            album: l.album.clone(),
                            duration_ms: k.durasi_ms.map(|d| d.max(0) as u64),
                        };
                        Row {
                            lagu: l.clone(),
                            dipilih: p.keputusan == Keputusan::Otomatis,
                            track: (p.keputusan != Keputusan::TidakAda).then_some(track),
                            skor: p.skor,
                            keputusan: p.keputusan,
                            alasan: p.alasan.join(" · "),
                        }
                    }
                    None => Row {
                        lagu: l.clone(),
                        track: None,
                        skor: 0.0,
                        keputusan: Keputusan::TidakAda,
                        alasan: "katalog tidak mengembalikan kandidat".into(),
                        dipilih: false,
                    },
                };

                if let Ok(mut p) = progress.lock() {
                    p.rows.push(row);
                    p.done = i + 1;
                    if i + 1 == lagu.len() || abort.load(Ordering::SeqCst) {
                        p.selesai = true;
                    }
                }
            }
            if let Ok(mut p) = progress.lock() {
                p.selesai = true;
            }
        });
    }

    /// Tutup dialog; kalau masih mencocok, hentikan job.
    pub(crate) fn import_close(&mut self, cx: &mut Context<Self>) {
        if let Some(job) = &self.import {
            job.abort.store(true, Ordering::SeqCst);
        }
        self.import = None;
        cx.notify();
    }

    pub(crate) fn import_set_filter(&mut self, f: Filter, cx: &mut Context<Self>) {
        if let Some(job) = &mut self.import {
            job.filter = f;
        }
        cx.notify();
    }

    pub(crate) fn import_toggle_row(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(job) = &mut self.import {
            if let Some(row) = job.rows.get_mut(idx) {
                if row.keputusan != Keputusan::TidakAda {
                    row.dipilih = !row.dipilih;
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn import_pilih_semua_review(&mut self, cx: &mut Context<Self>) {
        if let Some(job) = &mut self.import {
            for r in &mut job.rows {
                if r.keputusan == Keputusan::Review && r.track.is_some() {
                    r.dipilih = true;
                }
            }
        }
        cx.notify();
    }

    /// Ekspor lagu yang tidak dipilih / tidak ditemukan agar bisa dibenahi manual.
    pub(crate) fn import_ekspor_tidak_masuk(&mut self, cx: &mut Context<Self>) {
        let Some(job) = &self.import else { return };
        let mut out = String::from("judul,artis,album,durasi_ms,alasan\n");
        let mut n = 0;
        for r in &job.rows {
            if r.dipilih {
                continue;
            }
            let alasan = match r.keputusan {
                Keputusan::TidakAda => "tidak ditemukan",
                _ => "tidak dicentang",
            };
            out.push_str(&format!(
                "{},{},{},{},{}\n",
                csv_quote(&r.lagu.judul),
                csv_quote(&r.lagu.artis),
                csv_quote(r.lagu.album.as_deref().unwrap_or("")),
                r.lagu.durasi_ms.unwrap_or(0),
                alasan
            ));
            n += 1;
        }
        if n == 0 {
            let msg = self.bi(
                "Semua lagu masuk — tidak ada yang perlu diekspor",
                "All tracks matched — nothing to export",
            );
            self.show_toast(msg, ToastKind::Info);
            cx.notify();
            return;
        }
        files::save_text(
            Arc::clone(&self.pick_queue),
            self.bi("Simpan lagu yang tidak masuk", "Save unmatched tracks"),
            "kaset-unmatched.csv",
            out,
        );
        cx.notify();
    }

    /// Tahap 3 → 4: simpan lagu terpilih ke playlist (auto-merge nama sama).
    pub(crate) fn import_simpan(&mut self, cx: &mut Context<Self>) {
        let Some(job) = &self.import else { return };
        let nama = job.nama.trim().to_string();
        let pilihan: Vec<Track> = job
            .rows
            .iter()
            .filter(|r| r.dipilih)
            .filter_map(|r| r.track.clone())
            .collect();
        if pilihan.is_empty() {
            let msg = self.bi("Belum ada lagu yang dipilih", "No tracks selected");
            self.show_toast(msg, ToastKind::Danger);
            cx.notify();
            return;
        }

        // Auto-merge: playlist dengan nama sama ditambahkan ke sana.
        let tujuan = self
            .load
            .playlists
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(&nama))
            .map(|p| p.id);

        match db::playlist::impor_lagu(&self.state.db, tujuan, &nama, &pilihan) {
            Ok(hasil) => {
                self.load = crate::model::muat_playlist(&self.state);
                if let Some(job) = &mut self.import {
                    job.stage = Stage::Selesai;
                    job.saved = Some((hasil.playlist_id, hasil.ditambahkan, hasil.dobel));
                }
                self.show_toast(
                    format!(
                        "{} {}",
                        hasil.ditambahkan,
                        self.bi("lagu disimpan ke playlist", "tracks saved to playlist")
                    ),
                    ToastKind::Ok,
                );
                self.set_view(ActiveView::Playlist(hasil.playlist_id), cx);
            }
            Err(e) => self.show_toast(
                format!("{}: {e}", self.bi("Gagal menyimpan", "Failed to save")),
                ToastKind::Danger,
            ),
        }
        cx.notify();
    }
}

fn csv_quote(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn tombol_kecil(id: &'static str, label: &'static str) -> gpui::Stateful<Div> {
    ui::ghost(id, label).px_2().py_1()
}

/// Render overlay 4 tahap.
pub fn render(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let Some(job) = &root.import else {
        return div().id("import-none");
    };

    let head = div()
        .px_4()
        .py_3()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .border_b_1()
        .border_color(theme::line())
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::accent_text())
                        .child(root.bi("Impor CSV · Review", "Import CSV · Review")),
                )
                .child(
                    div()
                        .text_sm()
                        .font_family(theme::font_body())
                        .text_color(theme::ink())
                        .child(SharedString::from(
                            job.path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or(root.bi("berkas", "file"))
                                .to_string(),
                        )),
                ),
        )
        .child(
            tombol_kecil("imp-x", "×")
                .on_click(cx.listener(|this, _, _window, cx| this.import_close(cx))),
        );

    let body = match job.stage {
        Stage::Ringkasan => render_ringkasan(job, root, cx),
        Stage::Mencocok => render_mencocok(job, root, cx),
        Stage::Review => render_review(job, root, cx),
        Stage::Selesai => render_selesai(job, root, cx),
    };

    let card = div()
        .id("import-card")
        .w(px(760.0))
        .max_h(px(640.0))
        .rounded(theme::r_panel())
        .overflow_hidden()
        .flex()
        .flex_col()
        .bg(theme::panel_2())
        .border_1()
        .border_color(theme::line())
        .shadow_lg()
        .child(head)
        .child(body);

    div()
        .id("import-backdrop")
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_up(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::rgba(0x00000099))
        .child(card)
}

fn render_ringkasan(job: &ImportJob, root: &Root, cx: &mut Context<Root>) -> Div {
    let focus = &root.import_focus;
    let focused = true; // satu-satunya input di tahap ini; selalu siap ketik
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .child(
            div()
                .text_xs()
                .font_family(theme::font_body())
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme::muted())
                .child(root.bi("Tahap 1 · Ringkasan", "Step 1 · Summary")),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_4()
                .child(info_kolom(
                    root.bi("Baris terdeteksi", "Rows detected"),
                    format!("{}", job.total),
                ))
                .child(info_kolom(
                    root.bi("Playlist target", "Target playlist"),
                    if job.nama.is_empty() {
                        "-".into()
                    } else {
                        job.nama.clone()
                    },
                )),
        )
        .child(ui::label(
            root.bi("Nama playlist (bisa diedit)", "Playlist name (editable)"),
        ))
        .child(
            div()
                .id("import-nama")
                .track_focus(focus)
                .h(px(34.0))
                .flex()
                .items_center()
                .px_3()
                .text_sm()
                .font_family(theme::font_body())
                .bg(theme::bg())
                .border_1()
                .border_color(if focused {
                    theme::accent()
                } else {
                    theme::line()
                })
                .text_color(theme::ink())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.import_focus.focus(window);
                        cx.notify();
                    }),
                )
                .overflow_hidden()
                .cursor_text()
                .on_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, _w, cx| {
                    // Tab diteruskan ke handler root (pindah fokus); Esc juga,
                    // supaya dialognya tertutup.
                    if matches!(ev.keystroke.key.as_str(), "tab" | "escape") {
                        return;
                    }
                    cx.stop_propagation();
                    let Some(job) = &mut this.import else { return };
                    let hasil = crate::bidang_teks::ketik(
                        &mut job.nama,
                        &mut job.nama_caret,
                        &ev.keystroke,
                        80,
                        cx,
                    );
                    if hasil == crate::bidang_teks::Hasil::Kirim {
                        this.import_mulai(cx);
                        return;
                    }
                    cx.notify();
                }))
                .child(crate::bidang_teks::isi(
                    cx.entity(),
                    &job.nama,
                    job.nama_caret,
                    focused,
                    root.import_nama_tampil.clone(),
                    root.bi("Nama playlist", "Playlist name"),
                    |r| r.import.as_mut().map(|j| (&mut j.nama, &mut j.nama_caret)),
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_2()
                .pt_2()
                .child(
                    ui::ghost("imp-cancel", root.bi("Batal", "Cancel"))
                        .on_click(cx.listener(|this, _, _w, cx| this.import_close(cx))),
                )
                .child(
                    ui::primary("imp-start", root.bi("Mulai cocokkan", "Start matching"))
                        .on_click(cx.listener(|this, _, _w, cx| this.import_mulai(cx))),
                ),
        )
}

fn render_mencocok(job: &ImportJob, root: &Root, cx: &mut Context<Root>) -> Div {
    let total = job.total.max(1);
    let frac = job.done as f64 / total as f64;
    let mut bar = div().w_full().h(px(8.0)).flex().flex_row();
    const SEG: usize = 32;
    for i in 0..SEG {
        let filled = ((i as f64 + 0.5) / SEG as f64) <= frac;
        bar = bar.child(div().flex_1().h_full().bg(if filled {
            theme::seg_fill()
        } else {
            theme::seg_empty()
        }));
    }

    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .child(
            div()
                .text_xs()
                .font_family(theme::font_body())
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme::muted())
                .child(root.bi("Tahap 2 · Mencocokkan", "Step 2 · Matching")),
        )
        .child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::accent_text())
                .child(SharedString::from(format!("{} / {}", job.done, job.total))),
        )
        .child(bar)
        .child(
            div()
                .text_sm()
                .font_family(theme::font_body())
                .text_color(theme::ink())
                .child(SharedString::from(job.current.clone())),
        )
        .child(
            div().flex().flex_row().justify_end().child(
                ui::ghost("imp-abort", root.bi("Batal", "Cancel"))
                    .on_click(cx.listener(|this, _, _w, cx| this.import_close(cx))),
            ),
        )
}

fn render_review(job: &ImportJob, root: &Root, cx: &mut Context<Root>) -> Div {
    let (auto, review, tidak) = (
        job.jumlah_otomatis(),
        job.jumlah_review(),
        job.jumlah_tidak(),
    );

    let mut body = div()
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .child(
            div()
                .text_xs()
                .font_family(theme::font_body())
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme::accent_text())
                .child(root.bi("Tahap 3 · Review manual", "Step 3 · Manual review")),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .child(info_kolom(root.bi("Otomatis", "Auto"), format!("{auto}")))
                .child(info_kolom(
                    root.bi("Perlu review", "Needs review"),
                    format!("{review}"),
                ))
                .child(info_kolom(
                    root.bi("Tidak ditemukan", "Not found"),
                    format!("{tidak}"),
                )),
        );

    // Filter tab.
    let mut tabs = div().flex().flex_row().gap_1().pt_1();
    for (f, key, label) in [
        (Filter::Semua, "semua", root.bi("Semua", "All")),
        (Filter::Review, "review", "Review"),
        (
            Filter::Tidak,
            "tidak",
            root.bi("Tidak ditemukan", "Not found"),
        ),
    ] {
        tabs = tabs.child(
            ui::toggle(
                SharedString::from(format!("imp-f-{key}")),
                label,
                job.filter == f,
            )
            .on_click(cx.listener(move |this, _, _w, cx| this.import_set_filter(f, cx))),
        );
    }
    body = body.child(tabs);

    let mut list = div()
        .id("import-rows")
        .max_h(px(320.0))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_1();
    let mut tampil = 0usize;
    for (idx, r) in job.rows.iter().enumerate() {
        let cocok_filter = match job.filter {
            Filter::Semua => true,
            Filter::Review => r.keputusan == Keputusan::Review,
            Filter::Tidak => r.keputusan == Keputusan::TidakAda,
        };
        if !cocok_filter {
            continue;
        }
        tampil += 1;
        let warna = match r.keputusan {
            Keputusan::Otomatis => theme::ok(),
            Keputusan::Review => theme::accent_text(),
            Keputusan::TidakAda => theme::danger(),
        };
        let label = match r.keputusan {
            Keputusan::Otomatis => root.bi("Otomatis", "Auto"),
            Keputusan::Review => "Review",
            Keputusan::TidakAda => root.bi("Tidak", "None"),
        };
        list = list.child(
            div()
                .id(SharedString::from(format!("imp-row-{idx}")))
                .cursor_pointer()
                .flex()
                .flex_col()
                .gap_1()
                .p_2()
                .border_b_1()
                .border_color(theme::line())
                .hover(|s| s.bg(theme::panel_2()))
                .on_click(cx.listener(move |this, _, _w, cx| this.import_toggle_row(idx, cx)))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(ui::kotak_centang(r.dipilih))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_sm()
                                .text_color(theme::ink())
                                .overflow_hidden()
                                .child(SharedString::from(format!(
                                    "{} — {}",
                                    r.lagu.judul, r.lagu.artis
                                ))),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(warna)
                                .child(SharedString::from(format!(
                                    "{label} {:.0}%",
                                    r.skor * 100.0
                                ))),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(SharedString::from(
                            r.track
                                .as_ref()
                                .map(|t| format!("→ {} — {}", t.title, t.artist))
                                .unwrap_or_else(|| {
                                    root.bi("→ tidak ada kandidat", "→ no candidate").into()
                                }),
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(SharedString::from(r.alasan.clone())),
                ),
        );
    }
    if tampil == 0 {
        list = list.child(ui::empty_state(
            root.bi("Tidak ada baris", "No rows"),
            root.bi("Coba filter lain.", "Try another filter."),
        ));
    }
    body = body.child(list);

    let (dipilih, _) = job.hitung(|_| true);
    body.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .pt_2()
            .child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::muted())
                    .child(SharedString::from(format!(
                        "{dipilih} {}",
                        root.bi("dipilih", "selected")
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        tombol_kecil(
                            "imp-all-review",
                            root.bi("Pilih semua review", "Select all review"),
                        )
                        .on_click(
                            cx.listener(|this, _, _w, cx| this.import_pilih_semua_review(cx)),
                        ),
                    )
                    .child(
                        tombol_kecil(
                            "imp-export-miss",
                            root.bi("Ekspor tidak masuk", "Export unmatched"),
                        )
                        .on_click(
                            cx.listener(|this, _, _w, cx| this.import_ekspor_tidak_masuk(cx)),
                        ),
                    )
                    .child(
                        ui::primary(
                            "imp-save",
                            root.bi("Simpan ke playlist", "Save to playlist"),
                        )
                        .on_click(cx.listener(|this, _, _w, cx| this.import_simpan(cx))),
                    ),
            ),
    )
}

fn render_selesai(job: &ImportJob, root: &Root, cx: &mut Context<Root>) -> Div {
    let (pid, ditambah, dobel) = job.saved.unwrap_or((0, 0, 0));
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .child(
            div()
                .text_xs()
                .font_family(theme::font_body())
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme::ok())
                .child(root.bi("Tahap 4 · Selesai", "Step 4 · Complete")),
        )
        .child(
            div()
                .text_sm()
                .font_family(theme::font_body())
                .text_color(theme::ink())
                .child(SharedString::from(match root.bahasa_aktif() {
                    kaset_core::i18n::Bahasa::Id => {
                        format!(
                            "Playlist #{pid}: {ditambah} lagu ditambahkan, {dobel} dobel dilewati."
                        )
                    }
                    kaset_core::i18n::Bahasa::En => {
                        format!(
                            "Playlist #{pid}: {ditambah} tracks added, {dobel} duplicates skipped."
                        )
                    }
                })),
        )
        .child(
            div().flex().flex_row().justify_end().gap_2().child(
                ui::primary("imp-done", root.bi("Tutup", "Close"))
                    .on_click(cx.listener(|this, _, _w, cx| this.import_close(cx))),
            ),
        )
}

fn info_kolom(label: &str, value: String) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .child(SharedString::from(label.to_string())),
        )
        .child(
            div()
                .text_lg()
                .font_family(theme::font_display())
                .text_color(theme::accent_text())
                .child(SharedString::from(value)),
        )
}
