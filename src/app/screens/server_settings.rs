use std::time::Duration;

use egui::{
    Frame, Id, Margin, RichText, ScrollArea, Ui,
};

use super::super::App;
use super::{Note, UpnpCheckKind};
use crate::events::BgMsg;
use crate::i18n::t;
use crate::icons::Icon;
use crate::model::{self, Server, UpdateChannel};
use crate::server_ops;
use crate::theme;
use crate::components::{self, section, setting_row, tokens, ButtonVariant};

#[derive(Default)]
pub struct ServerSettingsUi {
    pub server_id: Option<String>,
    pub name: String,
    pub ram_min: String,
    pub ram_max: String,
    pub auto_restart: bool,
    pub auto_restart_delay: String,
    pub mod_backup: bool,
    pub update_channel: usize,
    pub java_auto: bool,
    pub java_id: Option<String>,
    pub jvm_args: String,
    pub status: Option<Note>,
    pub upnp_status: Option<Note>,
    pub upnp_checking: Option<UpnpCheckKind>,
    pub confirm_clear_backups: bool,
}

impl ServerSettingsUi {
    fn load(&mut self, server: &Server) {
        let s = &server.settings;
        self.server_id = Some(server.id.clone());
        self.name = server.name.clone();
        self.ram_min = s.ram_min.to_string();
        self.ram_max = s.ram_max.to_string();
        self.auto_restart = s.auto_restart;
        self.auto_restart_delay = s.auto_restart_delay.to_string();
        self.mod_backup = s.mod_backup_enabled;
        self.update_channel = UpdateChannel::ALL
            .iter()
            .position(|c| *c == s.update_channel)
            .unwrap_or(0);
        self.java_auto = s.java_auto_select;
        self.java_id = s.java_id.clone();
        self.jvm_args = s.java_args.join("\n");
        self.status = None;
        self.upnp_status = None;
        self.upnp_checking = None;
        self.confirm_clear_backups = false;
    }
}

fn java_label(java: &model::JavaInstallation) -> String {
    format!("{} · Java {} ({})", java.name, java.major_version, java.version)
}

