mod create_server;
mod mods;
mod properties;
mod server_detail;
mod server_settings;
mod servers;
mod settings;

pub use create_server::CreateForm;
pub use mods::{ModsUi, PendingModDelete, PendingModUpdate};
pub use properties::{PropStatus, PropertiesState};
pub use server_settings::ServerSettingsUi;
pub use settings::SettingsUi;

use gpui::{AnimationExt as _, AnyElement, Context, IntoElement, Window, div, prelude::*, px};

use crate::components::badge::{BadgeTone, badge};
use crate::components::button::{ButtonSize, ButtonVariant, button};
use crate::components::scroll_area;
use crate::components::tokens;
use crate::i18n::{Lang, t, t_fmt};
use crate::icons::{self, Icon};
use crate::process::{LaunchIssue, ModConflictReport};
use crate::server_ops;
use crate::theme::Palette;

use super::{App, LaunchError, Screen, ToastKind};

pub use crate::events::UpnpCheckKind;

/// Small status message with an auto-hide lifetime.
#[derive(Debug, Clone)]
pub struct Note {
    /// Localization key or raw text.
    pub text: String,
    pub is_key: bool,
    pub good: bool,
    pub created: f64,
}

impl Note {
    pub fn key(key: &str, good: bool, created: f64) -> Self {
        Self {
            text: key.to_string(),
            is_key: true,
            good,
            created,
        }
    }

    pub fn raw(text: impl Into<String>, good: bool, created: f64) -> Self {
        Self {
            text: text.into(),
            is_key: false,
            good,
            created,
        }
    }

    pub fn text(&self, lang: Lang) -> String {
        if self.is_key {
            t(lang, &self.text).to_string()
        } else {
            self.text.clone()
        }
    }
}

impl App {
    /// Routes text-field changes to the screen that owns the field.
    pub(crate) fn on_screen_input_change(
        &mut self,
        key: &str,
        value: String,
        cx: &mut Context<Self>,
    ) {
        match key {
            "console_command" | "rename_input" => {}
            "create_name" => self.create_form.name = value,
            "create_mc_version_input" => self.create_form.mc_version = value,
            "create_loader_version_input" => self.create_form.loader_version = value,
            "settings_ram_max" => {
                self.settings_ui.ram_max = value;
                self.on_settings_ram_change(cx);
            }
            "settings_ram_min" => {
                self.settings_ui.ram_min = value;
                self.on_settings_ram_change(cx);
            }
            "ssetting_name" => self.server_settings_ui.name = value,
            "ssetting_ram_min" => self.server_settings_ui.ram_min = value,
            "ssetting_ram_max" => self.server_settings_ui.ram_max = value,
            "ssetting_restart_delay" => self.server_settings_ui.auto_restart_delay = value,
            "ssetting_jvm_args" => self.server_settings_ui.jvm_args = value,
            other => {
                if let Some(field_key) = other.strip_prefix("prop_")
                    && let Some(field) = crate::properties::field(field_key)
                    && let Some(doc) = self.properties.doc.as_mut()
                {
                    doc.set_value(field.key, value);
                    self.properties.dirty = true;
                }
            }
        }
        let _ = cx;
    }

    /// Routes Enter presses in text fields.
    pub(crate) fn on_screen_input_enter(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match key {
            "console_command" => {
                if let Screen::ServerDetail(id) = self.screen.clone()
                    && self.processes.is_active(&id)
                {
                    self.send_console_command(cx, &id);
                }
            }
            "rename_input" => {
                if let Screen::ServerDetail(id) = self.screen.clone() {
                    self.commit_rename(window, cx, &id);
                }
            }
            _ => {}
        }
    }

