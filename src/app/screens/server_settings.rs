use std::time::Duration;

use gpui::{AnyElement, Context, IntoElement, Window, div, prelude::*, px};

use super::super::App;
use super::{Note, UpnpCheckKind};
use crate::components::button::{ButtonSize, ButtonVariant, button};
use crate::components::tokens;
use crate::components::{
    PageScroll, action_row, card_row, dropdown, footer_bar, input_field, scroll_area, section,
    setting_row, spinner, textarea_field, toggle,
};
use crate::events::BgMsg;
use crate::i18n::t;
use crate::icons::Icon;
use crate::model::{self, Server, UpdateChannel};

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
    pub enable_upnp: bool,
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
        self.enable_upnp = s.enable_upnp;
        self.status = None;
        self.upnp_status = None;
        self.upnp_checking = None;
        self.confirm_clear_backups = false;
    }
}

fn java_label(java: &model::JavaInstallation) -> String {
    format!(
        "{} · Java {} ({})",
        java.name, java.major_version, java.version
    )
}

impl App {
    pub(crate) fn server_settings_tab(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        server: &Server,
    ) -> impl IntoElement {
        if self.server_settings_ui.server_id.as_deref() != Some(server.id.as_str()) {
            self.server_settings_ui.load(server);
            for (key, value) in [
                ("ssetting_name", self.server_settings_ui.name.clone()),
                ("ssetting_ram_min", self.server_settings_ui.ram_min.clone()),
                ("ssetting_ram_max", self.server_settings_ui.ram_max.clone()),
                (
                    "ssetting_restart_delay",
                    self.server_settings_ui.auto_restart_delay.clone(),
                ),
                (
                    "ssetting_jvm_args",
                    self.server_settings_ui.jvm_args.clone(),
                ),
            ] {
                self.queue_input(key, value);
            }
        }
        let pal = self.palette;
        let lang = self.lang;
        let now = self.now();
        let weak = cx.entity().downgrade();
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

        let name_state = self.input(
            "ssetting_name",
            &self.server_settings_ui.name.clone(),
            "",
            window,
            cx,
        );
        let ram_min_state = self.input(
            "ssetting_ram_min",
            &self.server_settings_ui.ram_min.clone(),
            "1024",
            window,
            cx,
        );
        let ram_max_state = self.input(
            "ssetting_ram_max",
            &self.server_settings_ui.ram_max.clone(),
            "4096",
            window,
            cx,
        );
        let delay_state = self.input(
            "ssetting_restart_delay",
            &self.server_settings_ui.auto_restart_delay.clone(),
            "5",
            window,
            cx,
        );
        let jvm_state = self.textarea(
            "ssetting_jvm_args",
            &self.server_settings_ui.jvm_args.clone(),
            window,
            cx,
        );
        let scroll_key = format!("ssettings_scroll_{}", server.id);
        let page_scroll = PageScroll::new(&scroll_key, &cx.entity());

        // ---------- Footer ----------
        let weak_save = weak.clone();
        let server_id_save = server.id.clone();
        let status_note = self.server_settings_ui.status.clone();
        let footer_row = div()
            .flex_1()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(tokens::SPACE_2))
            .child(
                button(
                    "ssettings_save",
                    t(lang, "save"),
                    Some(Icon::Save),
                    ButtonVariant::Primary,
                    ButtonSize::Md,
                    &pal,
                    true,
                )
                .on_click(move |_, _, cx| {
                    let _ = weak_save.update(cx, |app, cx| {
                        app.save_server_settings(cx, &server_id_save);
                    });
                }),
            )
            .when_some(status_note, |row, note| {
                row.child(
                    div()
                        .text_size(px(tokens::CAPTION_SIZE))
                        .text_color(if note.good { pal.success } else { pal.danger })
                        .child(note.text(lang)),
                )
            });
        let footer = footer_bar(
            &pal,
            div()
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .child(footer_row),
        );

        // ---------- Content ----------
        let mut rows_all: Vec<AnyElement> = Vec::new();
        if active {
            rows_all.push(
                div()
                    .w_full()
                    .mb(px(tokens::SPACE_3))
                    .px(px(tokens::SPACE_3))
                    .py(px(tokens::SPACE_2))
                    .rounded(px(tokens::RADIUS_MD))
                    .bg(pal.warning_soft())
                    .text_size(px(tokens::CAPTION_SIZE))
                    .text_color(pal.warning)
                    .child(t(lang, "settings_running_warning"))
                    .into_any_element(),
            );
        }

        // General
        let general_rows = vec![
            setting_row(
                &pal,
                t(lang, "ssettings_name"),
                t(lang, "ssettings_name_desc"),
                input_field(&name_state, &pal, window, cx).w(px(200.0)),
                false,
            )
            .into_any_element(),
        ];

