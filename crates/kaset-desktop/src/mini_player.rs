//! Compact Mini-Player (v1.3.0 Batch 3): jendela diperkecil jadi satu dek
//! ringkas berisi cover, judul, transport, favorit, dan progress bar.
//!
//! Masuk: tombol MODE MINI di player bar atau `Ctrl+M`. Keluar: `Esc`,
//! `Ctrl+M`, atau tombol PERLUAS; ukuran jendela sebelumnya dipulihkan.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    div, prelude::*, px, size, Animation, AnimationExt, AnyElement, Bounds, Context, KeyDownEvent,
    MouseButton, MouseDownEvent, Pixels, SharedString, Size, Window,
};

use crate::audio::PlaybackStatus;
use crate::{anim, assets, covers, theme, ui, Root};

/// Ukuran isi jendela mini (px logis).
const LEBAR: f32 = 432.0;
const TINGGI: f32 = 124.0;
/// Tinggi mode lirik ringkas 2 baris: cukup lega untuk kartu lirik + progress bar.
const TINGGI_LIRIK: f32 = 186.0;
/// Tinggi mode lirik diperluas: lebar tetap, jendela memanjang ke bawah.
const TINGGI_DIPERLUAS: f32 = 388.0;
/// Ukuran mode Floating Desktop Lyrics ultra-ringkas (selalu di atas).
const LEBAR_FLOAT: f32 = 540.0;
const TINGGI_FLOAT: f32 = 88.0;
const COVER: f32 = 60.0;
const TINGGI_AREA_LIRIK_DIPERLUAS: f32 = 250.0;
/// Anggaran tinggi satu baris untuk menghitung jumlah baris dari tinggi area.
const ANGGARAN_BARIS_LIRIK: f32 = 34.0;
const TINGGI_BARIS_LIRIK: f32 = 30.0;
const TINGGI_BARIS_AKTIF: f32 = 64.0;

/// Keadaan jendela sebelum masuk mode mini.
pub(crate) struct ModeMini {
    ukuran: Size<Pixels>,
    maximized: bool,
    fullscreen: bool,
    /// Jendela mini "selalu di atas" (Windows).
    di_atas: bool,
    /// Kotak jendela normal dalam piksel layar, untuk memulihkan posisi (Windows).
    kotak: Rc<Cell<Option<Kotak>>>,
    /// `false` = sudah keluar; tugas jendela yang masih tertunda harus batal.
    aktif: Rc<Cell<bool>>,
    /// Posisi progress bar (diisi saat prepaint) untuk klik-seek.
    rel: Rc<Cell<Bounds<Pixels>>>,
}

/// x, y, lebar, tinggi.
type Kotak = [i32; 4];

