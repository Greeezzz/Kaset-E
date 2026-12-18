//! Komponen UI kecil yang dipakai berulang (Tahap 5A).
//!
//! Tujuannya hanya memendekkan `main.rs`: bukan sistem komponen. Semua builder
//! mengembalikan `Div` biasa supaya pemanggil tetap bisa merantai `.on_click`,
//! `.id`, atau `.when` seperti elemen GPUI lain.

use std::rc::Rc;

use gpui::{
    div, prelude::*, px, AnyView, App, Div, KeyDownEvent, MouseButton, SharedString, Stateful,
    Window,
};

use crate::theme;
use crate::Root;

/// Tebal cincin fokus keyboard (px).
const CINCIN: f32 = 2.0;

/// Ukuran tombol untuk menggambar cincin fokus TANPA menggeser layout.
///
/// gpui 0.2.2 tidak punya `outline`, jadi cincin = border 2 px pada gaya
/// `.focus(..)`. Tombol ukuran tetap (w/h) cukup ganti border (box-sizing
/// border-box). Tombol berpadding harus mengurangi padding sebesar selisih
/// border supaya ukuran luarnya identik dengan saat tidak fokus.
#[derive(Clone, Copy)]
pub enum Ukur {
    /// Lebar & tinggi tetap (tombol ikon player bar).
    Tetap,
    /// Padding asli (px) + border asli (px) tombol.
    Pad { x: f32, y: f32, border: f32 },
}

impl Ukur {
    /// `ui::ghost` / `ui::toggle` (`px_3 py_1 border_1`).
    pub const GHOST: Ukur = Ukur::Pad {
        x: 12.0,
        y: 4.0,
        border: 1.0,
    };
    /// `ui::primary` dan tombol blok bahaya (`px_4 py_1`, tanpa border).
    pub const PRIMARY: Ukur = Ukur::Pad {
        x: 16.0,
        y: 4.0,
        border: 0.0,
    };
    /// Baris context menu (`overlay::menu_item`: `px_2`, `py(7)`, tanpa border).
    pub const MENU: Ukur = Ukur::Pad {
        x: 8.0,
        y: 7.0,
        border: 0.0,
    };
    /// `ui::cta` (`px_4`, tinggi tetap 36 px sehingga tanpa padding vertikal, tanpa border).
    pub const CTA: Ukur = Ukur::Pad {
        x: 16.0,
        y: 0.0,
        border: 0.0,
    };
}

/// Lapisan tombol: menentukan kapan tombol ikut urutan `Tab`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lapisan {
    /// UI utama (player bar). Keluar dari urutan Tab saat ada modal.
    Dasar,
    /// Isi modal (overlay: menu klik kanan/picker/edit/konfirmasi, mix, OTP, import).
    Modal,
}

