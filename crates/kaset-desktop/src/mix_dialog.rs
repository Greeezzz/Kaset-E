//! `MixPlaylistDialog`: gabung beberapa playlist + Favorit menjadi satu
//! playlist baru. Aturan sama dengan web lama (`lib/mixPlaylist.ts`):
//! round-robin antar sumber, dedupe by `video_id`, opsi acak sebelum simpan.

use gpui::{div, prelude::*, px, Context, Div, SharedString};
use kaset_core::db;
use kaset_core::models::Track;

use crate::model::{ActiveView, ToastKind};
use crate::{theme, ui, Root};

/// Satu sumber yang bisa dicentang (Favorit atau satu playlist).
pub struct Sumber {
    pub label: String,
    pub jumlah: usize,
    pub tracks: Vec<Track>,
}

pub struct MixState {
    pub nama: String,
    pub sumber: Vec<Sumber>,
    pub dipilih: std::collections::HashSet<usize>,
    pub acak: bool,
    pub err: Option<String>,
}

/// Buka modal dengan semua sumber dimuat dari DB.
pub fn buka(root: &mut Root) {
    let mut sumber = Vec::new();
    if let Ok(fav) = db::library::list_favorites(&root.state.db) {
        sumber.push(Sumber {
            label: root.bi("Disukai", "Liked").to_string(),
            jumlah: fav.len(),
            tracks: fav,
        });
    }
    if let Ok(daftar) = db::playlist::list(&root.state.db) {
        for p in daftar {
            let tracks = db::playlist::tracks(&root.state.db, p.id).unwrap_or_default();
            sumber.push(Sumber {
                label: p.name,
                jumlah: tracks.len(),
                tracks,
            });
        }
    }
    root.mix = Some(MixState {
        nama: "Mix Kaset".to_string(),
        sumber,
        dipilih: std::collections::HashSet::new(),
        acak: false,
        err: None,
    });
    // Nama bawaan langsung terseleksi supaya mengetik menimpanya.
    root.mix_caret = crate::text_input::Caret {
        head: "Mix Kaset".len(),
        anchor: 0,
    };
}

/// Urutan hasil mix: round-robin antar sumber terpilih, dedupe `video_id`.
pub fn gabung(sumber: &[&Vec<Track>], acak: bool) -> Vec<Track> {
    let mut hasil: Vec<Track> = Vec::new();
    let mut sudah = std::collections::HashSet::new();
    let maks = sumber.iter().map(|l| l.len()).max().unwrap_or(0);
    for i in 0..maks {
        for daftar in sumber {
            if let Some(t) = daftar.get(i) {
                if sudah.insert(t.video_id.clone()) {
                    hasil.push(t.clone());
                }
            }
        }
    }
    if acak {
        // Fisher-Yates dengan xorshift; tidak perlu crate RNG baru.
        let mut seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15)
            | 1;
        for i in (1..hasil.len()).rev() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let j = (seed % (i as u64 + 1)) as usize;
            hasil.swap(i, j);
        }
    }
    hasil
}

fn estimasi(st: &MixState) -> usize {
    let daftar: Vec<&Vec<Track>> = st
        .dipilih
        .iter()
        .filter_map(|i| st.sumber.get(*i).map(|s| &s.tracks))
        .collect();
    gabung(&daftar, false).len()
}

