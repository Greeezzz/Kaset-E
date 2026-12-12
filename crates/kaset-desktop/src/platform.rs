//! Integrasi jendela khusus Windows: ikon titlebar/taskbar dan perbaikan hook titlebar Win10.

use std::sync::atomic::Ordering;

use gpui::Window;

/// Subclass Win32 WndProc untuk memperbaiki bug gpui 0.2.2 di Windows 10:
/// gpui mencegat `WM_NCLBUTTONDOWN` untuk `HTMINBUTTON`/`HTMAXBUTTON`/`HTCLOSE`
/// bahkan pada titlebar native (`hide_title_bar == false`), sehingga tombol
/// minimize/maximize/close tidak merespons klik. Meneruskannya langsung ke
/// `DefWindowProcW` mengembalikan perilaku tombol native Windows 10.
#[cfg(target_os = "windows")]
static ORIG_WNDPROC: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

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

#[cfg(target_os = "windows")]
unsafe extern "system" fn wndproc_titlebar_fix(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, WM_NCLBUTTONDOWN,
        WNDPROC,
    };

    if msg == WM_NCLBUTTONDOWN
        && matches!(wparam as u32, HTMINBUTTON | HTMAXBUTTON | HTCLOSE)
    {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let orig = ORIG_WNDPROC.load(Ordering::SeqCst);
    let my_proc = wndproc_titlebar_fix as *const () as isize;
    if orig != 0 && orig != my_proc {
        let proc_fn: WNDPROC = unsafe { std::mem::transmute(orig) };
        unsafe { CallWindowProcW(proc_fn, hwnd, msg, wparam, lparam) }
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn pasang_hook_titlebar_win10(window: &Window) {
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
    let my_proc = wndproc_titlebar_fix as *const () as isize;
    let prev = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, my_proc) };
    if prev != 0 && prev != my_proc {
        ORIG_WNDPROC.store(prev, Ordering::SeqCst);
    }
}
