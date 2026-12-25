use std::time::Duration;

use egui::ViewportCommand;

use super::screens::Note;
use super::{App, ToastKind};
use crate::events::BgMsg;
use crate::i18n::{t, t_fmt};
use crate::process::LineKind;
use crate::store;

impl App {
    /// Drains background task messages; called once per frame.
    pub(super) fn poll_background(&mut self, ctx: &egui::Context) {
        self.processes.tick(self.lang);
        while let Ok(msg) = self.bg_rx.try_recv() {
            match msg {
                BgMsg::McVersions(res) => {
                    self.create_form.versions_loading = false;
                    match res {
                        Ok(list) => {
                            self.create_form.mc_versions = list;
                            self.pick_default_mc_version();
                        }
                        Err(e) => {
                            crate::log::warn("api", format!("failed to load MC versions: {e}"));
                            self.create_form.versions_requested = false;
                            self.create_form.error =
                                Some(t(self.lang, "err_download_failed").to_string());
                        }
                    }
                }
                BgMsg::LoaderVersions { loader, mc, result } => {
                    let current = (
                        self.create_form.loader_type(),
                        self.create_form.mc_version.clone(),
                    );
                    if current.0 != loader || current.1 != mc {
                        continue;
                    }
                    self.create_form.loader_loading = false;
                    match result {
                        Ok(list) => {
                            self.create_form.loader_versions = list;
                            if self.create_form.loader_version.is_empty() {
                                if let Some(first) = self.create_form.loader_versions.first() {
                                    self.create_form.loader_version = first.clone();
                                }
                            }
                        }
                        Err(e) => {
                            crate::log::warn(
                                "api",
                                format!("failed to load loader versions: {e}"),
                            );
                            self.create_form.loader_versions.clear();
                        }
                    }
                }
                BgMsg::InstallProgress { line, percent } => {
                    if let Some(install) = self.create_form.install.as_mut() {
                        install.status = line;
                        if let Some(p) = percent {
                            install.percent = p.clamp(0.0, 100.0);
                        }
                    }
                }
                BgMsg::InstallDone(result) => self.finish_install(ctx, result),
                BgMsg::ImportDone(result) => self.finish_import(ctx, result),
                BgMsg::ProcReady { id, pid } => {
                    self.processes.handle_ready(&id, pid, self.lang);
                }
                BgMsg::ProcError { id, pid, key } => {
                    if self.processes.handle_error(&id, pid) {
                        let msg = t(self.lang, key);
                        self.push_toast(ctx, ToastKind::Error, msg);
                    }
                }
                BgMsg::ProcPlayers { id, pid, players } => {
                    self.processes.handle_players(&id, pid, players);
                }
                BgMsg::ProcExited {
                    id,
                    pid,
                    code,
                    error_lines,
                } => {
                    self.on_process_exited(ctx, &id, pid, code, &error_lines);
                }
                BgMsg::AutoRestart { id } => {
                    let wanted = self
                        .servers
                        .iter()
                        .find(|s| s.id == id)
                        .map(|s| s.settings.auto_restart)
                        .unwrap_or(false);
                    if wanted && !self.exiting && !self.processes.is_active(&id) {
                        self.start_server(ctx, &id);
                    }
                }
                BgMsg::ModsMetadata {
                    server_id,
                    metadata,
                    hashes,
                } => self.on_mods_metadata(ctx, &server_id, metadata, hashes),
                BgMsg::ModsChecked { server_id, result } => {
                    self.on_mods_checked(ctx, &server_id, result)
                }
                BgMsg::ModsUpdateProgress {
                    server_id,
                    current,
                    total,
                    name,
                } => {
                    if self.mods_ui.server_id.as_deref() == Some(server_id.as_str()) {
                        self.mods_ui.progress = Some((current, total, name));
                    }
                }
                BgMsg::ModUpdateResult {
                    server_id,
                    old_file_name,
                    old_file_path,
                    update,
                    result,
                } => self.on_mod_update_result(
                    ctx,
                    &server_id,
                    &old_file_name,
                    &old_file_path,
                    &update,
                    &result,
                ),
                BgMsg::ModsUpdateDone {
                    server_id,
                    success_count,
                    total,
                } => self.on_mods_update_done(ctx, &server_id, success_count, total),
                BgMsg::JavaScanDone(result) => self.on_java_scan_done(ctx, result),
                BgMsg::JavaAdded(result) => self.on_java_added(ctx, result),
                BgMsg::UpnpResult {
                    server_id,
                    kind,
                    result,
                } => self.on_upnp_result(ctx, &server_id, kind, result),
                BgMsg::UpdateCheckDone(result) => self.on_update_checked(ctx, result),
                BgMsg::UpdateProgress { percent, message } => {
                    if self.update_applying.is_some() {
                        self.update_applying = Some((percent, message));
                    }
                }
                BgMsg::UpdateApplyDone(result) => self.on_update_applied(ctx, result),
            }
        }
        self.maybe_start_pending_mods_update_all(ctx);
    }

    fn on_update_checked(
        &mut self,
        ctx: &egui::Context,
        result: Result<Option<crate::update::AvailableUpdate>, String>,
    ) {
        self.update_checking = false;
        let now = ctx.input(|i| i.time);
        let lang = self.lang;
        match result {
            Ok(found) => {
                crate::update::record_check(&mut self.config);
                match found {
                    Some(update) => {
                        self.settings_ui.update_status = None;
                        let msg = t_fmt(lang, "settings_update_available", &[&update.version]);
                        let is_new = self
                            .update_available
                            .as_ref()
                            .map(|u| u.version != update.version)
                            .unwrap_or(true);
                        self.update_available = Some(update);
                        if is_new {
                            self.push_toast(ctx, ToastKind::Info, msg);
                        }
                    }
                    None => {
                        self.update_available = None;
                        self.settings_ui.update_status =
                            Some(Note::key("status_up_to_date", true, now));
                        if self.update_check_manual {
                            self.push_toast(ctx, ToastKind::Success, t(lang, "status_up_to_date"));
                        }
                    }
                }
            }
            Err(e) => {
                crate::log::warn("update", format!("update check failed: {e}"));
                self.settings_ui.update_status =
                    Some(Note::key("settings_update_check_error", false, now));
                if self.update_check_manual {
                    self.push_toast(ctx, ToastKind::Error, t(lang, "settings_update_check_error"));
                }
            }
        }
        self.update_check_manual = false;
    }

