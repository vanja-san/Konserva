//! Windows-only helpers: single instance check, bringing the main window to
//! the front, and applying the embedded icon to the window.

#[cfg(windows)]
use std::ffi::c_void;

pub const WINDOW_TITLE: &str = "Konserva Manager";

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Creates the single-instance mutex. Returns `false` when another instance
/// already holds it.
pub fn acquire() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
        use windows_sys::Win32::System::Threading::CreateMutexW;

        let name = wide("Global\\Konserva.Rust.SingleInstance-9d2f6b7c");
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if handle.is_null() {
            return true;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            return false;
        }
        // Keep the handle for the lifetime of the process; the OS releases it on exit.
        let _ = handle;
        true
    }
    #[cfg(not(windows))]
    {
        true
    }
}

fn find_main_window() -> isize {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
        let title = wide(WINDOW_TITLE);
        FindWindowW(std::ptr::null(), title.as_ptr()) as isize
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// Restores and focuses the running instance's window.
pub fn focus_existing() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
        };
        let hwnd = find_main_window() as *mut c_void;
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_RESTORE);
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
        }
    }
}

/// Hides the window from the taskbar and Alt-Tab; the process stays alive in the tray.
pub fn hide_window(window: &gpui::Window) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
        let hwnd = crate::pickers::hwnd(window);
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
    let _ = window;
}

/// Brings this instance's window to the foreground (used by the tray icon).
pub fn focus_window() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
        };
        let hwnd = find_main_window() as *mut c_void;
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_SHOW);
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
}

/// Sets the window icon (taskbar + Alt-Tab) from the embedded exe resource.
/// Returns `true` once the window was found and updated.
pub fn apply_window_icon() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, ICON_BIG, ICON_SMALL, LR_DEFAULTCOLOR, LoadImageW, SM_CXICON,
            SM_CXSMICON, SM_CYICON, SM_CYSMICON, SendMessageW, WM_SETICON, IMAGE_ICON,
        };
        let hwnd = find_main_window() as *mut c_void;
        if hwnd.is_null() {
            return false;
        }
        let instance = GetModuleHandleW(std::ptr::null());
        // Resource id 1 is the application icon added by winresource in build.rs.
        let icon_id = 1usize as windows_sys::core::PCWSTR;
        let big = LoadImageW(
            instance,
            icon_id,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXICON),
            GetSystemMetrics(SM_CYICON),
            LR_DEFAULTCOLOR,
        );
        let small = LoadImageW(
            instance,
            icon_id,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_DEFAULTCOLOR,
        );
        if !big.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, big as isize);
        }
        if !small.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, small as isize);
        }
        true
    }
    #[cfg(not(windows))]
    {
        false
    }
}
