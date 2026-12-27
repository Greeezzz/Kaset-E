//! Halaman Profil Artis (v1.3.0 Batch 1, poin #5).
//!
//! Satu halaman `ActiveView::Artist` yang bisa dibuka dari mana saja lewat
//! [`Root::buka_artis`]: nama artis di player bar, baris daftar lagu, hasil
//! pencarian, atau menu klik kanan "Lihat Artis".
//!
//! ## Alur data
//!
//! `kaset_core::catalog::artist::muat_profil_artis_bertahap` berjalan di
//! runtime tokio dan menulis hasilnya ke `ArtisState::slot` (pola yang sama
//! dengan `home_recs_slot`). Loop UI 250 ms memanggil [`Root::poll_artis`].
//! Hasil BERTAHAP: koleksi + statistik lokal tiba lebih dulu (tanpa menunggu
//! jaringan), lalu profil online lengkap menyusul. Generasi (`gen`) membuang
//! hasil artis sebelumnya bila pengguna sudah pindah.
//!
//! ## Daftar lagu
//!
//! Tab LAGU POPULER / KOLEKSI LOKAL memakai ulang `Root::tracks` + `TrackList`
//! (lewat `daftar_lagu_bawah` di `library_view.rs`), jadi klik putar, menu
//! klik kanan, favorit, unduhan offline, dan cincin fokus identik dengan
//! halaman playlist. Tab RILISAN hanya daftar informasi; mengkliknya mencari
//! album itu di YouTube Music.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{div, prelude::*, px, Context, Div, SharedString, Window};

use kaset_core::catalog::artist::{self, JenisRilisan, ProfilArtis, SumberProfil};
use kaset_core::models::Track;

use crate::model::{ActiveView, ToastKind};
use crate::ui::{self, Lapisan, Ukur};
use crate::{assets, covers, theme, Root};

/// Tab di halaman artis.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TabArtis {
    Populer,
    Koleksi,
    Rilisan,
}

/// Hasil dari thread tokio: (generasi, profil/galat, `true` bila hasil akhir).
pub(crate) type SlotArtis = Arc<Mutex<Option<(u64, Result<ProfilArtis, String>, bool)>>>;

/// Seluruh state halaman artis (satu field di `Root`).
pub(crate) struct ArtisState {
    /// Nama artis utama yang sedang dibuka.
    pub(crate) nama: String,
    /// Tampilan sebelum halaman artis dibuka (tujuan tombol KEMBALI/Esc).
    pub(crate) kembali: ActiveView,
    pub(crate) tab: TabArtis,
    /// Masih menunggu hasil akhir (bagian online).
    pub(crate) memuat: bool,
    pub(crate) profil: Option<ProfilArtis>,
    pub(crate) galat: Option<String>,
    pub(crate) gen: Arc<AtomicU64>,
    pub(crate) slot: SlotArtis,
}

impl ArtisState {
    pub(crate) fn baru() -> Self {
        Self {
            nama: String::new(),
            kembali: ActiveView::Home,
            tab: TabArtis::Populer,
            memuat: false,
            profil: None,
            galat: None,
            gen: Arc::new(AtomicU64::new(0)),
            slot: Arc::new(Mutex::new(None)),
        }
    }
}

/// "3 J 12 M" / "45 MENIT" / "20 DTK" — durasi mendengar untuk badge.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn format_dengar(ms: i64) -> String {
    let detik = (ms.max(0) / 1000) as u64;
    if detik >= 3600 {
        format!("{} J {} M", detik / 3600, (detik % 3600) / 60)
    } else if detik >= 60 {
        format!("{} MENIT", detik / 60)
    } else {
        format!("{detik} DTK")
    }
}

fn format_dengar_lokal(ms: i64, bahasa: kaset_core::i18n::Bahasa) -> String {
    let detik = (ms.max(0) / 1000) as u64;
    match bahasa {
        kaset_core::i18n::Bahasa::Id => {
            if detik >= 3600 {
                format!("{}j {}m", detik / 3600, (detik % 3600) / 60)
            } else if detik >= 60 {
                format!("{} menit", detik / 60)
            } else {
                format!("{detik} dtk")
            }
        }
        kaset_core::i18n::Bahasa::En => {
            if detik >= 3600 {
                format!("{}h {}m", detik / 3600, (detik % 3600) / 60)
            } else if detik >= 60 {
                format!("{} min", detik / 60)
            } else {
                format!("{detik}s")
            }
        }
    }
}

