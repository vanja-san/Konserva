//! Windows-only helpers: single instance check, bringing the main window to
//! the front, and applying the embedded icon to the window.

#[cfg(windows)]
use std::ffi::c_void;

pub const WINDOW_TITLE: &str = "Konserva Manager";

/// Name of the message-only tray window class; the running instance listens on it.
#[cfg(windows)]
pub const TRAY_WINDOW_CLASS: &str = "KonservaTrayWindow";
/// Registered window message that asks the running instance to show its window.
#[cfg(windows)]
pub const FOCUS_MESSAGE_NAME: &str = "Konserva.FocusInstance";

#[cfg(windows)]
static MAIN_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Remembers this process's main window so focus and icon calls skip `FindWindowW`.
pub fn register_main_hwnd(window: &gpui::Window) {
    #[cfg(windows)]
    {
        let hwnd = crate::pickers::hwnd(window) as isize;
        if hwnd != 0 {
            MAIN_HWND.store(hwnd, std::sync::atomic::Ordering::Relaxed);
        }
    }
    let _ = window;
}

/// Shows a native error box when the app cannot continue. Exits the process.
pub fn show_fatal_error(message: &str) -> ! {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        let text = wide(message);
        let caption = wide("Konserva");
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
    std::process::exit(1);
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
    {
        let known = MAIN_HWND.load(std::sync::atomic::Ordering::Relaxed);
        if known != 0 {
            return known;
        }
        // Fallback for calls made before the window was registered.
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;
            let title = wide(WINDOW_TITLE);
            FindWindowW(std::ptr::null(), title.as_ptr()) as isize
        }
    }
    #[cfg(not(windows))]
    {
        0
    }
}

/// Restores and focuses the running instance's window.
/// A second launch posts a message to the first instance's tray window;
/// the old title lookup stays as a fallback.
pub fn focus_existing() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            FindWindowW, PostMessageW, RegisterWindowMessageW, SW_RESTORE, SW_SHOW,
            SetForegroundWindow, ShowWindow,
        };
        let class = wide(TRAY_WINDOW_CLASS);
        let tray_hwnd = FindWindowW(class.as_ptr(), std::ptr::null());
        if !tray_hwnd.is_null() {
            let name = wide(FOCUS_MESSAGE_NAME);
            let msg = RegisterWindowMessageW(name.as_ptr());
            if msg != 0 {
                PostMessageW(tray_hwnd, msg, 0, 0);
                return;
            }
        }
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
        use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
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
            SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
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
            GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW,
            SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON, SendMessageW, WM_SETICON,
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
