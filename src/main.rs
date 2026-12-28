#![cfg_attr(windows, windows_subsystem = "windows")]
mod api;
mod app;
mod components;
mod events;
mod i18n;
mod icons;
mod installer;
mod java;
mod launch;
mod log;
mod model;
mod mods;
mod notify;
mod paths;
mod pickers;
mod process;
mod properties;
mod server_ops;
mod single;
mod store;
mod theme;
mod tray;
mod update;
mod updater;
mod upnp;

use gpui::{AppContext as _, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;
use paths::Paths;

fn main() {
    if updater::run_if_requested() {
        return;
    }
    let paths = Paths::init();
    if let Err(e) = paths.ensure_dirs() {
        eprintln!("failed to create data directories: {e}");
    }
    log::init(&paths.log_file());
    log::info(
        "main",
        format!(
            "Konserva {} starting in {}",
            model::APP_VERSION,
            paths.root().display()
        ),
    );
    update::cleanup_stale_helper();

    // Only one instance: a second launch focuses the existing window and exits.
    if !single::acquire() {
        log::info("main", "another instance is already running; focusing it");
        single::focus_existing();
        return;
    }

    application().run(|cx: &mut gpui::App| {
        gpui_base::init(cx);
        cx.set_global(gpui_base::TooltipDefaults::new());
        let bounds = Bounds::centered(
            None,
            size(px(theme::WINDOW_WIDTH), px(theme::WINDOW_HEIGHT)),
            cx,
        );
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(
                    px(theme::WINDOW_MIN_WIDTH),
                    px(theme::WINDOW_MIN_HEIGHT),
                )),
                titlebar: Some(TitlebarOptions {
                    title: Some(single::WINDOW_TITLE.into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| app::App::new(window, cx)),
        )
        .detach();
        cx.activate(true);
    });
    log::info("main", "Konserva exiting");
}
