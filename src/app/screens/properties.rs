use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use gpui::{AnyElement, Context, IntoElement, Window, div, prelude::*, px};

use super::super::App;
use crate::components::button::{ButtonSize, ButtonVariant, button};
use crate::components::tokens;
use crate::components::{
    Segment, dropdown, footer_bar, input_field, scroll_area, section, segmented, setting_row,
    toggle, tooltip,
};
use crate::i18n::{Lang, t};
use crate::icons::Icon;
use crate::properties::{self, FieldDef, FieldKind, PropertiesDoc};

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
    pub dirty: bool,
    /// Pending reload (false) or reset-to-defaults (true) awaiting confirmation.
    pub pending_reload: Option<bool>,
}

#[derive(Clone, Copy)]
enum StatusTone {
    Good,
    Info,
    Error,
}

fn status_text(lang: Lang, status: &PropStatus) -> (String, StatusTone) {
    match status {
        PropStatus::Loaded => (t(lang, "prop_loaded").to_string(), StatusTone::Info),
        PropStatus::Saved => (t(lang, "prop_saved").to_string(), StatusTone::Good),
        PropStatus::Reset => (t(lang, "prop_reset").to_string(), StatusTone::Info),
        PropStatus::LoadError(e) => (
            format!("{}: {e}", t(lang, "prop_load_error")),
            StatusTone::Error,
        ),
        PropStatus::SaveError(e) => (
            format!("{}: {e}", t(lang, "prop_save_error")),
            StatusTone::Error,
        ),
    }
}

