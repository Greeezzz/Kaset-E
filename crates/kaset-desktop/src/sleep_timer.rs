//! Sleep timer: atur, batalkan, label sisa waktu, dan menu popover.

use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, Context, Div, SharedString};

use crate::model::ToastKind;
use crate::{theme, ui, Root};

impl Root {
    fn set_sleep_minutes(&mut self, menit: u64, cx: &mut Context<Self>) {
        self.sleep_end_of_track = false;
        self.sleep_deadline = Some(Instant::now() + Duration::from_secs(menit * 60));
        self.sleep_menu_open = false;
        self.show_toast(format!("Sleep timer {menit} menit"), ToastKind::Ok);
        cx.notify();
    }

    fn set_sleep_akhir_lagu(&mut self, cx: &mut Context<Self>) {
        self.sleep_deadline = None;
        self.sleep_end_of_track = true;
        self.sleep_menu_open = false;
        self.show_toast("Sleep timer: akhir lagu ini", ToastKind::Ok);
        cx.notify();
    }

    fn clear_sleep(&mut self, cx: &mut Context<Self>) {
        self.sleep_deadline = None;
        self.sleep_end_of_track = false;
        self.sleep_menu_open = false;
        self.show_toast("Sleep timer dimatikan", ToastKind::Info);
        cx.notify();
    }

    /// Sisa waktu untuk label player bar (`MM:SS`).
    pub(crate) fn sleep_label(&self) -> Option<String> {
        if self.sleep_end_of_track {
            return Some("AKHIR LAGU".into());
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
            .gap_1()
            .p_3()
            .bg(theme::panel())
            .border_1()
            .border_color(theme::line())
            .child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::accent_text())
                    .child("SLEEP TIMER"),
            )
            .child(
                div()
                    .text_xs()
                    .font_family(theme::font_mono())
                    .text_color(theme::muted())
                    .child(SharedString::from(match aktif {
                        Some(s) => format!("AKTIF · {s}"),
                        None => "Tidak aktif".to_string(),
                    })),
            );

        for (menit, label) in [
            (15u64, "15 MENIT"),
            (30, "30 MENIT"),
            (45, "45 MENIT"),
            (60, "60 MENIT"),
        ] {
            card = card.child(
                ui::ghost(SharedString::from(format!("sleep-{menit}")), label)
                    .w_full()
                    .on_click(
                        cx.listener(move |this, _, _w, cx| this.set_sleep_minutes(menit, cx)),
                    ),
            );
        }
        card = card.child(
            ui::ghost("sleep-eot", "AKHIR LAGU INI")
                .w_full()
                .on_click(cx.listener(|this, _, _w, cx| this.set_sleep_akhir_lagu(cx))),
        );
        card.child(
            ui::ghost("sleep-off", "MATIKAN TIMER")
                .w_full()
                .on_click(cx.listener(|this, _, _w, cx| this.clear_sleep(cx))),
        )
    }
}
