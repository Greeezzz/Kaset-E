//! Filter YouTube Liked (v1.3.0 Batch 1, poin #6): mode Seimbang/Ketat/Mati dan
//! aksi "Bersihkan Entri Non-Musik".
//!
//! Semua aturan klasifikasi ada di `kaset_core::import::filter_musik` dan
//! `kaset_core::import::bersihkan`; file ini hanya menyambungkannya ke UI:
//!
//! - **Status** — badge `FILTER: SEIMBANG|KETAT|MATI` tampil di sidebar,
//!   Pengaturan, dan header playlist YouTube Liked. Klik = putar mode.
//! - **Bersihkan** — memindai ulang playlist yang SUDAH tersimpan (offline),
//!   menampilkan pratinjau di dialog konfirmasi, lalu menghapus (soft-delete)
//!   dengan URUNGKAN (`Urungkan::PlaylistBanyak`, juga `Ctrl+Z`).

use gpui::{div, prelude::*, Context, Div};

use kaset_core::import::bersihkan;
use kaset_core::import::filter_musik::ModeFilter;

use crate::model::{muat_playlist, ToastKind, Urungkan};
use crate::overlay::Overlay;
use crate::ui::{self, Lapisan, Ukur};
use crate::Root;

/// Jumlah contoh entri di dialog konfirmasi.
const MAKS_CONTOH: usize = 8;

/// Penjelasan satu kalimat tiap mode (toast + Pengaturan).
#[allow(dead_code)]
pub(crate) fn deskripsi_mode(mode: ModeFilter) -> &'static str {
    deskripsi_mode_lokal(mode, kaset_core::i18n::Bahasa::Id)
}

pub(crate) fn deskripsi_mode_lokal(
    mode: ModeFilter,
    bahasa: kaset_core::i18n::Bahasa,
) -> &'static str {
    match mode {
        ModeFilter::Mati => ui::bi(
            bahasa,
            "Semua video yang kamu Like ikut ditarik saat sync.",
            "All videos you liked on YouTube are pulled when syncing.",
        ),
        ModeFilter::Seimbang => ui::bi(
            bahasa,
            "Menyaring Shorts, video terlalu pendek/panjang, dan kata kunci non-musik yang jelas.",
            "Filters Shorts, very short/long videos, and clear non-music keywords.",
        ),
        ModeFilter::Ketat => ui::bi(
            bahasa,
            "Lebih agresif: juga kompilasi, reaksi, tutorial, dan video non-resmi tanpa kategori Musik.",
            "Stricter: also filters compilations, reactions, tutorials, and uncategorized non-music videos.",
        ),
    }
}

pub(crate) fn label_mode_lokal(mode: ModeFilter, bahasa: kaset_core::i18n::Bahasa) -> &'static str {
    match mode {
        ModeFilter::Mati => ui::bi(bahasa, "Mati", "Off"),
        ModeFilter::Seimbang => ui::bi(bahasa, "Seimbang", "Balanced"),
        ModeFilter::Ketat => ui::bi(bahasa, "Ketat", "Strict"),
    }
}

impl Root {
    /// Putar mode filter: MATI → SEIMBANG → KETAT → MATI.
    pub(crate) fn siklus_filter_yt_liked(&mut self, cx: &mut Context<Self>) {
        let berikut = self.yt_liked_mode.berikutnya();
        self.atur_filter_yt_liked(berikut, cx);
    }

    pub(crate) fn atur_filter_yt_liked(&mut self, mode: ModeFilter, cx: &mut Context<Self>) {
        self.yt_liked_mode = mode;
        let bahasa = self.bahasa_aktif();
        match bersihkan::simpan_mode(&self.state.db, mode) {
            Ok(()) => self.show_toast(
                format!(
                    "{}: {}. {}",
                    self.bi("Filter YouTube Liked", "YouTube Liked Filter"),
                    label_mode_lokal(mode, bahasa),
                    deskripsi_mode_lokal(mode, bahasa)
                ),
                ToastKind::Info,
            ),
            Err(e) => self.show_toast(
                format!(
                    "{}: {e}",
                    self.bi("Mode filter gagal disimpan", "Failed to save filter mode")
                ),
                ToastKind::Danger,
            ),
        }
        cx.notify();
    }

