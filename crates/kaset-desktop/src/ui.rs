//! Komponen UI kecil yang dipakai berulang (Clean Modern).
//!
//! Semua builder mengembalikan `Div` / `Stateful<Div>` biasa supaya pemanggil
//! tetap bisa merantai `.on_click`, `.id`, atau `.when` seperti elemen GPUI lain.

use std::rc::Rc;

use gpui::{
    div, prelude::*, px, AnyView, App, Div, FontWeight, KeyDownEvent, MouseButton, SharedString,
    Stateful, Window,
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
    /// `ui::ghost` / `ui::toggle` (`px_3`, `py(6)`, tanpa border).
    pub const GHOST: Ukur = Ukur::Pad {
        x: 12.0,
        y: 6.0,
        border: 0.0,
    };
    /// `ui::primary` dan tombol blok bahaya (`px_4`, `py(6)`, tanpa border).
    pub const PRIMARY: Ukur = Ukur::Pad {
        x: 16.0,
        y: 6.0,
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

/// Akronim teknis yang harus dipertahankan bentuk kapitalnya saat mengubah
/// string ALL-CAPS menjadi *sentence case* di Desktop.
const AKRONIM_TERLINDUNGI: &[&str] = &[
    "EQ", "LUFS", "PNG", "JSON", "LRCLIB", "CSV", "ID", "EN", "OST", "DEV", "C-60", "C-90",
    "C-120", "OTP", "URL", "KST", "SHA-256", "UI", "UX", "QR", "AI", "MP3", "FLAC", "WAV", "AAC",
    "OGG", "OPUS",
];

fn akronim_kanonik(token: &str) -> Option<&'static str> {
    AKRONIM_TERLINDUNGI
        .iter()
        .copied()
        .find(|a| a.eq_ignore_ascii_case(token))
}

/// Ubah label ALL-CAPS (mis. dari `kaset_core::i18n`) menjadi *sentence case*
/// bersih untuk Desktop sambil melindungi akronim teknis (`EQ`, `LUFS`, `PNG`,
/// `JSON`, `LRCLIB`, `CSV`, `ID`, `EN`, `OST`, `DEV`, `C-60`, `OTP`, `URL`,
/// `KST`, `SHA-256`).
///
/// String yang sudah berhuruf campuran (mengandung huruf kecil) dikembalikan
/// apa adanya agar judul lagu/artis/nama pengguna tidak pernah berubah.
#[allow(dead_code)]
pub fn sentence_case(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    let ada_kecil = s.chars().any(char::is_lowercase);
    let ada_besar = s.chars().any(char::is_uppercase);
    if ada_kecil || !ada_besar {
        return s.to_string();
    }

    let mut out = String::with_capacity(s.len());
    let mut awal_kalimat = true;
    let mut chars = s.char_indices().peekable();

    while let Some(&(mulai, ch)) = chars.peek() {
        if ch.is_alphanumeric() {
            let mut akhir = mulai + ch.len_utf8();
            chars.next();
            // Gabungkan tanda hubung internal untuk kode seperti `C-60` / `SHA-256`.
            while let Some(&(idx, c)) = chars.peek() {
                if c.is_alphanumeric() {
                    akhir = idx + c.len_utf8();
                    chars.next();
                } else if c == '-' {
                    let mut look = chars.clone();
                    look.next();
                    if matches!(look.peek(), Some(&(_, next_c)) if next_c.is_alphanumeric()) {
                        akhir = idx + c.len_utf8();
                        chars.next();
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }

            let token = &s[mulai..akhir];
            if let Some(kanonik) = akronim_kanonik(token) {
                out.push_str(kanonik);
            } else if awal_kalimat {
                let mut iter = token.chars();
                if let Some(pertama) = iter.next() {
                    for u in pertama.to_uppercase() {
                        out.push(u);
                    }
                    for sisa in iter {
                        for l in sisa.to_lowercase() {
                            out.push(l);
                        }
                    }
                }
            } else {
                for l in token.chars().flat_map(char::to_lowercase) {
                    out.push(l);
                }
            }
            awal_kalimat = false;
        } else {
            out.push(ch);
            if matches!(ch, '.' | '!' | '?' | '·') {
                awal_kalimat = true;
            }
            chars.next();
        }
    }

    out
}

/// Pilih teks Indonesia atau Inggris mengikuti bahasa aplikasi aktif.
#[inline]
pub fn bi(bahasa: kaset_core::i18n::Bahasa, id: &'static str, en: &'static str) -> &'static str {
    match bahasa {
        kaset_core::i18n::Bahasa::Id => id,
        kaset_core::i18n::Bahasa::En => en,
    }
}

/// Label sekunder bersih.
pub fn label(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(theme::ts_label())
        .font_family(theme::font_body())
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::muted())
        .child(text.into())
}

/// Garis pemisah tipis 1px.
pub fn divider() -> Div {
    div().h(px(1.0)).w_full().bg(theme::line())
}

/// Tombol tonal sekunder dengan teks merah `danger`.
pub fn danger_ghost(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    ghost(id, text).text_color(theme::danger())
}

/// Tombol tonal netral tanpa bingkai kaku.
pub fn ghost(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .px_3()
        .py(px(6.0))
        .rounded(theme::r_md())
        .text_size(theme::ts_meta())
        .font_family(theme::font_body())
        .font_weight(FontWeight::MEDIUM)
        .bg(theme::panel_2())
        .text_color(theme::ink())
        .hover(|s| s.bg(theme::panel_3()))
        .child(text.into())
}

/// Tombol pill kuning (aksi utama).
pub fn primary(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .px_4()
        .py(px(6.0))
        .rounded(theme::r_pill())
        .text_size(theme::ts_meta())
        .font_family(theme::font_body())
        .font_weight(FontWeight::SEMIBOLD)
        .bg(theme::accent())
        .text_color(theme::accent_ink())
        .hover(|s| s.opacity(0.88))
        .child(text.into())
}

/// Tombol toggle tonal (`accent_soft` + `accent_text` saat aktif).
pub fn toggle(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    on: bool,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .px_3()
        .py(px(6.0))
        .rounded(theme::r_md())
        .text_size(theme::ts_meta())
        .font_family(theme::font_body())
        .font_weight(FontWeight::MEDIUM)
        .bg(if on {
            theme::accent_soft()
        } else {
            theme::panel_2()
        })
        .text_color(if on {
            theme::accent_text()
        } else {
            theme::muted()
        })
        .hover(|s| {
            if on {
                s.opacity(0.88)
            } else {
                s.bg(theme::panel_3()).text_color(theme::ink())
            }
        })
        .child(text.into())
}

/// CTA primer berbentuk pill penuh dengan aksen kuning Kaset.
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
        .rounded(theme::r_pill())
        .bg(theme::accent())
        .text_color(theme::accent_ink())
        .text_size(theme::ts_body())
        .font_family(theme::font_display())
        .font_weight(FontWeight::BOLD)
        .hover(|s| s.opacity(0.88))
        .child(text.into())
}

