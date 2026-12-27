//! Dropdown di bawah Search Bar: riwayat pencarian saat kosong, saran katalog
//! saat mengetik. Klik baris = langsung cari.

use gpui::{div, prelude::*, Context, Div, SharedString, Stateful, Window};
use kaset_core::db;

use crate::{theme, Root};

fn bersihkan_baris(teks: &str) -> String {
    teks.replace(['\n', '\r', '\0'], " ")
}

pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> Option<Stateful<Div>> {
    if !root.search_focus.is_focused(window) || root.search_force_closed {
        return None;
    }

    let kosong = root.search_query.trim().is_empty();
    let mut card = div()
        .id("search-dropdown")
        .w_full()
        .flex()
        .flex_col()
        .p_1p5()
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
        .border_1()
        .border_color(theme::line())
        .shadow_lg()
        .overflow_hidden();

    if kosong {
        if root.search_hist.is_empty() {
            return None;
        }
        card = card.child(
            div()
                .px_2p5()
                .py_1p5()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::muted())
                        .child(root.bi("Riwayat pencarian", "Search history")),
                )
                .child(
                    div()
                        .id("hist-bersihkan")
                        .cursor_pointer()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .hover(|s| s.text_color(theme::danger()))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            cx.stop_propagation();
                            if let Err(e) = db::search_history::kosongkan(&this.state.db) {
                                tracing::warn!(error = %e, "gagal mengosongkan riwayat");
                            }
                            this.muat_riwayat_cari();
                            cx.notify();
                        }))
                        .child(root.bi("Bersihkan", "Clear")),
                ),
        );

        for (i, q) in root.search_hist.iter().enumerate() {
            let teks = q.clone();
            let hapus = q.clone();
            card = card.child(
                div()
                    .id(SharedString::from(format!("hist-{i}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::panel_2()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.search_query = teks.clone();
                        this.search_caret = crate::text_input::Caret::di_akhir(&this.search_query);
                        this.run_search(cx);
                        this.root_focus.focus(window);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_sm()
                            .font_family(theme::font_body())
                            .text_color(theme::ink())
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .child(SharedString::from(bersihkan_baris(q))),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("hist-x-{i}")))
                            .px_1()
                            .text_xs()
                            .font_family(theme::font_mono())
                            .text_color(theme::muted())
                            .hover(|s| s.text_color(theme::danger()))
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                cx.stop_propagation();
                                let _ = db::search_history::hapus(&this.state.db, &hapus);
                                this.muat_riwayat_cari();
                                cx.notify();
                            }))
                            .child("×"),
                    ),
            );
        }
        return Some(card);
    }

    if root.suggest_items.is_empty() {
        return None;
    }

    card = card.child(
        div().px_2p5().py_1p5().child(
            div()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme::muted())
                .child(root.bi("Saran pencarian", "Suggestions")),
        ),
    );

    for (i, q) in root.suggest_items.iter().enumerate() {
        let teks = q.clone();
        card = card.child(
            div()
                .id(SharedString::from(format!("sug-{i}")))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .px_3()
                .py_2()
                .cursor_pointer()
                .hover(|s| s.bg(theme::panel_2()))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.search_query = teks.clone();
                    this.search_caret = crate::text_input::Caret::di_akhir(&this.search_query);
                    this.run_search(cx);
                    this.root_focus.focus(window);
                    cx.notify();
                }))
                .child(
                    div()
                        .text_sm()
                        .font_family(theme::font_body())
                        .text_color(theme::ink())
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(SharedString::from(bersihkan_baris(q))),
                )
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_mono())
                        .text_color(theme::accent_text())
                        .child("↗"),
                ),
        );
    }
    Some(card)
}
