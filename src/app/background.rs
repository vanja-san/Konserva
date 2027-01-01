use std::time::Duration;

use gpui::Context;

use super::screens::Note;
use super::{App, LaunchError, ToastKind, UpnpCmd};
use crate::events::BgMsg;
use crate::i18n::{t, t_fmt};
use crate::process::LineKind;

/// Runs serialized UPnP commands on a dedicated thread so add/delete never race.
pub(super) fn spawn_upnp_worker(
    rx: std::sync::mpsc::Receiver<UpnpCmd>,
    tx: tokio::sync::mpsc::UnboundedSender<BgMsg>,
) {
    std::thread::spawn(move || {
        while let Ok(cmd) = rx.recv() {
            match cmd {
                UpnpCmd::Add { port, name } => {
                    let res = (|| -> Result<String, String> {
                        let gateway = crate::upnp::discover(Duration::from_secs(3))
                            .ok_or_else(|| "no UPnP gateway found".to_string())?;
                        crate::upnp::add_mapping(&gateway, port, &format!("Konserva - {name}"))?;
                        Ok(format!("UPnP: port {port} forwarded for '{name}'"))
                    })();
                    match res {
                        Ok(line) => crate::log::info("upnp", line),
                        Err(e) => {
                            crate::log::warn("upnp", format!("port forward failed: {e}"));
                            let _ =
                                tx.send(BgMsg::UpnpTaskFailed(format!("port forward failed: {e}")));
                        }
                    }
                }
                UpnpCmd::Delete { port } => {
                    let res = (|| -> Result<String, String> {
                        let gateway = crate::upnp::discover(Duration::from_secs(3))
                            .ok_or_else(|| "no UPnP gateway found".to_string())?;
                        crate::upnp::delete_mapping(&gateway, port)?;
                        Ok(format!("UPnP: port {port} forward removed"))
                    })();
                    match res {
                        Ok(line) => crate::log::info("upnp", line),
                        Err(e) => {
                            crate::log::warn("upnp", format!("remove mapping failed: {e}"));
                            let _ = tx
                                .send(BgMsg::UpnpTaskFailed(format!("remove mapping failed: {e}")));
                        }
                    }
                }
            }
        }
    });
}