    fn on_update_applied(&mut self, ctx: &egui::Context, result: Result<(), String>) {
        match result {
            Ok(()) => {
                self.update_applying = Some((
                    100.0,
                    t(self.lang, "update_restarting").to_string(),
                ));
                self.exiting = true;
                self.processes.shutdown_all();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Err(e) => {
                self.update_applying = None;
                crate::log::error("update", format!("update failed: {e}"));
                let msg = format!("{}: {e}", t(self.lang, "update_failed"));
                self.push_toast(ctx, ToastKind::Error, msg);
            }
        }
    }

    fn on_process_exited(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        pid: u32,
        code: Option<i32>,
        error_lines: &[String],
    ) {
        let Some((manual, had_error)) = self
            .processes
            .handle_exited(id, pid, code, error_lines, self.lang)
        else {
            return;
        };
        if manual || self.exiting {
            return;
        }
        if !had_error && self.processes.status(id) == crate::model::ServerStatus::Error {
            let msg = error_lines
                .first()
                .cloned()
                .unwrap_or_else(|| t(self.lang, "log_server_crashed").to_string());
            self.push_toast(ctx, ToastKind::Error, msg);
        }
        let Some(server) = self.servers.iter().find(|s| s.id == id).cloned() else {
            return;
        };
        if !server.settings.auto_restart {
            return;
        }
        let delay = server.settings.auto_restart_delay.max(1);
        self.processes.push_line(
            id,
            LineKind::Info,
            t_fmt(self.lang, "log_auto_restart", &[&delay.to_string()]),
        );
        let tx = self.bg_tx.clone();
        let ctx_bg = ctx.clone();
        let id_bg = id.to_string();
        self.runtime.spawn(async move {
            tokio::time::sleep(Duration::from_secs(delay as u64)).await;
            let _ = tx.send(BgMsg::AutoRestart { id: id_bg });
            ctx_bg.request_repaint();
        });
    }

    pub(super) fn start_server(&mut self, ctx: &egui::Context, id: &str) {
        let Some(server) = self.servers.iter().find(|s| s.id == id).cloned() else {
            return;
        };
        let config = self.config.clone();
        match self
            .processes
            .start(&server, &config, self.lang, &self.bg_tx, ctx)
        {
            Ok(()) => {
                if let Some(s) = self.servers.iter_mut().find(|s| s.id == id) {
                    s.last_played =
                        Some(chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string());
                }
                if let Err(e) = store::save_servers(&self.servers) {
                    crate::log::error("store", format!("failed to save servers.json: {e}"));
                }
                if server.settings.enable_upnp {
                    let port = server.port;
                    let name = server.name.clone();
                    self.runtime.spawn(async move {
                        let res = tokio::task::spawn_blocking(move || -> Result<String, String> {
                            let gateway = crate::upnp::discover(Duration::from_secs(3))
                                .ok_or_else(|| "no UPnP gateway found".to_string())?;
                            crate::upnp::add_mapping(&gateway, port, &format!("Konserva - {name}"))?;
                            Ok(format!("UPnP: port {port} forwarded for '{name}'"))
                        })
                        .await
                        .unwrap_or_else(|e| Err(format!("UPnP task failed: {e}")));
                        match res {
                            Ok(line) => crate::log::info("upnp", line),
                            Err(e) => crate::log::warn("upnp", format!("port forward failed: {e}")),
                        }
                    });
                }
            }
            Err(msg) => self.push_toast(ctx, ToastKind::Error, msg),
        }
    }

    pub(super) fn stop_server(&mut self, id: &str) {
        self.processes.stop(id, self.lang);
        if let Some(server) = self.servers.iter().find(|s| s.id == id).cloned() {
            if server.settings.enable_upnp {
                let port = server.port;
                self.runtime.spawn(async move {
                    let res = tokio::task::spawn_blocking(move || -> Result<String, String> {
                        let gateway = crate::upnp::discover(Duration::from_secs(3))
                            .ok_or_else(|| "no UPnP gateway found".to_string())?;
                        crate::upnp::delete_mapping(&gateway, port)?;
                        Ok(format!("UPnP: port {port} forward removed"))
                    })
                    .await
                    .unwrap_or_else(|e| Err(format!("UPnP task failed: {e}")));
                    match res {
                        Ok(line) => crate::log::info("upnp", line),
                        Err(e) => crate::log::warn("upnp", format!("remove mapping failed: {e}")),
                    }
                });
            }
        }
    }

    pub(super) fn toggle_server(&mut self, ctx: &egui::Context, id: &str) {
        if self.processes.is_active(id) {
            self.stop_server(id);
        } else {
            self.start_server(ctx, id);
        }
    }

    pub(super) fn send_console_command(&mut self, ctx: &egui::Context, id: &str) {
        let command = self.console_input.clone();
        if command.trim().is_empty() {
            return;
        }
        match self.processes.send_command(id, &command) {
            Ok(()) => self.console_input.clear(),
            Err(key) => {
                let msg = t(self.lang, key);
                self.push_toast(ctx, ToastKind::Error, msg);
            }
        }
    }
}