fn waktu(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// Panggilan Win32 untuk hal yang tidak disediakan GPUI 0.2.2 (restore dari
/// maximize, posisi, selalu-di-atas). Semuanya dipanggil dari task foreground
/// di luar `update`, supaya `WM_SIZE` yang menyusul tidak menabrak GPUI.
#[cfg(target_os = "windows")]
mod jendela {
    use gpui::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, IsZoomed, SetWindowPos, ShowWindow, HWND_NOTOPMOST, HWND_TOPMOST,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_RESTORE,
    };

    pub(super) fn gagang(window: &Window) -> Option<isize> {
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
            _ => None,
        }
    }

    pub(super) fn pulihkan_dari_maximize(hwnd: isize) {
        let h = hwnd as HWND;
        unsafe {
            if IsZoomed(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
        }
    }

    pub(super) fn kotak(hwnd: isize) -> Option<super::Kotak> {
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let ok = unsafe { GetWindowRect(hwnd as HWND, &mut r) };
        (ok != 0).then_some([r.left, r.top, r.right - r.left, r.bottom - r.top])
    }

    pub(super) fn pasang_kotak(hwnd: isize, k: super::Kotak) {
        unsafe {
            SetWindowPos(
                hwnd as HWND,
                std::ptr::null_mut(),
                k[0],
                k[1],
                k[2],
                k[3],
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    pub(super) fn selalu_di_atas(hwnd: isize, aktif: bool) {
        let posisi = if aktif { HWND_TOPMOST } else { HWND_NOTOPMOST };
        unsafe {
            SetWindowPos(
                hwnd as HWND,
                posisi,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod jendela {
    use gpui::Window;

    pub(super) fn gagang(_window: &Window) -> Option<isize> {
        None
    }
    pub(super) fn pulihkan_dari_maximize(_hwnd: isize) {}
    pub(super) fn kotak(_hwnd: isize) -> Option<super::Kotak> {
        None
    }
    pub(super) fn pasang_kotak(_hwnd: isize, _k: super::Kotak) {}
    pub(super) fn selalu_di_atas(_hwnd: isize, _aktif: bool) {}
}

/// Jeda agar operasi jendela GPUI yang tertunda (fullscreen/resize) selesai.
const JEDA_JENDELA: Duration = Duration::from_millis(80);

impl Root {
    fn ukuran_mini(&self) -> Size<Pixels> {
        if self.mini_float_lyrics {
            size(px(LEBAR_FLOAT), px(TINGGI_FLOAT))
        } else {
            size(px(LEBAR), px(self.tinggi_mini()))
        }
    }

    fn tinggi_mini(&self) -> f32 {
        if !self.mini_lyrics {
            TINGGI
        } else if self.mini_expanded {
            TINGGI_DIPERLUAS
        } else {
            TINGGI_LIRIK
        }
    }

    /// Langsung masuk mode Floating Desktop Lyrics (strip lirik ringkas selalu di atas).
    pub(crate) fn masuk_floating_lyrics(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lyrics_fullscreen = false;
        self.mini_float_lyrics = true;
        self.mini_lyrics = true;
        let _ = kaset_core::db::set_setting(&self.state.db, "mini.float_lyrics", "1");
        let _ = kaset_core::db::set_setting(&self.state.db, "mini.lyrics", "1");
        if matches!(self.lyrics_state, crate::lyrics::LyricsState::Idle) {
            if let Some(track) = self.selected_track.clone() {
                self.muat_lirik_lokal(&track, cx);
            }
        }
        if self.mini.is_some() {
            window.resize(self.ukuran_mini());
            cx.notify();
        } else {
            self.masuk_mini(window, cx);
        }
    }

    /// Beralih antara Dek Mini biasa dan Strip Floating Desktop Lyrics.
    fn toggle_mini_float_lyrics(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mini.is_none() {
            return;
        }
        self.mini_float_lyrics = !self.mini_float_lyrics;
        if self.mini_float_lyrics {
            self.mini_lyrics = true;
            let _ = kaset_core::db::set_setting(&self.state.db, "mini.lyrics", "1");
            if matches!(self.lyrics_state, crate::lyrics::LyricsState::Idle) {
                if let Some(track) = self.selected_track.clone() {
                    self.muat_lirik_lokal(&track, cx);
                }
            }
        }
        let _ = kaset_core::db::set_setting(
            &self.state.db,
            "mini.float_lyrics",
            if self.mini_float_lyrics { "1" } else { "0" },
        );
        window.resize(self.ukuran_mini());
        cx.notify();
    }

    pub(crate) fn masuk_mini(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mini.is_some() {
            return;
        }
        self.lepas_mouse(cx);
        self.profile_menu = false;
        self.create_menu = false;
        self.sort_menu_open = false;
        self.sleep_menu_open = false;

        let fullscreen = window.is_fullscreen();
        let maximized = window.is_maximized();
        // `window_bounds` memberi ukuran *normal* walau sedang maximize/fullscreen.
        let ukuran = window.window_bounds().get_bounds().size;
        let kotak: Rc<Cell<Option<Kotak>>> = Rc::default();
        let aktif = Rc::new(Cell::new(true));
        self.mini = Some(ModeMini {
            ukuran,
            maximized,
            fullscreen,
            di_atas: true,
            kotak: Rc::clone(&kotak),
            aktif: Rc::clone(&aktif),
            rel: Rc::default(),
        });
        if self.mini_lyrics && matches!(self.lyrics_state, crate::lyrics::LyricsState::Idle) {
            if let Some(track) = self.selected_track.clone() {
                self.muat_lirik_lokal(&track, cx);
            }
        }
        if fullscreen {
            window.toggle_fullscreen();
        }
        let hwnd = jendela::gagang(window);
        let ukuran_awal = self.ukuran_mini();
        cx.spawn_in(window, async move |_, cx| {
            if fullscreen || maximized {
                cx.background_executor().timer(JEDA_JENDELA).await;
            }
            if !aktif.get() {
                return;
            }
            if let Some(h) = hwnd {
                jendela::pulihkan_dari_maximize(h);
                kotak.set(jendela::kotak(h));
            }
            let _ = cx.update(|window, _| window.resize(ukuran_awal));
            if let Some(h) = hwnd {
                jendela::selalu_di_atas(h, true);
            }
        })
        .detach();
        self.root_focus.focus(window);
        cx.notify();
    }

    pub(crate) fn keluar_mini(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mini) = self.mini.take() else {
            return;
        };
        mini.aktif.set(false);
        let hwnd = jendela::gagang(window);
        let (ukuran, maximized, fullscreen) = (mini.ukuran, mini.maximized, mini.fullscreen);
        let kotak = mini.kotak.get();
        cx.spawn_in(window, async move |this, cx| {
            // Sudah masuk mode mini lagi: biarkan jendelanya.
            let batal = |this: &gpui::WeakEntity<Root>, cx: &mut gpui::AsyncWindowContext| {
                this.read_with(cx, |root, _| root.mini.is_some())
                    .unwrap_or(true)
            };
            if batal(&this, cx) {
                return;
            }
            let mut dipulihkan = false;
            if let Some(h) = hwnd {
                jendela::selalu_di_atas(h, false);
                jendela::pulihkan_dari_maximize(h);
                if let Some(k) = kotak {
                    jendela::pasang_kotak(h, k);
                    dipulihkan = true;
                }
            }
            if !dipulihkan {
                let _ = cx.update(|window, _| window.resize(ukuran));
            }
            if !(maximized || fullscreen) {
                return;
            }
            // Maximize/fullscreen sesudah ukuran normal terpasang, supaya ukuran
            // normal jendela tidak tertinggal di ukuran mini.
            cx.background_executor().timer(JEDA_JENDELA).await;
            if batal(&this, cx) {
                return;
            }
            let _ = cx.update(|window, _| {
                if fullscreen {
                    if !window.is_fullscreen() {
                        window.toggle_fullscreen();
                    }
                } else if !window.is_maximized() {
                    window.zoom_window();
                }
            });
        })
        .detach();
        self.root_focus.focus(window);
        cx.notify();
    }

    fn toggle_pin_mini(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mini) = self.mini.as_mut() else {
            return;
        };
        mini.di_atas = !mini.di_atas;
        let di_atas = mini.di_atas;
        if let Some(h) = jendela::gagang(window) {
            cx.spawn(async move |_, _| jendela::selalu_di_atas(h, di_atas))
                .detach();
        }
        cx.notify();
    }

    /// Nyalakan/matikan strip lirik mini; pilihan disimpan permanen.
    fn toggle_mini_lyrics(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mini.is_none() {
            return;
        }
        self.mini_lyrics = !self.mini_lyrics;
        let _ = kaset_core::db::set_setting(
            &self.state.db,
            "mini.lyrics",
            if self.mini_lyrics { "1" } else { "0" },
        );
        let tinggi = self.tinggi_mini();
        window.resize(size(px(LEBAR), px(tinggi)));
        if self.mini_lyrics && matches!(self.lyrics_state, crate::lyrics::LyricsState::Idle) {
            if let Some(track) = self.selected_track.clone() {
                self.muat_lirik_lokal(&track, cx);
            }
        }
        cx.notify();
    }

    /// Ringkas <-> diperluas. Lebar dan posisi jendela tidak berubah; mode disimpan.
    fn toggle_mini_expanded(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mini.is_none() || !self.mini_lyrics {
            return;
        }
        self.mini_expanded = !self.mini_expanded;
        let _ = kaset_core::db::set_setting(
            &self.state.db,
            "mini.expanded",
            if self.mini_expanded { "1" } else { "0" },
        );
        let tinggi = self.tinggi_mini();
        window.resize(size(px(LEBAR), px(tinggi)));
        cx.notify();
    }

    /// Shortcut saat mode mini aktif (subset shortcut global).
    pub(crate) fn tombol_mini(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ks = &ev.keystroke;
        let m = &ks.modifiers;
        if ks.key == "escape" || (m.control && ks.key == "m") {
            self.keluar_mini(window, cx);
            return;
        }
        if m.shift && ks.key == "left" {
            self.tekan_prev(cx);
            return;
        }
        if m.shift && ks.key == "right" {
            self.tekan_next(cx);
            return;
        }
        if m.control || m.alt || m.platform {
            return;
        }
        match ks.key.as_str() {
            // Ditahan (key repeat) tidak boleh men-toggle berulang.
            "space" if !ev.is_held => self.tekan_putar(cx),
            "left" => self.seek_delta(-5000, cx),
            "right" => self.seek_delta(5000, cx),
            "up" => self.nudge_volume(0.05, cx),
            "down" => self.nudge_volume(-0.05, cx),
            "m" => self.toggle_mute(cx),
            _ => {}
        }
    }
}

/// Tombol ikon Clean Modern yang ikut urutan `Tab` (Play/Pause bulat).
#[allow(clippy::too_many_arguments)]
fn tombol(
    id: &'static str,
    ikon: &'static str,
    warna: gpui::Hsla,
    utama: bool,
    root: &Root,
    cx: &mut Context<Root>,
    aksi: fn(&mut Root, &mut Window, &mut Context<Root>),
) -> gpui::Stateful<gpui::Div> {
    let el = div()
        .id(id)
        .flex_none()
        .w(px(if utama { 30.0 } else { 26.0 }))
        .h(px(if utama { 30.0 } else { 26.0 }))
        .flex()
        .items_center()
        .justify_center()
        .rounded(if utama {
            theme::r_pill()
        } else {
            theme::r_sm()
        })
        .cursor_pointer()
        .when(utama, |el| el.bg(theme::accent()).hover(|s| s.opacity(0.9)))
        .when(!utama, |el| el.hover(|s| s.bg(theme::panel_2())))
        .child(assets::icon(ikon, if utama { 14.0 } else { 15.0 }, warna));
    ui::tombol_kb(el, root, ui::Lapisan::Dasar, ui::Ukur::Tetap, cx, aksi)
}

/// Teks satu baris mengikuti AKSARA/LATIN global (tanpa terjemahan).
fn teks_baris_ke(
    root: &Root,
    parsed: &kaset_core::lyrics::lrc::ParsedLyrics,
    idx: usize,
) -> kaset_core::lyrics::lrc::BarisTampil {
    use kaset_core::lyrics::lrc::susun_baris;
    let line = &parsed.lines[idx];
    let roman: Option<String> = if root.lyrics_roman {
        root.lyrics_roman_lines
            .get(idx)
            .cloned()
            .flatten()
            .or_else(|| line.romanized.clone())
    } else {
        None
    };
    susun_baris(
        &line.text,
        roman.as_deref(),
        root.lyrics_aksara,
        root.lyrics_roman,
    )
}

fn waktu_lirik(ms: i64) -> String {
    let s = (ms.max(0) / 1000) as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

fn placeholder_lirik(teks: &str) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(0.0))
        .overflow_hidden()
        .whitespace_nowrap()
        .line_clamp(1)
        .text_size(theme::ts_body())
        .line_height(px(15.0))
        .font_family(theme::font_body())
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(theme::muted())
        .child(SharedString::from(teks.to_string()))
}

/// Strip lirik dua baris untuk mini-player: baris aktif + baris berikutnya.
///
/// Hanya mengikuti pengaturan global AKSARA dan LATIN. TERJEMAH diabaikan total:
/// jalur mini tidak membaca atau memuat terjemahan. Teks diambil dari state lirik
/// yang sudah dimuat; tidak memicu request.
fn render_lirik(root: &Root) -> gpui::Div {
    use kaset_core::i18n::Kunci;
    use kaset_core::lyrics::lrc::ParsedLyrics;

    let dasar = div()
        .flex_none()
        .w_full()
        .h(px(54.0))
        .min_w(px(0.0))
        .px_3()
        .py_2()
        .rounded(theme::r_md())
        .bg(theme::panel_2())
        .border_l(px(3.0))
        .border_color(theme::accent())
        .overflow_hidden()
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(2.0));

    let parsed: &ParsedLyrics = match &root.lyrics_state {
        crate::lyrics::LyricsState::Ready(p) => p,
        crate::lyrics::LyricsState::Loading => {
            return dasar.child(placeholder_lirik(root.t(Kunci::Memuat)))
        }
        _ => return dasar.child(placeholder_lirik(root.t(Kunci::LirikMiniKosong))),
    };

    let compact = parsed.compact_lines(root.audio_snap.position_ms as i64, root.lyrics_offset);
    if compact.active.is_none() && compact.next.is_none() {
        return dasar.child(placeholder_lirik(root.t(Kunci::LirikMiniKosong)));
    }

    let (teks_aktif, roman_aktif, ada_aktif) = match compact.active {
        Some(idx) => {
            let baris = teks_baris_ke(root, parsed, idx);
            (baris.utama, baris.latin, true)
        }
        None => ("♪".to_string(), None, false),
    };

    let baris_aktif = div()
        .w_full()
        .min_w(px(0.0))
        .overflow_hidden()
        .whitespace_nowrap()
        .line_clamp(1)
        .text_size(px(13.5))
        .line_height(px(18.0))
        .font_family(theme::font_display())
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(if ada_aktif {
            theme::ink()
        } else {
            theme::muted()
        })
        .child(SharedString::from(teks_aktif));

    // Baris kedua: bacaan latin (jika mode Latin aktif) atau baris lirik
    // berikutnya agar tidak pernah bertabrakan horizontal dengan baris utama.
    let (teks_kedua, adalah_latin) = if let Some(roman) = roman_aktif {
        (Some(roman), true)
    } else {
        (
            compact
                .next
                .map(|idx| teks_baris_ke(root, parsed, idx).utama),
            false,
        )
    };

    let mut strip = dasar.child(baris_aktif);
    if let Some(teks) = teks_kedua {
        strip = strip.child(
            div()
                .w_full()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .line_clamp(1)
                .text_size(if adalah_latin { px(11.5) } else { px(12.0) })
                .line_height(px(15.0))
                .font_family(theme::font_body())
                .text_color(if adalah_latin {
                    theme::accent_text().opacity(0.85)
                } else {
                    theme::muted()
                })
                .child(SharedString::from(teks)),
        );
    }
    strip
}

/// Opasitas baris yang sudah lewat (dekat -> jauh): 60/42/28%.
fn opasitas_lewat(jarak: usize) -> f32 {
    match jarak {
        1 => 0.60,
        2 => 0.42,
        _ => 0.28,
    }
}

/// Opasitas baris yang belum dinyanyikan (dekat -> jauh): 40/24/13%.
fn opasitas_belum(jarak: usize) -> f32 {
    match jarak {
        1 => 0.40,
        2 => 0.24,
        _ => 0.13,
    }
}

fn baris_normal(teks: &str, opasitas: f32) -> gpui::Div {
    div()
        .flex_none()
        .w_full()
        .h(px(TINGGI_BARIS_LIRIK))
        .min_w(px(0.0))
        .px(px(14.0))
        .flex()
        .items_center()
        .overflow_hidden()
        .opacity(opasitas)
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .line_clamp(1)
                .text_size(px(15.0))
                .line_height(px(20.0))
                .font_family(theme::font_body())
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme::ink())
                .child(SharedString::from(teks.to_string())),
        )
}

/// Baris aktif mode diperluas: pita aksen selebar area lirik, bilah kiri 3px,
/// teks putih penuh lebih besar, latin di bawah lebih terang, waktu di kanan.
fn baris_aktif_diperluas(
    baris: &kaset_core::lyrics::lrc::BarisTampil,
    waktu: String,
) -> AnyElement {
    let mut isi = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .justify_center()
        .overflow_hidden()
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .line_clamp(1)
                .text_size(px(18.0))
                .line_height(px(23.0))
                .font_family(theme::font_display())
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(theme::ink())
                .child(SharedString::from(baris.utama.clone())),
        );
    if let Some(latin) = &baris.latin {
        isi = isi.child(
            div()
                .w_full()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .line_clamp(1)
                .text_size(px(13.0))
                .line_height(px(17.0))
                .font_family(theme::font_body())
                .text_color(theme::ink().opacity(0.82))
                .child(SharedString::from(latin.clone())),
        );
    }

    let row = div()
        .flex_none()
        .w_full()
        .h(px(TINGGI_BARIS_AKTIF))
        .min_w(px(0.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .pl(px(11.0))
        .pr(px(14.0))
        .border_l(px(3.0))
        .border_color(theme::accent_text())
        .bg(theme::accent().opacity(0.14))
        .child(isi)
        .child(
            div()
                .flex_none()
                .text_size(theme::ts_label())
                .line_height(px(14.0))
                .font_family(theme::font_mono())
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme::accent_text())
                .child(SharedString::from(waktu)),
        );

    row.into_any_element()
}

/// Mode lirik mini diperluas: sampai 7 baris, baris aktif di tengah, tepi memudar.
fn render_lirik_diperluas(root: &Root, window: &Window) -> gpui::Div {
    use kaset_core::i18n::Kunci;
    use kaset_core::lyrics::lrc::{jumlah_baris_lirik, ParsedLyrics};

    let area = div()
        .relative()
        .flex_none()
        .w_full()
        .h(px(TINGGI_AREA_LIRIK_DIPERLUAS))
        .min_w(px(0.0))
        .overflow_hidden();

    let parsed: &ParsedLyrics = match &root.lyrics_state {
        crate::lyrics::LyricsState::Ready(p) => p,
        crate::lyrics::LyricsState::Loading => {
            return area.child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(placeholder_lirik(root.t(Kunci::Memuat))),
            )
        }
        _ => {
            return area.child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(placeholder_lirik(root.t(Kunci::LirikMiniKosong))),
            )
        }
    };

    if parsed.lines.is_empty() || parsed.lines.iter().all(|l| l.text.trim().is_empty()) {
        return area.child(
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(placeholder_lirik(root.t(Kunci::LirikMiniKosong))),
        );
    }

    let tersedia = f32::from(window.viewport_size().height) - 90.0;
    let jumlah = jumlah_baris_lirik(tersedia.max(0.0), ANGGARAN_BARIS_LIRIK);

    let mut kolom = div()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(1.0))
        .overflow_hidden();

    if !parsed.is_synced {
        // Lirik tanpa timestamp: daftar statis tanpa sorotan (tanpa gulir palsu).
        for line in parsed.lines.iter().take(jumlah) {
            kolom = kolom.child(baris_normal(&line.text, 0.60));
        }
    } else {
        let jendela = parsed.jendela_lirik(
            root.audio_snap.position_ms as i64,
            root.lyrics_offset,
            jumlah,
        );
        for slot in &jendela.slot {
            match slot {
                Some(idx) if jendela.aktif == Some(*idx) => {
                    let baris = teks_baris_ke(root, parsed, *idx);
                    let waktu = waktu_lirik(parsed.lines[*idx].time_ms);
                    kolom = kolom.child(baris_aktif_diperluas(&baris, waktu));
                }
                Some(idx) => {
                    let baris = teks_baris_ke(root, parsed, *idx);
                    let opasitas = match jendela.aktif {
                        Some(a) if *idx < a => opasitas_lewat(a - *idx),
                        Some(a) => opasitas_belum(idx.saturating_sub(a)),
                        None => opasitas_belum(idx + 1),
                    };
                    kolom = kolom.child(baris_normal(&baris.utama, opasitas));
                }
                None => {
                    kolom = kolom.child(div().flex_none().h(px(TINGGI_BARIS_LIRIK)));
                }
            }
        }
    }

    // Geser halus hanya saat indeks aktif berubah (bukan render tiap frame).
    let kunci_aktif = match &root.lyrics_state {
        crate::lyrics::LyricsState::Ready(_) => {
            if parsed.is_synced {
                parsed
                    .active_index(root.audio_snap.position_ms as i64, root.lyrics_offset)
                    .map_or(-1, |i| i as i64)
            } else {
                -2
            }
        }
        _ => -3,
    };
    let isi = if root.animations_enabled {
        kolom
            .with_animation(
                SharedString::from(format!("mini-lirik-jendela-{kunci_aktif}")),
                Animation::new(Duration::from_millis(anim::TRANSITION_MS))
                    .with_easing(anim::ease_out_cubic),
                |el, t| el.mt(px(8.0 * (1.0 - t))),
            )
            .into_any_element()
    } else {
        kolom.into_any_element()
    };

    let panel = theme::panel();
    let fade_atas =
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(24.0))
            .bg(gpui::linear_gradient(
                180.0,
                gpui::linear_color_stop(panel, 0.0),
                gpui::linear_color_stop(panel.opacity(0.0), 1.0),
            ));
    let fade_bawah = div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .h(px(24.0))
        .bg(gpui::linear_gradient(
            180.0,
            gpui::linear_color_stop(panel.opacity(0.0), 0.0),
            gpui::linear_color_stop(panel, 1.0),
        ));

    area.child(isi).child(fade_atas).child(fade_bawah)
}