impl App {
    pub(super) fn server_settings_tab(&mut self, ui: &mut Ui, server: &Server) {
        if self.server_settings_ui.server_id.as_deref() != Some(server.id.as_str()) {
            self.server_settings_ui.load(server);
        }
        let pal = self.palette;
        let lang = self.lang;
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let active = self.processes.is_active(&server.id);

        self.server_settings_ui.status = self
            .server_settings_ui
            .status
            .take()
            .filter(|n| now - n.created < 6.0);
        self.server_settings_ui.upnp_status = self
            .server_settings_ui
            .upnp_status
            .take()
            .filter(|n| now - n.created < 8.0);

        let mut save_clicked = false;
        let mut clear_backups = false;
        let mut check_upnp = false;
        let mut check_port = false;

        // ---------- Footer ----------
        components::footer_bar(ui, "server_settings_footer", &pal, |ui| {
            if components::button(
                ui,
                &pal,
                t(lang, "save"),
                Some(Icon::Save),
                ButtonVariant::Primary,
            )
            .clicked()
            {
                save_clicked = true;
            }
            ui.add_space(tokens::SPACE_2);
            if let Some(note) = &self.server_settings_ui.status {
                ui.label(
                    RichText::new(note.text(lang))
                        .font(tokens::caption())
                        .color(if note.good { pal.success } else { pal.danger }),
                );
            }
        });

        if self.server_settings_ui.confirm_clear_backups {
            let result = components::confirm_dialog(
                &ctx,
                &pal,
                t(lang, "mod_backup_clear_title"),
                t(lang, "mod_backup_clear_confirm"),
                t(lang, "delete"),
                t(lang, "cancel"),
                true,
            );
            match result {
                Some(true) => {
                    let dir = std::path::Path::new(&server.path).join("mod-backups");
                    if dir.is_dir() {
                        if let Err(e) = std::fs::remove_dir_all(&dir) {
                            crate::log::warn("server", format!("failed to clear backups: {e}"));
                        }
                    }
                    self.server_settings_ui.status = Some(Note::key("mod_backup_clear_done", true, now));
                    self.server_settings_ui.confirm_clear_backups = false;
                }
                Some(false) => self.server_settings_ui.confirm_clear_backups = false,
                None => {}
            }
        }

        // ---------- Content ----------
        ScrollArea::vertical()
            .id_salt(("server_settings_scroll", server.id.as_str()))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(tokens::PAGE_PADDING_TOP);
                components::page(ui, |ui| {
                        if active {
                            Frame::new()
                                .fill(pal.warning.gamma_multiply(0.12))
                                .corner_radius(egui::CornerRadius::same(theme::RADIUS_LG))
                                .inner_margin(Margin::symmetric(14, 10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        RichText::new(t(lang, "settings_running_warning"))
                                            .font(theme::font_id(12.0))
                                            .color(pal.warning),
                                    );
                                });
                        }

                        // General
                        section(ui, &pal, t(lang, "ssettings_general"), |ui| {
                            setting_row(ui, &pal, t(lang, "ssettings_name"), t(lang, "ssettings_name_desc"), |ui| {
                                components::text_input(
                                    ui,
                                    &pal,
                                    Id::unique("ssetting_name"),
                                    &mut self.server_settings_ui.name,
                                    "",
                                    200.0,
                                );
                            });
                        });

                        // Memory
                        section(ui, &pal, t(lang, "ssettings_ram"), |ui| {
                            setting_row(ui, &pal, t(lang, "ssettings_ram_min"), t(lang, "ssettings_ram_min_desc"), |ui| {
                                components::text_input(
                                    ui,
                                    &pal,
                                    Id::unique("ssetting_ram_min"),
                                    &mut self.server_settings_ui.ram_min,
                                    "1024",
                                    100.0,
                                );
                            });
                            setting_row(ui, &pal, t(lang, "ssettings_ram_max"), t(lang, "ssettings_ram_max_desc"), |ui| {
                                components::text_input(
                                    ui,
                                    &pal,
                                    Id::unique("ssetting_ram_max"),
                                    &mut self.server_settings_ui.ram_max,
                                    "4096",
                                    100.0,
                                );
                            });
                        });

                        // Auto restart
                        section(ui, &pal, t(lang, "ssettings_auto_restart"), |ui| {
                            setting_row(ui, &pal, t(lang, "ssettings_auto_restart_enable"), t(lang, "ssettings_auto_restart_desc"), |ui| {
                                components::toggle(ui, &pal, &mut self.server_settings_ui.auto_restart);
                            });
                            setting_row(ui, &pal, t(lang, "ssettings_auto_restart_delay"), t(lang, "ssettings_auto_restart_delay_desc"), |ui| {
                                components::text_input(
                                    ui,
                                    &pal,
                                    Id::unique("ssetting_restart_delay"),
                                    &mut self.server_settings_ui.auto_restart_delay,
                                    "5",
                                    80.0,
                                );
                            });
                        });

                        // Mod updates
                        section(ui, &pal, t(lang, "ssettings_mods"), |ui| {
                            setting_row(ui, &pal, t(lang, "ssettings_mod_backup"), t(lang, "ssettings_mod_backup_desc"), |ui| {
                                components::toggle(ui, &pal, &mut self.server_settings_ui.mod_backup);
                            });
                            setting_row(ui, &pal, t(lang, "ssettings_channel"), t(lang, "ssettings_channel_desc"), |ui| {
                                let channel_items: Vec<String> = [
                                    "channel_stable",
                                    "channel_beta",
                                    "channel_alpha",
                                    "channel_any",
                                ]
                                .iter()
                                .map(|k| t(lang, k).to_string())
                                .collect();
                                let idx = self
                                    .server_settings_ui
                                    .update_channel
                                    .min(channel_items.len() - 1);
                                if let Some(i) = components::dropdown(
                                    ui,
                                    &pal,
                                    Id::unique("ssetting_channel"),
                                    &channel_items[idx],
                                    140.0,
                                    &channel_items,
                                ) {
                                    self.server_settings_ui.update_channel = i;
                                }
                            });
                            components::action_row(ui, &pal, |ui| {
                                if components::button(
                                    ui,
                                    &pal,
                                    t(lang, "ssettings_mod_backup_clear"),
                                    Some(Icon::Trash),
                                    ButtonVariant::Secondary,
                                )
                                .clicked()
                                {
                                    clear_backups = true;
                                }
                            });
                        });

                        // Java
                        section(ui, &pal, t(lang, "ssettings_java"), |ui| {
                            setting_row(ui, &pal, t(lang, "ssettings_java_auto"), t(lang, "ssettings_java_auto_desc"), |ui| {
                                components::toggle(ui, &pal, &mut self.server_settings_ui.java_auto);
                            });
                            if !self.server_settings_ui.java_auto {
                                setting_row(ui, &pal, t(lang, "ssettings_java_version"), "", |ui| {
                                    let mut items: Vec<String> = vec![t(lang, "ssettings_java_default").to_string()];
                                    let mut ids: Vec<Option<String>> = vec![None];
                                    for java in &self.config.java_installations {
                                        items.push(java_label(java));
                                        ids.push(Some(java.id.clone()));
                                    }
                                    let current_idx = self
                                        .server_settings_ui
                                        .java_id
                                        .as_ref()
                                        .and_then(|id| ids.iter().position(|x| x.as_ref() == Some(id)))
                                        .unwrap_or(0);
                                    if let Some(i) = components::dropdown(
                                        ui,
                                        &pal,
                                        Id::unique("ssetting_java"),
                                        &items[current_idx],
                                        210.0,
                                        &items,
                                    ) {
                                        self.server_settings_ui.java_id = ids.get(i).cloned().flatten();
                                    }
                                });
                            }
                            components::card_row(ui, &pal, |ui| {
                                ui.label(
                                    RichText::new(t(lang, "ssettings_jvm_args"))
                                        .font(tokens::body())
                                        .color(pal.text),
                                );
                                ui.label(
                                    RichText::new(t(lang, "ssettings_jvm_args_desc"))
                                        .font(tokens::caption())
                                        .color(pal.text_tertiary),
                                );
                                ui.add_space(tokens::SPACE_1);
                                components::multiline_input(
                                    ui,
                                    &pal,
                                    Id::unique("ssetting_jvm_args"),
                                    &mut self.server_settings_ui.jvm_args,
                                    8,
                                );
                            });
                        });

                        // UPnP
                        section(ui, &pal, t(lang, "ssettings_upnp"), |ui| {
                            setting_row(ui, &pal, t(lang, "ssettings_upnp_enable"), t(lang, "ssettings_upnp_enable_desc"), |ui| {
                                // Persist immediately, like the original app.
                                let mut enabled = server.settings.enable_upnp;
                                if components::toggle(ui, &pal, &mut enabled).changed() {
                                    if let Some(s) = self.servers.iter_mut().find(|s| s.id == server.id) {
                                        s.settings.enable_upnp = enabled;
                                    }
                                    self.save_servers();
                                }
                            });
                            components::card_row(ui, &pal, |ui| {
                                components::align_items::row(ui, tokens::SPACE_2, |ui| {
                                    let checking = self.server_settings_ui.upnp_checking;
                                    ui.add_enabled_ui(checking.is_none(), |ui| {
                                        if components::button(
                                            ui,
                                            &pal,
                                            t(lang, "ssettings_upnp_check"),
                                            Some(Icon::Refresh),
                                            ButtonVariant::Secondary,
                                        )
                                        .clicked()
                                        {
                                            check_upnp = true;
                                        }
                                        ui.add_space(tokens::SPACE_2);
                                        if components::button(
                                            ui,
                                            &pal,
                                            t(lang, "ssettings_upnp_check_port"),
                                            Some(Icon::Server),
                                            ButtonVariant::Secondary,
                                        )
                                        .clicked()
                                        {
                                            check_port = true;
                                        }
                                    });
                                    if let Some(kind) = checking {
                                        components::spinner(ui, &pal, 14.0);
                                        ui.label(
                                            RichText::new(t(
                                                lang,
                                                match kind {
                                                    UpnpCheckKind::Available => "ssettings_upnp_check",
                                                    UpnpCheckKind::Port => "ssettings_upnp_check_port",
                                                },
                                            ))
                                            .font(tokens::caption())
                                            .color(pal.text_secondary),
                                        );
                                    }
                                });
                                if let Some(note) = &self.server_settings_ui.upnp_status {
                                    ui.add_space(tokens::SPACE_2);
                                    ui.label(
                                        RichText::new(note.text(lang))
                                            .font(tokens::caption())
                                            .color(if note.good { pal.success } else { pal.warning }),
                                    );
                                }
                            });
                        });

                        ui.add_space(tokens::SPACE_3);
                });
            });

        if check_upnp {
            self.start_upnp_check(&ctx, &server.id, server.port, UpnpCheckKind::Available);
        }
        if check_port {
            self.start_upnp_check(&ctx, &server.id, server.port, UpnpCheckKind::Port);
        }
        if clear_backups {
            self.server_settings_ui.confirm_clear_backups = true;
        }
        if save_clicked {
            self.save_server_settings(&ctx, &server.id);
        }
    }

    fn start_upnp_check(
        &mut self,
        ctx: &egui::Context,
        server_id: &str,
        port: u16,
        kind: UpnpCheckKind,
    ) {
        self.server_settings_ui.upnp_checking = Some(kind);
        let tx = self.bg_tx.clone();
        let ctx_bg = ctx.clone();
        let id = server_id.to_string();
        self.runtime.spawn(async move {
            let res = tokio::task::spawn_blocking(move || -> Result<String, String> {
                match kind {
                    UpnpCheckKind::Available => {
                        if crate::upnp::discover(Duration::from_secs(3)).is_some() {
                            Ok("ssettings_upnp_available".to_string())
                        } else {
                            Err("ssettings_upnp_not_available".to_string())
                        }
                    }
                    UpnpCheckKind::Port => {
                        if crate::upnp::tcp_reachable(
                            &format!("127.0.0.1:{port}"),
                            Duration::from_millis(700),
                        ) {
                            return Ok("ssettings_upnp_port_open".to_string());
                        }
                        let Some(gateway) = crate::upnp::discover(Duration::from_secs(3)) else {
                            return Err("ssettings_upnp_port_unknown".to_string());
                        };
                        let Ok(ip) = crate::upnp::external_ip(&gateway) else {
                            return Err("ssettings_upnp_port_unknown".to_string());
                        };
                        if crate::upnp::tcp_reachable(&format!("{ip}:{port}"), Duration::from_secs(2))
                        {
                            Ok("ssettings_upnp_port_open".to_string())
                        } else {
                            Err("ssettings_upnp_port_closed".to_string())
                        }
                    }
                }
            })
            .await
            .unwrap_or_else(|e| Err(format!("check failed: {e}")));
            let _ = tx.send(BgMsg::UpnpResult {
                server_id: id,
                kind,
                result: res,
            });
            ctx_bg.request_repaint();
        });
    }

    pub(crate) fn on_upnp_result(
        &mut self,
        ctx: &egui::Context,
        server_id: &str,
        _kind: UpnpCheckKind,
        result: Result<String, String>,
    ) {
        if self.server_settings_ui.server_id.as_deref() != Some(server_id) {
            return;
        }
        let now = ctx.input(|i| i.time);
        self.server_settings_ui.upnp_checking = None;
        let note = match result {
            Ok(key) => Note::key(&key, true, now),
            Err(err) if err.starts_with("ssettings_upnp_") => Note::key(&err, false, now),
            Err(err) => Note::raw(err, false, now),
        };
        self.server_settings_ui.upnp_status = Some(note);
    }

    pub(super) fn save_server_settings(&mut self, ctx: &egui::Context, server_id: &str) {
        let now = ctx.input(|i| i.time);
        let state = &self.server_settings_ui;
        let new_name = state.name.trim().to_string();
        let ram_min_text = state.ram_min.trim().to_string();
        let ram_max_text = state.ram_max.trim().to_string();
        let delay_text = state.auto_restart_delay.trim().to_string();
        let auto_restart = state.auto_restart;
        let mod_backup = state.mod_backup;
        let channel_idx = state.update_channel;
        let java_auto = state.java_auto;
        let java_id = state.java_id.clone();
        let jvm_args_text = state.jvm_args.clone();

        let fail = |app: &mut App, key: &str| {
            app.server_settings_ui.status = Some(Note::key(key, false, now));
        };

        if new_name.is_empty() {
            fail(self, "err_name_empty");
            return;
        }
        let (Ok(ram_min), Ok(ram_max)) = (ram_min_text.parse::<u32>(), ram_max_text.parse::<u32>()) else {
            fail(self, "err_ram_range");
            return;
        };
        if model::validate_ram(ram_min, ram_max).is_err() {
            fail(self, "err_ram_range");
            return;
        }
        let Ok(delay) = delay_text.parse::<u32>() else {
            fail(self, "err_delay_range");
            return;
        };
        let delay = delay.min(3600);

        let Some(idx) = self.servers.iter().position(|s| s.id == server_id) else {
            fail(self, "err_server_not_found");
            return;
        };

        if self.servers[idx].name != new_name {
            if let Err(key) = server_ops::rename_server(&mut self.servers, server_id, &new_name) {
                fail(self, key);
                return;
            }
        }

        let Some(server) = self.servers.iter_mut().find(|s| s.id == server_id) else {
            return;
        };
        let settings = &mut server.settings;
        settings.ram_min = ram_min;
        settings.ram_max = ram_max;
        settings.auto_restart = auto_restart;
        settings.auto_restart_delay = delay;
        settings.mod_backup_enabled = mod_backup;
        settings.update_channel = UpdateChannel::ALL
            .get(channel_idx)
            .copied()
            .unwrap_or(UpdateChannel::Release);
        settings.java_auto_select = java_auto;
        settings.java_id = if java_auto { None } else { java_id };
        settings.java_args = jvm_args_text
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .map(|l| l.to_string())
            .collect();

        if let Err(e) = crate::store::save_servers(&self.servers) {
            crate::log::error("store", format!("failed to save servers.json: {e}"));
            fail(self, "err_save_servers");
            return;
        }
        self.server_settings_ui.status = Some(Note::key("message_settings_saved", true, now));
    }
}
