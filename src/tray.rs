//! Notification-area icon (system tray) implemented with `Shell_NotifyIconW`.
//! A hidden message-only window on its own thread owns the icon and its popup menu.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    Open,
    Exit,
}

#[derive(Debug, Clone)]
struct TrayTexts {
    open: String,
    status: String,
    exit: String,
    tooltip: String,
}

impl Default for TrayTexts {
    fn default() -> Self {
        Self {
            open: "Open Konserva".to_string(),
            status: "Servers: 0, running: 0".to_string(),
            exit: "Exit".to_string(),
            tooltip: "Konserva — Minecraft Server Manager".to_string(),
        }
    }
}

fn events() -> &'static Mutex<VecDeque<TrayEvent>> {
    static EVENTS: OnceLock<Mutex<VecDeque<TrayEvent>>> = OnceLock::new();
    EVENTS.get_or_init(|| Mutex::new(VecDeque::new()))
}

fn texts() -> &'static Mutex<TrayTexts> {
    static TEXTS: OnceLock<Mutex<TrayTexts>> = OnceLock::new();
    TEXTS.get_or_init(|| Mutex::new(TrayTexts::default()))
}

fn repaint_slot() -> &'static OnceLock<Box<dyn Fn() + Send + Sync>> {
    static REPAINT: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
    &REPAINT
}

fn push_event(event: TrayEvent) {
    if let Ok(mut queue) = events().lock() {
        queue.push_back(event);
    }
    if let Some(repaint) = repaint_slot().get() {
        repaint();
    }
}

/// Drains pending tray clicks/menu commands.
pub fn take_events() -> Vec<TrayEvent> {
    events()
        .lock()
        .map(|mut queue| queue.drain(..).collect())
        .unwrap_or_default()
}

/// Starts the tray thread. Safe to call once.
pub fn start(notify: crate::notify::Notify) {
    let _ = repaint_slot().set(Box::new(move || notify()));
    #[cfg(windows)]
    {
        static STARTED: std::sync::Once = std::sync::Once::new();
        STARTED.call_once(|| {
            let _ = std::thread::Builder::new()
                .name("konserva-tray".to_string())
                .spawn(|| {
                    if let Err(e) = imp::run() {
                        crate::log::warn("tray", format!("tray thread failed: {e}"));
                    }
                });
        });
    }
}

/// Shows or hides the tray icon.
pub fn set_enabled(enabled: bool) {
    if imp::set_enabled(enabled) {
        imp::post_refresh(imp::WM_TRAY_ENABLE);
    }
}

