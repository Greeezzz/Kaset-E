//! Animasi taktis Endfield: kecil, snappy, dan bisa dimatikan.
//!
//! Animasi kontinu tidak punya timer sendiri; `Root` menaikkan `anim_phase`
//! hanya selama frame tick aktif (Playing / resolving / syncing).

use std::f32::consts::TAU;

use gpui::{div, prelude::*, px, Animation, AnimationExt, AnyElement, Div, ElementId, Hsla};

/// Durasi kilat untuk hover/tekan.
pub const SNAP_MS: u64 = 130;
/// Durasi transisi masuk/keluar biasa.
pub const TRANSITION_MS: u64 = 180;
/// Durasi overlay/modal.
pub const MODAL_MS: u64 = 150;
/// Satu frame animasi kontinu (~30 fps).
pub const FRAME_MS: u64 = 33;
/// Durasi gulir halus ke baris lirik aktif (cubic-out).
pub const LYRIC_SCROLL_MS: u64 = 320;

/// Preferensi animasi sistem operasi (POLISH-UIUX B8).
///
/// Dipakai sebagai nilai awal `animations_enabled` HANYA bila pengguna belum
/// pernah menyetel toggle Animasi di Pengaturan (preferensi tersimpan menang).
/// Windows: "Animation effects" (Settings › Accessibility › Visual effects) via
/// `SPI_GETCLIENTAREAANIMATION`. OS lain / panggilan gagal: `true`.
#[cfg(target_os = "windows")]
pub fn os_animasi_aktif() -> bool {
    use windows_sys::Win32::Foundation::BOOL;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    };
    let mut aktif: BOOL = 1;
    // SAFETY: `pvparam` menunjuk BOOL lokal yang hidup sepanjang panggilan;
    // SPI_GETCLIENTAREAANIMATION menulis tepat satu BOOL ke sana. `uiparam`
    // dan `fwinini` wajib 0 untuk aksi GET ini.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            &mut aktif as *mut BOOL as *mut core::ffi::c_void,
            0,
        )
    };
    ok == 0 || aktif != 0
}