/// Chip pill ringkas: latar `panel_2`, teks redup; aktif memakai aksen penuh.
pub fn pill(id: impl Into<SharedString>, text: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .flex_none()
        .h(px(28.0))
        .px_3()
        .flex()
        .items_center()
        .rounded(theme::r_pill())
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
        .font_family(theme::font_body())
        .font_weight(FontWeight::MEDIUM)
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

/// Badge pill kecil berlatar aksen transparan.
pub fn badge(_id: impl Into<SharedString>, text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px_2p5()
        .h(px(22.0))
        .flex()
        .items_center()
        .rounded(theme::r_pill())
        .bg(theme::accent_soft())
        .text_color(theme::accent_text())
        .text_size(theme::ts_label())
        .font_family(theme::font_body())
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// Kartu permukaan tonal tanpa bingkai dan tanpa corner bracket.
pub fn surface_card() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
}

/// Pemisah tipis di dalam kartu.
pub fn card_rule() -> Div {
    div().h(px(1.0)).w_full().bg(theme::line())
}

/// Switch pill bulat modern. Aksi dipasang pemanggil.
pub fn switch(id: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex_none()
        .relative()
        .w(px(42.0))
        .h(px(24.0))
        .rounded(theme::r_pill())
        .cursor_pointer()
        .bg(if on {
            theme::accent()
        } else {
            theme::panel_3()
        })
        .child(
            div()
                .absolute()
                .top(px(3.0))
                .left(if on { px(21.0) } else { px(3.0) })
                .w(px(18.0))
                .h(px(18.0))
                .rounded(theme::r_pill())
                .bg(if on {
                    theme::accent_ink()
                } else {
                    theme::muted()
                }),
        )
}

/// Kotak centang sudut lembut, terisi aksen saat aktif.
pub fn kotak_centang(aktif: bool) -> Div {
    div()
        .flex_none()
        .w(px(18.0))
        .h(px(18.0))
        .rounded(px(5.0))
        .flex()
        .items_center()
        .justify_center()
        .when(!aktif, |el| {
            el.bg(theme::panel_3())
                .border_1()
                .border_color(theme::line_strong())
        })
        .when(aktif, |el| {
            el.bg(theme::accent())
                .child(crate::assets::icon("check", 12.0, theme::accent_ink()))
        })
}

/// Empty state tenang dengan tipografi Clean Modern.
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
                .text_size(theme::ts_title())
                .font_family(theme::font_display())
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::ink())
                .child(SharedString::from(title.to_string())),
        )
        .child(
            div()
                .text_size(theme::ts_body())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(SharedString::from(hint.to_string())),
        )
}