/// Updates the localized menu labels, status line and tooltip.
pub fn set_texts(open: &str, status: &str, exit: &str, tooltip: &str) {
    let changed = {
        let mut guard = match texts().lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if guard.open == open
            && guard.status == status
            && guard.exit == exit
            && guard.tooltip == tooltip
        {
            false
        } else {
            guard.open = open.to_string();
            guard.status = status.to_string();
            guard.exit = exit.to_string();
            guard.tooltip = tooltip.to_string();
            true
        }
    };
    if changed {
        imp::post_refresh(imp::WM_TRAY_REFRESH);
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
        Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
        DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW, IDI_APPLICATION, LoadIconW,
        MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, RegisterClassW, SetForegroundWindow,
        TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage,
        UnregisterClassW, WM_APP, WM_COMMAND, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
        WM_NULL, WM_RBUTTONUP, WNDCLASSW, WS_POPUP,
    };

    pub const WM_TRAY: u32 = WM_APP + 1;
    pub const WM_TRAY_REFRESH: u32 = WM_APP + 2;
    pub const WM_TRAY_ENABLE: u32 = WM_APP + 3;
    const WM_APP_ICON: u32 = WM_APP + 4;

    const CMD_OPEN: usize = 1;
    const CMD_EXIT: usize = 2;
    const ICON_UID: u32 = 1;

    static HWND: AtomicIsize = AtomicIsize::new(0);
    static ENABLED: AtomicBool = AtomicBool::new(false);
    static ADDED: AtomicBool = AtomicBool::new(false);
    static FOCUS_MESSAGE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

    /// Message sent by a second app launch to ask this instance to show its window.
    fn focus_message() -> u32 {
        let known = FOCUS_MESSAGE.load(Ordering::Relaxed);
        if known != 0 {
            return known;
        }
        let msg = unsafe {
            let name = wide(crate::single::FOCUS_MESSAGE_NAME);
            windows_sys::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW(name.as_ptr())
        };
        FOCUS_MESSAGE.store(msg, Ordering::Relaxed);
        msg
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn set_enabled(enabled: bool) -> bool {
        let prev = ENABLED.swap(enabled, Ordering::Relaxed);
        prev != enabled
    }

    pub fn post_refresh(msg: u32) {
        let hwnd = HWND.load(Ordering::Relaxed) as HWND;
        if !hwnd.is_null() {
            unsafe {
                PostMessageW(hwnd, msg, 0, 0);
            }
        }
    }

    fn read_texts() -> super::TrayTexts {
        super::texts().lock().map(|t| t.clone()).unwrap_or_default()
    }

    fn load_app_icon(hinstance: *mut c_void) -> *mut c_void {
        unsafe {
            // Resource id 1 is the application icon added by build.rs.
            let icon = LoadIconW(hinstance, std::ptr::without_provenance::<u16>(1));
            if !icon.is_null() {
                icon
            } else {
                LoadIconW(std::ptr::null_mut(), IDI_APPLICATION)
            }
        }
    }

    fn build_icon_data(hwnd: HWND, icon: *mut c_void, tip: &str, flags: u32) -> NOTIFYICONDATAW {
        unsafe {
            let mut data: NOTIFYICONDATAW = std::mem::zeroed();
            data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = hwnd;
            data.uID = ICON_UID;
            data.uFlags = flags;
            data.uCallbackMessage = WM_TRAY;
            data.hIcon = icon;
            let tip = wide(tip);
            let n = tip.len().min(data.szTip.len().saturating_sub(1));
            data.szTip[..n].copy_from_slice(&tip[..n]);
            data
        }
    }

    fn refresh_icon(hwnd: HWND) {
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let icon = load_app_icon(instance);
            let texts = read_texts();
            let enabled = ENABLED.load(Ordering::Relaxed);
            let added = ADDED.load(Ordering::Relaxed);
            if enabled {
                if !added {
                    let data = build_icon_data(
                        hwnd,
                        icon,
                        &texts.tooltip,
                        NIF_MESSAGE | NIF_ICON | NIF_TIP,
                    );
                    if Shell_NotifyIconW(NIM_ADD, &data) != 0 {
                        ADDED.store(true, Ordering::Relaxed);
                    }
                } else {
                    let data = build_icon_data(hwnd, icon, &texts.tooltip, NIF_TIP);
                    Shell_NotifyIconW(NIM_MODIFY, &data);
                }
            } else if added {
                let data = build_icon_data(hwnd, icon, "", 0);
                Shell_NotifyIconW(NIM_DELETE, &data);
                ADDED.store(false, Ordering::Relaxed);
            }
        }
    }

    fn show_menu(hwnd: HWND) {
        unsafe {
            let texts = read_texts();
            let open: Vec<u16> = wide(&texts.open);
            let status: Vec<u16> = wide(&texts.status);
            let exit: Vec<u16> = wide(&texts.exit);
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            AppendMenuW(menu, MF_STRING, CMD_OPEN, open.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, status.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(menu, MF_STRING, CMD_EXIT, exit.as_ptr());

            let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            // Required quirk: without foreground the menu does not close on outside clicks.
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                pt.x,
                pt.y,
                0,
                hwnd,
                std::ptr::null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            if cmd == CMD_OPEN as i32 {
                super::push_event(super::TrayEvent::Open);
            } else if cmd == CMD_EXIT as i32 {
                super::push_event(super::TrayEvent::Exit);
            }
        }
    }

    unsafe extern "system" fn wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let focus = focus_message();
        if focus != 0 && msg == focus {
            super::push_event(super::TrayEvent::Open);
            return 0;
        }
        match msg {
            WM_TRAY => {
                let mouse = lparam as u32;
                if mouse == WM_LBUTTONUP || mouse == WM_LBUTTONDBLCLK {
                    super::push_event(super::TrayEvent::Open);
                } else if mouse == WM_RBUTTONUP || mouse == WM_CONTEXTMENU {
                    show_menu(hwnd);
                }
                0
            }
            WM_TRAY_REFRESH | WM_TRAY_ENABLE | WM_APP_ICON => {
                refresh_icon(hwnd);
                0
            }
            WM_COMMAND => {
                let id = wparam & 0xffff;
                if id == CMD_OPEN {
                    super::push_event(super::TrayEvent::Open);
                } else if id == CMD_EXIT {
                    super::push_event(super::TrayEvent::Exit);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    pub fn run() -> Result<(), String> {
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let class_name = wide(crate::single::TRAY_WINDOW_CLASS);
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: instance,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);
            let title = wide("Konserva Tray");
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            );
            if hwnd.is_null() {
                return Err("CreateWindowExW failed".to_string());
            }
            HWND.store(hwnd as isize, Ordering::Relaxed);
            // Apply state that was set before the window existed.
            if ENABLED.load(Ordering::Relaxed) {
                refresh_icon(hwnd);
            }

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            DestroyWindow(hwnd);
            UnregisterClassW(class_name.as_ptr(), instance);
            let _ = FindWindowW;
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    pub const WM_TRAY: u32 = 0;
    pub const WM_TRAY_REFRESH: u32 = 0;
    pub const WM_TRAY_ENABLE: u32 = 0;
    pub fn set_enabled(_enabled: bool) -> bool {
        false
    }
    pub fn post_refresh(_msg: u32) {}
    pub fn run() -> Result<(), String> {
        Ok(())
    }
}
