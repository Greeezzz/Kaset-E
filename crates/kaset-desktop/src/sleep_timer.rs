//! Sleep timer: atur, batalkan, label sisa waktu, dan menu popover.

use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, Context, Div, SharedString};

use crate::model::ToastKind;
use crate::overlay::menu_item;
use crate::{theme, ui, Root};

impl Root {
    fn set_sleep_minutes(&mut self, menit: u64, cx: &mut Context<Self>) {
        self.sleep_end_of_track = false;
        self.sleep_deadline = Some(Instant::now() + Duration::from_secs(menit * 60));
        self.sleep_menu_open = false;
        self.show_toast(
            format!("Sleep timer: {menit} {}", self.bi("menit", "min")),
            ToastKind::Ok,
        );
        cx.notify();
    }

    fn set_sleep_akhir_lagu(&mut self, cx: &mut Context<Self>) {
        self.sleep_deadline = None;
        self.sleep_end_of_track = true;
        self.sleep_menu_open = false;
        let msg = self.bi("Sleep timer: akhir lagu ini", "Sleep timer: end of track");
        self.show_toast(msg, ToastKind::Ok);
        cx.notify();
    }

    fn clear_sleep(&mut self, cx: &mut Context<Self>) {
        self.sleep_deadline = None;
        self.sleep_end_of_track = false;
        self.sleep_menu_open = false;
        let msg = self.bi("Sleep timer dimatikan", "Sleep timer off");
        self.show_toast(msg, ToastKind::Info);
        cx.notify();
    }

    /// Sisa waktu untuk label player bar (`MM:SS`).
    pub(crate) fn sleep_label(&self) -> Option<String> {
        if self.sleep_end_of_track {
            return Some(self.bi("Akhir lagu", "End track").into());
        }
        let d = self.sleep_deadline?;
        let sisa = d.saturating_duration_since(Instant::now()).as_secs();
        Some(format!("{:02}:{:02}", sisa / 60, sisa % 60))
    }

    pub(crate) fn render_sleep_menu(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let aktif = self.sleep_label();
        let mut card = div()
            .id("sleep-card")
            .w(px(280.0))
            .flex()
            .flex_col()
            .gap_1p5()
            .p_3p5()
            .rounded(theme::r_lg())
            .bg(theme::panel_2())
            .border_1()
            .border_color(theme::line())
            .shadow_lg()
            .child(
                div()
                    .text_size(theme::ts_body())
                    .font_family(theme::font_display())
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(theme::ink())
                    .child(self.bi("Timer tidur", "Sleep timer")),
            )
            .child(
                div()
                    .text_size(theme::ts_label())
                    .font_family(theme::font_body())
                    .text_color(if aktif.is_some() {
                        theme::accent_text()
                    } else {
                        theme::muted()
                    })
                    .child(SharedString::from(match aktif {
                        Some(s) => format!("{} · {s}", self.bi("Aktif", "Active")),
                        None => self.bi("Tidak aktif", "Off").to_string(),
                    })),
            );

        card = card.child(ui::divider());
        let unit = self.bi("Menit", "Minutes");
        for menit in [15u64, 30, 45, 60] {
            let label = format!("{menit} {unit}");
            card = card.child(
                menu_item(
                    SharedString::from(format!("sleep-{menit}")),
                    "timer",
                    &label,
                    false,
                )
                .on_click(cx.listener(move |this, _, _w, cx| this.set_sleep_minutes(menit, cx))),
            );
        }
        card = card.child(
            menu_item(
                "sleep-eot",
                "next",
                self.bi("Akhir Lagu Ini", "End of Current Track"),
                false,
            )
            .on_click(cx.listener(|this, _, _w, cx| this.set_sleep_akhir_lagu(cx))),
        );
        card.child(
            menu_item(
                "sleep-off",
                "close",
                self.bi("Matikan Timer", "Turn Off Timer"),
                false,
            )
            .on_click(cx.listener(|this, _, _w, cx| this.clear_sleep(cx))),
        )
    }
}