    /// Confirmation dialogs layered over the whole window.
    pub(crate) fn modals_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let pal = self.palette;
        let lang = self.lang;
        if let Some(error) = self.launch_error.clone() {
            let weak_ok = cx.entity().downgrade();
            let ok = button(
                "launch_error_ok",
                self.tr("ok"),
                None,
                ButtonVariant::Primary,
                ButtonSize::Md,
                &pal,
                true,
            )
            .min_w(px(72.0))
            .on_click(move |_, _, cx| {
                let _ = weak_ok.update(cx, |app, cx| {
                    app.launch_error = None;
                    cx.notify();
                });
            });
            return Some(self.error_dialog_layer(&error, ok.into_any_element(), lang, window, cx));
        }
        if self.update_confirm {
            let required = self.update_available.as_ref().is_some_and(|u| u.required);
            let weak_confirm = cx.entity().downgrade();
            let weak_cancel = cx.entity().downgrade();
            let confirm = button(
                "confirm_update_yes",
                self.tr("update_confirm_yes"),
                None,
                ButtonVariant::Primary,
                ButtonSize::Md,
                &pal,
                true,
            )
            .w_full()
            .on_click(move |_, _, cx| {
                let _ = weak_confirm.update(cx, |app, cx| {
                    app.update_confirm = false;
                    app.start_update_apply(cx);
                });
            });
            let cancel = if required {
                None
            } else {
                Some(
                    button(
                        "confirm_update_no",
                        self.tr("cancel"),
                        None,
                        ButtonVariant::Secondary,
                        ButtonSize::Md,
                        &pal,
                        true,
                    )
                    .w_full()
                    .on_click(move |_, _, cx| {
                        let _ = weak_cancel.update(cx, |app, cx| {
                            app.update_confirm = false;
                            cx.notify();
                        });
                    })
                    .into_any_element(),
                )
            };
            let (title_key, message_key) = if required {
                ("update_required_title", "update_required_message")
            } else {
                ("update_confirm_title", "update_confirm_message")
            };
            return Some(self.dialog_layer(
                t(lang, title_key),
                t(lang, message_key),
                confirm.into_any_element(),
                cancel,
            ));
        }
        if self.server_settings_ui.confirm_clear_backups {
            let weak_confirm = cx.entity().downgrade();
            let weak_cancel = cx.entity().downgrade();
            let confirm = button(
                "confirm_clear_backups_yes",
                self.tr("delete"),
                None,
                ButtonVariant::Danger,
                ButtonSize::Md,
                &pal,
                true,
            )
            .w_full()
            .on_click(move |_, _, cx| {
                let _ = weak_confirm.update(cx, |app, cx| {
                    let mut ok = true;
                    if let Some(sid) = app.server_settings_ui.server_id.clone()
                        && let Some(server) = app.servers.iter().find(|s| s.id == sid)
                    {
                        let dir = std::path::Path::new(&server.path)
                            .join("backups")
                            .join("mods");
                        if dir.is_dir()
                            && let Err(e) = std::fs::remove_dir_all(&dir)
                        {
                            ok = false;
                            crate::log::warn("server", format!("failed to clear backups: {e}"));
                        }
                    }
                    let now = app.now();
                    app.server_settings_ui.status = Some(Note::key(
                        if ok {
                            "mod_backup_clear_done"
                        } else {
                            "mod_backup_clear_failed"
                        },
                        ok,
                        now,
                    ));
                    app.server_settings_ui.confirm_clear_backups = false;
                    cx.notify();
                });
            });
            let cancel = button(
                "confirm_clear_backups_no",
                self.tr("cancel"),
                None,
                ButtonVariant::Secondary,
                ButtonSize::Md,
                &pal,
                true,
            )
            .w_full()
            .on_click(move |_, _, cx| {
                let _ = weak_cancel.update(cx, |app, cx| {
                    app.server_settings_ui.confirm_clear_backups = false;
                    cx.notify();
                });
            });
            return Some(self.dialog_layer(
                t(lang, "mod_backup_clear_title"),
                t(lang, "mod_backup_clear_confirm"),
                confirm.into_any_element(),
                Some(cancel.into_any_element()),
            ));
        }
        if let Some(id) = self.settings_ui.pending_java_delete.clone() {
            let label = self
                .config
                .java_installations
                .iter()
                .find(|j| j.id == id)
                .map(|j| format!("{} {} ({})", j.name, j.major_version, j.path))
                .unwrap_or_default();
            let message = t_fmt(lang, "settings_java_delete_message", &[&label]);
            let weak_confirm = cx.entity().downgrade();
            let weak_cancel = cx.entity().downgrade();
            let confirm = button(
                "confirm_java_delete_yes",
                self.tr("delete"),
                None,
                ButtonVariant::Danger,
                ButtonSize::Md,
                &pal,
                true,
            )
            .w_full()
            .on_click(move |_, _, cx| {
                let id = id.clone();
                let _ = weak_confirm.update(cx, |app, cx| {
                    app.settings_ui.pending_java_delete = None;
                    if crate::java::remove_java(&mut app.config, &id) {
                        if app.save_config_with_toast(cx) {
                            app.note_saved("java");
                        }
                    } else {
                        app.push_toast(
                            cx,
                            ToastKind::Error,
                            t(app.lang, "settings_java_delete_failed"),
                        );
                    }
                    cx.notify();
                });
            });
            let cancel = button(
                "confirm_java_delete_no",
                self.tr("cancel"),
                None,
                ButtonVariant::Secondary,
                ButtonSize::Md,
                &pal,
                true,
            )
            .w_full()
            .on_click(move |_, _, cx| {
                let _ = weak_cancel.update(cx, |app, cx| {
                    app.settings_ui.pending_java_delete = None;
                    cx.notify();
                });
            });
            return Some(self.dialog_layer(
                self.tr("settings_java_delete_title"),
                &message,
                confirm.into_any_element(),
                Some(cancel.into_any_element()),
            ));
        }
        if let Some(reset) = self.properties.pending_reload {
            let sid = self.properties.server_id.clone();
            let weak_confirm = cx.entity().downgrade();
            let weak_cancel = cx.entity().downgrade();
            let confirm = button(
                "prop_discard_confirm",
                self.tr("prop_discard_confirm"),
                None,
                ButtonVariant::Danger,
                ButtonSize::Md,
                &pal,
                true,
            )
            .w_full()
            .on_click(move |_, _, cx| {
                let sid = sid.clone();
                let _ = weak_confirm.update(cx, |app, cx| {
                    if let Some(sid) = sid {
                        app.reload_properties(&sid, reset);
                    }
                    app.properties.pending_reload = None;
                    cx.notify();
                });
            });
            let cancel = button(
                "prop_discard_cancel",
                self.tr("cancel"),
                None,
                ButtonVariant::Secondary,
                ButtonSize::Md,
                &pal,
                true,
            )
            .w_full()
            .on_click(move |_, _, cx| {
                let _ = weak_cancel.update(cx, |app, cx| {
                    app.properties.pending_reload = None;
                    cx.notify();
                });
            });
            return Some(self.dialog_layer(
                t(lang, "prop_discard_title"),
                t(lang, "prop_discard_message"),
                confirm.into_any_element(),
                Some(cancel.into_any_element()),
            ));
        }
        if self.pending_mod_update.is_some() {
            let weak_confirm = cx.entity().downgrade();
            let weak_cancel = cx.entity().downgrade();
            let confirm = button(
                "confirm_mod_update_yes",
                self.tr("mods_update_confirm_yes"),
                None,
                ButtonVariant::Primary,
                ButtonSize::Md,
                &pal,
                true,
            )
            .w_full()
            .on_click(move |_, _, cx| {
                let _ = weak_confirm.update(cx, |app, cx| app.confirm_mods_update(cx));
            });
            let cancel = button(
                "confirm_mod_update_no",
                self.tr("cancel"),
                None,
                ButtonVariant::Secondary,
                ButtonSize::Md,
                &pal,
                true,
            )
            .w_full()
            .on_click(move |_, _, cx| {
                let _ = weak_cancel.update(cx, |app, cx| {
                    app.pending_mod_update = None;
                    cx.notify();
                });
            });
            return Some(self.dialog_layer(
                t(lang, "mods_update_confirm_title"),
                t(lang, "mods_update_confirm_message"),
                confirm.into_any_element(),
                Some(cancel.into_any_element()),
            ));
        }
        if let Some(id) = self.pending_delete.clone() {
            let name = self
                .servers
                .iter()
                .find(|s| s.id == id)
                .map(|s| s.name.clone())
                .unwrap_or_default();
            let message = t_fmt(lang, "delete_server_message", &[&name]);
            let weak = cx.entity().downgrade();
            let weak_confirm = weak.clone();
            let weak_cancel = weak.clone();
            let danger_confirm = button(
                "confirm_delete_yes",
                self.tr("delete"),
                None,
                ButtonVariant::Danger,
                ButtonSize::Md,
                &pal,
                true,
            )
            .w_full()
            .on_click(move |_, window, cx| {
                let _ = weak_confirm.update(cx, |app, cx| app.confirm_delete_server(window, cx));
            });
            let cancel = button(
                "confirm_delete_no",
                self.tr("cancel"),
                None,
                ButtonVariant::Secondary,
                ButtonSize::Md,
                &pal,
                true,
            )
            .w_full()
            .on_click(move |_, _, cx| {
                let _ = weak_cancel.update(cx, |app, cx| {
                    app.pending_delete = None;
                    cx.notify();
                });
            });
            return Some(self.dialog_layer(
                self.tr("delete_server_title"),
                &message,
                danger_confirm.into_any_element(),
                Some(cancel.into_any_element()),
            ));
        }
        if let Some(pending) = self.pending_mod_delete.clone() {
            let title_key = if pending.plugin {
                "delete_plugin_title"
            } else {
                "delete_mod_title"
            };
            let template = if pending.plugin {
                t(lang, "delete_plugin_confirm")
            } else {
                t(lang, "delete_mod_confirm")
            };
            let message =
                template
                    .replacen("{}", &pending.name, 1)
                    .replacen("{}", &pending.file_name, 1);
            let weak_confirm = cx.entity().downgrade();
            let weak_cancel = cx.entity().downgrade();
            let confirm = button(
                "confirm_mod_delete_yes",
                self.tr("delete"),
                None,
                ButtonVariant::Danger,
                ButtonSize::Md,
                &pal,
                true,
            )
            .w_full()
            .on_click(move |_, window, cx| {
                let _ = weak_confirm.update(cx, |app, cx| app.confirm_delete_mod(window, cx));
            });
            let cancel = button(
                "confirm_mod_delete_no",
                self.tr("cancel"),
                None,
                ButtonVariant::Secondary,
                ButtonSize::Md,
                &pal,
                true,
            )
            .w_full()
            .on_click(move |_, _, cx| {
                let _ = weak_cancel.update(cx, |app, cx| {
                    app.pending_mod_delete = None;
                    cx.notify();
                });
            });
            return Some(self.dialog_layer(
                t(lang, title_key),
                &message,
                confirm.into_any_element(),
                Some(cancel.into_any_element()),
            ));
        }
        None
    }

    /// WinUI 3 ContentDialog-like surface: dimmed backdrop, elevated solid
    /// card, 20 px title, readable body and two equal full-width commands.
    fn dialog_layer(
        &self,
        title: &str,
        message: &str,
        confirm: AnyElement,
        cancel: Option<AnyElement>,
    ) -> AnyElement {
        let pal = self.palette;
        let edge = pal.edge();
        let card = div()
            .w(px(crate::components::tokens::DIALOG_WIDTH))
            .flex()
            .flex_col()
            .rounded(px(crate::components::tokens::RADIUS_LG))
            .bg(pal.popup_bg)
            .border_1()
            .border_color(edge)
            .shadow_lg()
            .child(
                div()
                    .px(px(crate::components::tokens::SPACE_5))
                    .pt(px(crate::components::tokens::SPACE_5))
                    .pb(px(crate::components::tokens::SPACE_5))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(crate::components::tokens::DISPLAY_SIZE))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(pal.text)
                            .child(title.to_string()),
                    )
                    .child(
                        div()
                            .mt(px(crate::components::tokens::SPACE_2))
                            .text_size(px(crate::components::tokens::SUBHEADING_SIZE))
                            .text_color(pal.text_secondary)
                            .child(message.to_string()),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .px(px(crate::components::tokens::SPACE_5))
                    .pb(px(crate::components::tokens::SPACE_5))
                    .flex()
                    .gap(px(crate::components::tokens::SPACE_2))
                    .when_some(cancel, |row, cancel| {
                        row.child(div().flex_1().flex_col().child(cancel))
                    })
                    .child(div().flex_1().flex_col().child(confirm)),
            );
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(pal.overlay)
            .child(
                card.with_animation(
                    crate::components::eid(format!("dialog:{title}")),
                    gpui::Animation::new(crate::theme::MOTION_GENTLE)
                        .with_easing(crate::theme::ease_out),
                    |el, delta| el.opacity(delta),
                ),
            )
            .into_any_element()
    }

    /// Dialog listing every problem that prevented the server from starting.
    fn error_dialog_layer(
        &self,
        error: &LaunchError,
        confirm: AnyElement,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pal = self.palette;
        let edge = pal.edge();
        let has_mods = error
            .issues
            .iter()
            .any(|issue| matches!(issue, LaunchIssue::ModConflict(_)));
        let max_lines = 10;
        let mut list = div()
            .mt(px(tokens::SPACE_3))
            .flex()
            .flex_col()
            .gap(px(tokens::SPACE_2));
        let mut text_shown = 0usize;
        let mut text_total = 0usize;
        for issue in &error.issues {
            match issue {
                LaunchIssue::Text(text) => {
                    text_total += 1;
                    if text_shown < max_lines {
                        text_shown += 1;
                        list = list.child(text_issue_row(text, &pal));
                    }
                }
                LaunchIssue::ModConflict(report) => {
                    list = list.child(mod_conflict_section(report, lang, &pal));
                }
            }
        }
        let hidden = text_total.saturating_sub(text_shown);
        if hidden > 0 {
            list = list.child(
                div()
                    .text_size(px(tokens::CAPTION_SIZE))
                    .text_color(pal.text_tertiary)
                    .child(t_fmt(lang, "launch_error_more", &[&hidden.to_string()])),
            );
        }
        let header = div()
            .px(px(tokens::SPACE_5))
            .pt(px(tokens::SPACE_5))
            .pb(px(tokens::SPACE_2))
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_2))
            .child(icons::icon(Icon::Warning, 18.0, pal.danger, 1.8))
            .child(
                div()
                    .text_size(px(tokens::DISPLAY_SIZE))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(pal.text)
                    .child(error.title.clone()),
            );
        let body = div()
            .px(px(tokens::SPACE_5))
            .pb(px(tokens::SPACE_4))
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(tokens::SUBHEADING_SIZE))
                    .line_height(px(18.0))
                    .text_color(pal.text_secondary)
                    .child(error.message.clone()),
            )
            .child(list);
        let width = if has_mods {
            460.0
        } else {
            tokens::DIALOG_WIDTH
        };
        let max_h = (f32::from(window.viewport_size().height) - 32.0).max(320.0);
        let card = div()
            .w(px(width))
            .max_h(px(max_h))
            .flex()
            .flex_col()
            .rounded(px(tokens::RADIUS_LG))
            .bg(pal.popup_bg)
            .border_1()
            .border_color(edge)
            .shadow_lg()
            .child(header)
            .child(
                scroll_area("launch_error_scroll", &pal, cx.entity(), body)
                    .flex_1()
                    .min_h(px(0.0)),
            )
            .child(
                div()
                    .w_full()
                    .px(px(tokens::SPACE_5))
                    .py(px(tokens::SPACE_3))
                    .border_t_1()
                    .border_color(pal.divider)
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(confirm),
            );
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(pal.overlay)
            .child(
                card.with_animation(
                    crate::components::eid("dialog:launch_error"),
                    gpui::Animation::new(crate::theme::MOTION_GENTLE)
                        .with_easing(crate::theme::ease_out),
                    |el, delta| el.opacity(delta),
                ),
            )
            .into_any_element()
    }

    fn confirm_delete_server(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let _ = window;
        let Some(id) = self.pending_delete.clone() else {
            return;
        };
        self.processes.remove(&id);
        if self.properties.server_id.as_deref() == Some(id.as_str()) {
            self.properties = PropertiesState::default();
        }
        if self.mods_ui.server_id.as_deref() == Some(id.as_str()) {
            self.mods_ui = ModsUi::default();
        }
        if self.server_settings_ui.server_id.as_deref() == Some(id.as_str()) {
            self.server_settings_ui = ServerSettingsUi::default();
        }
        match server_ops::delete_server(&mut self.servers, &id) {
            Ok(kept_folder) => {
                let lang = self.lang;
                self.push_toast(cx, ToastKind::Success, t(lang, "server_deleted"));
                if let Some(folder) = kept_folder {
                    let path = folder.to_string_lossy();
                    let msg = t_fmt(lang, "server_deleted_folder_kept", &[&path]);
                    self.push_toast(cx, ToastKind::Warning, msg);
                }
                if self.screen == Screen::ServerDetail(id.clone()) {
                    self.screen = Screen::Servers;
                }
                if self
                    .renaming
                    .as_ref()
                    .map(|(rid, _)| rid == &id)
                    .unwrap_or(false)
                {
                    self.renaming = None;
                }
            }
            Err(key) => {
                let msg = self.tr(key);
                self.push_toast(cx, ToastKind::Error, msg);
            }
        }
        self.pending_delete = None;
        cx.notify();
    }
}

