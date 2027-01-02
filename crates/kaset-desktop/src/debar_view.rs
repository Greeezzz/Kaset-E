//! UI Panel Debar (Dengar Bareng Real-Time) pada dock kanan Kaset Desktop.
//!
//! 0 query SQLite / 0 network call di `render()` — semua data dibaca dari
//! [`crate::debar_state::DebarState`] di memori.

use std::rc::Rc;

use gpui::{div, prelude::*, px, Context, Div, FontWeight, KeyDownEvent, SharedString, Window};
use kaset_core::debar::QUICK_STAMPS;

use crate::debar_state::{DebarConn, DebarSubTab};
use crate::model::{format_duration, ToastKind};
use crate::{bidang_teks, theme, Root};

fn pill_btn(id: &'static str, label: &str, aktif: bool) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .flex_1()
        .h(px(26.0))
        .px_2()
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme::r_pill())
        .font_family(theme::font_body())
        .text_size(theme::ts_label())
        .font_weight(if aktif {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .when(aktif, |el| {
            el.bg(theme::accent()).text_color(theme::accent_ink())
        })
        .when(!aktif, |el| {
            el.bg(theme::panel_2())
                .text_color(theme::muted())
                .hover(|s| s.bg(theme::panel_3()).text_color(theme::ink()))
        })
        .child(SharedString::from(label.to_string()))
}

pub fn render(root: &Root, window: &Window, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let mut wrap = div()
        .id("debar-panel")
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .flex()
        .flex_col()
        .px_3()
        .py_3()
        .gap_2p5()
        .overflow_y_scroll();

    let Some(room) = root.debar.room.clone() else {
        return wrap.child(render_lobby(root, window, cx));
    };

    // 1. Header kanal aktif + badge peran + tombol salin & keluar.
    let role_lbl = if root.debar.is_host {
        "HOST"
    } else {
        root.bi("PENDENGAR", "LISTENER")
    };
    let (sync_lbl, sync_col) = match root.debar.conn {
        DebarConn::Sync => (
            if root.debar.is_host {
                root.bi("SIARAN AKTIF", "LIVE HOST").to_string()
            } else {
                format!("SYNC ±{}ms", root.debar.last_drift_ms.unsigned_abs())
            },
            theme::ok(),
        ),
        DebarConn::Drift(d) => (
            format!("DRIFT {:+.1}s", d as f32 / 1000.0),
            theme::accent_text(),
        ),
        DebarConn::HostPaused => (
            root.bi("HOST JEDA", "HOST PAUSED").to_string(),
            theme::muted(),
        ),
        DebarConn::Reconnecting => (
            root.bi("MENYAMBUNG ULANG", "RECONNECTING").to_string(),
            theme::danger(),
        ),
    };

    let code_copy = room.code.clone();
    let header_card = div()
        .w_full()
        .p_3()
        .rounded(theme::r_lg())
        .bg(theme::panel_2())
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(sync_col))
                        .child(
                            div()
                                .text_size(theme::ts_body())
                                .font_family(theme::font_mono())
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::ink())
                                .child(SharedString::from(room.code.clone())),
                        ),
                )
                .child(
                    div()
                        .px_2()
                        .py_0p5()
                        .rounded(theme::r_pill())
                        .bg(if root.debar.is_host {
                            theme::accent()
                        } else {
                            theme::panel_3()
                        })
                        .text_size(px(10.0))
                        .font_family(theme::font_mono())
                        .font_weight(FontWeight::BOLD)
                        .text_color(if root.debar.is_host {
                            theme::accent_ink()
                        } else {
                            theme::ink()
                        })
                        .child(SharedString::from(role_lbl)),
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
                        .text_size(px(11.0))
                        .font_family(theme::font_mono())
                        .text_color(sync_col)
                        .child(SharedString::from(sync_lbl)),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(SharedString::from(format!(
                            "{} {}",
                            root.debar.listener_count(),
                            root.bi("pendengar", "listening")
                        ))),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(
                    div()
                        .id("debar-copy-code")
                        .flex_1()
                        .h(px(28.0))
                        .rounded(theme::r_md())
                        .bg(theme::panel_3())
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .hover(|s| s.opacity(0.88))
                        .on_click(cx.listener(move |this, _, _w, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                code_copy.clone(),
                            ));
                            this.show_toast(
                                format!(
                                    "{} {}",
                                    this.bi("Kode disalin:", "Code copied:"),
                                    code_copy
                                ),
                                ToastKind::Ok,
                            );
                        }))
                        .child(root.bi("Salin Kode", "Copy Code")),
                )
                .when(
                    !root.debar.is_host && matches!(root.debar.conn, DebarConn::Drift(_)),
                    |el| {
                        el.child(
                            div()
                                .id("debar-resync")
                                .h(px(28.0))
                                .px_2p5()
                                .rounded(theme::r_md())
                                .bg(theme::accent())
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::accent_ink())
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.debar_manual_resync(cx);
                                }))
                                .child("Resync"),
                        )
                    },
                )
                .child(
                    div()
                        .id("debar-leave")
                        .h(px(28.0))
                        .px_2p5()
                        .rounded(theme::r_md())
                        .bg(theme::danger().opacity(0.16))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::danger())
                        .hover(|s| s.bg(theme::danger().opacity(0.24)))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.debar_leave_room(cx);
                        }))
                        .child(if root.debar.is_host {
                            root.bi("Tutup", "Close")
                        } else {
                            root.bi("Keluar", "Leave")
                        }),
                ),
        );

    wrap = wrap.child(header_card);

    // 2. Sub-tab: Obrolan | Antrean | Peserta.
    let sub = root.debar.sub_tab;
    let subtabs = div()
        .w_full()
        .flex()
        .flex_row()
        .gap_1()
        .child(
            pill_btn(
                "debar-sub-chat",
                root.bi("Obrolan", "Chat"),
                sub == DebarSubTab::Chat,
            )
            .on_click(cx.listener(|this, _, _w, cx| {
                this.debar.sub_tab = DebarSubTab::Chat;
                this.debar.unread_count = 0;
                cx.notify();
            })),
        )
        .child(
            pill_btn(
                "debar-sub-queue",
                &format!("{} ({})", root.bi("Antrean", "Queue"), room.queue.len()),
                sub == DebarSubTab::Queue,
            )
            .on_click(cx.listener(|this, _, _w, cx| {
                this.debar.sub_tab = DebarSubTab::Queue;
                cx.notify();
            })),
        )
        .child(
            pill_btn(
                "debar-sub-members",
                &format!(
                    "{} ({})",
                    root.bi("Peserta", "Peers"),
                    root.debar.listener_count()
                ),
                sub == DebarSubTab::Members,
            )
            .on_click(cx.listener(|this, _, _w, cx| {
                this.debar.sub_tab = DebarSubTab::Members;
                cx.notify();
            })),
        );

    wrap = wrap.child(subtabs);

    // 3. Isi sub-tab aktif.
    match sub {
        DebarSubTab::Chat => wrap.child(render_chat(root, window, cx)),
        DebarSubTab::Queue => wrap.child(render_shared_queue(root, &room, window, cx)),
        DebarSubTab::Members => wrap.child(render_members(root, &room)),
    }
}