impl Root {
    /// Buka halaman artis. `mentah` boleh berupa kolom artis lagu apa adanya
    /// ("A, B & C"); artis utamanya yang dibuka. Pemanggil yang berasal dari
    /// klik baris sebaiknya memeriksa `klik_diblokir()` sendiri.
    pub(crate) fn buka_artis(&mut self, mentah: &str, cx: &mut Context<Self>) {
        let nama = artist::artis_utama(mentah);
        if artist::normal_nama(&nama).is_empty() {
            let msg = self.bi("Artis lagu ini tidak diketahui", "Unknown artist");
            self.show_toast(msg, ToastKind::Info);
            cx.notify();
            return;
        }
        if self.view != ActiveView::Artist {
            self.artis.kembali = self.view;
        }
        self.overlay = None;
        self.artis.nama = nama.clone();
        self.artis.tab = TabArtis::Populer;
        self.artis.profil = None;
        self.artis.galat = None;
        self.artis.memuat = true;
        // Filter/urutan halaman lain tidak boleh menyaring daftar artis.
        self.track_filter_open = false;
        self.track_filter.clear();
        self.track_filter_caret = crate::text_input::Caret::default();

        let gen = self.artis.gen.fetch_add(1, Ordering::SeqCst) + 1;
        if let Ok(mut g) = self.artis.slot.lock() {
            *g = None;
        }
        self.set_view(ActiveView::Artist, cx);

        let state = Arc::clone(&self.state);
        let slot = Arc::clone(&self.artis.slot);
        self.rt.spawn(async move {
            if !state.catalog_is_live() {
                // Jangan biarkan upgrade katalog yang macet menahan data lokal.
                let _ = tokio::time::timeout(Duration::from_secs(5), state.upgrade_catalog()).await;
            }
            let katalog = state.catalog();
            let slot_awal = Arc::clone(&slot);
            let hasil = artist::muat_profil_artis_bertahap(
                &*katalog,
                &state.db,
                &nama,
                artist::TIMEOUT_ONLINE,
                move |p| {
                    if let Ok(mut g) = slot_awal.lock() {
                        *g = Some((gen, Ok(p), false));
                    }
                },
            )
            .await
            .map_err(|e| e.to_string());
            if let Ok(mut g) = slot.lock() {
                *g = Some((gen, hasil, true));
            }
        });
    }

    /// Tutup halaman artis dan kembali ke tampilan sebelumnya.
    pub(crate) fn tutup_artis(&mut self, cx: &mut Context<Self>) {
        // Hasil yang masih terbang dibuang.
        self.artis.gen.fetch_add(1, Ordering::SeqCst);
        self.artis.memuat = false;
        let balik = match self.artis.kembali {
            ActiveView::Artist => ActiveView::Home,
            v => v,
        };
        self.set_view(balik, cx);
    }

    /// Diperiksa loop UI (250 ms). `true` bila ada hasil baru.
    pub(crate) fn poll_artis(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((gen, hasil, akhir)) = self.artis.slot.lock().ok().and_then(|mut g| g.take())
        else {
            return false;
        };
        if gen != self.artis.gen.load(Ordering::SeqCst) {
            return false;
        }
        // Hasil sebagian yang terlambat tidak boleh menimpa hasil akhir.
        if !self.artis.memuat && !akhir {
            return false;
        }
        match hasil {
            Ok(p) => {
                self.artis.profil = Some(p);
                self.artis.galat = None;
            }
            Err(e) => {
                self.artis.galat = Some(e);
            }
        }
        if akhir {
            self.artis.memuat = false;
        }
        if self.view == ActiveView::Artist {
            self.load_collection(cx);
        } else {
            cx.notify();
        }
        true
    }

    /// Lagu yang ditampilkan tab aktif (dipakai `load_collection`).
    pub(crate) fn artis_tracks_aktif(&self) -> Vec<Track> {
        match (&self.artis.profil, self.artis.tab) {
            (Some(p), TabArtis::Populer) => p.lagu_populer.clone(),
            (Some(p), TabArtis::Koleksi) => p.koleksi_lokal.clone(),
            _ => Vec::new(),
        }
    }

