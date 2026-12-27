//! Login Email OTP 6 digit (D2) — UI tipis di atas `kaset-core::auth`.
//!
//! Semua panggilan Supabase, validasi, dan parsing sesi ada di core. Modul ini
//! hanya menyimpan langkah dialog dan meneruskan hasil lewat `AuthEvent`.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, Context, Div, SharedString};

use kaset_core::auth as core_auth;
use kaset_core::auth::SupabaseAuth;

use crate::auth_sync::{self, AuthEvent};
use crate::{theme, ui, Root};

const COOLDOWN: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tahap {
    Email,
    Kode,
}

pub struct OtpState {
    pub email: String,
    pub kode: String,
    pub tahap: Tahap,
    pub busy: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub kirim_pada: Option<Instant>,
}

impl OtpState {
    fn baru() -> Self {
        Self {
            email: String::new(),
            kode: String::new(),
            tahap: Tahap::Email,
            busy: false,
            error: None,
            notice: None,
            kirim_pada: None,
        }
    }

    /// Sisa cooldown kirim ulang dalam detik (0 = boleh kirim).
    pub fn sisa_cooldown(&self) -> u64 {
        self.kirim_pada
            .map(|t| COOLDOWN.saturating_sub(t.elapsed()).as_secs())
            .unwrap_or(0)
    }
}

impl Root {
    pub fn otp_buka(&mut self, cx: &mut Context<Self>) {
        self.profile_menu = false;
        self.otp = Some(OtpState::baru());
        cx.notify();
    }

    pub fn otp_tutup(&mut self, cx: &mut Context<Self>) {
        self.otp = None;
        cx.notify();
    }

