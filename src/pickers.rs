//! Native Windows file and folder dialogs through `windows-pickers`.
//! The dialog is owned by the GPUI window, so it opens modal over it.

use std::path::PathBuf;

use gpui::Window;
use raw_window_handle::RawWindowHandle;
use windows_core::init_sta;
use windows_pickers::{FolderPicker, OpenFilePicker};

/// Raw HWND of a GPUI window, or null when it is not available.
pub fn hwnd(window: &Window) -> *mut core::ffi::c_void {
    match raw_window_handle::HasWindowHandle::window_handle(window) {
        Ok(handle) => match handle.as_raw() {
            RawWindowHandle::Win32(win32) => win32.hwnd.get() as *mut core::ffi::c_void,
            _ => std::ptr::null_mut(),
        },
        Err(_) => std::ptr::null_mut(),
    }
}

/// Runs a native picker on its own STA thread. A modal dialog pumps messages,
/// so showing it inside the GPUI event handler would let the app's background
/// tasks run while the app state is still borrowed, which aborts the process.
fn spawn_picker<T: Send + 'static>(
    show: impl FnOnce(*mut core::ffi::c_void) -> Option<T> + Send + 'static,
    hwnd: usize,
    on_done: impl FnOnce(Option<T>) + Send + 'static,
) {
    std::thread::spawn(move || {
        let picked = if init_sta().is_ok() {
            show(hwnd as *mut core::ffi::c_void)
        } else {
            None
        };
        on_done(picked);
    });
}

/// Shows the native folder picker without blocking the UI thread.
/// `on_done` runs on the picker thread; send the result to the UI with a channel.
pub fn pick_folder_async(
    hwnd: usize,
    title: String,
    on_done: impl FnOnce(Option<PathBuf>) + Send + 'static,
) {
    spawn_picker(
        move |hwnd| {
            FolderPicker::new()
                .title(title)
                .show_for_hwnd(hwnd)
                .ok()
                .flatten()
        },
        hwnd,
        on_done,
    );
}

/// Shows the native open-file dialog with one extension filter, off the UI thread.
pub fn pick_file_async(
    hwnd: usize,
    title: String,
    filter_name: String,
    extension: String,
    on_done: impl FnOnce(Option<PathBuf>) + Send + 'static,
) {
    spawn_picker(
        move |hwnd| {
            OpenFilePicker::new()
                .title(title)
                .filter_extensions(filter_name, [extension])
                .filter_all()
                .show_for_hwnd(hwnd)
                .ok()
                .flatten()
        },
        hwnd,
        on_done,
    );
}