/// Strip toast melayang (diposisikan pemanggil via `.absolute()`).
pub fn toast(message: &str, color: gpui::Hsla) -> Div {
    div()
        .px_3p5()
        .py_2()
        .rounded(theme::r_md())
        .text_size(theme::ts_meta())
        .font_family(theme::font_body())
        .font_weight(FontWeight::MEDIUM)
        .bg(theme::panel_2())
        .border_l_4()
        .border_color(color)
        .text_color(theme::ink())
        .child(SharedString::from(message.to_string()))
}

/// Tooltip modern (label bersih + chip shortcut opsional).
///
/// Dipasang lewat `.tooltip(ui::tip("Acak", Some("S")))` pada elemen ber-`id`.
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
            .px_2p5()
            .py_1()
            .rounded(theme::r_sm())
            .bg(theme::panel_3())
            .text_size(theme::ts_label())
            .font_family(theme::font_body())
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::ink())
            .child(self.label.clone())
            .when_some(self.kunci.clone(), |el, k| {
                el.child(
                    div()
                        .px_1p5()
                        .py(px(1.0))
                        .rounded(px(4.0))
                        .bg(theme::panel_2())
                        .font_family(theme::font_mono())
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

    #[test]
    fn sentence_case_lindungi_akronim_dan_pertahankan_teks_campuran() {
        assert_eq!(sentence_case("BERANDA"), "Beranda");
        assert_eq!(sentence_case("TERAKHIR DIPUTAR"), "Terakhir diputar");
        assert_eq!(sentence_case("EKSPOR PNG"), "Ekspor PNG");
        assert_eq!(sentence_case("STIKER C-60"), "Stiker C-60");
        assert_eq!(
            sentence_case("NORMALISASI LUFS & EQ"),
            "Normalisasi LUFS & EQ"
        );
        assert_eq!(
            sentence_case("CARI LIRIK DI LRCLIB"),
            "Cari lirik di LRCLIB"
        );
        assert_eq!(
            sentence_case("CADANGKAN KE JSON / CSV"),
            "Cadangkan ke JSON / CSV"
        );
        assert_eq!(sentence_case("TERJEMAH (ID / EN)"), "Terjemah (ID / EN)");
        assert_eq!(sentence_case("GAME OST · MODE DEV"), "Game OST · Mode DEV");
        assert_eq!(sentence_case("KODE OTP"), "Kode OTP");
        // String campuran dibiarkan apa adanya.
        assert_eq!(sentence_case("Putar Semua"), "Putar Semua");
        assert_eq!(sentence_case("Wuthering Waves"), "Wuthering Waves");
        assert_eq!(sentence_case(""), "");
    }
}