        // Memory
        let memory_rows = vec![
            setting_row(
                &pal,
                t(lang, "ssettings_ram_min"),
                t(lang, "ssettings_ram_min_desc"),
                input_field(&ram_min_state, &pal, window, cx).w(px(100.0)),
                false,
            )
            .into_any_element(),
            setting_row(
                &pal,
                t(lang, "ssettings_ram_max"),
                t(lang, "ssettings_ram_max_desc"),
                input_field(&ram_max_state, &pal, window, cx).w(px(100.0)),
                true,
            )
            .into_any_element(),
        ];

        // Auto restart
        let weak_ar = weak.clone();
        let auto_restart = self.server_settings_ui.auto_restart;
        let auto_rows = vec![
            setting_row(
                &pal,
                t(lang, "ssettings_auto_restart_enable"),
                t(lang, "ssettings_auto_restart_desc"),
                toggle(
                    "ssetting_auto_restart",
                    auto_restart,
                    &pal,
                    move |next, _, _, cx| {
                        let _ = weak_ar.update(cx, |app, cx| {
                            app.server_settings_ui.auto_restart = next;
                            cx.notify();
                        });
                    },
                ),
                false,
            )
            .into_any_element(),
            setting_row(
                &pal,
                t(lang, "ssettings_auto_restart_delay"),
                t(lang, "ssettings_auto_restart_delay_desc"),
                input_field(&delay_state, &pal, window, cx).w(px(80.0)),
                true,
            )
            .into_any_element(),
        ];

        // Mod updates
        let weak_mb = weak.clone();
        let mod_backup = self.server_settings_ui.mod_backup;
        let channel_labels: Vec<String> = [
            "channel_stable",
            "channel_beta",
            "channel_alpha",
            "channel_any",
        ]
        .iter()
        .map(|k| t(lang, k).to_string())
        .collect();
        let channel_idx = self
            .server_settings_ui
            .update_channel
            .min(channel_labels.len() - 1);
        let weak_channel_open = weak.clone();
        let weak_channel_pick = weak.clone();
        let weak_clear = weak.clone();
        let mod_rows = vec![
            setting_row(
                &pal,
                t(lang, "ssettings_mod_backup"),
                t(lang, "ssettings_mod_backup_desc"),
                toggle(
                    "ssetting_mod_backup",
                    mod_backup,
                    &pal,
                    move |next, _, _, cx| {
                        let _ = weak_mb.update(cx, |app, cx| {
                            app.server_settings_ui.mod_backup = next;
                            cx.notify();
                        });
                    },
                ),
                false,
            )
            .into_any_element(),
            setting_row(
                &pal,
                t(lang, "ssettings_channel"),
                t(lang, "ssettings_channel_desc"),
                dropdown(
                    "ssetting_channel",
                    channel_labels[channel_idx].clone(),
                    channel_idx,
                    140.0,
                    channel_labels,
                    self.open_popup == Some("ssetting_channel"),
                    &pal,
                    true,
                    move |open, _, cx| {
                        let _ = weak_channel_open.update(cx, |app, cx| {
                            if open {
                                app.open_popup = Some("ssetting_channel");
                            } else if app.open_popup == Some("ssetting_channel") {
                                app.open_popup = None;
                            }
                            cx.notify();
                        });
                    },
                    move |i, _, cx| {
                        let _ = weak_channel_pick.update(cx, |app, cx| {
                            app.server_settings_ui.update_channel = i;
                            app.open_popup = None;
                            cx.notify();
                        });
                    },
                ),
                true,
            )
            .into_any_element(),
            action_row(
                &pal,
                button(
                    "ssetting_clear_backups",
                    t(lang, "ssettings_mod_backup_clear"),
                    Some(Icon::Trash),
                    ButtonVariant::Secondary,
                    ButtonSize::Md,
                    &pal,
                    true,
                )
                .on_click(move |_, _, cx| {
                    let _ = weak_clear.update(cx, |app, cx| {
                        app.server_settings_ui.confirm_clear_backups = true;
                        cx.notify();
                    });
                }),
                true,
            )
            .into_any_element(),
        ];

