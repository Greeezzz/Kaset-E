//! Modal Stiker Kutipan Lirik C-60 (Desktop GPUI).
//!
//! Memungkinkan pengguna memilih 1..=3 baris lirik, melihat pratinjau langsung
//! stiker C-60 (tema Terminal Malam / Terminal Kertas), menyalin teks kutipan,
//! atau mengekspor PNG tajam lebar `1080px` lewat dialog `rfd`.

use gpui::{
    div, prelude::*, px, rgb, rgba, ClipboardItem, Context, Div, MouseButton, SharedString,
};
use kaset_core::quote_card::{
    format_quote_clipboard, format_timecode_label, pick_default_quote_index,
    toggle_quote_selection, QuoteCardSpec, QuoteLine, QuoteTheme, MAX_QUOTE_LINES,
};

use crate::lyrics::LyricsState;
use crate::model::ToastKind;
use crate::{files, theme, Root};

#[derive(Debug, Clone)]
pub(crate) struct QuoteDialogState {
    pub selected: Vec<usize>,
    pub dark: bool,
}

impl Root {
    pub(crate) fn open_quote_dialog(&mut self, cx: &mut Context<Self>) {
        let LyricsState::Ready(parsed) = &self.lyrics_state else {
            self.show_toast("Belum ada lirik untuk dikutip", ToastKind::Info);
            cx.notify();
            return;
        };
        if parsed.lines.is_empty() {
            self.show_toast("Belum ada lirik untuk dikutip", ToastKind::Info);
            cx.notify();
            return;
        }
        let preferred = self
            .lyrics_active
            .unwrap_or(0)
            .min(parsed.lines.len().saturating_sub(1));
        let texts: Vec<&str> = parsed.lines.iter().map(|l| l.text.as_str()).collect();
        let awal = pick_default_quote_index(&texts, preferred);
        self.quote_dialog = Some(QuoteDialogState {
            selected: vec![awal],
            dark: theme::mode() == theme::Mode::Dark,
        });
        cx.notify();
    }

    pub(crate) fn close_quote_dialog(&mut self, cx: &mut Context<Self>) {
        self.quote_dialog = None;
        cx.notify();
    }

    pub(crate) fn quote_toggle_line(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(dlg) = self.quote_dialog.as_mut() else {
            return;
        };
        if let Err(msg) = toggle_quote_selection(&mut dlg.selected, idx, MAX_QUOTE_LINES) {
            self.show_toast(msg, ToastKind::Info);
        }
        cx.notify();
    }

    pub(crate) fn quote_toggle_theme(&mut self, dark: bool, cx: &mut Context<Self>) {
        if let Some(dlg) = self.quote_dialog.as_mut() {
            dlg.dark = dark;
            cx.notify();
        }
    }

    pub(crate) fn build_quote_spec(&self) -> Option<QuoteCardSpec> {
        let dlg = self.quote_dialog.as_ref()?;
        let LyricsState::Ready(parsed) = &self.lyrics_state else {
            return None;
        };
        let (title, artist) = self
            .selected_track
            .as_ref()
            .map(|t| (t.title.clone(), t.artist.clone()))
            .unwrap_or_else(|| ("Tanpa Judul".into(), "Kaset".into()));

        let mut lines = Vec::new();
        let mut first_time: Option<i64> = None;
        for &idx in &dlg.selected {
            let Some(line) = parsed.lines.get(idx) else {
                continue;
            };
            if first_time.is_none() && parsed.is_synced && line.time_ms >= 0 {
                first_time = Some(line.time_ms);
            }
            let roman = self
                .lyrics_roman_lines
                .get(idx)
                .and_then(|r| r.as_ref())
                .filter(|s| !s.trim().is_empty());
            let trans = if self.lyrics_trans_aktif() {
                self.lyrics_trans_lines
                    .get(idx)
                    .and_then(|t| t.as_ref())
                    .filter(|s| !s.trim().is_empty())
            } else {
                None
            };
            let (text, subtext) = if !self.lyrics_aksara {
                (
                    roman.cloned().unwrap_or_else(|| line.text.clone()),
                    trans.cloned(),
                )
            } else {
                let sub = trans
                    .or(if self.lyrics_roman { roman } else { None })
                    .cloned();
                (line.text.clone(), sub)
            };
            lines.push(QuoteLine { text, subtext });
        }

        if lines.is_empty() {
            return None;
        }
        Some(QuoteCardSpec {
            title,
            artist,
            lines,
            timecode_ms: if parsed.is_synced { first_time } else { None },
            theme: if dlg.dark {
                QuoteTheme::Dark
            } else {
                QuoteTheme::Light
            },
        })
    }