/// Simpan hasil mix jadi playlist baru lalu buka playlist itu.
pub fn buat(root: &mut Root, cx: &mut Context<Root>) {
    let Some(st) = root.mix.take() else { return };
    let nama = st.nama.trim().to_string();
    if nama.is_empty() {
        root.mix = Some(MixState {
            err: Some(
                root.bi("Nama playlist wajib diisi.", "Playlist name is required.")
                    .into(),
            ),
            ..st
        });
        cx.notify();
        return;
    }
    if st.dipilih.is_empty() {
        root.mix = Some(MixState {
            err: Some(
                root.bi("Pilih minimal satu sumber.", "Select at least one source.")
                    .into(),
            ),
            ..st
        });
        cx.notify();
        return;
    }
    let daftar: Vec<&Vec<Track>> = st
        .dipilih
        .iter()
        .filter_map(|i| st.sumber.get(*i).map(|s| &s.tracks))
        .collect();
    let lagu = gabung(&daftar, st.acak);

    match db::playlist::create(&root.state.db, &nama) {
        Ok(pl) => match db::playlist::impor_lagu(&root.state.db, Some(pl.id), &nama, &lagu) {
            Ok(rep) => {
                root.load = crate::model::muat_playlist(&root.state);
                root.jadwalkan_auto_sync();
                let msg = match root.bahasa_aktif() {
                    kaset_core::i18n::Bahasa::Id => format!(
                        "Mix dibuat: {} lagu ({} dobel dilewati)",
                        rep.ditambahkan, rep.dobel
                    ),
                    kaset_core::i18n::Bahasa::En => format!(
                        "Mix created: {} tracks ({} duplicates skipped)",
                        rep.ditambahkan, rep.dobel
                    ),
                };
                root.show_toast(msg, ToastKind::Ok);
                root.set_view(ActiveView::Playlist(pl.id), cx);
            }
            Err(e) => root.show_toast(
                format!(
                    "{}: {e}",
                    root.bi("Gagal mengisi mix", "Failed to populate mix")
                ),
                ToastKind::Danger,
            ),
        },
        Err(e) => root.show_toast(
            format!(
                "{}: {e}",
                root.bi("Gagal membuat playlist", "Failed to create playlist")
            ),
            ToastKind::Danger,
        ),
    }
    cx.notify();
}

fn baris_sumber(
    idx: usize,
    label: String,
    jumlah: usize,
    aktif: bool,
    root: &Root,
    cx: &mut Context<Root>,
) -> gpui::Stateful<Div> {
    let el = div()
        .id(SharedString::from(format!("mix-src-{idx}")))
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .px_3()
        .py_2()
        .border_1()
        .border_color(if aktif {
            theme::accent()
        } else {
            theme::line()
        })
        .when(aktif, |el| el.bg(theme::panel_2()))
        .when(!aktif, |el| el.hover(|s| s.bg(theme::panel_2())))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .min_w_0()
                .child(ui::kotak_centang(aktif))
                .child(
                    div()
                        .text_sm()
                        .font_family(theme::font_body())
                        .text_color(theme::ink())
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(SharedString::from(label)),
                ),
        )
        .child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .child(SharedString::from(format!(
                    "{jumlah} {}",
                    root.bi("lagu", "tracks")
                ))),
        );
    // B6: baris sumber bisa dipilih lewat Tab + Spasi/Enter.
    ui::tombol_kb(
        el,
        root,
        ui::Lapisan::Modal,
        // `px_3 py_2 border_1`.
        ui::Ukur::Pad {
            x: 12.0,
            y: 8.0,
            border: 1.0,
        },
        cx,
        move |this, _w, cx| {
            if let Some(m) = this.mix.as_mut() {
                if !m.dipilih.remove(&idx) {
                    m.dipilih.insert(idx);
                }
                m.err = None;
            }
            cx.notify();
        },
    )
}