    /// Sufiks kunci `uniform_list` supaya posisi gulir tidak terbawa antar tab.
    pub(crate) fn artis_kunci_daftar(&self) -> &'static str {
        if self.view != ActiveView::Artist {
            return "";
        }
        match self.artis.tab {
            TabArtis::Populer => "-pop",
            TabArtis::Koleksi => "-kol",
            TabArtis::Rilisan => "-ril",
        }
    }

    fn pilih_tab_artis(&mut self, tab: TabArtis, cx: &mut Context<Self>) {
        if self.artis.tab == tab {
            return;
        }
        self.artis.tab = tab;
        self.load_collection(cx);
    }

    /// PUTAR SEMUA / ACAK untuk daftar tab aktif.
    fn artis_putar(&mut self, acak: bool, cx: &mut Context<Self>) {
        if self.klik_diblokir() {
            return;
        }
        let order = self.full_sorted_indices();
        if order.is_empty() {
            let msg = self.bi(
                "Belum ada lagu untuk diputar",
                "No tracks available to play",
            );
            self.show_toast(msg, ToastKind::Info);
            cx.notify();
            return;
        }
        if acak {
            if !self.shuffle_on {
                self.toggle_shuffle(cx);
            }
            let jitter = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as usize)
                .unwrap_or(0);
            let start = order[jitter % order.len()];
            self.play_order(order, start, cx);
        } else {
            self.play_view_track(order[0], cx);
        }
    }

    /// Klik rilisan: cari album/single itu di YouTube Music.
    fn cari_rilisan(&mut self, judul: &str, cx: &mut Context<Self>) {
        self.search_query = format!("{} {}", self.artis.nama, judul);
        self.search_caret.koreksi(&self.search_query);
        self.run_search(cx);
    }

    pub(crate) fn render_artist(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let nama = self.artis.nama.clone();
        let tab = self.artis.tab;
        let memuat = self.artis.memuat;
        let galat = self.artis.galat.clone();

        // Salinan kecil (tanpa daftar lagu) supaya pinjaman profil lepas
        // sebelum `daftar_lagu_bawah` (butuh `&mut self`).
        let (stat, pelanggan, deskripsi, catatan, sumber, n_pop, n_kol, n_ril) =
            match &self.artis.profil {
                Some(p) => (
                    p.statistik.clone(),
                    p.pelanggan.clone(),
                    p.deskripsi.clone(),
                    p.catatan.clone(),
                    Some(p.sumber),
                    p.lagu_populer.len(),
                    p.koleksi_lokal.len(),
                    p.rilisan.len(),
                ),
                None => (
                    artist::StatLokal::default(),
                    None,
                    None,
                    None,
                    None,
                    0,
                    0,
                    0,
                ),
            };
        let ada_profil = sumber.is_some();
        let denyut = if self.pulse_tick % 2 == 0 { 0.55 } else { 0.95 };

        // ---- baris kembali + label
        let bahasa = self.bahasa_aktif();
        let baris_atas = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .child(ui::tombol_kb(
                ui::ghost("artis-kembali", self.bi("← Kembali", "← Back")),
                self,
                Lapisan::Dasar,
                Ukur::GHOST,
                cx,
                |this, _w, cx| this.tutup_artis(cx),
            ))
            .child(
                div()
                    .text_xs()
                    .font_family(theme::font_body())
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme::accent_text())
                    .child(self.bi("Profil artis", "Artist profile")),
            );

        // ---- badge ringkasan
        let mut badge = div().flex().flex_row().flex_wrap().items_center().gap_2();
        if let Some(p) = pelanggan {
            badge = badge.child(ui::badge("artis-pelanggan", p));
        }
        badge = badge
            .child(ui::badge(
                "artis-putaran",
                format!("{} {}", stat.total_putaran, self.bi("putaran", "plays")),
            ))
            .child(ui::badge(
                "artis-dengar",
                format!(
                    "{} {}",
                    format_dengar_lokal(stat.total_ms, bahasa),
                    self.bi("didengar", "listened")
                ),
            ))
            .child(ui::badge(
                "artis-simpan",
                format!("{} {}", stat.lagu_tersimpan, self.bi("tersimpan", "saved")),
            ));
        if stat.offline > 0 {
            badge = badge.child(ui::badge(
                "artis-offline",
                format!("{} offline", stat.offline),
            ));
        }
        if memuat {
            badge = badge.child(
                div()
                    .opacity(denyut)
                    .text_xs()
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child(self.bi("Memuat data online…", "Loading online data…")),
            );
        }

        let mut info = div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_size(px(34.0))
                    .line_height(px(40.0))
                    .font_family(theme::font_display())
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(theme::ink())
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .line_clamp(1)
                    .child(SharedString::from(nama.clone())),
            )
            .child(badge);
        if let Some(d) = deskripsi {
            info = info.child(
                div()
                    .max_w(px(640.0))
                    .text_sm()
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child(SharedString::from(d)),
            );
        }
        let ada_catatan = catatan.is_some();
        if let Some(c) = catatan {
            info = info.child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::muted())
                    .child(SharedString::from(catatan_ringkas(&c))),
            );
        }
        if matches!(sumber, Some(SumberProfil::HanyaLokal)) && !memuat && !ada_catatan {
            info = info.child(
                div()
                    .text_xs()
                    .font_family(theme::font_body())
                    .text_color(theme::accent_text())
                    .child(self.bi(
                        "Mode lokal · data online tidak tersedia",
                        "Local mode · online data unavailable",
                    )),
            );
        }

        let kepala = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_4()
            .pb_2()
            .child(
                div()
                    .flex_none()
                    .rounded(theme::r_lg())
                    .overflow_hidden()
                    .child(covers::placeholder(132.0, &nama)),
            )
            .child(info);

        // ---- aksi + tab
        let baris_aksi = div()
            .w_full()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(ui::tombol_kb(
                ui::cta("artis-putar", self.bi("Putar semua", "Play all")),
                self,
                Lapisan::Dasar,
                Ukur::CTA,
                cx,
                |this, _w, cx| this.artis_putar(false, cx),
            ))
            .child(ui::tombol_kb(
                ui::ghost("artis-acak", self.bi("Acak", "Shuffle")),
                self,
                Lapisan::Dasar,
                Ukur::GHOST,
                cx,
                |this, _w, cx| this.artis_putar(true, cx),
            ))
            .child(div().w_full().h(px(0.0)))
            .child(pill_tab(
                "artis-tab-pop",
                format!("{} · {n_pop}", self.bi("Lagu populer", "Popular tracks")),
                tab == TabArtis::Populer,
                TabArtis::Populer,
                self,
                cx,
            ))
            .child(pill_tab(
                "artis-tab-kol",
                format!("{} · {n_kol}", self.bi("Koleksi lokal", "Local library")),
                tab == TabArtis::Koleksi,
                TabArtis::Koleksi,
                self,
                cx,
            ))
            .child(pill_tab(
                "artis-tab-ril",
                format!("{} · {n_ril}", self.bi("Rilisan", "Releases")),
                tab == TabArtis::Rilisan,
                TabArtis::Rilisan,
                self,
                cx,
            ));

        let mut halaman = div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap_2()
            .child(baris_atas)
            .child(kepala)
            .child(baris_aksi);

        if tab == TabArtis::Rilisan {
            return halaman.child(self.render_rilisan(cx, denyut));
        }

        if self.tracks.is_empty() {
            if memuat && !ada_profil {
                return halaman.child(skeleton_baris(denyut));
            }
            let (t, h) = match tab {
                TabArtis::Koleksi => (
                    self.bi("Koleksi lokal kosong", "Local library is empty"),
                    self.bi(
                        "Belum ada lagu artis ini di favorit, playlist, atau unduhan.",
                        "No tracks by this artist in your likes, playlists, or downloads yet.",
                    ),
                ),
                _ if memuat => (
                    self.bi("Memuat…", "Loading…"),
                    self.bi(
                        "Mengambil lagu populer dari YouTube Music.",
                        "Fetching popular tracks from YouTube Music.",
                    ),
                ),
                _ => (
                    self.bi("Tidak ada lagu populer", "No popular tracks"),
                    self.bi(
                        "Data online tidak tersedia. Lihat tab Koleksi lokal atau coba lagi nanti.",
                        "Online data unavailable. Check Local library or try again later.",
                    ),
                ),
            };
            halaman = halaman.child(ui::empty_state(t, h));
            if let Some(e) = galat {
                halaman = halaman.child(
                    div()
                        .px_3()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::danger())
                        .child(SharedString::from(crate::init::ringkas_galat(&e))),
                );
            }
            return halaman;
        }

        self.daftar_lagu_bawah(halaman, window, cx)
    }

    fn render_rilisan(&self, cx: &mut Context<Self>, denyut: f32) -> gpui::Stateful<Div> {
        let mut daftar = div()
            .id("artis-rilisan")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1();
        let rilisan = self
            .artis
            .profil
            .as_ref()
            .map(|p| p.rilisan.clone())
            .unwrap_or_default();
        if rilisan.is_empty() {
            return daftar.child(if self.artis.memuat {
                skeleton_baris(denyut)
            } else {
                ui::empty_state(
                    self.bi("Tidak ada rilisan", "No releases"),
                    self.bi(
                        "YouTube Music tidak mengirim daftar album/single untuk artis ini.",
                        "YouTube Music did not return albums or singles for this artist.",
                    ),
                )
            });
        }
        for (i, r) in rilisan.into_iter().enumerate() {
            let judul = r.judul.clone();
            let jenis = match r.jenis {
                JenisRilisan::Album => "Album",
                JenisRilisan::Single => "Single/EP",
            };
            let ket = match &r.tahun {
                Some(t) => format!("{jenis} · {t}"),
                None => jenis.to_string(),
            };
            daftar = daftar.child(
                div()
                    .id(SharedString::from(format!("artis-ril-{i}")))
                    .cursor_pointer()
                    .w_full()
                    .h(px(52.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .rounded(theme::r_micro())
                    .hover(|s| s.bg(theme::panel_2()))
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        if this.klik_diblokir() {
                            return;
                        }
                        this.cari_rilisan(&judul, cx);
                    }))
                    .child(covers::placeholder(36.0, &r.judul))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .font_family(theme::font_body())
                                    .text_color(theme::ink())
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .line_clamp(1)
                                    .child(SharedString::from(r.judul.clone())),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .text_color(theme::muted())
                                    .child(SharedString::from(ket)),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(assets::icon("search", 13.0, theme::muted()))
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(theme::font_mono())
                                    .text_color(theme::muted())
                                    .child(self.bi("Cari", "Search")),
                            ),
                    ),
            );
        }
        daftar
    }
}