fn text_issue_row(text: &str, pal: &Palette) -> gpui::Div {
    div()
        .flex()
        .items_start()
        .gap(px(tokens::SPACE_2))
        .child(
            div()
                .flex_none()
                .mt(px(6.0))
                .size(px(5.0))
                .rounded(px(2.5))
                .bg(pal.danger),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(px(tokens::BODY_SIZE))
                .line_height(px(18.0))
                .text_color(pal.text)
                .child(text.to_string()),
        )
}

fn mod_conflict_section(report: &ModConflictReport, lang: Lang, pal: &Palette) -> gpui::Div {
    let mut cards = div().flex().flex_col().gap(px(6.0));
    for m in &report.mods {
        let mut header = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(tokens::SPACE_2));
        header = header.child(
            div()
                .text_size(px(tokens::BODY_SIZE))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(pal.text)
                .child(m.name.clone()),
        );
        if !m.id.is_empty() {
            header = header.child(
                div()
                    .text_size(px(tokens::CAPTION_SIZE))
                    .text_color(pal.text_tertiary)
                    .child(m.id.clone()),
            );
        }
        if !m.version.is_empty() {
            header = header.child(badge(m.version.clone(), BadgeTone::Neutral, pal));
        }
        let mut card = div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .px(px(tokens::SPACE_2))
            .py(px(6.0))
            .rounded(px(tokens::RADIUS_MD))
            .bg(pal.control)
            .border_1()
            .border_color(pal.border)
            .child(header);
        if let Some(req) = &m.requirement {
            card = card.child(
                div()
                    .text_size(px(tokens::CAPTION_SIZE))
                    .line_height(px(16.0))
                    .text_color(pal.text_secondary)
                    .child(report.requirement_text(req, lang)),
            );
        }
        if let Some(line) = report.replacement_text(m, lang) {
            card = card.child(
                div()
                    .text_size(px(tokens::CAPTION_SIZE))
                    .line_height(px(16.0))
                    .text_color(pal.text_secondary)
                    .child(line),
            );
        }
        if let Some(suggestion) = &m.suggestion {
            card = card.child(
                div()
                    .text_size(px(tokens::CAPTION_SIZE))
                    .line_height(px(16.0))
                    .text_color(pal.text_secondary)
                    .child(suggestion.clone()),
            );
        }
        if !m.compatible_with.is_empty() {
            let targets: Vec<String> = m
                .compatible_with
                .iter()
                .map(|target| report.compatibility_text(target, lang))
                .collect();
            card = card.child(
                div()
                    .text_size(px(tokens::CAPTION_SIZE))
                    .line_height(px(16.0))
                    .text_color(pal.text_secondary)
                    .child(format!(
                        "{} {}",
                        t(lang, "mod_replace_compatible"),
                        targets.join(", ")
                    )),
            );
        }
        cards = cards.child(card);
    }
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(tokens::SUBHEADING_SIZE))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(pal.danger)
                .child(t_fmt(
                    lang,
                    "mods_incompatible_count",
                    &[&report.mods.len().to_string()],
                )),
        )
        .child(cards)
}