        // Java
        let weak_ja = weak.clone();
        let java_auto = self.server_settings_ui.java_auto;
        let mut java_rows: Vec<AnyElement> = vec![
            setting_row(
                &pal,
                t(lang, "ssettings_java_auto"),
                t(lang, "ssettings_java_auto_desc"),
                toggle(
                    "ssetting_java_auto",
                    java_auto,
                    &pal,
                    move |next, _, _, cx| {
                        let _ = weak_ja.update(cx, |app, cx| {
                            app.server_settings_ui.java_auto = next;
                            cx.notify();
                        });
                    },
                ),
                false,
            )
            .into_any_element(),
        ];
        if !java_auto {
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
            let weak_open = weak.clone();
            let weak_pick = weak.clone();
            java_rows.push(
                setting_row(
                    &pal,
                    t(lang, "ssettings_java_version"),
                    "",
                    dropdown(
                        "ssetting_java",
                        items[current_idx].clone(),
                        current_idx,
                        210.0,
                        items,
                        self.open_popup == Some("ssetting_java"),
                        &pal,
                        true,
                        move |open, _, cx| {
                            let _ = weak_open.update(cx, |app, cx| {
                                if open {
                                    app.open_popup = Some("ssetting_java");
                                } else if app.open_popup == Some("ssetting_java") {
                                    app.open_popup = None;
                                }
                                cx.notify();
                            });
                        },
                        move |i, _, cx| {
                            let picked = ids.get(i).cloned().flatten();
                            let _ = weak_pick.update(cx, |app, cx| {
                                app.server_settings_ui.java_id = picked;
                                app.open_popup = None;
                                cx.notify();
                            });
                        },
                    ),
                    true,
                )
                .into_any_element(),
            );
        }
        java_rows.push(
            card_row(
                &pal,
                div()
                    .flex()
                    .flex_col()
                    .gap(px(tokens::TITLE_DESC_GAP))
                    .child(
                        div()
                            .text_size(px(tokens::BODY_SIZE))
                            .text_color(pal.text)
                            .child(t(lang, "ssettings_jvm_args")),
                    )
                    .child(
                        div()
                            .text_size(px(tokens::CAPTION_SIZE))
                            .text_color(pal.text_tertiary)
                            .child(t(lang, "ssettings_jvm_args_desc")),
                    )
                    .child(div().mt(px(4.0)).child(textarea_field(
                        &jvm_state,
                        Some(page_scroll),
                        &pal,
                        window,
                        cx,
                    ))),
                !java_rows.is_empty(),
            )
            .into_any_element(),
        );

        // UPnP
        let weak_upnp = weak.clone();
        let upnp_enabled = self.server_settings_ui.enable_upnp;
        let weak_upnp_check = weak.clone();
        let id_check = server.id.clone();
        let port_check = server.port;
        let weak_port_check = weak.clone();
        let id_port = server.id.clone();
        let checking = self.server_settings_ui.upnp_checking;
        let upnp_note = self.server_settings_ui.upnp_status.clone();

