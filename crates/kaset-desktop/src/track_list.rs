//! Daftar lagu utama (playlist / favorit / riwayat / unduhan) sebagai view
//! GPUI tersendiri — POLISH-UIUX B9.
//!
//! ## Kenapa view terpisah
//!
//! `Root` di-render ulang ±30×/detik selama musik diputar (tick animasi dan
//! posisi). Dulu tiap render itu ikut membangun ulang semua baris
//! `uniform_list`. Sekarang daftar dirender sebagai `AnyView::cached(..)`:
//! GPUI memakai ulang hasil frame sebelumnya selama view ini tidak "dirty".
//!
//! ## Kapan daftar dirender ulang
//!
//! View yang di-cache TIDAK ikut dirty ketika `Root` di-notify (gpui 0.2.2
//! hanya menandai entity yang di-notify + leluhurnya). Karena itu:
//! 1. `TrackList` meng-`observe` `Root`; tiap `Root` notify, `Root::sig_daftar()`
//!    (hash murah dari SEMUA data yang dibaca baris) dibandingkan. Hanya kalau
//!    berbeda view ini di-notify. Observer berjalan sebagai effect, di luar fase
//!    draw, jadi tidak ada loop render.
//! 2. Jaring pengaman: `Root::render_library` mengecek ulang sig dan, bila
//!    meleset (mis. notify yang terjadi di tengah draw), menjadwalkan notify
//!    lewat `window.defer`.
//! 3. Scroll roda mouse, hover baris (`group_hover`), dan klik di dalam daftar
//!    sudah otomatis me-notify view ini (GPUI memakai `current_view`).
//!
//! Catatan: hover baris tetap ikut me-render `Root` (gpui menandai leluhur view
//! yang dirty), tapi tick animasi/posisi tidak lagi membangun ulang daftar —
//! kecuali baris yang sedang diputar terlihat dan ekualizernya bergerak.
//!
//! Semua aksi (klik putar, menu konteks klik-kanan, tombol fav, tombol menu)
//! diteruskan ke method `Root` yang sama seperti sebelumnya.

use std::ops::Range;

use gpui::{
    div, prelude::*, px, uniform_list, AnyElement, Context, Div, Entity, MouseButton, SharedString,
    Subscription, WeakEntity, Window,
};

use crate::audio::PlaybackStatus;
use crate::model::{format_duration, TrackRow};
use crate::{anim, assets, covers, theme, Root};

pub struct TrackList {
    root: WeakEntity<Root>,
    /// `Root::sig_daftar()` terakhir yang sudah dirender.
    sig: u64,
    _observer: Subscription,
}

/// Data satu baris, dikumpulkan saat `Root` dipinjam baca. Pinjaman dilepas
/// sebelum listener dibuat (`cx.listener` butuh `&mut cx`).
struct BarisLagu {
    idx: usize,
    trk: TrackRow,
    is_active: bool,
    is_resolving: bool,
    is_fav: bool,
    is_offline: bool,
    is_unduh: bool,
    is_unavailable: bool,
    label_unavail: &'static str,
    tip_cari_pengganti: &'static str,
    nomor: AnyElement,
    cover: Div,
}

impl TrackList {
    /// `sig_awal` diisi `Root` (yang sedang dirender) karena `Root` tidak boleh
    /// dibaca dari sini selama ia masih dipinjam.
    pub fn new(root: &Entity<Root>, sig_awal: u64, cx: &mut Context<Self>) -> Self {
        let observer = cx.observe(root, |this, root, cx| {
            let sig = root.read(cx).sig_daftar();
            this.segarkan(sig, cx);
        });
        Self {
            root: root.downgrade(),
            sig: sig_awal,
            _observer: observer,
        }
    }

    pub fn sig(&self) -> u64 {
        self.sig
    }

    /// Notify hanya bila data yang ditampilkan memang berubah.
    pub fn segarkan(&mut self, sig: u64, cx: &mut Context<Self>) {
        if self.sig != sig {
            self.sig = sig;
            cx.notify();
        }
    }

    /// Teruskan aksi ke `Root` (tidak melakukan apa-apa bila `Root` sudah hilang).
    fn ke_root(&self, cx: &mut Context<Self>, f: impl FnOnce(&mut Root, &mut Context<Root>)) {
        if let Some(root) = self.root.upgrade() {
            root.update(cx, f);
        }
    }
}