/// Tab artis yang bisa dinavigasi keyboard (`Tab`/`Enter`/`Spasi`, B6).
fn pill_tab(
    id: &'static str,
    label: String,
    aktif: bool,
    tab: TabArtis,
    root: &Root,
    cx: &mut Context<Root>,
) -> gpui::Stateful<Div> {
    ui::tombol_kb(
        ui::pill(id, label, aktif),
        root,
        Lapisan::Dasar,
        Ukur::Pad {
            x: 10.0,
            y: 0.0,
            border: 1.0,
        },
        cx,
        move |this, _w, cx| this.pilih_tab_artis(tab, cx),
    )
}

/// Enam baris kerangka berdenyut saat profil belum tiba.
fn skeleton_baris(denyut: f32) -> Div {
    let mut kolom = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .pt_2()
        .opacity(denyut);
    for _ in 0..6 {
        kolom = kolom.child(
            div()
                .w_full()
                .h(px(52.0))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .px_3()
                .rounded(theme::r_micro())
                .bg(theme::panel_2())
                .child(
                    div()
                        .size(px(36.0))
                        .flex_none()
                        .rounded(theme::r_micro())
                        .bg(theme::panel()),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .flex_1()
                        .child(
                            div()
                                .h(px(10.0))
                                .w(gpui::relative(0.5))
                                .rounded(theme::r_micro())
                                .bg(theme::panel()),
                        )
                        .child(
                            div()
                                .h(px(8.0))
                                .w(gpui::relative(0.3))
                                .rounded(theme::r_micro())
                                .bg(theme::panel()),
                        ),
                ),
        );
    }
    kolom
}