        let mut check_row = div()
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_2))
            .child(
                button(
                    "ssettings_upnp_check",
                    t(lang, "ssettings_upnp_check"),
                    Some(Icon::Refresh),
                    ButtonVariant::Secondary,
                    ButtonSize::Md,
                    &pal,
                    checking.is_none(),
                )
                .on_click(move |_, _, cx| {
                    let _ = weak_upnp_check.update(cx, |app, cx| {
                        app.start_upnp_check(cx, &id_check, port_check, UpnpCheckKind::Available);
                    });
                }),
            )
            .child(
                button(
                    "ssettings_upnp_port",
                    t(lang, "ssettings_upnp_check_port"),
                    Some(Icon::Server),
                    ButtonVariant::Secondary,
                    ButtonSize::Md,
                    &pal,
                    checking.is_none(),
                )
                .on_click(move |_, _, cx| {
                    let _ = weak_port_check.update(cx, |app, cx| {
                        app.start_upnp_check(cx, &id_port, port_check, UpnpCheckKind::Port);
                    });
                }),
            );
        if let Some(kind) = checking {
            let label = match kind {
                UpnpCheckKind::Available => "ssettings_upnp_check",
                UpnpCheckKind::Port => "ssettings_upnp_check_port",
            };
            check_row = check_row
                .child(spinner("ssettings_upnp_check", 14.0, &pal))
                .child(
                    div()
                        .text_size(px(tokens::CAPTION_SIZE))
                        .text_color(pal.text_secondary)
                        .child(t(lang, label)),
                );
        }
        let mut upnp_row = card_row(&pal, check_row, true);
        if let Some(note) = upnp_note {
            upnp_row = upnp_row.child(
                div()
                    .mt(px(tokens::SPACE_2))
                    .text_size(px(tokens::CAPTION_SIZE))
                    .text_color(if note.good { pal.success } else { pal.warning })
                    .child(note.text(lang)),
            );
        }
        let upnp_rows = vec![
            setting_row(
                &pal,
                t(lang, "ssettings_upnp_enable"),
                t(lang, "ssettings_upnp_enable_desc"),
                toggle(
                    "ssetting_upnp",
                    upnp_enabled,
                    &pal,
                    move |next, _, _, cx| {
                        let _ = weak_upnp.update(cx, |app, cx| {
                            app.server_settings_ui.enable_upnp = next;
                            cx.notify();
                        });
                    },
                ),
                false,
            )
            .into_any_element(),
            upnp_row.into_any_element(),
        ];

        rows_all.push(section(&pal, t(lang, "ssettings_general"), general_rows).into_any_element());
        rows_all.push(section(&pal, t(lang, "ssettings_ram"), memory_rows).into_any_element());
        rows_all
            .push(section(&pal, t(lang, "ssettings_auto_restart"), auto_rows).into_any_element());
        rows_all.push(section(&pal, t(lang, "ssettings_mods"), mod_rows).into_any_element());
        rows_all.push(section(&pal, t(lang, "ssettings_java"), java_rows).into_any_element());
        rows_all.push(section(&pal, t(lang, "ssettings_upnp"), upnp_rows).into_any_element());

        let content = div()
            .w_full()
            .px(px(tokens::PAGE_PADDING_X))
            .pb(px(tokens::SPACE_3))
            .flex()
            .flex_col()
            .children(rows_all);

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                scroll_area(scroll_key, &pal, cx.entity(), content)
                    .flex_1()
                    .min_h(px(0.0)),
            )
            .child(footer)
    }

    fn start_upnp_check(
        &mut self,
        cx: &mut Context<Self>,
        server_id: &str,
        port: u16,
        kind: UpnpCheckKind,
    ) {
        self.server_settings_ui.upnp_checking = Some(kind);
        let tx = self.bg_tx.clone();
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
                        if crate::upnp::tcp_reachable(
                            &format!("{ip}:{port}"),
                            Duration::from_secs(2),
                        ) {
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
        });
        cx.notify();
    }

    pub(crate) fn on_upnp_result(
        &mut self,
        cx: &mut Context<Self>,
        server_id: &str,
        _kind: UpnpCheckKind,
        result: Result<String, String>,
    ) {
        if self.server_settings_ui.server_id.as_deref() != Some(server_id) {
            return;
        }
        let now = self.now();
        self.server_settings_ui.upnp_checking = None;
        let note = match result {
            Ok(key) => Note::key(&key, true, now),
            Err(err) if err.starts_with("ssettings_upnp_") => Note::key(&err, false, now),
            Err(err) => Note::raw(err, false, now),
        };
        self.server_settings_ui.upnp_status = Some(note);
        cx.notify();
    }

    pub(crate) fn save_server_settings(&mut self, cx: &mut Context<Self>, server_id: &str) {
        let now = self.now();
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
        let enable_upnp = state.enable_upnp;

        let fail = |app: &mut App, key: &str| {
            app.server_settings_ui.status = Some(Note::key(key, false, now));
        };

        if new_name.is_empty() {
            fail(self, "err_name_empty");
            cx.notify();
            return;
        }
        let (Ok(ram_min), Ok(ram_max)) = (ram_min_text.parse::<u32>(), ram_max_text.parse::<u32>())
        else {
            fail(self, "err_ram_range");
            cx.notify();
            return;
        };
        if model::validate_ram(ram_min, ram_max).is_err() {
            fail(self, "err_ram_range");
            cx.notify();
            return;
        }
        let Ok(delay) = delay_text.parse::<u32>() else {
            fail(self, "err_delay_range");
            cx.notify();
            return;
        };
        let delay = delay.min(3600);

        let Some(idx) = self.servers.iter().position(|s| s.id == server_id) else {
            fail(self, "err_server_not_found");
            cx.notify();
            return;
        };
        let was_upnp = self.servers[idx].settings.enable_upnp;

        if self.servers[idx].name != new_name
            && let Err(key) =
                crate::server_ops::rename_server(&mut self.servers, server_id, &new_name)
        {
            fail(self, key);
            cx.notify();
            return;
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
        settings.enable_upnp = enable_upnp;
        settings.java_args = jvm_args_text
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .map(|l| l.to_string())
            .collect();

        if let Err(e) = crate::store::save_servers(&self.servers) {
            crate::log::error("store", format!("failed to save servers.json: {e}"));
            fail(self, "err_save_servers");
            cx.notify();
            return;
        }
        if enable_upnp != was_upnp
            && self.processes.is_active(server_id)
            && let Some(server) = self.servers.iter().find(|s| s.id == server_id)
        {
            let cmd = if enable_upnp {
                super::super::UpnpCmd::Add {
                    port: server.port,
                    name: server.name.clone(),
                }
            } else {
                super::super::UpnpCmd::Delete { port: server.port }
            };
            let _ = self.upnp_tx.send(cmd);
        }
        self.server_settings_ui.status = Some(Note::key("message_settings_saved", true, now));
        cx.notify();
    }
}