/// Non-Windows: tidak ada API setara yang andal → animasi aktif.
#[cfg(not(target_os = "windows"))]
pub fn os_animasi_aktif() -> bool {
    true
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn ease_in_out_sine(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    -((std::f32::consts::PI * t).cos() - 1.0) / 2.0
}

/// Transisi masuk: fade + geser vertikal mikro. Statis saat animasi dimatikan.
pub fn enter(
    el: Div,
    id: impl Into<ElementId>,
    enabled: bool,
    duration_ms: u64,
    dy: f32,
) -> AnyElement {
    if !enabled {
        return el.into_any_element();
    }
    el.with_animation(
        id,
        Animation::new(std::time::Duration::from_millis(duration_ms)).with_easing(ease_out_cubic),
        move |el, t| el.opacity(t).mt(px(dy * (1.0 - t))),
    )
    .into_any_element()
}

/// Micro-pop singkat untuk tombol yang berubah state.
pub fn pop(el: Div, id: impl Into<ElementId>, enabled: bool) -> AnyElement {
    if !enabled {
        return el.into_any_element();
    }
    el.with_animation(
        id,
        Animation::new(std::time::Duration::from_millis(SNAP_MS)).with_easing(ease_out_cubic),
        |el, t| el.opacity(0.55 + 0.45 * t).mt(px(-3.0 * (1.0 - t))),
    )
    .into_any_element()
}

/// Frame tick hanya perlu hidup saat ada proses yang benar-benar bergerak.
pub fn should_tick(enabled: bool, playing: bool, resolving: bool, syncing: bool) -> bool {
    enabled && (playing || resolving || syncing)
}

/// Tinggi satu batang equalizer. Paused = minimum yang rapi.
pub fn bar_height(phase: f32, index: usize, playing: bool, max_h: f32) -> f32 {
    if !playing {
        return 3.0;
    }
    let offset = index as f32 * 1.7;
    let wave = ((phase * TAU + offset).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
    3.0 + wave * (max_h - 3.0)
}

pub fn equalizer_bars(phase: f32, playing: bool, accent: Hsla) -> Div {
    let mut row = div().h(px(16.0)).flex().flex_row().items_end().gap(px(2.0));
    for i in 0..4 {
        let h = bar_height(phase, i, playing, 16.0);
        row = row.child(div().w(px(2.0)).h(px(h)).rounded_full().bg(if playing {
            accent
        } else {
            accent.opacity(0.55)
        }));
    }
    row
}

/// Garis pindai tipis untuk status MEMUAT / resolving.
pub fn tactical_scanner_bar(phase: f32, accent: Hsla) -> Div {
    let travel = ease_in_out_sine(phase) * 0.72;
    div()
        .relative()
        .w_full()
        .h(px(3.0))
        .overflow_hidden()
        .rounded_full()
        .bg(accent.opacity(0.14))
        .child(
            div()
                .absolute()
                .top(px(0.0))
                .h_full()
                .w(gpui::relative(0.28))
                .left(gpui::relative(travel))
                .rounded_full()
                .bg(accent),
        )
}

fn reel(phase: f32, playing: bool, accent: Hsla, reverse: bool) -> Div {
    let a = phase * TAU * if reverse { -1.0 } else { 1.0 };
    let x = (a.cos() * 3.0 + 4.0).clamp(0.0, 8.0);
    let y = (a.sin() * 3.0 + 4.0).clamp(0.0, 8.0);
    div()
        .relative()
        .w(px(14.0))
        .h(px(14.0))
        .rounded_full()
        .border_1()
        .border_color(accent.opacity(if playing { 0.85 } else { 0.4 }))
        .child(
            div()
                .absolute()
                .top(px(y))
                .left(px(x))
                .w(px(3.0))
                .h(px(3.0))
                .rounded_full()
                .bg(accent),
        )
}

/// Mikro-dek kaset untuk panel NOW PLAYING.
pub fn cassette_telemetry_strip(phase: f32, playing: bool) -> Div {
    let accent = crate::theme::accent();
    let tick = ((phase * 100.0) as u32) % 100;
    div()
        .w_full()
        .h(px(24.0))
        .px_2()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .bg(crate::theme::panel_2())
        .child(reel(phase, playing, accent, false))
        .child(reel(phase, playing, accent, true))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_xs()
                .font_family(crate::theme::font_mono())
                .text_color(crate::theme::muted())
                .whitespace_nowrap()
                .overflow_hidden()
                .child(if playing {
                    format!("TAPE // T-{tick:02}")
                } else {
                    "TAPE // STANDBY".to_string()
                }),
        )
        .child(div().w(px(4.0)).h(px(4.0)).rounded_full().bg(if playing {
            accent
        } else {
            crate::theme::muted()
        }))
}

/// Siku sudut taktis; dipasang absolut di atas cover.
pub fn corner_brackets(accent: Hsla) -> Div {
    let mut layer = div()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0));
    let corners = [(true, true), (true, false), (false, true), (false, false)];
    for (top, left) in corners {
        let mut c = div().absolute().w(px(16.0)).h(px(16.0));
        c = if top {
            c.top(px(0.0)).child(div().w_full().h(px(1.0)).bg(accent))
        } else {
            c.bottom(px(0.0)).child(
                div()
                    .absolute()
                    .bottom(px(0.0))
                    .w_full()
                    .h(px(1.0))
                    .bg(accent),
            )
        };
        c = if left {
            c.left(px(0.0)).child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .w(px(1.0))
                    .h_full()
                    .bg(accent),
            )
        } else {
            c.right(px(0.0)).child(
                div()
                    .absolute()
                    .top(px(0.0))
                    .right(px(0.0))
                    .w(px(1.0))
                    .h_full()
                    .bg(accent),
            )
        };
        layer = layer.child(c);
    }
    layer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_selalu_dalam_rentang() {
        for i in 0..=100 {
            let t = i as f32 / 100.0;
            for v in [ease_out_cubic(t), ease_in_out_sine(t)] {
                assert!((0.0..=1.0).contains(&v), "easing keluar {v} untuk t={t}");
            }
        }
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert!((ease_out_cubic(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn equalizer_bergerak_saat_playing_dan_diam_saat_paused() {
        let a = bar_height(0.13, 0, true, 16.0);
        let b = bar_height(0.47, 0, true, 16.0);
        assert!((3.0..=16.0).contains(&a));
        assert!((a - b).abs() > 0.1, "fase berbeda harus mengubah tinggi");
        assert_eq!(bar_height(0.47, 2, false, 16.0), 3.0);
    }

    #[test]
    fn frame_tick_hanya_saat_aktif_dan_diizinkan() {
        assert!(should_tick(true, true, false, false));
        assert!(should_tick(true, false, true, false));
        assert!(should_tick(true, false, false, true));
        assert!(!should_tick(false, true, true, true));
        assert!(!should_tick(true, false, false, false));
    }
}