    /// Minta kode ke Supabase; berjalan di thread terpisah.
    pub fn otp_kirim(&mut self, cx: &mut Context<Self>) {
        let bahasa = self.bahasa_aktif();
        let Some(st) = self.otp.as_mut() else { return };
        if st.busy {
            return;
        }
        let email = st.email.trim().to_string();
        if !core_auth::email_valid(&email) {
            st.error = Some(
                ui::bi(
                    bahasa,
                    "Email tidak valid. Periksa lagi penulisannya.",
                    "Invalid email address. Please double-check.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        st.busy = true;
        st.error = None;
        st.notice = Some(ui::bi(bahasa, "Mengirim kode…", "Sending code…").into());
        let (tx, rx) = mpsc::channel();
        self.auth_rx = Some(rx);
        let gen = auth_sync::auth_gen_sekarang();
        std::thread::spawn(move || {
            let hasil = blok(async move {
                let klien = SupabaseAuth::kaset().map_err(|e| e.to_string())?;
                klien.kirim_otp(&email).await.map_err(|e| e.to_string())
            });
            if !auth_sync::auth_gen_aktif(gen) {
                return;
            }
            match hasil {
                Ok(()) => {
                    let _ = tx.send(AuthEvent::OtpTerkirim { gen });
                }
                Err(e) => {
                    let _ = tx.send(AuthEvent::OtpGagal { gen, msg: e });
                }
            }
        });
        cx.notify();
    }

    /// Tukar kode 6 digit menjadi sesi Supabase standar.
    pub fn otp_verifikasi(&mut self, cx: &mut Context<Self>) {
        let bahasa = self.bahasa_aktif();
        let Some(st) = self.otp.as_mut() else { return };
        if st.busy {
            return;
        }
        let email = st.email.trim().to_string();
        let kode = core_auth::normalisasi_kode(&st.kode);
        if !core_auth::email_valid(&email) {
            st.error = Some(ui::bi(bahasa, "Email tidak valid.", "Invalid email address.").into());
            cx.notify();
            return;
        }
        if !core_auth::kode_valid(&kode) {
            st.error = Some(
                ui::bi(
                    bahasa,
                    "Kode harus 6 digit angka.",
                    "Code must be 6 digits.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        st.busy = true;
        st.error = None;
        st.notice = Some(ui::bi(bahasa, "Memverifikasi kode…", "Verifying code…").into());
        let (tx, rx) = mpsc::channel();
        self.auth_rx = Some(rx);
        let gen = auth_sync::auth_gen_naik();
        std::thread::spawn(move || {
            let hasil = blok(async move {
                let klien = SupabaseAuth::kaset().map_err(|e| e.to_string())?;
                klien
                    .verifikasi_otp(&email, &kode)
                    .await
                    .map_err(|e| e.to_string())
            });
            if !auth_sync::auth_gen_aktif(gen) {
                return;
            }
            match hasil {
                Ok(sesi) => {
                    // Skema sama dengan Google: refresh_session & sync_now
                    // langsung memakai file ini tanpa cabang khusus.
                    if let Err(e) = auth_sync::simpan_session_untuk_gen(&sesi, gen) {
                        let _ = tx.send(AuthEvent::OtpGagal { gen, msg: e });
                        return;
                    }
                    let _ = tx.send(AuthEvent::Login {
                        gen,
                        session: Box::new(sesi),
                    });
                }
                Err(e) => {
                    let _ = tx.send(AuthEvent::OtpGagal { gen, msg: e });
                }
            }
        });
        cx.notify();
    }

    pub fn otp_ganti_email(&mut self, cx: &mut Context<Self>) {
        if let Some(st) = self.otp.as_mut() {
            st.tahap = Tahap::Email;
            st.kode.clear();
            st.error = None;
            st.notice = None;
            st.busy = false;
            st.kirim_pada = None;
        }
        cx.notify();
    }
}

fn blok<T>(fut: impl std::future::Future<Output = T>) -> T {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime OTP");
    rt.block_on(fut)
}

/// Ketikan keyboard untuk dialog OTP. Dipanggil dari handler root sebelum
/// overlay lain supaya email/kode selalu bisa diketik.
pub fn ketik(root: &mut Root, ks: &gpui::Keystroke, cx: &mut Context<Root>) {
    let Some((busy, tahap)) = root.otp.as_ref().map(|s| (s.busy, s.tahap)) else {
        return;
    };
    if busy {
        return;
    }
    if ks.key == "escape" {
        root.otp = None;
        cx.notify();
        return;
    }
    if ks.key == "enter" {
        match tahap {
            Tahap::Email => root.otp_kirim(cx),
            Tahap::Kode => root.otp_verifikasi(cx),
        }
        return;
    }
    if ks.key == "backspace" {
        if let Some(st) = root.otp.as_mut() {
            match tahap {
                Tahap::Email => {
                    st.email.pop();
                }
                Tahap::Kode => {
                    st.kode.pop();
                }
            }
        }
        cx.notify();
        return;
    }
    if ks.modifiers.control && ks.key == "v" {
        if let Some(teks) = cx.read_from_clipboard().and_then(|i| i.text()) {
            if let Some(st) = root.otp.as_mut() {
                match tahap {
                    Tahap::Email => st.email.push_str(teks.trim()),
                    Tahap::Kode => {
                        for c in teks.chars().filter(|c| c.is_ascii_digit()).take(6) {
                            if st.kode.len() < 6 {
                                st.kode.push(c);
                            }
                        }
                    }
                }
            }
            cx.notify();
        }
        return;
    }
    let Some(ch) = ks
        .key_char
        .as_deref()
        .and_then(|t| t.chars().next())
        .filter(|c| !c.is_control() && !ks.modifiers.control && !ks.modifiers.alt)
    else {
        return;
    };
    if let Some(st) = root.otp.as_mut() {
        match tahap {
            Tahap::Email if ch.is_ascii() && st.email.len() < 254 => st.email.push(ch),
            Tahap::Kode if ch.is_ascii_digit() && st.kode.len() < 6 => st.kode.push(ch),
            _ => {}
        }
    }
    cx.notify();
}

pub fn render(root: &Root, cx: &mut Context<Root>) -> gpui::Stateful<Div> {
    let Some(st) = root.otp.as_ref() else {
        return div().id("otp-none");
    };

    let input = |teks: &str, placeholder: &str| {
        div()
            .px_3()
            .py_2()
            .bg(theme::bg())
            .border_1()
            .border_color(theme::line())
            .text_sm()
            .font_family(theme::font_body())
            .text_color(if teks.is_empty() {
                theme::muted()
            } else {
                theme::ink()
            })
            .child(SharedString::from(if teks.is_empty() {
                placeholder.to_string()
            } else {
                teks.to_string()
            }))
    };

    let mut langkah = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .child(match st.tahap {
                    Tahap::Email => root.bi("Langkah 1 · Masukkan email", "Step 1 · Enter email"),
                    Tahap::Kode => root.bi(
                        "Langkah 2 · Masukkan kode 6 digit",
                        "Step 2 · Enter 6-digit code",
                    ),
                }),
        )
        .child(match st.tahap {
            Tahap::Email => input(&st.email, root.bi("nama@email.com", "name@email.com")),
            Tahap::Kode => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::font_body())
                        .text_color(theme::muted())
                        .child(SharedString::from(format!(
                            "{} {}",
                            root.bi("Kode dikirim ke", "Code sent to"),
                            st.email
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .text_2xl()
                                .font_family(theme::font_mono())
                                .text_color(theme::accent_text())
                                .child(SharedString::from(if st.kode.is_empty() {
                                    "______".to_string()
                                } else {
                                    st.kode.clone()
                                })),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .child(root.bi(
                                    "6 angka · Enter untuk verifikasi",
                                    "6 digits · Enter to verify",
                                )),
                        ),
                ),
        });

    if let Some(err) = &st.error {
        langkah = langkah.child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::danger())
                .child(SharedString::from(err.clone())),
        );
    } else if let Some(n) = st.notice.as_ref().filter(|_| st.busy) {
        langkah = langkah.child(
            div()
                .text_xs()
                .font_family(theme::font_mono())
                .text_color(theme::muted())
                .child(SharedString::from(n.clone())),
        );
    }

    let sisa = st.sisa_cooldown();
    let tombol = match st.tahap {
        Tahap::Email => div().flex().flex_row().gap_2().child(ui::tombol_kb(
            ui::primary(
                "otp-kirim",
                if st.busy {
                    root.bi("Mengirim…", "Sending…")
                } else {
                    root.bi("Kirim kode", "Send code")
                },
            ),
            root,
            ui::Lapisan::Modal,
            ui::Ukur::PRIMARY,
            cx,
            |this, _w, cx| this.otp_kirim(cx),
        )),
        Tahap::Kode => div()
            .flex()
            .flex_row()
            .gap_2()
            .flex_wrap()
            .child(ui::tombol_kb(
                ui::primary(
                    "otp-verif",
                    if st.busy {
                        root.bi("Memeriksa…", "Verifying…")
                    } else {
                        root.bi("Verifikasi", "Verify")
                    },
                ),
                root,
                ui::Lapisan::Modal,
                ui::Ukur::PRIMARY,
                cx,
                |this, _w, cx| this.otp_verifikasi(cx),
            ))
            .child(ui::tombol_kb(
                ui::ghost(
                    "otp-ulang",
                    if sisa > 0 {
                        format!("{} ({sisa}s)", root.bi("Kirim ulang", "Resend"))
                    } else {
                        root.bi("Kirim ulang", "Resend").to_string()
                    },
                ),
                root,
                ui::Lapisan::Modal,
                ui::Ukur::GHOST,
                cx,
                |this, _w, cx| {
                    if this
                        .otp
                        .as_ref()
                        .map(|s| s.sisa_cooldown() == 0)
                        .unwrap_or(false)
                    {
                        this.otp_kirim(cx);
                    }
                },
            ))
            .child(ui::tombol_kb(
                ui::ghost("otp-ganti", root.bi("Ganti email", "Change email")),
                root,
                ui::Lapisan::Modal,
                ui::Ukur::GHOST,
                cx,
                |this, _w, cx| this.otp_ganti_email(cx),
            )),
    };

    div()
        .id("otp-backdrop")
        .absolute()
        .inset_0()
        .bg(gpui::rgba(0x00000088))
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_mouse_up(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .id("otp-card")
                .w(px(420.0))
                .rounded(theme::r_panel())
                .overflow_hidden()
                .flex()
                .flex_col()
                .bg(theme::panel_2())
                .border_1()
                .border_color(theme::line())
                .shadow_lg()
                .child(
                    div()
                        .px_4()
                        .py_3()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .border_b_1()
                        .border_color(theme::line())
                        .child(
                            div()
                                .text_size(theme::ts_title())
                                .font_family(theme::font_display())
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::ink())
                                .child(root.bi("Masuk via Email (OTP)", "Sign in with Email (OTP)")),
                        )
                        .child(ui::tombol_kb(
                            ui::ghost("otp-x", "×"),
                            root,
                            ui::Lapisan::Modal,
                            ui::Ukur::GHOST,
                            cx,
                            |this, _w, cx| this.otp_tutup(cx),
                        )),
                )
                .child(
                    div()
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(langkah)
                        .child(ui::divider())
                        .child(tombol)
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::font_body())
                                .text_color(theme::muted())
                                .child(root.bi(
                                    "Kode berlaku ±1 jam. Cek folder spam bila belum masuk.",
                                    "Code valid for ~1 hour. Check your spam folder if not received.",
                                )),
                        ),
                ),
        )
}