fn render_lobby(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    let logged_in = root.auth.masuk();
    let join_focused = root.debar.join_focus.is_focused(window);
    let busy = root.debar.busy;

    let mut box_el = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .w_full()
                .p_3()
                .rounded(theme::r_lg())
                .bg(theme::panel_2())
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_size(theme::ts_title())
                        .font_family(theme::font_display())
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme::ink())
                        .child("Debar · Dengar Bareng"),
                )
                .child(
                    div()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(root.bi(
                            "Putar musik bareng teman secara sinkron. Buat kode ruang 6 karakter atau gabung ke ruang temanmu.",
                            "Listen together in sync. Host a 6-char room code or join a friend's room.",
                        )),
                )
                .when(!logged_in, |el| {
                    el.child(
                        div()
                            .p_2()
                            .rounded(theme::r_md())
                            .bg(theme::accent_soft())
                            .text_size(theme::ts_label())
                            .font_family(theme::font_body())
                            .text_color(theme::accent_text())
                            .child(root.bi(
                                "Masuk dulu lewat menu akun di kanan atas untuk membuat atau gabung ruang Debar.",
                                "Sign in via the top-right account menu to host or join a Debar room.",
                            )),
                    )
                })
                .when(logged_in, |el| {
                    el.child(
                        div()
                            .id("debar-create-btn")
                            .w_full()
                            .h(px(34.0))
                            .rounded(theme::r_md())
                            .bg(theme::accent())
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(theme::ts_meta())
                            .font_family(theme::font_body())
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme::accent_ink())
                            .hover(|s| s.opacity(0.9))
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.debar_create_room(cx);
                            }))
                            .child(if busy {
                                root.bi("Membuka ruang…", "Opening room…")
                            } else {
                                root.bi("Buat Ruang Debar", "Create Debar Room")
                            }),
                    )
                }),
        )
        .child(
            div()
                .w_full()
                .p_3()
                .rounded(theme::r_lg())
                .bg(theme::panel_2())
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_size(theme::ts_label())
                        .font_family(theme::font_body())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .child(root.bi("Gabung dengan kode", "Join with code")),
                )
                .child(
                    div()
                        .id("debar-join-field")
                        .w_full()
                        .h(px(34.0))
                        .px_2p5()
                        .rounded(theme::r_md())
                        .bg(theme::panel())
                        .border_1()
                        .border_color(if join_focused {
                            theme::accent()
                        } else {
                            theme::line()
                        })
                        .flex()
                        .items_center()
                        .font_family(theme::font_mono())
                        .text_size(theme::ts_meta())
                        .track_focus(&root.debar.join_focus)
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                this.debar.join_focus.focus(window);
                                cx.notify();
                            }),
                        )
                        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                            let h = bidang_teks::ketik(
                                &mut this.debar.join_input,
                                &mut this.debar.join_caret,
                                &ev.keystroke,
                                64,
                                cx,
                            );
                            match h {
                                bidang_teks::Hasil::Kirim => {
                                    this.debar_join_room(cx);
                                }
                                bidang_teks::Hasil::Batal => {
                                    this.root_focus.focus(window);
                                }
                                bidang_teks::Hasil::Lanjut => {}
                            }
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .child(bidang_teks::isi(
                            cx.entity().clone(),
                            &root.debar.join_input,
                            root.debar.join_caret,
                            join_focused,
                            Rc::clone(&root.debar.join_tampil),
                            "KST-7X9",
                            |r| Some((&mut r.debar.join_input, &mut r.debar.join_caret)),
                        )),
                )
                .child(
                    div()
                        .id("debar-join-btn")
                        .w_full()
                        .h(px(32.0))
                        .rounded(theme::r_md())
                        .bg(theme::panel_3())
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(theme::ts_meta())
                        .font_family(theme::font_body())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .hover(|s| s.opacity(0.88))
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.debar_join_room(cx);
                        }))
                        .child(root.bi("Gabung Ruang", "Join Room")),
                ),
        );

    if let Some(err) = &root.debar.error {
        box_el = box_el.child(
            div()
                .w_full()
                .p_2p5()
                .rounded(theme::r_md())
                .bg(theme::danger().opacity(0.14))
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .text_color(theme::danger())
                .child(SharedString::from(err.clone())),
        );
    }

    box_el
}