/// Mode Floating Desktop Lyrics ultra-ringkas (selalu di atas):
/// indikator VU audio-reaktif + lirik aktif besar + baris berikut/latin + kontrol mikro.
fn render_floating_lyrics(root: &Root, mini: &ModeMini, cx: &mut Context<Root>) -> AnyElement {
    use kaset_core::i18n::Kunci;
    use kaset_core::lyrics::lrc::ParsedLyrics;

    let memutar = matches!(root.audio_snap.status, PlaybackStatus::Playing);
    let lagu = root.selected_track.as_ref();
    let total = lagu.and_then(|t| t.duration_ms).unwrap_or(0);
    let posisi = match total {
        0 => root.audio_snap.position_ms,
        t => root.audio_snap.position_ms.min(t),
    };
    let frac = if total > 0 {
        (posisi as f32 / total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let meta_lagu = lagu.map_or_else(
        || root.bi("Kaset · Standby", "Kaset · Standby").to_string(),
        |t| format!("{} — {}", t.title, t.artist),
    );

    let (baris_1, baris_2, ada_aktif) = match &root.lyrics_state {
        crate::lyrics::LyricsState::Ready(parsed) => {
            let p: &ParsedLyrics = parsed;
            let compact = p.compact_lines(root.audio_snap.position_ms as i64, root.lyrics_offset);
            match compact.active {
                Some(idx) => {
                    let b = teks_baris_ke(root, p, idx);
                    let kedua = b
                        .latin
                        .or_else(|| compact.next.map(|ni| teks_baris_ke(root, p, ni).utama));
                    (b.utama, kedua, true)
                }
                None => {
                    let berikut = compact.next.map(|ni| teks_baris_ke(root, p, ni).utama);
                    (
                        berikut.unwrap_or_else(|| meta_lagu.clone()),
                        Some(meta_lagu.clone()),
                        false,
                    )
                }
            }
        }
        crate::lyrics::LyricsState::Loading => (
            root.t(Kunci::Memuat).to_string(),
            Some(meta_lagu.clone()),
            false,
        ),
        _ => (
            meta_lagu.clone(),
            Some(root.t(Kunci::LirikMiniKosong).to_string()),
            false,
        ),
    };

    // 3 bilah VU mikro audio-reaktif di tepi kiri.
    let vu = root.vu_levels;
    let avg = (vu.left + vu.right) * 0.5;
    let h1 = 6.0 + vu.left * 34.0;
    let h2 = 8.0 + avg.max(vu.peak_l.max(vu.peak_r) * 0.75) * 38.0;
    let h3 = 6.0 + vu.right * 34.0;
    let vu_bars = div()
        .flex_none()
        .h(px(46.0))
        .w(px(16.0))
        .flex()
        .flex_row()
        .items_end()
        .justify_center()
        .gap(px(2.0))
        .child(
            div()
                .w(px(3.5))
                .h(px(h1))
                .rounded_full()
                .bg(theme::accent().opacity(if vu.left > 0.03 { 0.9 } else { 0.3 })),
        )
        .child(
            div()
                .w(px(3.5))
                .h(px(h2))
                .rounded_full()
                .bg(theme::accent().opacity(if avg > 0.03 { 1.0 } else { 0.35 })),
        )
        .child(
            div()
                .w(px(3.5))
                .h(px(h3))
                .rounded_full()
                .bg(theme::accent().opacity(if vu.right > 0.03 { 0.9 } else { 0.3 })),
        );

    let teks = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(2.0))
        .overflow_hidden()
        .child(
            div()
                .w_full()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .line_clamp(1)
                .text_size(px(16.5))
                .line_height(px(22.0))
                .font_family(theme::font_display())
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(if ada_aktif {
                    theme::ink()
                } else {
                    theme::ink().opacity(0.82)
                })
                .child(SharedString::from(baris_1)),
        )
        .when_some(baris_2, |el, sub| {
            el.child(
                div()
                    .w_full()
                    .min_w(px(0.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .line_clamp(1)
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child(SharedString::from(sub)),
            )
        });

    let kontrol = div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(3.0))
        .child(tombol(
            "float-play",
            if memutar { "pause" } else { "play" },
            theme::accent_ink(),
            true,
            root,
            cx,
            |this, _w, cx| this.tekan_putar(cx),
        ))
        .child(tombol(
            "float-next",
            "next",
            theme::ink(),
            false,
            root,
            cx,
            |this, _w, cx| this.tekan_next(cx),
        ))
        .when(cfg!(target_os = "windows"), |el| {
            el.child(
                tombol(
                    "float-pin",
                    "pin",
                    if mini.di_atas {
                        theme::accent_text()
                    } else {
                        theme::muted()
                    },
                    false,
                    root,
                    cx,
                    |this, window, cx| this.toggle_pin_mini(window, cx),
                )
                .tooltip(ui::tip(root.bi("Selalu di atas", "Always on top"), None)),
            )
        })
        .child(
            tombol(
                "float-deck",
                "mini",
                theme::accent_text(),
                false,
                root,
                cx,
                |this, window, cx| this.toggle_mini_float_lyrics(window, cx),
            )
            .tooltip(ui::tip(
                root.bi("Kembali ke Dek Mini", "Back to Mini Deck"),
                None,
            )),
        )
        .child(
            tombol(
                "float-expand",
                "expand",
                theme::muted(),
                false,
                root,
                cx,
                |this, window, cx| this.keluar_mini(window, cx),
            )
            .tooltip(ui::tip(root.t(kaset_core::i18n::Kunci::MiniKeluar), None)),
        );

    let slot = Rc::clone(&mini.rel);
    let slot_klik = Rc::clone(&mini.rel);
    let rel_bawah = div()
        .flex_none()
        .w_full()
        .h(px(6.0))
        .flex()
        .items_end()
        .cursor_pointer()
        .on_children_prepainted(move |b, _w, _cx| {
            if let Some(r) = b.first() {
                slot.set(*r);
            }
        })
        .id("float-seek")
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                let f = crate::player_bar::frac_di(slot_klik.get(), ev.position);
                this.seek_fraction(f, cx);
            }),
        )
        .child(
            div()
                .w_full()
                .h(px(3.0))
                .bg(theme::seg_empty())
                .child(div().h_full().w(gpui::relative(frac)).bg(theme::seg_fill())),
        );

    div()
        .flex_1()
        .w_full()
        .flex()
        .flex_col()
        .justify_between()
        .bg(theme::panel())
        .child(
            div()
                .flex_1()
                .w_full()
                .px_3p5()
                .pt_2p5()
                .pb_1()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(vu_bars)
                .child(teks)
                .child(kontrol),
        )
        .child(rel_bawah)
        .into_any_element()
}

