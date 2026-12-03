//! Mode Lirik Lebar: mengambil alih area Sidebar + Area Tengah.
//! Header kaya kontrol Lirik Pro, area baca besar & lapang.

use gpui::{div, prelude::*, px, Context, Div, SharedString, Window};

use crate::audio::PlaybackStatus;
use crate::lyrics::LyricsState;
use crate::{assets, covers, lyrics, theme, Root};

pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let (judul, artis) = root
        .selected_track
        .as_ref()
        .map(|t| (t.title.clone(), t.artist.clone()))
        .unwrap_or_else(|| ("Belum ada lagu".into(), "-".into()));
    let sumber = match &root.lyrics_state {
        LyricsState::Ready(p) if p.is_synced => "LRCLIB // SYNCED",
        LyricsState::Ready(_) => "LRCLIB // PLAIN",
        LyricsState::Loading => "MEMUAT…",
        LyricsState::Empty(_) => "TIDAK ADA LIRIK",
        LyricsState::Idle => "STANDBY",
    };
    let status = match root.audio_snap.status {
        PlaybackStatus::Playing => "PLAYING",
        PlaybackStatus::Paused => "PAUSED",
        _ => "STANDBY",
    };

    let mut head = div()
        .w_full()
        .px_6()
        .py_4()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .border_b_1()
        .border_color(theme::line());
    if let Some(trk) = &root.selected_track {
        head = head.child(covers::art(56.0, &trk.video_id, &trk.title, &root.covers));
    }
    head = head
        .child(
            div()
                .flex()
                .flex_col()
                .min_w(px(0.0))
                .flex_1()
                .child(
                    div()
                        .text_xl()
                        .font_family(theme::font_display())
                        .text_color(theme::ink())
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(SharedString::from(judul)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .child(SharedString::from(artis)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::accent_text())
                                .child(SharedString::from(sumber)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_mono())
                                .text_color(theme::muted())
                                .child(SharedString::from(status)),
                        ),
                ),
        )
        .child(
            div()
                .id("lyr-wide-close")
                .w(px(30.0))
                .h(px(30.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .cursor_pointer()
                .hover(|s| s.bg(theme::panel_2()))
                .on_click(cx.listener(|this, _, _w, cx| this.tutup_lirik_lebar(cx)))
                .child(assets::icon("close", 16.0, theme::muted())),
        );

    div()
        .id("wide-lyrics")
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex()
        .flex_col()
        .bg(theme::bg())
        .child(head)
        .child(lyrics::render_tools(root, cx, true))
        .child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .w_full()
                        .max_w(px(900.0))
                        .flex_1()
                        .min_h(px(0.0))
                        .mx_auto()
                        .px_10()
                        .py_4()
                        .child(lyrics::render_lines(root, window, cx)),
                ),
        )
}