/// B6 — tombol yang bisa dinavigasi keyboard.
///
/// - Klik mouse menjalankan `aksi` (pengganti `.on_click` biasa).
/// - Ikut urutan `Tab`/`Shift+Tab` (`tab_index(0)`, urutan = urutan render).
///   Tombol `Dasar` tetap focusable tapi bukan `tab_stop` selama modal terbuka,
///   jadi fokus terkurung di modal dan handle-nya tidak pernah basi.
/// - `Enter`/`Spasi` menjalankan `aksi` HANYA bila fokus datang dari keyboard
///   (`Root::fokus_kb`). Setelah klik mouse, `Spasi` tetap diteruskan ke
///   shortcut global (play/pause) — klik memang ikut memindah fokus ke tombol.
/// - Cincin `theme::focus_ring()` 2 px hanya digambar saat `fokus_kb`.
pub fn tombol_kb(
    el: Stateful<Div>,
    root: &Root,
    lapisan: Lapisan,
    ukur: Ukur,
    cx: &mut Context<Root>,
    aksi: impl Fn(&mut Root, &mut Window, &mut Context<Root>) + 'static,
) -> Stateful<Div> {
    let modal = root.modal_aktif();
    let lapisan_aktif = (lapisan == Lapisan::Modal) == modal;
    let aksi = Rc::new(aksi);
    let aksi_klik = aksi.clone();
    el.tab_index(0)
        .tab_stop(lapisan_aktif)
        .when(root.fokus_kb && lapisan_aktif, |el| {
            el.focus(move |s| {
                let s = s.border_color(theme::focus_ring());
                let s = match ukur {
                    Ukur::Tetap => s,
                    Ukur::Pad { x, y, border } => {
                        let susut = (CINCIN - border).max(0.0);
                        s.px(px((x - susut).max(0.0))).py(px((y - susut).max(0.0)))
                    }
                };
                s.border_2()
            })
        })
        // Klik mouse = keluar dari mode keyboard (cincin hilang, Spasi = play/pause).
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _w, cx| {
                if this.fokus_kb {
                    this.fokus_kb = false;
                    cx.notify();
                }
            }),
        )
        .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, window, cx| {
            // GPUI "mengklik" elemen berfokus saat Spasi/Enter dilepas.
            // Keyboard sudah ditangani `on_key_down` di bawah (dan setelah
            // klik mouse, Spasi milik play/pause), jadi ini diabaikan.
            if matches!(ev, gpui::ClickEvent::Mouse(_)) {
                (*aksi_klik)(this, window, cx);
            }
        }))
        .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
            let ks = &ev.keystroke;
            let m = &ks.modifiers;
            if !this.fokus_kb || m.control || m.alt || m.platform || m.shift {
                return;
            }
            if (lapisan == Lapisan::Modal) != this.modal_aktif() {
                return;
            }
            if ks.key == "enter" || ks.key == "space" {
                // Jangan sampai ke handler root (Spasi = play/pause, Enter = kirim).
                cx.stop_propagation();
                if !ev.is_held {
                    (*aksi)(this, window, cx);
                }
            }
        }))
}

/// Label teknis mono (uppercase disiapkan pemanggil).
pub fn label(text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .font_family(theme::font_mono())
        .text_color(theme::muted())
        .child(text.into())
}

/// Garis pemisah 1px.
pub fn divider() -> Div {
    div().h(px(1.0)).w_full().bg(theme::line())
}

/// Tombol outline netral.
/// Tombol gaya hantu dengan bingkai & teks merah `danger`.
pub fn danger_ghost(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    ghost(id, text)
        .border_color(theme::danger())
        .text_color(theme::danger())
}

pub fn ghost(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .px_3()
        .py_1()
        .text_xs()
        .font_family(theme::font_mono())
        .border_1()
        .border_color(theme::line())
        .text_color(theme::ink())
        .hover(|s| s.bg(theme::panel_2()))
        .child(text.into())
}

/// Tombol blok kuning (aksi utama).
pub fn primary(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .px_4()
        .py_1()
        .text_xs()
        .font_family(theme::font_mono())
        .bg(theme::accent())
        .text_color(theme::accent_ink())
        .hover(|s| s.opacity(0.85))
        .child(text.into())
}

/// Tombol toggle dengan state aktif jelas (kuning penuh vs outline).
pub fn toggle(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    on: bool,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .px_3()
        .py_1()
        .text_xs()
        .font_family(theme::font_mono())
        .border_1()
        .border_color(if on { theme::accent() } else { theme::line() })
        .bg(if on { theme::accent() } else { theme::panel() })
        .text_color(if on {
            theme::accent_ink()
        } else {
            theme::muted()
        })
        .hover(|s| s.bg(theme::panel_2()))
        .child(text.into())
}

/// CTA primer bergaya mockup: blok aksen dengan sudut nyaris siku (chamfer
/// didekati radius 3 px karena GPUI tidak punya clip-path), label mono tebal.
pub fn cta(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .flex_none()
        .h(px(36.0))
        .px_4()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .bg(theme::accent())
        .text_color(theme::accent_ink())
        .text_size(theme::ts_label())
        .font_family(theme::font_mono())
        .font_weight(gpui::FontWeight::BOLD)
        .hover(|s| s.opacity(0.86))
        .child(text.into())
}