fn render_chat(root: &Root, window: &Window, cx: &mut Context<Root>) -> Div {
    let chat_focused = root.debar.chat_focus.is_focused(window);

    // Quick stamps 4 tombol.
    let mut stamps = div().w_full().flex().flex_row().flex_wrap().gap_1();
    for (idx, &(code, text)) in QUICK_STAMPS.iter().enumerate() {
        stamps = stamps.child(
            div()
                .id(SharedString::from(format!("debar-stamp-{idx}")))
                .cursor_pointer()
                .px_2()
                .py_1()
                .rounded(theme::r_pill())
                .bg(theme::panel_2())
                .hover(|s| s.bg(theme::accent_soft()).text_color(theme::accent_text()))
                .text_size(px(10.5))
                .font_family(theme::font_mono())
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::muted())
                .on_click(cx.listener(move |this, _, _w, cx| {
                    this.debar_send_stamp(code, text, cx);
                }))
                .child(code),
        );
    }

    // Daftar pesan (terbaru di bawah, maks 40 tampil terakhir agar tetap ringan).
    let mut log = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1p5()
        .p_2()
        .rounded(theme::r_md())
        .bg(theme::panel_2())
        .min_h(px(160.0));

    if root.debar.messages.is_empty() {
        log = log.child(
            div()
                .py_6()
                .text_center()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(root.bi(
                    "Belum ada pesan. Kirim stamp atau sapa temanmu!",
                    "No messages yet. Send a stamp or say hi!",
                )),
        );
    } else {
        let start = root.debar.messages.len().saturating_sub(40);
        for msg in &root.debar.messages[start..] {
            if msg.kind == "sys" {
                log = log.child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded(theme::r_sm())
                        .bg(theme::panel())
                        .text_size(px(11.0))
                        .font_family(theme::font_mono())
                        .text_color(theme::muted())
                        .child(SharedString::from(format!("[SYS] {}", msg.body))),
                );
            } else {
                log = log.child(
                    div()
                        .px_2()
                        .py_1p5()
                        .rounded(theme::r_sm())
                        .bg(if msg.kind == "stamp" {
                            theme::accent_soft()
                        } else {
                            theme::panel()
                        })
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_family(theme::font_body())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::ink())
                                        .child(SharedString::from(msg.author.clone())),
                                )
                                .when_some(msg.stamp_code.clone(), |el, st| {
                                    el.child(
                                        div()
                                            .px_1p5()
                                            .rounded(theme::r_sm())
                                            .bg(theme::accent())
                                            .text_size(px(9.5))
                                            .font_family(theme::font_mono())
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::accent_ink())
                                            .child(SharedString::from(st)),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .text_color(theme::ink().opacity(0.9))
                                .child(SharedString::from(msg.body.clone())),
                        ),
                );
            }
        }
    }

    // Input kirim pesan.
    let input_row = div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .child(
            div()
                .id("debar-chat-field")
                .flex_1()
                .min_w(px(0.0))
                .h(px(32.0))
                .px_2p5()
                .rounded(theme::r_md())
                .bg(theme::panel_2())
                .border_1()
                .border_color(if chat_focused {
                    theme::accent()
                } else {
                    theme::line()
                })
                .flex()
                .items_center()
                .font_family(theme::font_body())
                .text_size(theme::ts_label())
                .track_focus(&root.debar.chat_focus)
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        this.debar.chat_focus.focus(window);
                        cx.notify();
                    }),
                )
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                    let h = bidang_teks::ketik(
                        &mut this.debar.chat_input,
                        &mut this.debar.chat_caret,
                        &ev.keystroke,
                        kaset_core::debar::MAX_CHAT_LEN,
                        cx,
                    );
                    match h {
                        bidang_teks::Hasil::Kirim => {
                            this.debar_send_chat(cx);
                        }
                        bidang_teks::Hasil::Batal => {
                            this.root_focus.focus(window);
                        }
                        bidang_teks::Hasil::Lanjut => {}
                    }
                    cx.stop_propagation();
                    cx.notify();
                }))
                .child(bidang_teks::isi(
                    cx.entity().clone(),
                    &root.debar.chat_input,
                    root.debar.chat_caret,
                    chat_focused,
                    Rc::clone(&root.debar.chat_tampil),
                    root.bi("Tulis pesan…", "Write a message…"),
                    |r| Some((&mut r.debar.chat_input, &mut r.debar.chat_caret)),
                )),
        )
        .child(
            div()
                .id("debar-chat-send")
                .flex_none()
                .h(px(32.0))
                .px_3()
                .rounded(theme::r_md())
                .bg(theme::accent())
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .font_weight(FontWeight::BOLD)
                .text_color(theme::accent_ink())
                .hover(|s| s.opacity(0.9))
                .on_click(cx.listener(|this, _, _w, cx| {
                    this.debar_send_chat(cx);
                }))
                .child(root.bi("Kirim", "Send")),
        );

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .child(stamps)
        .child(log)
        .child(input_row)
}

