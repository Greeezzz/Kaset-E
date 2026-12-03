//! Integrasi OS: System Tray + SMTC/media keys (Windows), dengan bridge
//! channel dua arah ke event loop GPUI. Di OS lain semua fungsi jadi no-op.

use std::sync::mpsc::{Receiver, Sender, TryRecvError};

/// Perintah yang datang dari tray / tombol media sistem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsEvent {
    PlayPause,
    Play,
    Pause,
    Next,
    Previous,
    Stop,
    ShowWindow,
    Quit,
}

/// Status playback ringkas untuk tray/SMTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsPlayback {
    Playing,
    Paused,
    Stopped,
}

/// Pembaruan dari UI ke OS. Dikirim hanya saat lagu/status berubah.
#[derive(Debug, Clone)]
pub struct OsUpdate {
    pub title: String,
    pub artist: String,
    pub cover_path: Option<String>,
    pub duration_ms: Option<u64>,
    pub playback: OsPlayback,
    pub position_ms: u64,
    pub tooltip: String,
}

pub struct OsBridge {
    rx: Receiver<OsEvent>,
    tx: Sender<OsUpdate>,
    /// Sinyal berhenti ke thread pump Win32 (hanya Windows).
    quit: Option<Sender<()>>,
}

impl OsBridge {
    /// Ambil semua perintah OS yang menunggu (non-blocking).
    pub fn poll(&self) -> Vec<OsEvent> {
        let mut out = Vec::new();
        loop {
            match self.rx.try_recv() {
                Ok(ev) => out.push(ev),
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
        out
    }

    pub fn send(&self, upd: OsUpdate) {
        let _ = self.tx.send(upd);
    }
}

impl Drop for OsBridge {
    fn drop(&mut self) {
        if let Some(q) = &self.quit {
            let _ = q.send(());
        }
    }
}

#[cfg(target_os = "windows")]
pub fn start() -> Option<OsBridge> {
    windows_impl::start()
}

#[cfg(not(target_os = "windows"))]
pub fn start() -> Option<OsBridge> {
    tracing::info!("integrasi tray/SMTC hanya tersedia di Windows — dilewati");
    None
}

/// Angkat jendela utama Kaset ke depan (Win32, tanpa perlu handle GPUI).
#[cfg(target_os = "windows")]
pub fn bring_to_front() {
    windows_impl::bring_to_front();
}

#[cfg(not(target_os = "windows"))]
pub fn bring_to_front() {}

// ===================== Windows =====================

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::*;
    use std::ffi::c_void;
    use std::time::Duration;

    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIconBuilder, TrayIconEvent};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, EnumWindows, GetWindowTextW, IsWindowVisible, PeekMessageW,
        SetForegroundWindow, ShowWindow, TranslateMessage, MSG, PM_REMOVE, SW_RESTORE,
    };

    const ICON_PNG: &[u8] = include_bytes!("../../../src-tauri/icons/32x32.png");

    fn decode_icon() -> Option<Icon> {
        let img = image::load_from_memory(ICON_PNG).ok()?.to_rgba8();
        let (w, h) = img.dimensions();
        Icon::from_rgba(img.into_raw(), w, h).ok()
    }

    pub fn start() -> Option<OsBridge> {
        let (event_tx, event_rx) = std::sync::mpsc::channel::<OsEvent>();
        let (update_tx, update_rx) = std::sync::mpsc::channel::<OsUpdate>();
        let (quit_tx, quit_rx) = std::sync::mpsc::channel::<()>();

        let spawned = std::thread::Builder::new()
            .name("kaset-os".into())
            .spawn(move || pump(event_tx, update_rx, quit_rx));

        match spawned {
            Ok(_) => Some(OsBridge {
                rx: event_rx,
                tx: update_tx,
                quit: Some(quit_tx),
            }),
            Err(e) => {
                tracing::warn!(error = %e, "gagal membuat thread integrasi OS");
                None
            }
        }
    }

    fn pump(event_tx: Sender<OsEvent>, update_rx: Receiver<OsUpdate>, quit_rx: Receiver<()>) {
        let menu = Menu::new();
        let (id_buka, id_toggle, id_next, id_prev, id_keluar) = (
            "kaset.buka",
            "kaset.putar",
            "kaset.berikut",
            "kaset.sebelum",
            "kaset.keluar",
        );
        let items = [
            MenuItem::with_id(id_buka, "Buka Kaset", true, None),
            MenuItem::with_id(id_toggle, "Putar / Jeda", true, None),
            MenuItem::with_id(id_next, "Berikutnya", true, None),
            MenuItem::with_id(id_prev, "Sebelumnya", true, None),
            MenuItem::with_id(id_keluar, "Keluar", true, None),
        ];
        let _ = menu.append_items(&[
            &items[0],
            &PredefinedMenuItem::separator(),
            &items[1],
            &items[2],
            &items[3],
            &PredefinedMenuItem::separator(),
            &items[4],
        ]);

        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Kaset — Standby")
            .with_menu_on_left_click(false);
        if let Some(icon) = decode_icon() {
            builder = builder.with_icon(icon);
        }
        let tray = match builder.build() {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!(error = %e, "gagal membuat tray icon — aplikasi tetap jalan");
                return;
            }
        };

        // SMTC memakai HWND milik tray (window tersembunyi di thread ini).
        let mut smtc = match souvlaki::MediaControls::new(souvlaki::PlatformConfig {
            display_name: "Kaset",
            dbus_name: "kaset",
            hwnd: Some(tray.window_handle() as *mut c_void),
        }) {
            Ok(mut c) => {
                let tx = event_tx.clone();
                if let Err(e) = c.attach(move |ev| {
                    use souvlaki::MediaControlEvent as M;
                    let mapped = match ev {
                        M::Play => Some(OsEvent::Play),
                        M::Pause => Some(OsEvent::Pause),
                        M::Toggle => Some(OsEvent::PlayPause),
                        M::Next => Some(OsEvent::Next),
                        M::Previous => Some(OsEvent::Previous),
                        M::Stop => Some(OsEvent::Stop),
                        M::Raise => Some(OsEvent::ShowWindow),
                        M::Quit => Some(OsEvent::Quit),
                        _ => None,
                    };
                    if let Some(m) = mapped {
                        let _ = tx.send(m);
                    }
                }) {
                    tracing::warn!(error = %e, "SMTC attach gagal");
                }
                Some(c)
            }
            Err(e) => {
                tracing::warn!(error = %e, "SMTC tidak tersedia — media keys tetap via tray");
                None
            }
        };

        let mut msg: MSG = unsafe { std::mem::zeroed() };
        let mut jalan = true;
        while jalan {
            unsafe {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            // Menu tray.
            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                let mapped = match ev.id.0.as_str() {
                    "kaset.buka" => Some(OsEvent::ShowWindow),
                    "kaset.putar" => Some(OsEvent::PlayPause),
                    "kaset.berikut" => Some(OsEvent::Next),
                    "kaset.sebelum" => Some(OsEvent::Previous),
                    "kaset.keluar" => Some(OsEvent::Quit),
                    _ => None,
                };
                if let Some(m) = mapped {
                    let _ = event_tx.send(m);
                }
            }

            // Klik ikon tray.
            while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
                if let TrayIconEvent::Click { button, .. }
                | TrayIconEvent::DoubleClick { button, .. } = ev
                {
                    if button == tray_icon::MouseButton::Left {
                        let _ = event_tx.send(OsEvent::ShowWindow);
                    }
                }
            }

            // Pembaruan dari UI.
            loop {
                match update_rx.try_recv() {
                    Ok(upd) => {
                        let _ = tray.set_tooltip(Some(&upd.tooltip));
                        if let Some(c) = smtc.as_mut() {
                            let cover = upd.cover_path.as_deref();
                            let _ = c.set_metadata(souvlaki::MediaMetadata {
                                title: Some(&upd.title),
                                artist: Some(&upd.artist),
                                cover_url: cover,
                                duration: upd.duration_ms.map(Duration::from_millis),
                                ..Default::default()
                            });
                            let playback = match upd.playback {
                                OsPlayback::Playing => souvlaki::MediaPlayback::Playing {
                                    progress: Some(souvlaki::MediaPosition(Duration::from_millis(
                                        upd.position_ms,
                                    ))),
                                },
                                OsPlayback::Paused => souvlaki::MediaPlayback::Paused {
                                    progress: Some(souvlaki::MediaPosition(Duration::from_millis(
                                        upd.position_ms,
                                    ))),
                                },
                                OsPlayback::Stopped => souvlaki::MediaPlayback::Stopped,
                            };
                            let _ = c.set_playback(playback);
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        jalan = false;
                        break;
                    }
                }
            }

            if quit_rx.try_recv().is_ok() {
                jalan = false;
            }
            std::thread::sleep(Duration::from_millis(40));
        }

        drop(smtc);
        drop(tray);
        tracing::info!("thread integrasi OS berhenti");
    }

    unsafe extern "system" fn cari_window(hwnd: *mut c_void, _l: isize) -> i32 {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut buf = [0u16; 128];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len <= 0 {
            return 1;
        }
        let judul = String::from_utf16_lossy(&buf[..len as usize]);
        if judul.starts_with("Kaset") && !judul.starts_with("Kaset —") {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
            return 0;
        }
        1
    }

    pub fn bring_to_front() {
        unsafe {
            EnumWindows(Some(cari_window), 0);
        }
    }
}