impl App {
    /// Handles one background task message.
    pub(super) fn poll_background(&mut self, msg: BgMsg, cx: &mut Context<Self>) {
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
                    return;
                }
                self.create_form.loader_loading = false;
                match result {
                    Ok(list) => {
                        self.create_form.loader_versions = list;
                        if self.create_form.loader_version.is_empty()
                            && let Some(first) = self.create_form.loader_versions.first()
                        {
                            self.create_form.loader_version = first.clone();
                        }
                    }
                    Err(e) => {
                        crate::log::warn("api", format!("failed to load loader versions: {e}"));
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
            BgMsg::InstallDone(result) => self.finish_install(cx, result),
            BgMsg::ImportDone(result) => self.finish_import(cx, result),
            BgMsg::ProcReady { id, pid } => {
                self.processes.handle_ready(&id, pid, self.lang);
            }
            BgMsg::ProcError { id, pid, key } => {
                if self.processes.handle_error(&id, pid) {
                    let msg = t(self.lang, key);
                    self.push_toast(cx, ToastKind::Error, msg);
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
                self.on_process_exited(cx, &id, pid, code, &error_lines);
            }
            BgMsg::AutoRestart { id } => {
                let wanted = self
                    .servers
                    .iter()
                    .find(|s| s.id == id)
                    .map(|s| s.settings.auto_restart)
                    .unwrap_or(false);
                if wanted && !self.exiting && !self.processes.is_active(&id) {
                    self.start_server(cx, &id);
                }
            }
            BgMsg::ModsMetadata {
                server_id,
                metadata,
                hashes,
            } => self.on_mods_metadata(cx, &server_id, metadata, hashes),
            BgMsg::ModsChecked { server_id, result } => {
                self.on_mods_checked(cx, &server_id, result)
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
                cx,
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
            } => self.on_mods_update_done(cx, &server_id, success_count, total),
            BgMsg::JavaScanDone(result) => self.on_java_scan_done(cx, result),
            BgMsg::JavaAdded(result) => self.on_java_added(cx, result),
            BgMsg::FolderPicked { kind, path } => {
                let Some(path) = path else { return };
                match kind {
                    crate::events::FolderPickKind::ImportServer => self.start_import(path, cx),
                    crate::events::FolderPickKind::CreateServer => {
                        self.create_form.custom_parent = Some(path.to_string_lossy().to_string());
                        self.create_form.error = None;
                    }
                }
            }
            BgMsg::JavaFilePicked(path) => {
                if let Some(path) = path {
                    self.start_java_add(path, cx);
                }
            }
            BgMsg::UpnpResult {
                server_id,
                kind,
                result,
            } => self.on_upnp_result(cx, &server_id, kind, result),
            BgMsg::UpnpTaskFailed(e) => {
                crate::log::warn("upnp", &e);
                let msg = format!("{}: {e}", t(self.lang, "err_upnp_failed"));
                self.push_toast(cx, ToastKind::Error, msg);
            }
            BgMsg::UpdateCheckDone(result) => self.on_update_checked(cx, result),
            BgMsg::UpdateProgress { percent, message } => {
                if self.update_applying.is_some() {
                    let (key, arg) = match message.split_once('|') {
                        Some((key, arg)) => (key, Some(arg)),
                        None => (message.as_str(), None),
                    };
                    let mut text = if key.starts_with("update_") {
                        t(self.lang, key).to_string()
                    } else if key.is_empty() {
                        message.clone()
                    } else {
                        key.to_string()
                    };
                    if let Some(arg) = arg {
                        text = format!("{text} ({arg}%)");
                    }
                    self.update_applying = Some((percent, text));
                }
            }
            BgMsg::UpdateApplyDone(result) => self.on_update_applied(cx, result),
            BgMsg::ShutdownDone => {
                self.finish_exit(cx);
                return;
            }
        }
        self.maybe_start_pending_mods_update_all(cx);
    }

    fn on_update_checked(
        &mut self,
        cx: &mut Context<Self>,
        result: Result<Option<crate::update::AvailableUpdate>, String>,
    ) {
        self.update_checking = false;
        let now = self.now();
        let lang = self.lang;
        match result {
            Ok(found) => match found {
                Some(update) => {
                    self.settings_ui.update_status = None;
                    let msg = t_fmt(lang, "settings_update_available", &[&update.version]);
                    let required = update.required;
                    let is_new = self
                        .update_available
                        .as_ref()
                        .map(|u| u.version != update.version)
                        .unwrap_or(true);
                    self.update_available = Some(update);
                    if required {
                        self.update_confirm = true;
                    } else if is_new {
                        self.push_toast(cx, ToastKind::Info, msg);
                    }
                }
                None => {
                    self.update_available = None;
                    self.settings_ui.update_status =
                        Some(Note::key("status_up_to_date", true, now));
                    if self.update_check_manual {
                        self.push_toast(cx, ToastKind::Success, t(lang, "status_up_to_date"));
                    }
                }
            },
            Err(e) => {
                crate::log::warn("update", format!("update check failed: {e}"));
                self.settings_ui.update_status =
                    Some(Note::key("settings_update_check_error", false, now));
                if self.update_check_manual {
                    self.push_toast(cx, ToastKind::Error, t(lang, "settings_update_check_error"));
                }
            }
        }
        self.update_check_manual = false;
    }

    fn on_update_applied(&mut self, cx: &mut Context<Self>, result: Result<(), String>) {
        match result {
            Ok(()) => {
                self.update_applying = Some((100.0, t(self.lang, "update_restarting").to_string()));
                self.close_now(cx);
            }
            Err(e) => {
                self.update_applying = None;
                crate::log::error("update", format!("update failed: {e}"));
                let msg = format!("{}: {e}", t(self.lang, "update_failed"));
                self.push_toast(cx, ToastKind::Error, msg);
            }
        }
    }

    fn on_process_exited(
        &mut self,
        cx: &mut Context<Self>,
        id: &str,
        pid: u32,
        code: Option<i32>,
        error_lines: &[crate::process::LaunchIssue],
    ) {
        let was_running = self.processes.status(id) == crate::model::ServerStatus::Running;
        let Some((manual, had_error)) =
            self.processes
                .handle_exited(id, pid, code, error_lines, self.lang)
        else {
            return;
        };
        if manual || self.exiting {
            return;
        }
        if !had_error && self.processes.status(id) == crate::model::ServerStatus::Error {
            let name = self
                .servers
                .iter()
                .find(|s| s.id == id)
                .map(|s| s.name.clone())
                .unwrap_or_default();
            let mut issues = error_lines.to_vec();
            if issues.is_empty() {
                issues.push(crate::process::LaunchIssue::Text(
                    t(self.lang, "log_server_crashed").to_string(),
                ));
            }
            let (title_key, message_key) = if was_running {
                ("server_crashed_title", "server_crashed_message")
            } else {
                ("launch_error_title", "launch_error_message")
            };
            self.launch_error = Some(LaunchError {
                title: t(self.lang, title_key).to_string(),
                message: t_fmt(self.lang, message_key, &[&name]),
                issues,
            });
            cx.notify();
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
        let id_bg = id.to_string();
        self.runtime.spawn(async move {
            tokio::time::sleep(Duration::from_secs(delay as u64)).await;
            let _ = tx.send(BgMsg::AutoRestart { id: id_bg });
        });
    }

    pub(super) fn start_server(&mut self, cx: &mut Context<Self>, id: &str) {
        let Some(server) = self.servers.iter().find(|s| s.id == id).cloned() else {
            return;
        };
        let config = self.config.clone();
        match self
            .processes
            .start(&server, &config, self.lang, &self.bg_tx, &self.notify)
        {
            Ok(()) => {
                if let Some(s) = self.servers.iter_mut().find(|s| s.id == id) {
                    s.last_played =
                        Some(chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string());
                }
                self.save_servers_with_toast(cx);
                if server.settings.enable_upnp {
                    let _ = self.upnp_tx.send(UpnpCmd::Add {
                        port: server.port,
                        name: server.name.clone(),
                    });
                }
                cx.notify();
            }
            Err(issues) => {
                self.launch_error = Some(LaunchError {
                    title: t(self.lang, "launch_error_title").to_string(),
                    message: t_fmt(self.lang, "launch_error_message", &[&server.name]),
                    issues: issues
                        .into_iter()
                        .map(crate::process::LaunchIssue::Text)
                        .collect(),
                });
                cx.notify();
            }
        }
    }

    pub(super) fn stop_server(&mut self, id: &str) {
        self.processes.stop(id, self.lang);
        if let Some(server) = self.servers.iter().find(|s| s.id == id).cloned()
            && server.settings.enable_upnp
        {
            let _ = self.upnp_tx.send(UpnpCmd::Delete { port: server.port });
        }
    }

    pub(super) fn toggle_server(&mut self, cx: &mut Context<Self>, id: &str) {
        if self.processes.is_active(id) {
            self.stop_server(id);
            cx.notify();
        } else {
            self.start_server(cx, id);
        }
    }

    pub(super) fn send_console_command(&mut self, cx: &mut Context<Self>, id: &str) {
        let command = self.console_input.clone();
        if command.trim().is_empty() {
            return;
        }
        match self.processes.send_command(id, &command) {
            Ok(()) => {
                self.console_input.clear();
                self.queue_input("console_command", "");
                cx.notify();
            }
            Err(key) => {
                let msg = t(self.lang, key);
                self.push_toast(cx, ToastKind::Error, msg);
            }
        }
    }
}