fn render_shared_queue(
    root: &Root,
    room: &kaset_core::debar::DebarRoom,
    window: &Window,
    cx: &mut Context<Root>,
) -> Div {
    let can_add = root.debar.is_host || room.queue_open;
    let search_focused = root.debar.queue_search_focus.is_focused(window);
    let mut wrap = div().w_full().flex().flex_col().gap_2().child(
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .text_size(theme::ts_label())
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child(if room.queue_open {
                        root.bi("Izin antrean: Bebas", "Queue: Open")
                    } else {
                        root.bi("Izin antrean: Kunci", "Queue: Locked")
                    }),
            )
            .when(root.debar.is_host, |el| {
                el.child(
                    div()
                        .id("debar-toggle-qopen")
                        .cursor_pointer()
                        .px_2()
                        .py_0p5()
                        .rounded(theme::r_pill())
                        .bg(theme::panel_2())
                        .hover(|s| s.bg(theme::panel_3()))
                        .text_size(px(11.0))
                        .font_family(theme::font_body())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::ink())
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.debar_toggle_queue_open(cx);
                        }))
                        .child(if room.queue_open {
                            root.bi("Kunci", "Lock")
                        } else {
                            root.bi("Buka", "Unlock")
                        }),
                )
            }),
    );

    if can_add {
        // Kotak cari lagu langsung di dalam tab Antrean Debar.
        let search_row = div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap_1p5()
            .child(
                div()
                    .id("debar-q-search-field")
                    .track_focus(&root.debar.queue_search_focus)
                    .flex_1()
                    .min_w(px(0.0))
                    .h(px(32.0))
                    .px_2p5()
                    .rounded(theme::r_md())
                    .bg(theme::panel_2())
                    .border_1()
                    .border_color(if search_focused {
                        theme::accent()
                    } else {
                        theme::line()
                    })
                    .cursor_text()
                    .flex()
                    .items_center()
                    .text_size(theme::ts_label())
                    .font_family(theme::font_body())
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.debar.queue_search_focus.focus(window);
                            this.debar
                                .queue_search_caret
                                .koreksi(&this.debar.queue_search_input);
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        cx.stop_propagation();
                        use crate::text_input::{self, Aksi};
                        match text_input::kunci(
                            &mut this.debar.queue_search_input,
                            &mut this.debar.queue_search_caret,
                            &ev.keystroke,
                            120,
                        ) {
                            Aksi::Batal => {
                                this.debar.queue_search_input.clear();
                                this.debar.queue_search_caret = text_input::Caret::default();
                                this.debar.queue_search_results.clear();
                                this.root_focus.focus(window);
                            }
                            Aksi::Kirim => {
                                this.debar_search_queue_tracks(cx);
                                return;
                            }
                            Aksi::Salin(t) | Aksi::Potong(t) => {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(t));
                            }
                            Aksi::Tempel => {
                                if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) {
                                    text_input::sisip(
                                        &mut this.debar.queue_search_input,
                                        &mut this.debar.queue_search_caret,
                                        t.trim(),
                                        120,
                                    );
                                }
                            }
                            Aksi::Berubah | Aksi::Diam => {}
                        }
                        cx.notify();
                    }))
                    .child(bidang_teks::isi(
                        cx.entity().clone(),
                        &root.debar.queue_search_input,
                        root.debar.queue_search_caret,
                        search_focused,
                        Rc::clone(&root.debar.queue_search_tampil),
                        root.bi("Cari lagu untuk antrean…", "Search track to queue…"),
                        |r| {
                            Some((
                                &mut r.debar.queue_search_input,
                                &mut r.debar.queue_search_caret,
                            ))
                        },
                    )),
            )
            .when(!root.debar.queue_search_input.is_empty(), |el| {
                el.child(
                    div()
                        .id("debar-q-search-clear")
                        .flex_none()
                        .w(px(28.0))
                        .h(px(32.0))
                        .rounded(theme::r_md())
                        .bg(theme::panel_2())
                        .hover(|s| s.bg(theme::panel_3()))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(theme::ts_label())
                        .text_color(theme::muted())
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.debar.queue_search_input.clear();
                            this.debar.queue_search_caret = crate::text_input::Caret::default();
                            this.debar.queue_search_results.clear();
                            this.debar.queue_search_loading = false;
                            cx.notify();
                        }))
                        .child("×"),
                )
            })
            .child(
                div()
                    .id("debar-q-search-go")
                    .flex_none()
                    .h(px(32.0))
                    .px_2p5()
                    .rounded(theme::r_md())
                    .bg(theme::accent())
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(theme::ts_label())
                    .font_family(theme::font_body())
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::accent_ink())
                    .hover(|s| s.opacity(0.9))
                    .on_click(cx.listener(|this, _, _w, cx| {
                        this.debar_search_queue_tracks(cx);
                    }))
                    .child(root.bi("Cari", "Find")),
            );

        wrap = wrap.child(search_row);

        if root.debar.queue_search_loading {
            wrap = wrap.child(
                div()
                    .w_full()
                    .px_2()
                    .py_1()
                    .text_size(px(11.0))
                    .font_family(theme::font_body())
                    .text_color(theme::muted())
                    .child(root.bi("Mencari lagu…", "Searching tracks…")),
            );
        } else if !root.debar.queue_search_results.is_empty() {
            let mut list_box = div()
                .w_full()
                .p_2()
                .rounded(theme::r_md())
                .bg(theme::panel_2())
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_family(theme::font_body())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::muted())
                        .child(root.bi(
                            "Hasil pencarian · klik + untuk antrekan",
                            "Search results · click + to queue",
                        )),
                );
            for (idx, trk) in root.debar.queue_search_results.iter().enumerate() {
                let row_clone = trk.clone();
                list_box = list_box.child(
                    div()
                        .w_full()
                        .px_2()
                        .py_1()
                        .rounded(theme::r_sm())
                        .bg(theme::panel())
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_family(theme::font_body())
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::ink())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .line_clamp(1)
                                        .child(SharedString::from(trk.title.clone())),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .font_family(theme::font_body())
                                        .text_color(theme::muted())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .line_clamp(1)
                                        .child(SharedString::from(trk.artist.clone())),
                                ),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("debar-qres-add-{idx}")))
                                .flex_none()
                                .h(px(24.0))
                                .px_2()
                                .rounded(theme::r_pill())
                                .bg(theme::accent())
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::accent_ink())
                                .hover(|s| s.opacity(0.9))
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    this.debar_enqueue_track(row_clone.clone(), cx);
                                }))
                                .child("+"),
                        ),
                );
            }
            wrap = wrap.child(list_box);
        } else if root.debar.queue_search_input.trim().is_empty() && !root.home_recent.is_empty() {
            // Quick-pick 4 lagu terakhir dari riwayat pengguna.
            let mut qp = div()
                .w_full()
                .p_2()
                .rounded(theme::r_md())
                .bg(theme::panel_2())
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_family(theme::font_body())
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::muted())
                        .child(root.bi(
                            "Tambah cepat (baru diputar) · atau klik ••• pada lagu mana saja",
                            "Quick add (recent) · or use ••• on any track",
                        )),
                );
            for (idx, trk) in root.home_recent.iter().take(4).enumerate() {
                let row_clone = trk.clone();
                qp = qp.child(
                    div()
                        .w_full()
                        .px_2()
                        .py_1()
                        .rounded(theme::r_sm())
                        .bg(theme::panel())
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_family(theme::font_body())
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::ink())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .line_clamp(1)
                                        .child(SharedString::from(trk.title.clone())),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_family(theme::font_body())
                                        .text_color(theme::muted())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .line_clamp(1)
                                        .child(SharedString::from(trk.artist.clone())),
                                ),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("debar-qp-add-{idx}")))
                                .flex_none()
                                .h(px(22.0))
                                .px_2()
                                .rounded(theme::r_pill())
                                .bg(theme::panel_3())
                                .hover(|s| s.bg(theme::accent()).text_color(theme::accent_ink()))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme::ink())
                                .on_click(cx.listener(move |this, _, _w, cx| {
                                    this.debar_enqueue_track(row_clone.clone(), cx);
                                }))
                                .child("+"),
                        ),
                );
            }
            wrap = wrap.child(qp);
        }
    }

    if room.queue.is_empty() {
        return wrap.child(
            div()
                .w_full()
                .p_4()
                .rounded(theme::r_md())
                .bg(theme::panel_2())
                .text_center()
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(root.bi("Antrean bersama masih kosong.", "Shared queue is empty.")),
        );
    }

    for (idx, item) in room.queue.iter().enumerate() {
        let uid_play = item.uid.clone();
        let uid_del = item.uid.clone();
        wrap = wrap.child(
            div()
                .w_full()
                .p_2()
                .rounded(theme::r_md())
                .bg(theme::panel_2())
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_1p5()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::ink())
                                .child(SharedString::from(format!("{}. {}", idx + 1, item.title))),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(10.5))
                                .font_family(theme::font_mono())
                                .text_color(theme::muted())
                                .child(SharedString::from(format_duration(item.duration_ms))),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_1()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .text_size(px(11.0))
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .child(SharedString::from(format!(
                                    "{} · + {}",
                                    item.artist, item.added_by
                                ))),
                        )
                        .when(root.debar.is_host, |el| {
                            el.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("debar-qplay-{idx}")))
                                            .cursor_pointer()
                                            .px_2()
                                            .py_0p5()
                                            .rounded(theme::r_sm())
                                            .bg(theme::accent())
                                            .text_size(px(10.5))
                                            .font_family(theme::font_body())
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::accent_ink())
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.debar_host_play_queued(&uid_play, cx);
                                            }))
                                            .child(root.bi("Putar", "Play")),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("debar-qdel-{idx}")))
                                            .cursor_pointer()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded(theme::r_sm())
                                            .bg(theme::danger().opacity(0.16))
                                            .text_size(px(10.5))
                                            .text_color(theme::danger())
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.debar_host_remove_queued(&uid_del, cx);
                                            }))
                                            .child("×"),
                                    ),
                            )
                        }),
                ),
        );
    }

    wrap
}

