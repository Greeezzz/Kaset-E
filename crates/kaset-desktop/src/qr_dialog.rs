//! Modal **Kartu QR Profil** Clean Modern: pratinjau kartu + matriks QR tajam
//! (`kaset://u/<handle>`), toggle tema Gelap/Kertas, salin `@handle` / tautan,
//! dan ekspor PNG 1080px lewat `rfd` di thread terpisah.

use gpui::{div, img, prelude::*, px, rgb, Context, Div, MouseButton, ObjectFit, SharedString};

use kaset_core::qr_card::{profile_deep_link, render_qr_card_png, QrCardSpec, QrCardTheme};

use crate::model::ToastKind;
use crate::social_state::QrDialogState;
use crate::{files, overlay, seasonal_ui, theme, ui, Root};

impl Root {
    pub(crate) fn close_qr_dialog(&mut self, cx: &mut Context<Self>) {
        self.social.qr_modal = None;
        self.tahan_klik();
        cx.notify();
    }

    pub(crate) fn set_qr_dialog_theme(
        &mut self,
        theme_choice: QrCardTheme,
        cx: &mut Context<Self>,
    ) {
        if let Some(m) = self.social.qr_modal.as_mut() {
            m.theme = theme_choice;
            cx.notify();
        }
    }

    pub(crate) fn export_qr_card_png(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.social.qr_modal.clone() else {
            return;
        };
        let avatar_bytes = self
            .resolve_social_avatar(&m.user_id, m.avatar_url.as_deref())
            .and_then(|p| std::fs::read(p).ok());
        let spec = QrCardSpec {
            display_name: m.display_name.clone(),
            handle: m.handle.clone(),
            equipped_title: m.equipped_title.clone(),
            bio: m.bio.clone(),
            listening_hours: m.listening_hours,
            active_streak: m.active_streak,
            avatar_bytes,
            theme: m.theme,
        };
        match render_qr_card_png(&spec) {
            Ok(bytes) => {
                let filename = format!("kaset-qr-{}.png", m.handle);
                let title = self.bi("Simpan Kartu QR Profil", "Save Profile QR Card");
                files::save_png_bytes(self.pick_queue.clone(), title, &filename, bytes);
            }
            Err(e) => {
                self.show_toast(
                    format!(
                        "{}: {e}",
                        self.bi("Gagal membuat PNG QR", "Failed to generate QR PNG")
                    ),
                    ToastKind::Danger,
                );
                cx.notify();
            }
        }
    }
}