    pub(crate) fn quote_copy_text(&mut self, cx: &mut Context<Self>) {
        let Some(spec) = self.build_quote_spec() else {
            return;
        };
        let payload = format_quote_clipboard(&spec);
        cx.write_to_clipboard(ClipboardItem::new_string(payload));
        let msg = self.bi(
            "Kutipan lirik disalin ke clipboard",
            "Lyrics quote copied to clipboard",
        );
        self.show_toast(msg, ToastKind::Ok);
        cx.notify();
    }

    pub(crate) fn quote_export_png(&mut self, cx: &mut Context<Self>) {
        let Some(spec) = self.build_quote_spec() else {
            return;
        };
        files::export_quote_png(self.pick_queue.clone(), spec);
        let msg = self.bi(
            "Menyiapkan dialog simpan PNG…",
            "Preparing PNG save dialog…",
        );
        self.show_toast(msg, ToastKind::Info);
        cx.notify();
    }
}

pub fn render(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let Some(dlg) = root.quote_dialog.as_ref() else {
        return div().id("quote-empty-0");
    };
    let Some(spec) = root.build_quote_spec() else {
        return div().id("quote-empty-1");
    };
    let LyricsState::Ready(parsed) = &root.lyrics_state else {
        return div().id("quote-empty-2");
    };

    let (card_bg, card_ink, card_sub, card_muted, card_line, card_border) = if dlg.dark {
        (
            rgb(0x14161B),
            rgb(0xF4F5F8),
            rgb(0xFFE600),
            rgb(0xB8BEC8),
            rgb(0x2C313C),
            rgb(0xFFE600),
        )
    } else {
        (
            rgb(0xF3F2EC),
            rgb(0x121417),
            rgb(0x6B5300),
            rgb(0x525761),
            rgb(0xCFCBC0),
            rgb(0x121417),
        )
    };

    let tc = format_timecode_label(spec.timecode_ms);
    let band_bg = rgb(0xFFE600);
    let band_ink = rgb(0x0C0D10);

    let mut picker = div()
        .id("quote-line-picker")
        .w_full()
        .max_h(px(176.0))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_1()
        .p_1()
        .bg(theme::bg())
        .border_1()
        .border_color(theme::line());

    for (idx, line) in parsed.lines.iter().enumerate() {
        let picked = dlg.selected.contains(&idx);
        let teks = line.text.trim();
        let label = if teks.is_empty() { "♪" } else { teks };
        picker = picker.child(
            div()
                .id(SharedString::from(format!("quote-pick-{idx}")))
                .cursor_pointer()
                .w_full()
                .px_3()
                .py_2()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .bg(if picked {
                    theme::accent()
                } else {
                    theme::panel()
                })
                .border_1()
                .border_color(if picked {
                    theme::accent_ink()
                } else {
                    theme::line()
                })
                .text_size(theme::ts_body())
                .font_family(theme::font_body())
                .font_weight(if picked {
                    gpui::FontWeight::BOLD
                } else {
                    gpui::FontWeight::NORMAL
                })
                .text_color(if picked {
                    theme::accent_ink()
                } else {
                    theme::ink()
                })
                .hover(|s| {
                    if picked {
                        s.opacity(0.9)
                    } else {
                        s.bg(theme::panel_2())
                    }
                })
                .on_click(cx.listener(move |this, _, _w, cx| {
                    this.quote_toggle_line(idx, cx);
                }))
                .child(
                    div()
                        .flex_none()
                        .font_family(theme::font_mono())
                        .text_size(theme::ts_label())
                        .child(if picked { "[✓]" } else { "[ ]" }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .line_clamp(1)
                        .child(SharedString::from(label.to_string())),
                ),
        );
    }

    let preview = div()
        .w_full()
        .bg(card_bg)
        .border_2()
        .border_color(card_border)
        .flex()
        .flex_col()
        .child(
            div()
                .w_full()
                .px_4()
                .py_2()
                .bg(band_bg)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .line_clamp(1)
                        .font_family(theme::font_display())
                        .text_size(theme::ts_title())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(band_ink)
                        .child(SharedString::from(spec.title.to_uppercase())),
                )
                .child(
                    div()
                        .flex_none()
                        .font_family(theme::font_mono())
                        .text_size(theme::ts_label())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(band_ink)
                        .child("KASET // SIDE-A"),
                ),
        )
        .child(
            div()
                .w_full()
                .px_5()
                .py_5()
                .flex()
                .flex_col()
                .gap_3()
                .children(spec.lines.iter().map(|l| {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .font_family(theme::font_body())
                                .text_size(px(18.0))
                                .line_height(px(24.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(card_ink)
                                .child(SharedString::from(l.text.clone())),
                        )
                        .when_some(l.subtext.clone(), |el, s| {
                            el.child(
                                div()
                                    .font_family(theme::font_body())
                                    .text_size(theme::ts_body())
                                    .text_color(card_sub)
                                    .child(SharedString::from(s)),
                            )
                        })
                })),
        )
        .child(
            div()
                .w_full()
                .px_5()
                .py_3()
                .border_t_1()
                .border_color(card_line)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .line_clamp(1)
                        .font_family(theme::font_mono())
                        .text_size(theme::ts_label())
                        .text_color(card_muted)
                        .child(SharedString::from(spec.artist.to_uppercase())),
                )
                .child(
                    div()
                        .flex_none()
                        .font_family(theme::font_mono())
                        .text_size(theme::ts_label())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(card_ink)
                        .child(SharedString::from(tc)),
                ),
        );

    let act_btn = |id: &'static str, label: &'static str, accent: bool| {
        div()
            .id(id)
            .cursor_pointer()
            .h(px(36.0))
            .px_4()
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme::r_micro())
            .bg(if accent {
                theme::accent()
            } else {
                theme::panel_2()
            })
            .border_1()
            .border_color(if accent {
                theme::accent_ink()
            } else {
                theme::line_strong()
            })
            .font_family(theme::font_mono())
            .text_size(theme::ts_label())
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(if accent {
                theme::accent_ink()
            } else {
                theme::ink()
            })
            .hover(|s| {
                if accent {
                    s.opacity(0.9)
                } else {
                    s.bg(theme::panel_3())
                }
            })
            .child(label)
    };

    div()
        .id("quote-backdrop")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .bg(rgba(0x08090CD1))
        .flex()
        .items_center()
        .justify_center()
        .p_4()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, _w, cx| {
                this.close_quote_dialog(cx);
            }),
        )
        .child(
            div()
                .id("quote-dialog")
                .occlude()
                .w(px(580.0))
                .max_w_full()
                .p_5()
                .rounded(theme::r_panel())
                .flex()
                .flex_col()
                .gap_3p5()
                .bg(theme::panel_2())
                .border_1()
                .border_color(theme::line())
                .shadow_lg()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .font_family(theme::font_display())
                                .text_size(px(20.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::ink())
                                .child(
                                    root.bi(
                                        "Stiker Kutipan Lirik C-60",
                                        "C-60 Lyrics Quote Sticker",
                                    ),
                                ),
                        )
                        .child(
                            act_btn("quote-close", root.bi("Tutup [Esc]", "Close [Esc]"), false)
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.close_quote_dialog(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .font_family(theme::font_mono())
                                .text_size(theme::ts_label())
                                .text_color(theme::muted())
                                .child(SharedString::from(match root.bahasa_aktif() {
                                    kaset_core::i18n::Bahasa::Id => format!(
                                        "Pilih 1–{MAX_QUOTE_LINES} baris ({}/{})",
                                        dlg.selected.len(),
                                        MAX_QUOTE_LINES
                                    ),
                                    kaset_core::i18n::Bahasa::En => format!(
                                        "Select 1–{MAX_QUOTE_LINES} lines ({}/{})",
                                        dlg.selected.len(),
                                        MAX_QUOTE_LINES
                                    ),
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap_1p5()
                                .child(
                                    act_btn("quote-theme-dark", root.bi("Gelap", "Dark"), dlg.dark)
                                        .on_click(cx.listener(|this, _, _w, cx| {
                                            this.quote_toggle_theme(true, cx);
                                        })),
                                )
                                .child(
                                    act_btn(
                                        "quote-theme-light",
                                        root.bi("Kertas", "Paper"),
                                        !dlg.dark,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _w, cx| {
                                            this.quote_toggle_theme(false, cx);
                                        },
                                    )),
                                ),
                        ),
                )
                .child(picker)
                .child(preview)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(
                            act_btn("quote-copy", root.bi("Salin Teks", "Copy Text"), false)
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.quote_copy_text(cx);
                                })),
                        )
                        .child(
                            act_btn(
                                "quote-export",
                                root.bi("Simpan PNG (1080px)", "Save PNG (1080px)"),
                                true,
                            )
                            .on_click(cx.listener(
                                |this, _, _w, cx| {
                                    this.quote_export_png(cx);
                                },
                            )),
                        ),
                ),
        )
}