/// Stable `'static` id for a property field control (one leak per field).
fn static_id(prefix: &str, key: &'static str) -> &'static str {
    static IDS: OnceLock<Mutex<HashMap<&'static str, &'static str>>> = OnceLock::new();
    let map = IDS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(id) = guard.get(key) {
        return id;
    }
    let leaked: &'static str = Box::leak(format!("{prefix}_{key}").into_boxed_str());
    guard.insert(key, leaked);
    leaked
}

pub(super) fn prop_input_key(field_key: &str) -> String {
    format!("prop_{field_key}")
}

impl App {
    /// Pushes every edit field of the loaded document into the text editors.
    fn queue_all_prop_inputs(&mut self) {
        let Some(doc) = self.properties.doc.as_ref() else {
            return;
        };
        let mut updates = Vec::new();
        for sec in properties::sections() {
            for field in sec.fields {
                match field.kind {
                    FieldKind::Text | FieldKind::Int => {
                        updates.push((prop_input_key(field.key), doc.value(field)));
                    }
                    _ => {}
                }
            }
        }
        for (key, value) in updates {
            self.queue_input(&key, value);
        }
    }

    pub(crate) fn load_properties(&mut self, server_id: &str, status: Option<PropStatus>) {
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
        self.properties.dirty = false;
        self.properties.pending_reload = None;
        self.queue_all_prop_inputs();
    }

    pub(crate) fn properties_tab(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        server_id: &str,
    ) -> AnyElement {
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
        let weak = cx.entity().downgrade();

        let missing_dir = self
            .properties
            .doc
            .as_ref()
            .is_none_or(|doc| !doc.file_existed());
        if missing_dir {
            let weak_reload = weak.clone();
            let sid = server_id.to_string();
            let mut col = div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(tokens::SPACE_3));
            if self.properties.doc.is_some() {
                col = col.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(tokens::TITLE_DESC_GAP))
                        .child(
                            div()
                                .text_size(px(tokens::SUBHEADING_SIZE))
                                .text_color(pal.text_secondary)
                                .child(t(lang, "prop_file_missing")),
                        )
                        .child(
                            div()
                                .text_size(px(tokens::CAPTION_SIZE))
                                .text_color(pal.text_tertiary)
                                .child(t(lang, "prop_file_missing_hint")),
                        ),
                );
            }
            if let Some((text, tone)) = &status
                && matches!(tone, StatusTone::Error)
            {
                col = col.child(
                    div()
                        .text_size(px(tokens::BODY_SIZE))
                        .text_color(pal.danger)
                        .child(text.clone()),
                );
            }
            col = col.child(
                button(
                    "prop_reload_nodoc",
                    t(lang, "prop_reload"),
                    Some(Icon::Refresh),
                    ButtonVariant::Secondary,
                    ButtonSize::Md,
                    &pal,
                    true,
                )
                .on_click(move |_, _, cx| {
                    let sid = sid.clone();
                    let _ = weak_reload.update(cx, |app, cx| {
                        app.load_properties(&sid, Some(PropStatus::Loaded));
                        cx.notify();
                    });
                }),
            );
            return col.into_any_element();
        }

        // ---------- Footer ----------
        let weak_save = weak.clone();
        let weak_reload = weak.clone();
        let weak_reset = weak.clone();
        let sid_save = server_id.to_string();
        let sid_reload = server_id.to_string();
        let sid_reset = server_id.to_string();
        let status_el = if let Some((text, tone)) = &status {
            let color = match tone {
                StatusTone::Good => pal.success,
                StatusTone::Info => pal.text_secondary,
                StatusTone::Error => pal.danger,
            };
            div()
                .min_w(px(0.0))
                .flex_1()
                .text_size(px(tokens::CAPTION_SIZE))
                .text_color(color)
                .child(text.clone())
        } else {
            div().flex_1()
        };
        let actions = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_2))
            .child(
                button(
                    "prop_reset_btn",
                    "",
                    Some(Icon::Reset),
                    ButtonVariant::Icon,
                    ButtonSize::Md,
                    &pal,
                    true,
                )
                .tooltip(tooltip(t(lang, "prop_reset_btn"), &pal))
                .on_click(move |_, _, cx| {
                    let sid = sid_reset.clone();
                    let _ = weak_reset.update(cx, |app, cx| {
                        app.request_reload_properties(&sid, true, cx);
                    });
                }),
            )
            .child(
                button(
                    "prop_reload",
                    "",
                    Some(Icon::Refresh),
                    ButtonVariant::Icon,
                    ButtonSize::Md,
                    &pal,
                    true,
                )
                .tooltip(tooltip(t(lang, "prop_reload"), &pal))
                .on_click(move |_, _, cx| {
                    let sid = sid_reload.clone();
                    let _ = weak_reload.update(cx, |app, cx| {
                        app.request_reload_properties(&sid, false, cx);
                    });
                }),
            )
            .child(
                button(
                    "prop_save",
                    t(lang, "save"),
                    Some(Icon::Save),
                    ButtonVariant::Primary,
                    ButtonSize::Md,
                    &pal,
                    true,
                )
                .on_click(move |_, _, cx| {
                    let sid = sid_save.clone();
                    let _ = weak_save.update(cx, |app, cx| {
                        app.save_properties(&sid);
                        cx.notify();
                    });
                }),
            );
        let footer_row = div()
            .flex_1()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(tokens::SPACE_2))
            .child(status_el)
            .child(actions);
        let footer = footer_bar(&pal, footer_row);

        // ---------- Sections ----------
        let mut sections_el: Vec<AnyElement> = Vec::new();
        for sec in properties::sections() {
            let doc = self.properties.doc.as_ref().unwrap();
            let visible: Vec<&FieldDef> = sec
                .fields
                .iter()
                .filter(|f| doc.is_visible(f.key))
                .collect();
            if visible.is_empty() {
                continue;
            }
            let mut rows: Vec<AnyElement> = Vec::new();
            for (i, field) in visible.iter().enumerate() {
                let divider = i > 0;
                let doc = self.properties.doc.as_ref().unwrap();
                let value = doc.value(field);
                let control: AnyElement = match field.kind {
                    FieldKind::Text | FieldKind::Int => {
                        let key = prop_input_key(field.key);
                        let state = self.input(&key, &value, "", window, cx);
                        input_field(&state, &pal, window, cx)
                            .w(px(200.0))
                            .into_any_element()
                    }
                    FieldKind::Bool => {
                        let flag =
                            properties::parse_bool(&value).unwrap_or(field.default == "true");
                        let weak_toggle = weak.clone();
                        let field_key: &'static str = field.key;
                        let field_default: &'static str = field.default;
                        toggle(
                            static_id("prop_toggle", field.key),
                            flag,
                            &pal,
                            move |next, _, _, cx| {
                                let _ = weak_toggle.update(cx, |app, cx| {
                                    if let Some(doc) = app.properties.doc.as_mut() {
                                        let v = if next { "true" } else { "false" };
                                        let _ = field_default;
                                        doc.set_value(field_key, v.to_string());
                                        app.properties.dirty = true;
                                    }
                                    cx.notify();
                                });
                            },
                        )
                        .into_any_element()
                    }
                    FieldKind::Enum(options) => {
                        let mut labels: Vec<String> = options
                            .iter()
                            .map(|o| t(lang, o.label_key).to_string())
                            .collect();
                        let mut values: Vec<String> =
                            options.iter().map(|o| o.value.to_string()).collect();
                        if !value.is_empty()
                            && !values.iter().any(|v| v.eq_ignore_ascii_case(&value))
                        {
                            values.push(value.clone());
                            labels.push(value.clone());
                        }
                        let current_idx =
                            values.iter().position(|v| v.eq_ignore_ascii_case(&value));
                        if values.len() == 2 && current_idx.is_some() {
                            let items: Vec<Segment> =
                                labels.iter().map(|l| Segment::text(l.clone())).collect();
                            let weak_seg = weak.clone();
                            let field_key: &'static str = field.key;
                            let values_for_seg = values.clone();
                            segmented(
                                static_id("prop_segmented", field.key),
                                current_idx.unwrap_or(0),
                                items,
                                None,
                                &pal,
                                true,
                                move |idx, _, _, cx| {
                                    let v = values_for_seg.get(idx).cloned().unwrap_or_default();
                                    let _ = weak_seg.update(cx, |app, cx| {
                                        if let Some(doc) = app.properties.doc.as_mut() {
                                            doc.set_value(field_key, v);
                                        }
                                        app.properties.dirty = true;
                                        cx.notify();
                                    });
                                },
                            )
                            .into_any_element()
                        } else {
                            let current_label = current_idx
                                .map(|i| labels[i].clone())
                                .unwrap_or_else(|| value.clone());
                            let id = static_id("prop_dropdown", field.key);
                            let weak_open = weak.clone();
                            let weak_pick = weak.clone();
                            let field_key: &'static str = field.key;
                            let values_for_pick = values.clone();
                            let selected_idx =
                                current_idx.unwrap_or_else(|| values.len().saturating_sub(1));
                            dropdown(
                                id,
                                current_label,
                                selected_idx,
                                200.0,
                                labels,
                                self.open_popup == Some(id),
                                &pal,
                                true,
                                move |open, _, cx| {
                                    let _ = weak_open.update(cx, |app, cx| {
                                        if open {
                                            app.open_popup = Some(id);
                                        } else if app.open_popup == Some(id) {
                                            app.open_popup = None;
                                        }
                                        cx.notify();
                                    });
                                },
                                move |idx, _, cx| {
                                    let v = values_for_pick.get(idx).cloned().unwrap_or_default();
                                    let _ = weak_pick.update(cx, |app, cx| {
                                        if let Some(doc) = app.properties.doc.as_mut() {
                                            doc.set_value(field_key, v);
                                        }
                                        app.properties.dirty = true;
                                        app.open_popup = None;
                                        cx.notify();
                                    });
                                },
                            )
                            .into_any_element()
                        }
                    }
                };
                rows.push(
                    setting_row(
                        &pal,
                        t(lang, field.label_key),
                        t(lang, field.desc_key),
                        control,
                        divider,
                    )
                    .into_any_element(),
                );
            }
            sections_el.push(section(&pal, t(lang, sec.title_key), rows).into_any_element());
        }

        let content = div()
            .w_full()
            .px(px(tokens::PAGE_PADDING_X))
            .pt(px(tokens::SPACE_1))
            .pb(px(tokens::SPACE_2))
            .flex()
            .flex_col()
            .children(sections_el);

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                scroll_area(
                    format!("properties_scroll_{server_id}"),
                    &pal,
                    cx.entity(),
                    content,
                )
                .flex_1()
                .min_h(px(0.0)),
            )
            .child(footer)
            .into_any_element()
    }

    /// Confirms before throwing away unsaved property edits.
    pub(crate) fn request_reload_properties(
        &mut self,
        server_id: &str,
        reset: bool,
        cx: &mut Context<Self>,
    ) {
        if self.properties.dirty {
            self.properties.pending_reload = Some(reset);
        } else {
            self.reload_properties(server_id, reset);
        }
        cx.notify();
    }

    pub(crate) fn reload_properties(&mut self, server_id: &str, reset: bool) {
        let Some(server) = self.servers.iter().find(|s| s.id == server_id) else {
            return;
        };
        let path = PathBuf::from(&server.path).join("server.properties");
        match PropertiesDoc::load(&path) {
            Ok(mut new_doc) => {
                if reset {
                    new_doc.reset_to_defaults();
                }
                self.properties.server_id = Some(server_id.to_string());
                self.properties.doc = Some(new_doc);
                self.properties.status = Some(if reset {
                    PropStatus::Reset
                } else {
                    PropStatus::Loaded
                });
                self.properties.dirty = false;
                self.properties.pending_reload = None;
            }
            Err(e) => {
                crate::log::warn(
                    "properties",
                    format!("failed to reload {}: {e}", path.display()),
                );
                self.properties.status = Some(PropStatus::LoadError(e));
            }
        }
        self.queue_all_prop_inputs();
    }

    pub(crate) fn save_properties(&mut self, server_id: &str) {
        let Some(doc) = self.properties.doc.as_ref() else {
            return;
        };
        match doc.save() {
            Ok(()) => {
                self.properties.status = Some(PropStatus::Saved);
                self.properties.dirty = false;
                if let Some(port) = doc.current_port()
                    && let Some(server) = self.servers.iter_mut().find(|s| s.id == server_id)
                    && server.port != port
                {
                    server.port = port;
                    if let Err(e) = crate::store::save_servers(&self.servers) {
                        crate::log::error("store", format!("failed to save servers.json: {e}"));
                    }
                }
            }
            Err(e) => {
                crate::log::warn("properties", format!("failed to save properties: {e}"));
                self.properties.status = Some(PropStatus::SaveError(e));
            }
        }
    }
}
