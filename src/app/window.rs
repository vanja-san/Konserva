use egui::ViewportCommand;

use super::App;
use crate::model::MinimizeToTrayMode;
use crate::tray::{self, TrayEvent};

impl App {
    /// Handles tray commands, close-to-tray and minimize-to-tray.
    pub(super) fn handle_window_events(&mut self, ctx: &egui::Context) {
        for ev in tray::take_events() {
            match ev {
                TrayEvent::Open => {
                    self.in_tray = false;
                    self.restored_at = ctx.input(|i| i.time);
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                    crate::single::focus_window();
                }
                TrayEvent::Exit => {
                    self.exiting = true;
                    self.processes.shutdown_all();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }

        let mode = self.config.minimize_to_tray_mode;
        if ctx.input(|i| i.viewport().close_requested()) && !self.exiting {
            if matches!(mode, MinimizeToTrayMode::OnClose | MinimizeToTrayMode::Always) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.hide_to_tray(ctx);
            }
        }

        let now = ctx.input(|i| i.time);
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if minimized && !self.in_tray && now - self.restored_at > 0.6 {
            if matches!(mode, MinimizeToTrayMode::OnMinimize | MinimizeToTrayMode::Always) {
                self.hide_to_tray(ctx);
            }
        }

        // Keep the tray icon and its localized labels in sync with the app state.
        let total = self.servers.len();
        let running = self.processes.running_count();
        tray::set_enabled(mode != MinimizeToTrayMode::None);
        let key = (total, running, self.lang, mode);
        if self.tray_key != Some(key) {
            self.tray_key = Some(key);
            let lang = self.lang;
            let status = crate::i18n::t_fmt(
                lang,
                "tray_status",
                &[&total.to_string(), &running.to_string()],
            );
            let tooltip = if running > 0 {
                format!(
                    "Konserva — {}/{} {}",
                    running,
                    total,
                    crate::i18n::t(lang, "status_running").to_lowercase()
                )
            } else {
                crate::i18n::t(lang, "tray_tooltip").to_string()
            };
            tray::set_texts(
                crate::i18n::t(lang, "tray_open"),
                &status,
                crate::i18n::t(lang, "tray_exit"),
                &tooltip,
            );
        }

        // While hidden, keep polling so tray clicks are handled promptly.
        if self.in_tray {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    fn hide_to_tray(&mut self, ctx: &egui::Context) {
        if self.in_tray {
            return;
        }
        self.in_tray = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }
}