pub fn render(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let Some(m) = &root.social.qr_modal else {
        return overlay::backdrop(cx);
    };
    let dark_card = m.theme == QrCardTheme::Dark;
    let card_bg = if dark_card {
        rgb(0x151820)
    } else {
        rgb(0xF8F7F3)
    };
    let card_surface = if dark_card {
        rgb(0x1E222D)
    } else {
        rgb(0xEEEDE5)
    };
    let card_ink = if dark_card {
        rgb(0xF3F5F8)
    } else {
        rgb(0x14171D)
    };
    let card_muted = if dark_card {
        rgb(0x969FB0)
    } else {
        rgb(0x5D6472)
    };
    let card_accent_text = if dark_card {
        rgb(0xFACC15)
    } else {
        rgb(0x926B00)
    };

    let link = profile_deep_link(&m.handle);
    let handle_at = format!("@{}", m.handle);
    let initials = seasonal_ui::inisial(&m.display_name);
    let avatar_path = root.resolve_social_avatar(&m.user_id, m.avatar_url.as_deref());
    let stats_pill = match root.bahasa_aktif() {
        kaset_core::i18n::Bahasa::Id => {
            format!(
                "{}j · {}h",
                m.listening_hours.max(0),
                m.active_streak.max(0)
            )
        }
        kaset_core::i18n::Bahasa::En => {
            format!(
                "{}h · {}d",
                m.listening_hours.max(0),
                m.active_streak.max(0)
            )
        }
    };

    // Render matriks QR tajam langsung sebagai grid cell GPUI.
    let qr_grid = render_qr_matrix(m);

    let preview = div()
        .w_full()
        .p_5()
        .rounded(theme::r_panel())
        .bg(card_bg)
        .border_1()
        .border_color(if dark_card {
            rgb(0x2B3140)
        } else {
            rgb(0xD4D0C4)
        })
        .flex()
        .flex_col()
        .items_center()
        .gap_3()
        .child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(22.0))
                                .h(px(22.0))
                                .rounded(px(6.0))
                                .bg(rgb(0xFACC15))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .font_family(theme::font_display())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(rgb(0x101217))
                                .child("K"),
                        )
                        .child(
                            div()
                                .text_size(theme::ts_meta())
                                .font_family(theme::font_display())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(card_ink)
                                .child("Kaset"),
                        ),
                )
                .when(m.listening_hours > 0 || m.active_streak > 0, |el| {
                    el.child(
                        div()
                            .px_2p5()
                            .py_0p5()
                            .rounded(theme::r_pill())
                            .bg(card_surface)
                            .text_size(theme::ts_label())
                            .font_family(theme::font_mono())
                            .text_color(card_muted)
                            .child(SharedString::from(stats_pill)),
                    )
                }),
        )
        .child(
            div()
                .w(px(58.0))
                .h(px(58.0))
                .rounded_full()
                .overflow_hidden()
                .border_2()
                .border_color(rgb(0xFACC15))
                .bg(card_surface)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(22.0))
                .font_family(theme::font_display())
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(card_accent_text)
                .child(match avatar_path {
                    Some(path) => img(path)
                        .size_full()
                        .rounded_full()
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                    None => div().child(initials).into_any_element(),
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(theme::ts_head())
                        .font_family(theme::font_display())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(card_ink)
                        .child(SharedString::from(m.display_name.clone())),
                )
                .child(
                    div()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(card_accent_text)
                        .child(SharedString::from(handle_at.clone())),
                )
                .when_some(m.equipped_title.clone(), |el, title| {
                    el.child(
                        div()
                            .mt_1()
                            .px_2p5()
                            .py_0p5()
                            .rounded(theme::r_pill())
                            .bg(card_surface)
                            .text_size(theme::ts_label())
                            .font_family(theme::font_body())
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(card_ink)
                            .child(SharedString::from(title)),
                    )
                }),
        )
        .child(qr_grid)
        .child(
            div()
                .text_size(theme::ts_label())
                .font_family(theme::font_mono())
                .text_color(card_muted)
                .child(SharedString::from(link.clone())),
        );

    let handle_copy = handle_at.clone();
    let link_copy = link.clone();

    let modal = div()
        .id("qr-modal-card")
        .w(px(420.0))
        .max_h(px(680.0))
        .overflow_y_scroll()
        .p_5()
        .rounded(theme::r_panel())
        .bg(theme::panel())
        .border_1()
        .border_color(theme::line())
        .shadow_lg()
        .flex()
        .flex_col()
        .gap_4()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(theme::ts_title())
                        .font_family(theme::font_display())
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::ink())
                        .child(root.bi("Kartu QR Profil", "Profile QR Card")),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(
                            ui::pill(
                                "qr-theme-dark",
                                root.bi("Gelap", "Dark"),
                                m.theme == QrCardTheme::Dark,
                            )
                            .on_click(cx.listener(
                                |this, _, _w, cx| {
                                    this.set_qr_dialog_theme(QrCardTheme::Dark, cx);
                                },
                            )),
                        )
                        .child(
                            ui::pill(
                                "qr-theme-light",
                                root.bi("Kertas", "Paper"),
                                m.theme == QrCardTheme::Light,
                            )
                            .on_click(cx.listener(
                                |this, _, _w, cx| {
                                    this.set_qr_dialog_theme(QrCardTheme::Light, cx);
                                },
                            )),
                        ),
                ),
        )
        .child(preview)
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .child(
                    ui::ghost("qr-copy-handle", root.bi("Salin @handle", "Copy @handle")).on_click(
                        cx.listener(move |this, _, _w, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                handle_copy.clone(),
                            ));
                            this.show_toast(
                                this.bi("@handle disalin", "@handle copied"),
                                ToastKind::Ok,
                            );
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    ui::ghost("qr-copy-link", root.bi("Salin tautan", "Copy link")).on_click(
                        cx.listener(move |this, _, _w, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                link_copy.clone(),
                            ));
                            this.show_toast(
                                this.bi("Tautan profil disalin", "Profile link copied"),
                                ToastKind::Ok,
                            );
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    ui::primary(
                        "qr-save-png",
                        root.bi("Simpan PNG (1080px)", "Save PNG (1080px)"),
                    )
                    .on_click(cx.listener(|this, _, _w, cx| {
                        this.export_qr_card_png(cx);
                    })),
                ),
        )
        .child(
            div().flex().flex_row().justify_end().child(
                ui::ghost("qr-close", root.bi("Tutup", "Close"))
                    .on_click(cx.listener(|this, _, _w, cx| this.close_qr_dialog(cx))),
            ),
        );

    overlay::backdrop(cx)
        .on_click(cx.listener(|this, _, _w, cx| {
            cx.stop_propagation();
            this.close_qr_dialog(cx);
        }))
        .child(modal)
}

fn render_qr_matrix(m: &QrDialogState) -> Div {
    let Some(mat) = &m.matrix else {
        return div()
            .size(px(216.0))
            .rounded(theme::r_lg())
            .bg(rgb(0xFFFFFF))
            .border_1()
            .border_color(rgb(0xD4D0C4))
            .flex()
            .items_center()
            .justify_center()
            .text_xs()
            .text_color(rgb(0x14171D))
            .child("QR");
    };
    // Pastikan quiet zone putih murni minimal 4 modul di sekeliling matriks QR
    // pada kedua tema (Gelap & Kertas) agar 100% instan terbaca kamera HP.
    let target_px = 224.0_f32;
    let total_modules = (mat.size + 8) as f32;
    let cell = (target_px / total_modules).floor().max(4.0);
    let quiet_px = cell * 4.0;
    let mut rows = div().flex().flex_col();
    for y in 0..mat.size {
        let mut row = div().flex().flex_row();
        for x in 0..mat.size {
            let dark = mat.get(x, y);
            row = row.child(div().w(px(cell)).h(px(cell)).flex_none().bg(if dark {
                rgb(0x101217)
            } else {
                rgb(0xFFFFFF)
            }));
        }
        rows = rows.child(row);
    }
    div()
        .p(px(quiet_px))
        .rounded(theme::r_lg())
        .bg(rgb(0xFFFFFF))
        .border_1()
        .border_color(rgb(0xD4D0C4))
        .flex()
        .items_center()
        .justify_center()
        .child(rows)
}
