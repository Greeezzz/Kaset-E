//! Integrasi jendela khusus Windows: ikon titlebar/taskbar dan tombol titlebar.

#[cfg(target_os = "windows")]
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};

#[cfg(target_os = "windows")]
use gpui::Window;

#[cfg(target_os = "windows")]
use crate::titlebar::{aksi_saat_lepas, tombol_jendela, Aksi};

/// WndProc gpui yang dibungkus subclass di bawah.
#[cfg(target_os = "windows")]
static ORIG_WNDPROC: AtomicIsize = AtomicIsize::new(0);
/// Kode hit-test tombol yang sedang ditekan (`0` = tidak ada).
#[cfg(target_os = "windows")]
static DITEKAN: AtomicU32 = AtomicU32::new(0);

/// Pasang ikon resource `.exe` (ID 1) langsung ke HWND. GPUI membuat window
/// class sendiri dan tidak selalu mewarisi ikon executable, jadi titlebar,
/// Alt+Tab, dan taskbar perlu `WM_SETICON` eksplisit.
#[cfg(target_os = "windows")]
pub(crate) fn pasang_icon_jendela(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED,
        WM_SETICON,
    };

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(w) = handle.as_raw() else {
        return;
    };
    let hwnd = w.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    // MAKEINTRESOURCEW(1): resource ikon pertama di app.rc.
    let nama = std::ptr::without_provenance::<u16>(1);
    unsafe {
        for (tipe, ukuran) in [(ICON_BIG, 0), (ICON_SMALL, 0)] {
            let icon = LoadImageW(
                std::ptr::null_mut(),
                nama,
                IMAGE_ICON,
                ukuran,
                ukuran,
                LR_DEFAULTSIZE | LR_SHARED,
            );
            if !icon.is_null() {
                SendMessageW(hwnd, WM_SETICON, tipe as usize, icon as isize);
            }
        }
    }
}

/// Tombol `_` `□` `×` dikerjakan sendiri, tanpa lewat gpui 0.2.2 (yang
/// menelan `WM_NCLBUTTONDOWN` tombol titlebar) dan tanpa bergantung pada loop
/// pelacakan modal `DefWindowProcW`:
///
/// - hit-test dijawab langsung oleh Windows (benar di semua skala DPI, dan
///   Snap Layouts Windows 11 tetap muncul),
/// - aksi dikirim sebagai `WM_SYSCOMMAND` saat tombol mouse dilepas.
///
/// Geser dan klik ganda di area titlebar tidak disentuh.
#[cfg(target_os = "windows")]
unsafe extern "system" fn wndproc_titlebar(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, IsZoomed, PostMessageW, SC_CLOSE, SC_MAXIMIZE,
        SC_MINIMIZE, SC_RESTORE, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_NCHITTEST, WM_NCLBUTTONDBLCLK,
        WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_SYSCOMMAND, WNDPROC,
    };

    match msg {
        WM_NCHITTEST => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
            let hit = wparam as u32;
            if tombol_jendela(hit) {
                DITEKAN.store(hit, Ordering::SeqCst);
                return 0;
            }
            DITEKAN.store(0, Ordering::SeqCst);
        }
        WM_NCLBUTTONUP => {
            let ditekan = DITEKAN.swap(0, Ordering::SeqCst);
            let maksimal = unsafe { IsZoomed(hwnd) } != 0;
            if let Some(aksi) = aksi_saat_lepas(ditekan, wparam as u32, maksimal) {
                let perintah = match aksi {
                    Aksi::Minimize => SC_MINIMIZE,
                    Aksi::Maximize => SC_MAXIMIZE,
                    Aksi::Restore => SC_RESTORE,
                    Aksi::Tutup => SC_CLOSE,
                };
                unsafe { PostMessageW(hwnd, WM_SYSCOMMAND, perintah as usize, 0) };
                return 0;
            }
        }
        // Ditekan di tombol lalu dilepas di dalam jendela: batal.
        WM_LBUTTONDOWN | WM_LBUTTONUP => DITEKAN.store(0, Ordering::SeqCst),
        _ => {}
    }

    let orig = ORIG_WNDPROC.load(Ordering::SeqCst);
    let my_proc = wndproc_titlebar as *const () as isize;
    if orig != 0 && orig != my_proc {
        let proc_fn: WNDPROC = unsafe { std::mem::transmute(orig) };
        unsafe { CallWindowProcW(proc_fn, hwnd, msg, wparam, lparam) }
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn pasang_hook_titlebar(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowLongPtrW, GWLP_WNDPROC};

    if ORIG_WNDPROC.load(Ordering::SeqCst) != 0 {
        return;
    }
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(w) = handle.as_raw() else {
        return;
    };
    let hwnd = w.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    let my_proc = wndproc_titlebar as *const () as isize;
    let prev = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, my_proc) };
    if prev != 0 && prev != my_proc {
        ORIG_WNDPROC.store(prev, Ordering::SeqCst);
    }
}