impl Render for TrackList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(root) = self.root.upgrade() else {
            return div().into_any_element();
        };
        let (list_id, item_count, scroll) = {
            let r = root.read(cx);
            (
                SharedString::from(format!(
                    "track-list-{}-{}{}",
                    r.selected_playlist.as_ref().map(|p| p.id).unwrap_or(0),
                    r.view.list_key(),
                    r.artis_kunci_daftar()
                )),
                r.track_indices().len(),
                r.pl_scroll.clone(),
            )
        };

        uniform_list(
            list_id,
            item_count,
            cx.processor(move |this, range: Range<usize>, window, cx| {
                let Some(root) = this.root.upgrade() else {
                    return Vec::new();
                };
                // Jendela prefetch cover (dibaca loop tick `Root`) + deteksi scroll header playlist.
                let ubah_header = root.update(cx, |r, _| {
                    r.cover_window = (range.start, range.end);
                    r.cek_collapse_header_playlist()
                });
                if ubah_header {
                    let root_notif = root.clone();
                    window.defer(cx, move |_w, cx| {
                        root_notif.update(cx, |_, cx| cx.notify());
                    });
                }

                // ---- Fase baca: kumpulkan data baris dari `Root`.
                let (playlist_id, baris) = {
                    let r = root.read(cx);
                    let tampil = r.track_indices();
                    let playlist_id = if r.view.is_playlist() {
                        r.selected_playlist.as_ref().map(|p| p.id)
                    } else {
                        None
                    };
                    let active_vid = r.selected_track.as_ref().map(|t| t.video_id.as_str());
                    let playing = r.animations_enabled
                        && matches!(r.audio_snap.status, PlaybackStatus::Playing);
                    let mut baris = Vec::with_capacity(range.len());
                    for slot in range {
                        let Some(&idx) = tampil.get(slot) else {
                            continue;
                        };
                        let Some(trk) = r.tracks.get(idx) else {
                            continue;
                        };
                        let is_active = active_vid == Some(trk.video_id.as_str());
                        let nomor = if is_active {
                            anim::equalizer_bars(r.anim_phase, playing, theme::accent())
                                .into_any_element()
                        } else {
                            div()
                                .child(SharedString::from(format!("{:02}", idx + 1)))
                                .into_any_element()
                        };
                        baris.push(BarisLagu {
                            idx,
                            trk: trk.clone(),
                            is_active,
                            is_resolving: r.resolving_track_id.as_deref()
                                == Some(trk.video_id.as_str()),
                            is_fav: r.fav_ids.contains(&trk.video_id),
                            is_offline: r.offline_snap.offline_ids.contains(&trk.video_id),
                            is_unduh: r.offline_snap.downloading_ids.contains(&trk.video_id)
                                || r.offline_snap.queued_ids.contains(&trk.video_id),
                            is_unavailable: r.unavailable_ids.contains(&trk.video_id),
                            label_unavail: r.bi("Tidak tersedia", "Unavailable"),
                            tip_cari_pengganti: r.bi("Cari pengganti", "Find replacement"),
                            nomor,
                            cover: covers::art(36.0, &trk.video_id, &trk.title, &r.covers),
                        });
                    }
                    (playlist_id, baris)
                };

                // ---- Fase bangun: elemen + listener.
                baris
                    .into_iter()
                    .map(|b| baris_lagu(b, playlist_id, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .size_full()
        .track_scroll(scroll)
        .into_any_element()
    }
}

/// Satu baris lagu — identik dengan versi lama di `Root::render_library`.
fn baris_lagu(
    b: BarisLagu,
    playlist_id: Option<i64>,
    cx: &mut Context<TrackList>,
) -> gpui::Stateful<Div> {
    let BarisLagu {
        idx,
        trk,
        is_active,
        is_resolving,
        is_fav,
        is_offline,
        is_unduh,
        is_unavailable,
        label_unavail,
        tip_cari_pengganti,
        nomor,
        cover,
    } = b;
    // Grup hover per baris: overlay play muncul lewat `group_hover`
    // (gaya murni GPUI), bukan state + `cx.notify()`.
    let grup_baris = SharedString::from(format!("trk-row-{idx}"));
    let trk_fav = trk.clone();
    let trk_menu = trk.clone();
    let trk_rmenu = trk.clone();
    let trk_replace = trk.clone();
    let artis_klik = trk.artist.clone();

    div()
        .id(SharedString::from(format!("trk-{idx}-{}", trk.video_id)))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &gpui::MouseDownEvent, _window, cx| {
                let pos = (f32::from(ev.position.x), f32::from(ev.position.y));
                this.ke_root(cx, |r, cx| {
                    r.open_track_menu_at(&trk_rmenu, playlist_id, pos, cx)
                });
            }),
        )
        .group(grup_baris.clone())
        .w_full()
        .h(px(52.0))
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .pl_3()
        .pr_3()
        .rounded(theme::r_md())
        .when(is_unavailable, |el| el.opacity(0.6))
        .when(is_active || is_resolving, |el| el.bg(theme::accent_soft()))
        .when(!is_active && !is_resolving, |el| {
            el.hover(|s| s.bg(theme::panel_2()))
        })
        .when(is_active, |el| {
            el.child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .top(px(8.0))
                    .bottom(px(8.0))
                    .w(px(3.0))
                    .rounded(theme::r_pill())
                    .bg(theme::accent()),
            )
        })
        .child(
            div()
                .id(SharedString::from(format!("trk-play-{idx}")))
                .cursor_pointer()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.ke_root(cx, |r, cx| r.play_view_track(idx, cx));
                }))
                .child(
                    div()
                        .w(px(32.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(if is_active {
                                    theme::accent_text()
                                } else {
                                    theme::muted()
                                })
                                .child(nomor),
                        ),
                )
                .child(
                    div()
                        .relative()
                        .flex_none()
                        .rounded(theme::r_sm())
                        .overflow_hidden()
                        .child(cover)
                        .child(
                            div()
                                .absolute()
                                .top(px(7.0))
                                .left(px(7.0))
                                .size(px(22.0))
                                .rounded_full()
                                .bg(theme::accent())
                                .flex()
                                .items_center()
                                .justify_center()
                                // Selalu ada di tree; tampil saat baris
                                // di-hover (grup) atau sedang di-resolve.
                                .when(!is_resolving, |el| {
                                    el.invisible()
                                        .group_hover(grup_baris.clone(), |s| s.visible())
                                })
                                .child(assets::icon("play", 11.0, theme::accent_ink())),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .overflow_hidden()
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme::font_body())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .text_color(if is_active || is_resolving {
                                    theme::accent_text()
                                } else {
                                    theme::ink()
                                })
                                .child(SharedString::from(trk.title.clone())),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(
                                    // Nama artis = tautan ke halaman artis. Klik tidak
                                    // boleh ikut memutar lagu (baris induk `trk-play`
                                    // juga clickable), jadi mouse-down & click dihentikan.
                                    div()
                                        .id(SharedString::from(format!("trk-artis-{idx}")))
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_family(theme::font_body())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .line_clamp(1)
                                        .text_color(theme::muted())
                                        .hover(|s| s.text_color(theme::accent_text()))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation()
                                        })
                                        .on_click(cx.listener(move |this, _, _window, cx| {
                                            cx.stop_propagation();
                                            let nama = artis_klik.clone();
                                            this.ke_root(cx, |r, cx| {
                                                if r.klik_diblokir() {
                                                    return;
                                                }
                                                r.buka_artis(&nama, cx)
                                            });
                                        }))
                                        .child(SharedString::from(trk.artist.clone())),
                                )
                                .when(is_offline && !is_unduh, |el| {
                                    el.child(
                                        assets::icon("offline", 11.0, theme::accent_text())
                                            .flex_none(),
                                    )
                                })
                                .when(is_unduh, |el| {
                                    el.child(
                                        assets::icon("download", 11.0, theme::accent_text())
                                            .flex_none(),
                                    )
                                })
                                .when(is_unavailable, |el| {
                                    el.child(
                                        div()
                                            .flex_none()
                                            .px_1p5()
                                            .py(px(1.0))
                                            .rounded(theme::r_sm())
                                            .bg(theme::panel_3())
                                            .text_size(px(10.0))
                                            .font_family(theme::font_body())
                                            .text_color(theme::danger())
                                            .child(label_unavail),
                                    )
                                }),
                        ),
                ),
        )
        .when(is_unavailable, |el| {
            el.child(
                div()
                    .id(SharedString::from(format!("trk-replace-{idx}")))
                    .cursor_pointer()
                    .flex_none()
                    .px_2()
                    .h(px(26.0))
                    .flex()
                    .items_center()
                    .gap_1()
                    .rounded(theme::r_sm())
                    .bg(theme::panel_2())
                    .hover(|s| s.bg(theme::panel_3()))
                    .text_size(px(11.0))
                    .font_family(theme::font_body())
                    .text_color(theme::accent_text())
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        let t = trk_replace.clone();
                        this.ke_root(cx, |r, cx| r.cari_pengganti_lagu(&t, cx));
                    }))
                    .child(assets::icon("search", 12.0, theme::accent_text()))
                    .child(tip_cari_pengganti),
            )
        })
        .child(
            div()
                .id(SharedString::from(format!("trk-fav-{idx}")))
                .cursor_pointer()
                .flex_none()
                .w(px(28.0))
                .h(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::r_micro())
                .hover(|s| s.bg(theme::panel_3()))
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.ke_root(cx, |r, cx| r.toggle_favorite(&trk_fav, cx));
                }))
                .child(assets::icon(
                    if is_fav { "heart-filled" } else { "heart" },
                    15.0,
                    if is_fav {
                        theme::heart()
                    } else {
                        theme::muted()
                    },
                )),
        )
        .child(
            div()
                .id(SharedString::from(format!("trk-more-{idx}")))
                .cursor_pointer()
                .flex_none()
                .w(px(28.0))
                .h(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::r_micro())
                .hover(|s| s.bg(theme::panel_3()))
                .on_click(
                    cx.listener(move |this, ev: &gpui::ClickEvent, _window, cx| {
                        let pos = match ev {
                            gpui::ClickEvent::Mouse(m) => {
                                (f32::from(m.down.position.x), f32::from(m.down.position.y))
                            }
                            gpui::ClickEvent::Keyboard(_) => (24.0, 96.0),
                        };
                        this.ke_root(cx, |r, cx| {
                            r.open_track_menu_at(&trk_menu, playlist_id, pos, cx)
                        });
                    }),
                )
                .child(assets::icon("more", 15.0, theme::muted())),
        )
        .child(
            div()
                .w(px(56.0))
                .text_right()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .child(SharedString::from(format_duration(trk.duration_ms))),
        )
}
