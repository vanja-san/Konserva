mod create_server;
mod mods;
mod properties;
mod server_detail;
mod server_settings;
mod servers;
mod settings;

pub use create_server::CreateForm;
pub use mods::{ModsUi, PendingModDelete};
pub use properties::{PropStatus, PropertiesState};
pub use server_settings::ServerSettingsUi;
pub use settings::SettingsUi;

use egui::{Pos2, Rect, Ui, Vec2};

use crate::i18n::{Lang, t, t_fmt};
use crate::server_ops;
use crate::components;

use super::{App, Screen, ToastKind};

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
    #[allow(dead_code)]
    pub(super) fn placeholder_screen(&mut self, ui: &mut Ui, title: &str, subtitle: &str) {
        let pal = self.palette;
        let rect = ui.available_rect_before_wrap();
        let center = rect.center();
        let row_w = (rect.width() - 2.0 * crate::components::tokens::PAGE_PADDING_X).max(120.0);
        crate::components::align_text::paint_in(
            ui.painter(),
            Rect::from_center_size(Pos2::new(center.x, center.y - 12.0), Vec2::new(row_w, 22.0)),
            title,
            crate::components::tokens::heading(),
            pal.text,
            crate::components::TextAnchor::Center,
        );
        crate::components::align_text::paint_in(
            ui.painter(),
            Rect::from_center_size(Pos2::new(center.x, center.y + 12.0), Vec2::new(row_w, 20.0)),
            subtitle,
            crate::components::tokens::caption(),
            pal.text_tertiary,
            crate::components::TextAnchor::Center,
        );
    }

    pub(super) fn content(&mut self, ui: &mut egui::Ui) {
        match self.screen.clone() {
            Screen::Servers => self.servers_screen(ui),
            Screen::CreateServer => self.create_server_screen(ui),
            Screen::ServerDetail(id) => self.server_detail_screen(ui, &id),
            Screen::Settings => self.settings_screen(ui),
        }
    }

    pub(super) fn pending_delete_modal(&mut self, ctx: &egui::Context) {
        let Some(id) = self.pending_delete.clone() else {
            return;
        };
        let name = self
            .servers
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.name.clone())
            .unwrap_or_default();
        let pal = self.palette;
        let lang = self.lang;
        let message = t_fmt(lang, "delete_server_message", &[&name]);
        let result = components::confirm_dialog(
            ctx,
            &pal,
            self.tr("delete_server_title"),
            &message,
            self.tr("delete"),
            self.tr("cancel"),
            true,
        );
        match result {
            Some(true) => {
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
                    Ok(()) => {
                        self.push_toast(ctx, ToastKind::Success, self.tr("server_deleted"));
                        if self.screen == Screen::ServerDetail(id.clone()) {
                            self.screen = Screen::Servers;
                        }
                        if self.renaming.as_ref().map(|(rid, _)| rid == &id).unwrap_or(false) {
                            self.renaming = None;
                        }
                    }
                    Err(key) => {
                        let msg = self.tr(key);
                        self.push_toast(ctx, ToastKind::Error, msg);
                    }
                }
                self.pending_delete = None;
            }
            Some(false) => self.pending_delete = None,
            None => {}
        }
    }
}