/// Chip kecil bergaya mockup (`mc-pill`): latar panel-2, teks redup, aktif
/// memakai aksen penuh.
pub fn pill(id: impl Into<SharedString>, text: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .flex_none()
        .h(px(24.0))
        .px_2p5()
        .flex()
        .items_center()
        .rounded(theme::r_micro())
        .border_1()
        .border_color(if on { theme::accent() } else { theme::line() })
        .bg(if on {
            theme::accent()
        } else {
            theme::panel_2()
        })
        .text_color(if on {
            theme::accent_ink()
        } else {
            theme::muted()
        })
        .text_size(theme::ts_label())
        .font_family(theme::font_mono())
        .font_weight(gpui::FontWeight::MEDIUM)
        .whitespace_nowrap()
        .hover(|s| {
            if on {
                s.opacity(0.88)
            } else {
                s.bg(theme::panel_3()).text_color(theme::ink())
            }
        })
        .child(text.into())
}

/// Badge angka kecil berlatar aksen transparan (`6 FIXES`, `#042 / 479`).
pub fn badge(_id: impl Into<SharedString>, text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px_2()
        .h(px(20.0))
        .flex()
        .items_center()
        .rounded(theme::r_micro())
        .bg(theme::accent_soft())
        .text_color(theme::accent_text())
        .text_size(theme::ts_label())
        .font_family(theme::font_mono())
        .font_weight(gpui::FontWeight::BOLD)
        .child(text.into())
}

/// Kartu permukaan mockup (`.surface-card`): panel, garis tipis, sudut 14 px.
pub fn surface_card() -> Div {
    bracketed(
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .rounded(theme::r_micro())
            .bg(theme::panel())
            .border_1()
            .border_color(theme::line()),
    )
}

/// Corner bracket Endfield: siku 10 px di kiri-atas & kanan-bawah.
///
/// Pengganti chamfer (GPUI tidak punya clip-path). Siku digambar sebagai
/// child `absolute` sehingga tidak ikut alur flex/gap pemanggil; elemen dibuat
/// `relative` di sini. Dekoratif murni — tanpa interaksi.
pub fn bracketed(el: Div) -> Div {
    let siku = |atas: bool| {
        let d = div()
            .absolute()
            .w(px(10.0))
            .h(px(10.0))
            .border_color(theme::line_strong());
        if atas {
            d.top_0().left_0().border_t_2().border_l_2()
        } else {
            d.bottom_0().right_0().border_b_2().border_r_2()
        }
    };
    el.relative().child(siku(true)).child(siku(false))
}

/// Garis aksen pendek di atas judul halaman (`AccentHairline`).
pub fn hairline() -> Div {
    div()
        .w(px(28.0))
        .h(px(2.0))
        .rounded(theme::r_micro())
        .bg(theme::accent())
}

/// Pemisah tipis di dalam kartu.
pub fn card_rule() -> Div {
    div().h(px(1.0)).w_full().bg(theme::line())
}

/// Switch pill taktis (mockup `.pill-switch`). Aksi dipasang pemanggil.
pub fn switch(id: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex_none()
        .relative()
        .w(px(44.0))
        .h(px(24.0))
        .rounded(theme::r_micro())
        .cursor_pointer()
        .bg(if on {
            theme::accent()
        } else {
            theme::panel_3()
        })
        .border_1()
        .border_color(if on {
            theme::accent()
        } else {
            theme::line_strong()
        })
        .child(
            div()
                .absolute()
                .top(px(2.0))
                .left(if on { px(22.0) } else { px(2.0) })
                .w(px(18.0))
                .h(px(18.0))
                .rounded(theme::r_micro())
                .bg(if on {
                    theme::accent_ink()
                } else {
                    theme::muted()
                }),
        )
}