pub(crate) fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> AnyElement {
    let Some(mini) = root.mini.as_ref() else {
        return div().into_any_element();
    };
    if root.mini_float_lyrics {
        return render_floating_lyrics(root, mini, cx);
    }
    let lirik_on = root.mini_lyrics;
    let ukuran_sampul = COVER;
    let memutar = matches!(root.audio_snap.status, PlaybackStatus::Playing);
    let lagu = root.selected_track.as_ref();
    let total = lagu.and_then(|t| t.duration_ms).unwrap_or(0);
    let posisi = match total {
        0 => root.audio_snap.position_ms,
        t => root.audio_snap.position_ms.min(t),
    };
    let frac = if total > 0 {
        (posisi as f32 / total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let judul = lagu.map_or_else(
        || root.bi("Belum ada lagu", "No track playing").to_string(),
        |t| t.title.clone(),
    );
    let artis = match &root.audio_snap.status {
        PlaybackStatus::Error(_) => root.bi("Gagal memutar", "Playback failed").to_string(),
        _ if root.resolving_track_id.is_some() => root.bi("Memuat…", "Loading…").to_string(),
        _ => lagu.map_or_else(
            || {
                root.bi("Pilih lagu untuk mulai", "Pick a track to start")
                    .to_string()
            },
            |t| t.artist.clone(),
        ),
    };
    let favorit = lagu.is_some_and(|t| root.fav_ids.contains(&t.video_id));

    let sampul = div()
        .flex_none()
        .w(px(ukuran_sampul))
        .h(px(ukuran_sampul))
        .rounded(theme::r_md())
        .border_1()
        .border_color(theme::line())
        .overflow_hidden()
        .map(|el| match lagu {
            Some(t) => el.child(covers::art(
                ukuran_sampul,
                &t.video_id,
                &t.title,
                &root.covers,
            )),
            None => el.bg(theme::panel_2()),
        });

    let nama_artis = ui::tombol_kb(
        div()
            .id("mini-artis")
            .cursor_pointer()
            .min_w(px(0.0))
            .flex_shrink_0()
            .text_size(theme::ts_label())
            .line_height(px(14.0))
            .font_family(theme::font_body())
            .text_color(theme::muted())
            .whitespace_nowrap()
            .line_clamp(1)
            .overflow_hidden()
            .hover(|s| s.text_color(theme::accent_text()))
            .child(SharedString::from(artis)),
        root,
        ui::Lapisan::Dasar,
        ui::Ukur::Pad {
            x: 0.0,
            y: 0.0,
            border: 0.0,
        },
        cx,
        |this, window, cx| {
            if let Some(t) = this.selected_track.clone() {
                this.keluar_mini(window, cx);
                this.buka_artis(&t.artist, cx);
            }
        },
    );

    let kontrol = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(tombol(
            "mini-prev",
            "prev",
            theme::ink(),
            false,
            root,
            cx,
            |this, _w, cx| this.tekan_prev(cx),
        ))
        .child(tombol(
            "mini-play",
            if memutar { "pause" } else { "play" },
            theme::accent_ink(),
            true,
            root,
            cx,
            |this, _w, cx| this.tekan_putar(cx),
        ))
        .child(tombol(
            "mini-next",
            "next",
            theme::ink(),
            false,
            root,
            cx,
            |this, _w, cx| this.tekan_next(cx),
        ))
        .child(tombol(
            "mini-fav",
            if favorit { "heart-filled" } else { "heart" },
            if favorit {
                theme::heart()
            } else {
                theme::muted()
            },
            false,
            root,
            cx,
            |this, _w, cx| {
                if let Some(t) = this.selected_track.clone() {
                    this.toggle_favorite(&t, cx);
                }
            },
        ))
        .child(
            tombol(
                "mini-lyrics",
                "lyrics",
                if root.mini_lyrics {
                    theme::accent_text()
                } else {
                    theme::muted()
                },
                false,
                root,
                cx,
                |this, window, cx| this.toggle_mini_lyrics(window, cx),
            )
            .tooltip(ui::tip(
                root.t(if root.mini_lyrics {
                    kaset_core::i18n::Kunci::LirikMiniSembunyi
                } else {
                    kaset_core::i18n::Kunci::LirikMiniTampil
                }),
                None,
            )),
        )
        .child(div().flex_1())
        .when(lirik_on, |el| {
            el.child(
                tombol(
                    "mini-lirik-ukuran",
                    if root.mini_expanded {
                        "chevron-up"
                    } else {
                        "chevron-down"
                    },
                    if root.mini_expanded {
                        theme::accent_text()
                    } else {
                        theme::muted()
                    },
                    false,
                    root,
                    cx,
                    |this, window, cx| this.toggle_mini_expanded(window, cx),
                )
                .tooltip(ui::tip(
                    root.t(if root.mini_expanded {
                        kaset_core::i18n::Kunci::LirikMiniCiutkan
                    } else {
                        kaset_core::i18n::Kunci::LirikMiniPerluas
                    }),
                    None,
                )),
            )
        })
        .child(
            tombol(
                "mini-float-mode",
                "mini",
                theme::muted(),
                false,
                root,
                cx,
                |this, window, cx| this.toggle_mini_float_lyrics(window, cx),
            )
            .tooltip(ui::tip(
                root.bi(
                    "Strip Lirik Mengambang (ultra-ringkas)",
                    "Floating Lyrics Strip (ultra-compact)",
                ),
                None,
            )),
        )
        .when(cfg!(target_os = "windows"), |el| {
            el.child(tombol(
                "mini-pin",
                "pin",
                if mini.di_atas {
                    theme::accent_text()
                } else {
                    theme::muted()
                },
                false,
                root,
                cx,
                |this, window, cx| this.toggle_pin_mini(window, cx),
            ))
        })
        .child(
            tombol(
                "mini-expand",
                "expand",
                theme::muted(),
                false,
                root,
                cx,
                |this, window, cx| this.keluar_mini(window, cx),
            )
            .tooltip(ui::tip(root.t(kaset_core::i18n::Kunci::MiniKeluar), None)),
        );

    let info = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap_1p5()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .w_full()
                .min_w(px(0.0))
                .overflow_hidden()
                .child(
                    div()
                        .flex_none()
                        .w_full()
                        .text_size(px(14.0))
                        // Tinggi baris eksplisit: tanpa ini glyph CJK/emoji terpotong.
                        .line_height(px(19.0))
                        .font_family(theme::font_display())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .line_clamp(1)
                        .child(SharedString::from(judul)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_none()
                        .w_full()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .child(nama_artis),
                ),
        )
        .child(kontrol);

    let teks_waktu = |teks: String| {
        div()
            .flex_none()
            .text_size(theme::ts_label())
            .font_family(theme::font_mono())
            .text_color(theme::muted())
            .child(SharedString::from(teks))
    };
    let slot = Rc::clone(&mini.rel);
    let slot_klik = Rc::clone(&mini.rel);
    let progres = div()
        .flex_1()
        .h(px(14.0))
        .flex()
        .items_center()
        .cursor_pointer()
        .on_children_prepainted(move |b, _w, _cx| {
            if let Some(r) = b.first() {
                slot.set(*r);
            }
        })
        .id("mini-seek")
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                let f = crate::player_bar::frac_di(slot_klik.get(), ev.position);
                this.seek_fraction(f, cx);
            }),
        )
        .child(
            div()
                .w_full()
                .h(px(4.0))
                .rounded_full()
                .overflow_hidden()
                .bg(theme::seg_empty())
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(frac))
                        .rounded_full()
                        .bg(theme::seg_fill()),
                ),
        );

    let baris_atas = div()
        .flex()
        .flex_row()
        .gap_3()
        .items_center()
        .child(sampul)
        .child(info);
    let baris_waktu = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(teks_waktu(waktu(posisi)))
        .child(progres)
        .child(teks_waktu(if total > 0 {
            waktu(total)
        } else {
            "--:--".into()
        }));

    let mut dek = div()
        .flex_1()
        .flex()
        .flex_col()
        .justify_between()
        .py_3()
        .gap_2p5()
        .bg(theme::panel())
        .child(div().px_3p5().child(baris_atas));
    if lirik_on {
        if root.mini_expanded {
            // Area lirik penuh selebar jendela supaya pita aktif sampai tepi.
            dek = dek.child(render_lirik_diperluas(root, window));
        } else {
            dek = dek.child(div().px_3p5().child(render_lirik(root)));
        }
    }
    dek.child(div().px_3p5().w_full().child(baris_waktu))
        .into_any_element()
}
