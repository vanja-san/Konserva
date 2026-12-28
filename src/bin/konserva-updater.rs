//! `konserva-updater.exe` — self-update helper.
//! Works only when started by the main application (see `src/updater.rs`).

#![cfg_attr(windows, windows_subsystem = "windows")]

#[path = "../log.rs"]
mod log;
#[path = "../updater.rs"]
mod updater;

fn main() {
    updater::main_entry();
}