pub fn render(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let Some(st) = root.mix.as_ref() else {
        return div().id("mix-none");
    };

    let mut daftar = div()
        .id("mix-src-list")
        .flex()
        .flex_col()
        .gap_1()
        .max_h(px(300.0))
        .overflow_y_scroll();
    for (i, s) in st.sumber.iter().enumerate() {
        let aktif = st.dipilih.contains(&i);
        daftar = daftar.child(baris_sumber(i, s.label.clone(), s.jumlah, aktif, root, cx));
    }

    let unik = estimasi(st);
    let total_src: usize = st
        .dipilih
        .iter()
        .filter_map(|i| st.sumber.get(*i))
        .map(|s| s.jumlah)
        .sum();

    div()
        .id("mix-card-wrap")
        .absolute()
        .inset_0()
        .bg(gpui::rgba(0x00000088))
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_up(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .id("mix-card")
                .w(px(620.0))
                .max_h(px(660.0))
                .rounded(theme::r_panel())
                .overflow_hidden()
                .flex()
                .flex_col()
                .bg(theme::panel_2())
                .border_1()
                .border_color(theme::line())
                .shadow_lg()
                .child(
                    div()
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
                                .text_size(theme::ts_title())
                                .font_family(theme::font_display())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::ink())
                                .child(root.bi("Mix Playlist", "Mix Playlists")),
                        )
                        .child(ui::tombol_kb(
                            ui::ghost("mix-x", "×"),
                            root,
                            ui::Lapisan::Modal,
                            ui::Ukur::GHOST,
                            cx,
                            |this, _w, cx| this.mix_close(cx),
                        )),
                )
                .child(
                    div()
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme::font_body())
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(theme::muted())
                                        .child(root.bi("Nama playlist baru", "New playlist name")),
                                )
                                .child(
                                    div()
                                        .px_3()
                                        .py_2()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .overflow_hidden()
                                        .bg(theme::bg())
                                        .border_1()
                                        .border_color(theme::accent())
                                        .text_sm()
                                        .font_family(theme::font_body())
                                        .child(crate::bidang_teks::isi(
                                            cx.entity(),
                                            &st.nama,
                                            root.mix_caret,
                                            true,
                                            root.mix_tampil.clone(),
                                            root.bi("Nama playlist…", "Playlist name…"),
                                            |r| match (&mut r.mix, &mut r.mix_caret) {
                                                (Some(m), c) => Some((&mut m.nama, c)),
                                                _ => None,
                                            },
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme::font_body())
                                        .text_color(theme::muted())
                                        .child(root.bi(
                                            "Ketik untuk mengubah · Enter untuk buat",
                                            "Type to rename · Enter to create",
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme::font_body())
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(theme::muted())
                                        .child(root.bi(
                                            "Sumber · centang yang digabung",
                                            "Sources · select playlists to merge",
                                        )),
                                )
                                .child(daftar),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(ui::tombol_kb(
                                    div()
                                        .id("mix-acak")
                                        .cursor_pointer()
                                        // Ruang cincin fokus 2 px tanpa menggeser
                                        // layout: padding 2 px dibalas margin -2 px.
                                        .p(px(2.0))
                                        .m(px(-2.0))
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(ui::kotak_centang(st.acak))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_family(theme::font_body())
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(if st.acak {
                                                    theme::accent_text()
                                                } else {
                                                    theme::muted()
                                                })
                                                .child(root.bi("Acak urutan", "Shuffle order")),
                                        ),
                                    root,
                                    ui::Lapisan::Modal,
                                    ui::Ukur::Pad {
                                        x: 2.0,
                                        y: 2.0,
                                        border: 0.0,
                                    },
                                    cx,
                                    |this, _w, cx| {
                                        if let Some(m) = this.mix.as_mut() {
                                            m.acak = !m.acak;
                                        }
                                        cx.notify();
                                    },
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme::font_mono())
                                        .text_color(theme::muted())
                                        .child(SharedString::from(match root.bahasa_aktif() {
                                            kaset_core::i18n::Bahasa::Id => {
                                                format!("Estimasi {unik} unik / {total_src} total")
                                            }
                                            kaset_core::i18n::Bahasa::En => {
                                                format!("Est. {unik} unique / {total_src} total")
                                            }
                                        })),
                                ),
                        )
                        .when_some(st.err.clone(), |el, err| {
                            el.child(
                                div()
                                    .text_xs()
                                    .font_family(theme::font_body())
                                    .text_color(theme::danger())
                                    .child(SharedString::from(err)),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_end()
                                .gap_2()
                                .child(ui::tombol_kb(
                                    ui::ghost("mix-batal", root.bi("Batal", "Cancel")),
                                    root,
                                    ui::Lapisan::Modal,
                                    ui::Ukur::GHOST,
                                    cx,
                                    |this, _w, cx| this.mix_close(cx),
                                ))
                                .child(ui::tombol_kb(
                                    ui::primary("mix-buat", root.bi("Buat Mix", "Create Mix")),
                                    root,
                                    ui::Lapisan::Modal,
                                    ui::Ukur::PRIMARY,
                                    cx,
                                    |this, _w, cx| buat(this, cx),
                                )),
                        ),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trk(id: &str) -> Track {
        Track {
            video_id: id.into(),
            title: id.into(),
            artist: "A".into(),
            album: None,
            duration_ms: Some(1000),
            cover_key: Track::cover_key_for(id),
        }
    }

    #[test]
    fn gabung_round_robin_tanpa_dobel() {
        let a = vec![trk("1"), trk("2"), trk("3")];
        let b = vec![trk("3"), trk("4")];
        let hasil = gabung(&[&a, &b], false);
        let ids: Vec<&str> = hasil.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, vec!["1", "3", "2", "4"]);
    }

    #[test]
    fn gabung_acak_tetap_lengkap() {
        let a = vec![trk("1"), trk("2"), trk("3"), trk("4")];
        let hasil = gabung(&[&a], true);
        let mut ids: Vec<&str> = hasil.iter().map(|t| t.video_id.as_str()).collect();
        ids.sort();
        assert_eq!(ids, vec!["1", "2", "3", "4"]);
    }
}
