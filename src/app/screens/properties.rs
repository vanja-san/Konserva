use std::path::PathBuf;

use egui::{Id, RichText, ScrollArea, Ui, UiBuilder};

use super::super::App;
use crate::i18n::{Lang, t};
use crate::icons::Icon;
use crate::properties::{self, FieldDef, FieldKind, PropertiesDoc};
use crate::store;
use crate::theme::Palette;
use crate::components::{self, tokens, ButtonVariant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropStatus {
    Loaded,
    Saved,
    Reset,
    LoadError(String),
    SaveError(String),
}

#[derive(Default)]
pub struct PropertiesState {
    pub server_id: Option<String>,
    pub doc: Option<PropertiesDoc>,
    pub status: Option<PropStatus>,
}

impl App {
    pub(super) fn load_properties(&mut self, server_id: &str, status: Option<PropStatus>) {
        let Some(server) = self.servers.iter().find(|s| s.id == server_id) else {
            return;
        };
        let path = PathBuf::from(&server.path).join("server.properties");
        self.properties.server_id = Some(server_id.to_string());
        match PropertiesDoc::load(&path) {
            Ok(doc) => {
                let missing = !doc.file_existed();
                self.properties.doc = Some(doc);
                self.properties.status = if missing { None } else { status };
            }
            Err(e) => {
                crate::log::warn(
                    "properties",
                    format!("failed to load {}: {e}", path.display()),
                );
                self.properties.doc = None;
                self.properties.status = Some(PropStatus::LoadError(e));
            }
        }
    }

    pub(super) fn properties_tab(&mut self, ui: &mut Ui, server_id: &str) {
        if self.properties.server_id.as_deref() != Some(server_id) {
            self.load_properties(server_id, Some(PropStatus::Loaded));
        }
        let pal = self.palette;
        let lang = self.lang;
        let status = self
            .properties
            .status
            .as_ref()
            .map(|s| status_text(lang, s));

        let Some(mut doc) = self.properties.doc.take() else {
            let mut reload = false;
            let rect = ui.available_rect_before_wrap();
            let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
            child.vertical_centered(|ui| {
                ui.add_space(rect.height() * 0.4);
                if let Some((text, _)) = &status {
                    ui.label(
                        RichText::new(text)
                            .font(tokens::body())
                            .color(pal.text_secondary),
                    );
                }
                ui.add_space(10.0);
                if components::button(
                    ui,
                    &pal,
                    t(lang, "prop_reload"),
                    Some(Icon::Refresh),
                    ButtonVariant::Secondary,
                )
                .clicked()
                {
                    reload = true;
                }
            });
            if reload {
                self.load_properties(server_id, Some(PropStatus::Loaded));
            }
            return;
        };

        if !doc.file_existed() {
            components::empty_state(
                ui,
                &pal,
                Icon::File,
                t(lang, "prop_file_missing"),
                t(lang, "prop_file_missing_hint"),
            );
            self.properties.doc = Some(doc);
            return;
        }

        let mut save = false;
        let mut reload = false;
        let mut reset = false;

        components::footer_bar(ui, "properties_bottom_panel", &pal, |ui| {
            if components::button(
                ui,
                &pal,
                t(lang, "save"),
                Some(Icon::Save),
                ButtonVariant::Primary,
            )
            .clicked()
            {
                save = true;
            }
            ui.add_space(tokens::SPACE_2);
            if components::button(ui, &pal, t(lang, "prop_reload"), None, ButtonVariant::Secondary)
                .clicked()
            {
                reload = true;
            }
            ui.add_space(tokens::SPACE_2);
            if components::button(
                ui,
                &pal,
                t(lang, "prop_reset_btn"),
                None,
                ButtonVariant::Secondary,
            )
            .clicked()
            {
                reset = true;
            }
            if let Some((text, is_error)) = &status {
                ui.add_space(tokens::SPACE_2);
                ui.label(
                    RichText::new(text)
                        .font(tokens::caption())
                        .color(if *is_error { pal.danger } else { pal.success }),
                );
            }
        });

        ScrollArea::vertical()
            .id_salt(("properties_scroll", server_id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(tokens::PAGE_PADDING_TOP);
                components::page(ui, |ui| {
                    for section in properties::sections() {
                        let visible: Vec<&FieldDef> = section
                            .fields
                            .iter()
                            .filter(|f| doc.is_visible(f.key))
                            .collect();
                        if visible.is_empty() {
                            continue;
                        }
                        components::section(ui, &pal, t(lang, section.title_key), |ui| {
                            for field in visible {
                                let title = t(lang, field.label_key);
                                let desc = t(lang, field.desc_key);
                                components::setting_row(ui, &pal, title, desc, |ui| {
                                    render_control(ui, &pal, lang, &mut doc, field);
                                });
                            }
                        });
                    }
                    ui.add_space(tokens::SPACE_2);
                });
            });

        if save {
            match doc.save() {
                Ok(()) => {
                    self.properties.status = Some(PropStatus::Saved);
                    if let Some(port) = doc.current_port() {
                        if let Some(server) = self.servers.iter_mut().find(|s| s.id == server_id) {
                            if server.port != port {
                                server.port = port;
                                if let Err(e) = store::save_servers(&self.servers) {
                                    crate::log::error(
                                        "store",
                                        format!("failed to save servers.json: {e}"),
                                    );
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    crate::log::warn("properties", format!("failed to save properties: {e}"));
                    self.properties.status = Some(PropStatus::SaveError(e));
                }
            }
        }

        if reload || reset {
            let path = doc.path().to_path_buf();
            match PropertiesDoc::load(&path) {
                Ok(new_doc) => {
                    doc = new_doc;
                    self.properties.status = Some(if reset {
                        PropStatus::Reset
                    } else {
                        PropStatus::Loaded
                    });
                }
                Err(e) => {
                    crate::log::warn(
                        "properties",
                        format!("failed to reload {}: {e}", path.display()),
                    );
                    self.properties.status = Some(PropStatus::LoadError(e));
                }
            }
        }

        self.properties.doc = Some(doc);
    }
}

fn status_text(lang: Lang, status: &PropStatus) -> (String, bool) {
    match status {
        PropStatus::Loaded => (t(lang, "prop_loaded").to_string(), false),
        PropStatus::Saved => (t(lang, "prop_saved").to_string(), false),
        PropStatus::Reset => (t(lang, "prop_reset").to_string(), false),
        PropStatus::LoadError(e) => (
            format!("{}: {e}", t(lang, "prop_load_error")),
            true,
        ),
        PropStatus::SaveError(e) => (
            format!("{}: {e}", t(lang, "prop_save_error")),
            true,
        ),
    }
}

fn render_control(
    ui: &mut Ui,
    pal: &Palette,
    lang: Lang,
    doc: &mut PropertiesDoc,
    field: &FieldDef,
) {
    let value = doc.value(field);
    match field.kind {
        FieldKind::Text | FieldKind::Int => {
            let mut text = value;
            let resp = components::text_input(
                ui,
                pal,
                Id::unique(("prop_input", field.key)),
                &mut text,
                "",
                200.0,
            );
            if resp.changed() {
                doc.set_value(field.key, text);
            }
        }
        FieldKind::Bool => {
            let mut flag = properties::parse_bool(&value).unwrap_or(field.default == "true");
            if components::toggle(ui, pal, &mut flag).changed() {
                doc.set_value(
                    field.key,
                    if flag { "true" } else { "false" }.to_string(),
                );
            }
        }
        FieldKind::Enum(options) => {
            let mut labels: Vec<String> =
                options.iter().map(|o| t(lang, o.label_key).to_string()).collect();
            let mut values: Vec<String> =
                options.iter().map(|o| o.value.to_string()).collect();
            // Keep custom values that are not in the schema selectable and intact.
            if !value.is_empty() && !values.iter().any(|v| v.eq_ignore_ascii_case(&value)) {
                values.push(value.clone());
                labels.push(value.clone());
            }
            let current_idx = values.iter().position(|v| v.eq_ignore_ascii_case(&value));
            // Small option sets use a segmented control; larger ones a dropdown.
            if values.len() <= 3 && current_idx.is_some() {
                let items: Vec<components::Segment> = labels
                    .iter()
                    .map(|l| components::Segment::text(l.as_str()))
                    .collect();
                if let Some(idx) = components::segmented(
                    ui,
                    pal,
                    Id::unique(("prop_segmented", field.key)),
                    current_idx.unwrap_or(0),
                    &items,
                    0.0,
                ) {
                    doc.set_value(field.key, values[idx].clone());
                }
            } else {
                let current_label = current_idx
                    .map(|i| labels[i].clone())
                    .unwrap_or_else(|| value.clone());
                if let Some(idx) = components::dropdown(
                    ui,
                    pal,
                    Id::unique(("prop_dropdown", field.key)),
                    &current_label,
                    200.0,
                    &labels,
                ) {
                    doc.set_value(field.key, values[idx].clone());
                }
            }
        }
    }
}