fn render_members(root: &Root, room: &kaset_core::debar::DebarRoom) -> Div {
    let mut wrap = div().w_full().flex().flex_col().gap_1p5();
    if root.debar.members.is_empty() {
        return wrap.child(
            div()
                .w_full()
                .p_3()
                .rounded(theme::r_md())
                .bg(theme::panel_2())
                .text_size(theme::ts_label())
                .font_family(theme::font_body())
                .text_color(theme::muted())
                .child(SharedString::from(format!("Host: {}", room.host_name))),
        );
    }
    for m in &root.debar.members {
        let is_host = m.user_id == room.host_user_id;
        wrap = wrap.child(
            div()
                .w_full()
                .px_2p5()
                .py_2()
                .rounded(theme::r_md())
                .bg(theme::panel_2())
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .min_w(px(0.0))
                        .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(theme::ok()))
                        .child(
                            div()
                                .text_size(theme::ts_label())
                                .font_family(theme::font_body())
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::ink())
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .line_clamp(1)
                                .child(SharedString::from(m.callsign.clone())),
                        ),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_row()
                        .gap_1()
                        .when(is_host, |el| {
                            el.child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(theme::r_sm())
                                    .bg(theme::accent())
                                    .text_size(px(9.5))
                                    .font_family(theme::font_mono())
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::accent_ink())
                                    .child("HOST"),
                            )
                        })
                        .when(m.is_dev, |el| {
                            el.child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(theme::r_sm())
                                    .bg(theme::panel_3())
                                    .text_size(px(9.5))
                                    .font_family(theme::font_mono())
                                    .text_color(theme::accent_text())
                                    .child("DEV"),
                            )
                        }),
                ),
        );
    }
    wrap
}