    /// Pindai ulang playlist YouTube Liked yang sudah tersimpan dan buka dialog
    /// konfirmasi bila ada yang tertangkap. `pid = None` → cari playlist-nya.
    pub(crate) fn pindai_non_musik_liked(&mut self, pid: Option<i64>, cx: &mut Context<Self>) {
        if self.klik_diblokir() {
            return;
        }
        let pid = pid.or_else(|| bersihkan::id_playlist_liked(&self.state.db).ok().flatten());
        let Some(pid) = pid else {
            let msg = self.bi(
                "Playlist YouTube Liked belum ada. Sinkronkan dulu.",
                "YouTube Liked playlist does not exist yet. Sync first.",
            );
            self.show_toast(msg, ToastKind::Info);
            cx.notify();
            return;
        };
        // Pembersihan manual tidak pernah memakai MATI (lihat `atau_seimbang`).
        let mode = self.yt_liked_mode.atau_seimbang();
        let bahasa = self.bahasa_aktif();
        match bersihkan::pindai(&self.state.db, pid, mode) {
            Ok(h) if h.kandidat.is_empty() => {
                let msg = match bahasa {
                    kaset_core::i18n::Bahasa::Id => {
                        let saran = if mode == ModeFilter::Seimbang {
                            " Coba mode Ketat untuk pemeriksaan lebih agresif."
                        } else {
                            ""
                        };
                        format!(
                            "Tidak ada entri non-musik ({} lagu diperiksa, filter {}).{saran}",
                            h.total,
                            label_mode_lokal(mode, bahasa)
                        )
                    }
                    kaset_core::i18n::Bahasa::En => {
                        let saran = if mode == ModeFilter::Seimbang {
                            " Try Strict mode for a more aggressive scan."
                        } else {
                            ""
                        };
                        format!(
                            "No non-music entries found ({} tracks scanned, {} filter).{saran}",
                            h.total,
                            label_mode_lokal(mode, bahasa)
                        )
                    }
                };
                self.show_toast(msg, ToastKind::Ok);
            }
            Ok(h) => {
                let contoh: Vec<(String, String)> = h
                    .kandidat
                    .iter()
                    .take(MAKS_CONTOH)
                    .map(|k| (k.track.title.clone(), k.alasan.label()))
                    .collect();
                self.overlay = Some(Overlay::BersihLiked {
                    playlist_id: h.playlist_id,
                    mode: h.mode,
                    total: h.total,
                    jumlah: h.kandidat.len(),
                    contoh,
                });
            }
            Err(e) => self.show_toast(
                format!("{}: {e}", self.bi("Gagal memindai", "Scan failed")),
                ToastKind::Danger,
            ),
        }
        cx.notify();
    }

    /// Hapus entri non-musik (soft-delete) dan tawarkan URUNGKAN.
    pub(crate) fn jalankan_bersihkan_liked(
        &mut self,
        pid: i64,
        mode: ModeFilter,
        cx: &mut Context<Self>,
    ) {
        self.close_overlay(cx);
        let bahasa = self.bahasa_aktif();
        match bersihkan::bersihkan(&self.state.db, pid, mode) {
            Ok(h) => {
                let n = h.dihapus.len();
                self.load = muat_playlist(&self.state);
                self.saved_dirty = true;
                self.jadwalkan_auto_sync();
                self.load_collection(cx);
                if n == 0 {
                    let pesan = match h.galat {
                        Some(e) => {
                            format!("{}: {e}", self.bi("Pembersihan gagal", "Cleanup failed"))
                        }
                        None => self
                            .bi("Tidak ada entri yang dihapus", "No entries removed")
                            .to_string(),
                    };
                    self.show_toast(pesan, ToastKind::Info);
                } else {
                    let pesan = match (h.galat, bahasa) {
                        (Some(e), kaset_core::i18n::Bahasa::Id) => {
                            format!("{n} entri dihapus, lalu berhenti: {e}")
                        }
                        (Some(e), kaset_core::i18n::Bahasa::En) => {
                            format!("{n} entries removed, then stopped: {e}")
                        }
                        (None, kaset_core::i18n::Bahasa::Id) => {
                            format!("{n} entri non-musik dihapus dari YouTube Liked")
                        }
                        (None, kaset_core::i18n::Bahasa::En) => {
                            format!("{n} non-music entries removed from YouTube Liked")
                        }
                    };
                    self.show_toast_urungkan(
                        pesan,
                        Urungkan::PlaylistBanyak {
                            pid: h.playlist_id,
                            entri: h.dihapus,
                        },
                    );
                }
            }
            Err(e) => self.show_toast(
                format!("{}: {e}", self.bi("Gagal membersihkan", "Cleanup failed")),
                ToastKind::Danger,
            ),
        }
        cx.notify();
    }

    /// Dua kontrol di header playlist YouTube Liked: status/putar mode filter
    /// dan tombol BERSIHKAN NON-MUSIK. Keduanya bisa dinavigasi keyboard (B6).
    pub(crate) fn render_filter_liked(&self, pid: i64, cx: &mut Context<Self>) -> Div {
        let mode = self.yt_liked_mode;
        let bahasa = self.bahasa_aktif();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(ui::tombol_kb(
                ui::toggle(
                    "liked-filter-mode",
                    format!("Filter: {}", label_mode_lokal(mode, bahasa)),
                    mode.aktif(),
                ),
                self,
                Lapisan::Dasar,
                Ukur::GHOST,
                cx,
                |this, _w, cx| this.siklus_filter_yt_liked(cx),
            ))
            .child(ui::tombol_kb(
                ui::ghost(
                    "liked-bersihkan",
                    self.bi("Bersihkan non-musik", "Clean non-music"),
                ),
                self,
                Lapisan::Dasar,
                Ukur::GHOST,
                cx,
                move |this, _w, cx| this.pindai_non_musik_liked(Some(pid), cx),
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setiap_mode_punya_penjelasan_berbeda() {
        let semua = [ModeFilter::Mati, ModeFilter::Seimbang, ModeFilter::Ketat];
        for (i, a) in semua.iter().enumerate() {
            assert!(!deskripsi_mode(*a).is_empty());
            for b in &semua[i + 1..] {
                assert_ne!(deskripsi_mode(*a), deskripsi_mode(*b));
            }
        }
    }

    #[test]
    fn putaran_mode_kembali_ke_awal_setelah_tiga_kali() {
        let mut m = ModeFilter::Mati;
        let mut lihat = Vec::new();
        for _ in 0..3 {
            m = m.berikutnya();
            lihat.push(m);
        }
        assert_eq!(
            lihat,
            vec![ModeFilter::Seimbang, ModeFilter::Ketat, ModeFilter::Mati]
        );
    }
}