/// Kotak centang Endfield: siku tajam, terisi aksen saat aktif.
pub fn kotak_centang(aktif: bool) -> Div {
    div()
        .flex_none()
        .w(px(16.0))
        .h(px(16.0))
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(if aktif {
            theme::accent()
        } else {
            theme::line_strong()
        })
        .when(aktif, |el| {
            el.bg(theme::accent())
                .child(crate::assets::icon("check", 12.0, theme::accent_ink()))
        })
}

/// Empty state gaya terminal: judul mono + instruksi.
pub fn empty_state(title: &str, hint: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .py_12()
        .px_4()
        .text_center()
        .child(
            div()
                .text_sm()
                .font_family(theme::font_mono())
                .text_color(theme::accent_text())
                .child(SharedString::from(title.to_string())),
        )
        .child(
            div()
                .text_sm()
                .text_color(theme::muted())
                .child(SharedString::from(hint.to_string())),
        )
}

/// Strip toast melayang (diposisikan pemanggil via `.absolute()`).
pub fn toast(message: &str, color: gpui::Hsla) -> Div {
    div()
        .px_3()
        .py_2()
        .text_xs()
        .font_family(theme::font_mono())
        .bg(theme::panel())
        .border_1()
        .border_color(color)
        .border_l_4()
        .text_color(theme::ink())
        .child(SharedString::from(message.to_string()))
}

/// Tooltip taktis (label mono + hint shortcut opsional di kotak kecil).
///
/// Dipasang lewat `.tooltip(ui::tip("ACAK", Some("S")))` pada elemen ber-`id`.
pub struct Tip {
    label: SharedString,
    kunci: Option<SharedString>,
}

impl Render for Tip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .bg(theme::panel_3())
            .border_1()
            .border_color(theme::line_strong())
            .text_size(theme::ts_label())
            .font_family(theme::font_mono())
            .text_color(theme::ink())
            .child(self.label.clone())
            .when_some(self.kunci.clone(), |el, k| {
                el.child(
                    div()
                        .px_1()
                        .border_1()
                        .border_color(theme::line_strong())
                        .text_color(theme::accent_text())
                        .child(k),
                )
            })
    }
}

/// Builder tooltip untuk `StatefulInteractiveElement::tooltip`.
pub fn tip(
    label: &'static str,
    kunci: Option<&'static str>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |_window, cx| {
        cx.new(|_| Tip {
            label: SharedString::from(label),
            kunci: kunci.map(SharedString::from),
        })
        .into()
    }
}

/// Pemotongan teks berbasis batas karakter Unicode (aman untuk emoji 4-byte UTF-8).
///
/// Dipakai sebagai pengganti `.text_ellipsis()` GPUI 0.2.2 yang memiliki bug
/// mutasi `runs` lintas pass pengukuran Taffy di Windows DirectWrite.
#[allow(dead_code)]
pub fn potong_aman(teks: &str, maks_karakter: usize) -> String {
    if maks_karakter == 0 {
        return String::new();
    }
    let mut iter = teks.char_indices();
    if let Some((batas_byte, _)) = iter.nth(maks_karakter) {
        let mut out = String::with_capacity(batas_byte + 3);
        out.push_str(&teks[..batas_byte]);
        out.push('…');
        out
    } else {
        teks.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn potong_aman_emoji_empat_byte_tidak_panic() {
        assert_eq!(potong_aman("🤓😈", 2), "🤓😈");
        assert_eq!(potong_aman("🤓😈", 1), "🤓…");
        assert_eq!(potong_aman("🤓😈", 0), "");
    }

    #[test]
    fn potong_aman_campuran_teks_dan_emoji() {
        assert_eq!(potong_aman("Mix 🤓😈 Malam", 6), "Mix 🤓😈…");
        assert_eq!(potong_aman("Mix 🤓😈 Malam", 20), "Mix 🤓😈 Malam");
    }

    #[test]
    fn potong_aman_string_panjang() {
        let panjang = "Playlist 🤓😈 ".repeat(20);
        let hasil = potong_aman(&panjang, 15);
        assert!(hasil.ends_with('…'));
        assert_eq!(hasil.chars().count(), 16);
    }
}
