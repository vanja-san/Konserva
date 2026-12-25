#![cfg_attr(windows, windows_subsystem = "windows")]
// A few shared helpers (Java import, mod helpers, icons) exist for completeness.
#![allow(dead_code)]
mod api;
mod components;
mod app;
mod events;
mod i18n;
mod icons;
mod installer;
mod java;
mod launch;
mod log;
mod model;
mod mods;
mod paths;
mod process;
mod properties;
mod server_ops;
mod single;
mod store;
mod theme;
mod tray;
mod update;
mod upnp;

use paths::Paths;

fn main() {
    let paths = Paths::init();
    if let Err(e) = paths.ensure_dirs() {
        // Nothing to log to yet; eframe will still start with in-memory defaults.
        eprintln!("failed to create data directories: {e}");
    }
    log::init(&paths.log_file());
    log::info(
        "main",
        format!("Konserva {} starting in {}", model::APP_VERSION, paths.root().display()),
    );

    // Only one instance: a second launch focuses the existing window and exits.
    if !single::acquire() {
        log::info("main", "another instance is already running; focusing it");
        single::focus_existing();
        return;
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(single::WINDOW_TITLE)
            .with_inner_size([theme::WINDOW_WIDTH, theme::WINDOW_HEIGHT])
            .with_min_inner_size([theme::WINDOW_MIN_WIDTH, theme::WINDOW_MIN_HEIGHT])
            .with_decorations(false)
            .with_resizable(true),
        ..Default::default()
    };

    let result = eframe::run_native(
        single::WINDOW_TITLE,
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    );
    if let Err(e) = result {
        log::error("main", format!("eframe failed: {e}"));
    }
    log::info("main", "Konserva exiting");
}