/// Catatan dari core bisa memuat alasan teknis dalam kurung; itu sudah tercatat
/// di log, jadi di layar cukup kalimat utamanya.
fn catatan_ringkas(catatan: &str) -> String {
    match (catatan.find(" ("), catatan.rfind(')')) {
        (Some(a), Some(b)) if b > a => format!("{}{}", &catatan[..a], &catatan[b + 1..]),
        _ => catatan.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_dengar_memilih_satuan_yang_pas() {
        assert_eq!(format_dengar(-5), "0 DTK");
        assert_eq!(format_dengar(20_000), "20 DTK");
        assert_eq!(format_dengar(59_999), "59 DTK");
        assert_eq!(format_dengar(60_000), "1 MENIT");
        assert_eq!(format_dengar(45 * 60_000), "45 MENIT");
        assert_eq!(format_dengar(3_600_000), "1 J 0 M");
        assert_eq!(format_dengar(3 * 3_600_000 + 12 * 60_000), "3 J 12 M");
    }

    #[test]
    fn state_awal_bersih() {
        let s = ArtisState::baru();
        assert!(s.nama.is_empty() && !s.memuat && s.profil.is_none() && s.galat.is_none());
        assert_eq!(s.tab, TabArtis::Populer);
        assert_eq!(s.kembali, ActiveView::Home);
        assert_eq!(s.gen.load(Ordering::SeqCst), 0);
    }
}
