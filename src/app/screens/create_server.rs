use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{AnimationExt as _, Context, FontWeight, IntoElement, Window, div, prelude::*, px};

use super::super::{App, Screen, ToastKind};
use crate::api;
use crate::components::button::{ButtonSize, ButtonVariant, button};
use crate::components::tokens;
use crate::components::{
    dropdown, input_field, input_field_disabled, progress_bar_fluid, scroll_area, spinner, toggle,
};
use crate::events::BgMsg;
use crate::i18n::t;
use crate::icons::Icon;
use crate::installer::{self, Reporter};
use crate::model::{ModLoaderType, Server, VersionEntry};
use crate::paths::Paths;
use crate::server_ops;

pub struct InstallUi {
    pub server_id: String,
    pub percent: f32,
    pub status: String,
    pub cancel: Arc<AtomicBool>,
}

pub struct CreateForm {
    pub name: String,
    pub mc_version: String,
    pub loader_idx: usize,
    pub loader_version: String,
    pub show_prereleases: bool,
    /// Destination root chosen by the user; `None` means the default `servers` folder.
    pub custom_parent: Option<String>,
    pub error: Option<String>,
    pub mc_versions: Vec<VersionEntry>,
    pub versions_loading: bool,
    pub versions_requested: bool,
    pub loader_versions: Vec<String>,
    pub loader_loading: bool,
    pub loader_request: Option<(ModLoaderType, String)>,
    pub install: Option<InstallUi>,
    pub importing: bool,
}

impl CreateForm {
    pub fn new(_config: &crate::model::AppConfig, _servers: &[Server]) -> Self {
        Self {
            name: String::new(),
            mc_version: String::new(),
            loader_idx: 0,
            loader_version: String::new(),
            show_prereleases: false,
            custom_parent: None,
            error: None,
            mc_versions: Vec::new(),
            versions_loading: false,
            versions_requested: false,
            loader_versions: Vec::new(),
            loader_loading: false,
            loader_request: None,
            install: None,
            importing: false,
        }
    }

    pub fn reset_error(&mut self) {
        self.error = None;
    }

    /// Drops the previous loader's version list so a new loader never shows stale values.
    pub fn reset_loader_versions(&mut self) {
        self.loader_version.clear();
        self.loader_versions.clear();
        self.loader_loading = false;
        self.loader_request = None;
    }

    /// Clears user input but keeps cached version lists.
    pub fn reset(&mut self) {
        self.name.clear();
        self.mc_version.clear();
        self.loader_idx = 0;
        self.loader_version.clear();
        self.show_prereleases = false;
        self.custom_parent = None;
        self.error = None;
        self.loader_versions.clear();
        self.loader_loading = false;
        self.loader_request = None;
        self.install = None;
    }

    pub fn loader_type(&self) -> ModLoaderType {
        ModLoaderType::ALL
            .get(self.loader_idx)
            .copied()
            .unwrap_or(ModLoaderType::Vanilla)
    }

    pub fn folder_preview(&self) -> String {
        let base = match &self.custom_parent {
            Some(parent) => std::path::PathBuf::from(parent),
            None => Paths::get().servers_dir(),
        };
        let name = self.name.trim();
        if name.is_empty() {
            base.to_string_lossy().to_string()
        } else {
            base.join(name).to_string_lossy().to_string()
        }
    }
}

fn field_label(
    pal: &crate::theme::Palette,
    text: impl Into<gpui::SharedString>,
) -> impl IntoElement {
    div()
        .pb(px(4.0))
        .text_size(px(tokens::CAPTION_SIZE))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(pal.text_secondary)
        .child(text.into())
}

fn loading_field(
    id: &'static str,
    pal: &crate::theme::Palette,
    text: String,
    width: f32,
) -> gpui::Div {
    div()
        .when(width > 0.0, |d| d.w(px(width)))
        .when(width <= 0.0, |d| d.w_full())
        .h(px(tokens::CONTROL_HEIGHT))
        .px(px(tokens::CONTROL_PADDING_X))
        .flex()
        .items_center()
        .justify_between()
        .rounded(px(tokens::RADIUS_MD))
        .bg(pal.input_bg)
        .border_1()
        .border_color(pal.border)
        .text_size(px(tokens::BODY_SIZE))
        .text_color(pal.text_secondary)
        .child(text)
        .child(spinner(id, 14.0, pal))
}

impl App {
    fn request_mc_versions(&mut self, cx: &mut Context<Self>) {
        let _ = cx;
        if self.create_form.versions_requested {
            return;
        }
        self.create_form.versions_requested = true;
        if let Some(cached) = api::load_cached_mc_versions() {
            self.create_form.mc_versions = cached;
            self.pick_default_mc_version();
            return;
        }
        self.create_form.versions_loading = true;
        let tx = self.bg_tx.clone();
        let client = self.http.clone();
        let source = self.config.download_source;
        self.runtime.spawn(async move {
            let res = api::fetch_mc_versions(&client, source).await;
            if let Ok(list) = &res {
                api::save_cached_mc_versions(list);
            }
            let _ = tx.send(BgMsg::McVersions(res));
        });
    }

    pub(crate) fn pick_default_mc_version(&mut self) {
        if !self.create_form.mc_version.is_empty() {
            return;
        }
        if let Some(v) = self
            .create_form
            .mc_versions
            .iter()
            .find(|v| v.kind == "release")
            .or_else(|| self.create_form.mc_versions.first())
        {
            self.create_form.mc_version = v.id.clone();
        }
    }

    fn request_loader_versions(&mut self, cx: &mut Context<Self>) {
        let _ = cx;
        let loader = self.create_form.loader_type();
        if loader == ModLoaderType::Vanilla {
            return;
        }
        let mc = self.create_form.mc_version.clone();
        if mc.is_empty() {
            return;
        }
        let key = (loader, mc.clone());
        if self.create_form.loader_request.as_ref() == Some(&key) {
            return;
        }
        self.create_form.loader_request = Some(key);
        self.create_form.loader_loading = true;
        self.create_form.loader_versions.clear();
        self.create_form.loader_version.clear();

        let tx = self.bg_tx.clone();
        let client = self.http.clone();
        self.runtime.spawn(async move {
            let result: Result<Vec<String>, String> = match loader {
                ModLoaderType::Paper => api::fetch_paper_builds(&client, &mc).await.map(|builds| {
                    builds
                        .into_iter()
                        .map(|b| format!("{} ({})", b.id, b.channel))
                        .collect()
                }),
                ModLoaderType::Fabric => api::fetch_fabric_loaders(&client, &mc).await,
                ModLoaderType::Quilt => api::fetch_quilt_loaders(&client, &mc).await,
                ModLoaderType::Forge => api::fetch_forge_versions(&client, &mc).await,
                ModLoaderType::NeoForge => api::fetch_neoforge_versions(&client, &mc).await,
                ModLoaderType::Vanilla => Ok(Vec::new()),
            };
            let _ = tx.send(BgMsg::LoaderVersions { loader, mc, result });
        });
    }

    pub(crate) fn finish_install(&mut self, cx: &mut Context<Self>, result: Result<(), String>) {
        let failed_id = self.create_form.install.take().map(|i| i.server_id);
        let lang = self.lang;
        match result {
            Ok(_) => {
                self.create_form.reset();
                for (key, value) in [
                    ("create_name", String::new()),
                    ("create_mc_version_input", String::new()),
                    ("create_loader_version_input", String::new()),
                ] {
                    self.queue_input(key, value);
                }
                self.detail_tab = 0;
                self.show_create = false;
                self.screen = Screen::Servers;
                self.push_toast(cx, ToastKind::Success, t(lang, "server_created"));
            }
            Err(err) => {
                if let Some(id) = failed_id {
                    server_ops::discard_failed_install(&mut self.servers, &id);
                }
                let msg = crate::i18n::t_err(lang, &err).unwrap_or_else(|| {
                    crate::log::warn("installer", format!("installation failed: {err}"));
                    t(lang, "err_install_failed").to_string()
                });
                self.create_form.error = Some(msg);
                cx.notify();
            }
        }
    }

    pub(crate) fn finish_import(&mut self, cx: &mut Context<Self>, result: Result<Server, String>) {
        self.create_form.importing = false;
        let lang = self.lang;
        match result {
            Ok(server) => {
                let id = server.id.clone();
                self.show_create = false;
                self.servers.push(server);
                if let Err(e) = crate::store::save_servers(&self.servers) {
                    crate::log::error("store", format!("failed to save servers.json: {e}"));
                    self.push_toast(cx, ToastKind::Error, t(lang, "err_save_servers"));
                }
                self.create_form.reset();
                for (key, value) in [
                    ("create_name", String::new()),
                    ("create_mc_version_input", String::new()),
                    ("create_loader_version_input", String::new()),
                ] {
                    self.queue_input(key, value);
                }
                self.detail_tab = 0;
                self.screen = Screen::ServerDetail(id);
                self.push_toast(cx, ToastKind::Success, t(lang, "server_created"));
            }
            Err(err) => {
                let msg = crate::i18n::t_err(lang, &err).unwrap_or_else(|| {
                    crate::log::warn("server_ops", format!("import failed: {err}"));
                    t(lang, "err_import_failed").to_string()
                });
                self.create_form.error = Some(msg);
            }
        }
    }

    pub(crate) fn start_import(&mut self, folder: std::path::PathBuf, cx: &mut Context<Self>) {
        self.create_form.importing = true;
        self.create_form.error = None;
        let tx = self.bg_tx.clone();
        let snapshot = self.servers.clone();
        self.runtime.spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                server_ops::import_server(&snapshot, &folder).map_err(|k| k.to_string())
            })
            .await
            .unwrap_or_else(|e| Err(format!("import task failed: {e}")));
            let _ = tx.send(BgMsg::ImportDone(res));
        });
        cx.notify();
    }

    /// Create-server dialog shown over the server list.
    pub(crate) fn create_modal_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        if !self.show_create {
            return None;
        }
        let pal = self.palette;
        let lang = self.lang;
        self.request_mc_versions(cx);
        if self.create_form.loader_type() != ModLoaderType::Vanilla {
            self.request_loader_versions(cx);
        }
        let weak = cx.entity().downgrade();

        let installing = self.create_form.install.is_some();
        let importing = self.create_form.importing;
        let install_view = self
            .create_form
            .install
            .as_ref()
            .map(|i| (i.status.clone(), i.percent, i.cancel.clone()));

        // Footer bar content.
        let footer_content: gpui::AnyElement =
            if let Some((status, percent, _cancel)) = install_view.clone() {
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(tokens::SPACE_1))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(tokens::SPACE_2))
                            .child(spinner("create_install", 16.0, &pal))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(tokens::CAPTION_SIZE))
                                    .text_color(pal.text_secondary)
                                    .child(status),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(tokens::CAPTION_SIZE))
                                    .text_color(pal.text_secondary)
                                    .child(format!("{:.0}%", percent)),
                            ),
                    )
                    .child(progress_bar_fluid(percent / 100.0, &pal))
                    .into_any_element()
            } else {
                let weak_create = weak.clone();
                let weak_import = weak.clone();
                let error = self.create_form.error.clone();
                let create_btn = button(
                    "create_submit",
                    t(lang, "create"),
                    Some(Icon::Check),
                    ButtonVariant::Primary,
                    ButtonSize::Md,
                    &pal,
                    !importing,
                )
                .on_click(move |_, _, cx| {
                    let _ = weak_create.update(cx, |app, cx| app.submit_create(cx));
                });
                let import_btn = button(
                    "create_import",
                    t(lang, "import"),
                    None,
                    ButtonVariant::Secondary,
                    ButtonSize::Md,
                    &pal,
                    !importing,
                )
                .on_click(move |_, window, cx| {
                    let tx = weak_import.update(cx, |app, _| app.bg_tx.clone()).ok();
                    if let Some(tx) = tx {
                        crate::pickers::pick_folder_async(
                            crate::pickers::hwnd(window) as usize,
                            t(lang, "import").to_string(),
                            move |path| {
                                let _ = tx.send(BgMsg::FolderPicked {
                                    kind: crate::events::FolderPickKind::ImportServer,
                                    path,
                                });
                            },
                        );
                    }
                });
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(tokens::SPACE_2))
                    .when_some(error, |row, err| {
                        row.child(
                            div()
                                .text_size(px(tokens::CAPTION_SIZE))
                                .text_color(pal.danger)
                                .child(err),
                        )
                    })
                    .when(importing, |row| {
                        row.child(spinner("create_import", 16.0, &pal)).child(
                            div()
                                .text_size(px(tokens::CAPTION_SIZE))
                                .text_color(pal.text_secondary)
                                .child(t(lang, "importing")),
                        )
                    })
                    .child(import_btn)
                    .child(create_btn)
                    .into_any_element()
            };
        // Left footer action: cancel the running install, or close the dialog.
        let left_action: gpui::AnyElement = if let Some((_, _, cancel)) = install_view.clone() {
            let weak_cancel = weak.clone();
            button(
                "create_cancel",
                t(lang, "cancel"),
                None,
                ButtonVariant::Secondary,
                ButtonSize::Md,
                &pal,
                true,
            )
            .on_click(move |_, _, cx| {
                let _ = weak_cancel.update(cx, |app, cx| {
                    if let Some(inst) = app.create_form.install.as_mut() {
                        inst.cancel.store(true, Ordering::Relaxed);
                        inst.status = t(app.lang, "cancelling").to_string();
                    }
                    let _ = &cancel;
                    cx.notify();
                });
            })
            .into_any_element()
        } else {
            let weak_close = weak.clone();
            button(
                "create_dialog_cancel",
                t(lang, "cancel"),
                None,
                ButtonVariant::Secondary,
                ButtonSize::Md,
                &pal,
                !importing,
            )
            .on_click(move |_, _, cx| {
                let _ = weak_close.update(cx, |app, cx| {
                    app.show_create = false;
                    app.open_popup = None;
                    cx.notify();
                });
            })
            .into_any_element()
        };
        let footer = div()
            .w_full()
            .px(px(tokens::SPACE_5))
            .py(px(tokens::SPACE_3))
            .border_t_1()
            .border_color(pal.divider)
            .child(
                div()
                    .w_full()
                    .min_h(px(tokens::BUTTON_HEIGHT))
                    .flex()
                    .items_center()
                    .gap(px(if installing {
                        tokens::SPACE_4
                    } else {
                        tokens::SPACE_2
                    }))
                    .child(left_action)
                    .child(footer_content),
            );

        // Form card.
        let name_val =
            if self.value("create_name").is_empty() && !self.inputs.contains_key("create_name") {
                self.create_form.name.clone()
            } else {
                self.value("create_name")
            };
        let name_state = self.input(
            "create_name",
            &name_val,
            t(lang, "name_placeholder"),
            window,
            cx,
        );

        let mut card_children: Vec<gpui::AnyElement> = Vec::new();
        let name_col: gpui::AnyElement = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .child(field_label(&pal, t(lang, "name")))
            .child(input_field(&name_state, &pal, window, cx).w_full())
            .into_any_element();

        // MC version selector.
        let mut mc_controls: Vec<gpui::AnyElement> = Vec::new();
        if self.create_form.versions_loading {
            mc_controls.push(
                loading_field(
                    "create_mc_loading",
                    &pal,
                    t(lang, "loading_versions").to_string(),
                    0.0,
                )
                .into_any_element(),
            );
        } else if self.create_form.mc_versions.is_empty() {
            let mc_state = self.input(
                "create_mc_version_input",
                &self.create_form.mc_version.clone(),
                "1.21.1",
                window,
                cx,
            );
            if !installing {
                mc_controls.push(
                    input_field(&mc_state, &pal, window, cx)
                        .w_full()
                        .into_any_element(),
                );
            } else {
                mc_controls.push(
                    input_field_disabled(&mc_state, &pal, window, cx)
                        .w_full()
                        .into_any_element(),
                );
            }
            mc_state.update(cx, |state, cx| state.set_disabled(installing, cx));
        } else {
            // Keep every release and cap only pre-releases so old releases never drop out.
            let mut items: Vec<String> = Vec::new();
            let mut prerelease_count = 0usize;
            for v in &self.create_form.mc_versions {
                if v.kind == "release" {
                    items.push(v.id.clone());
                } else if self.create_form.show_prereleases && prerelease_count < 100 {
                    prerelease_count += 1;
                    items.push(v.id.clone());
                }
            }
            let current = if self.create_form.mc_version.is_empty() {
                t(lang, "select_version").to_string()
            } else {
                self.create_form.mc_version.clone()
            };
            let weak_open = weak.clone();
            let weak_pick = weak.clone();
            let pick_items = items.clone();
            let mc_selected = items
                .iter()
                .position(|v| v == &self.create_form.mc_version)
                .unwrap_or(usize::MAX);
            mc_controls.push(
                dropdown(
                    "create_mc_version_dd",
                    current,
                    mc_selected,
                    0.0,
                    items,
                    self.open_popup == Some("create_mc_version_dd"),
                    &pal,
                    !installing,
                    move |open, _, cx| {
                        let _ = weak_open.update(cx, |app, cx| {
                            if open {
                                app.open_popup = Some("create_mc_version_dd");
                            } else if app.open_popup == Some("create_mc_version_dd") {
                                app.open_popup = None;
                            }
                            cx.notify();
                        });
                    },
                    move |idx, _, cx| {
                        let picked = pick_items.get(idx).cloned().unwrap_or_default();
                        let _ = weak_pick.update(cx, |app, cx| {
                            app.create_form.mc_version = picked;
                            app.create_form.reset_loader_versions();
                            if app.inputs.contains_key("create_loader_version_input") {
                                app.queue_input("create_loader_version_input", "");
                            }
                            app.open_popup = None;
                            cx.notify();
                        });
                    },
                )
                .into_any_element(),
            );
        }
        // Row 1: server name and Minecraft version side by side.
        card_children.push(
            div()
                .w_full()
                .py(px(10.0))
                .flex()
                .items_start()
                .gap(px(12.0))
                .child(name_col)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(field_label(&pal, t(lang, "mc_version")))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .children(mc_controls),
                        ),
                )
                .into_any_element(),
        );

        // Row 3: pre-release toggle (placed after the loader row below).
        let weak_pre = weak.clone();
        let show_pre = self.create_form.show_prereleases;
        let prereleases_row: gpui::AnyElement = div()
            .w_full()
            .py(px(10.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(tokens::BODY_SIZE))
                    .text_color(pal.text)
                    .child(t(lang, "show_prereleases")),
            )
            .child(toggle(
                "create_prereleases",
                show_pre,
                &pal,
                move |next, _, _, cx| {
                    let _ = weak_pre.update(cx, |app, cx| {
                        app.create_form.show_prereleases = next;
                        let selected_prerelease = app
                            .create_form
                            .mc_versions
                            .iter()
                            .any(|v| v.id == app.create_form.mc_version && v.kind != "release");
                        if !next && selected_prerelease {
                            app.create_form.mc_version.clear();
                            app.pick_default_mc_version();
                            app.create_form.reset_loader_versions();
                            if app.inputs.contains_key("create_loader_version_input") {
                                app.queue_input("create_loader_version_input", "");
                            }
                        }
                        cx.notify();
                    });
                },
            ))
            .into_any_element();

        // Loader + loader version row.
        let loader_items: Vec<String> = ModLoaderType::ALL
            .iter()
            .map(|l| l.display_name().to_string())
            .collect();
        let loader_current =
            loader_items[self.create_form.loader_idx.min(loader_items.len() - 1)].clone();
        let loader_selected = self.create_form.loader_idx.min(loader_items.len() - 1);
        let weak_loader_open = weak.clone();
        let weak_loader_pick = weak.clone();
        let loader_dd = dropdown(
            "create_loader",
            loader_current,
            loader_selected,
            0.0,
            loader_items,
            self.open_popup == Some("create_loader"),
            &pal,
            !installing,
            move |open, _, cx| {
                let _ = weak_loader_open.update(cx, |app, cx| {
                    if open {
                        app.open_popup = Some("create_loader");
                    } else if app.open_popup == Some("create_loader") {
                        app.open_popup = None;
                    }
                    cx.notify();
                });
            },
            move |idx, _, cx| {
                let _ = weak_loader_pick.update(cx, |app, cx| {
                    app.create_form.loader_idx = idx;
                    app.create_form.reset_loader_versions();
                    if app.inputs.contains_key("create_loader_version_input") {
                        app.queue_input("create_loader_version_input", "");
                    }
                    app.open_popup = None;
                    cx.notify();
                });
            },
        );

        let loader = self.create_form.loader_type();
        let loader_version_el: gpui::AnyElement = if loader == ModLoaderType::Vanilla {
            let st = self.input("create_loader_version_input", "-", "-", window, cx);
            st.update(cx, |state, cx| state.set_disabled(true, cx));
            input_field_disabled(&st, &pal, window, cx)
                .w_full()
                .into_any_element()
        } else if self.create_form.loader_loading {
            loading_field(
                "create_loader_loading",
                &pal,
                t(lang, "loading_versions").to_string(),
                0.0,
            )
            .into_any_element()
        } else if self.create_form.loader_versions.is_empty() {
            let st = self.input(
                "create_loader_version_input",
                &self.create_form.loader_version.clone(),
                t(lang, "latest"),
                window,
                cx,
            );
            st.update(cx, |state, cx| state.set_disabled(installing, cx));
            if installing {
                input_field_disabled(&st, &pal, window, cx)
                    .w_full()
                    .into_any_element()
            } else {
                input_field(&st, &pal, window, cx)
                    .w_full()
                    .into_any_element()
            }
        } else {
            let current = self.create_form.loader_version.clone();
            let weak_open = weak.clone();
            let weak_pick = weak.clone();
            let items = self.create_form.loader_versions.clone();
            let pick_items = items.clone();
            let selected = items.iter().position(|v| v == &current).unwrap_or(0);
            dropdown(
                "create_loader_version_dd",
                current,
                selected,
                0.0,
                items,
                self.open_popup == Some("create_loader_version_dd"),
                &pal,
                !installing,
                move |open, _, cx| {
                    let _ = weak_open.update(cx, |app, cx| {
                        if open {
                            app.open_popup = Some("create_loader_version_dd");
                        } else if app.open_popup == Some("create_loader_version_dd") {
                            app.open_popup = None;
                        }
                        cx.notify();
                    });
                },
                move |idx, _, cx| {
                    let picked = pick_items.get(idx).cloned().unwrap_or_default();
                    let _ = weak_pick.update(cx, |app, cx| {
                        app.create_form.loader_version = picked;
                        app.open_popup = None;
                        cx.notify();
                    });
                },
            )
            .into_any_element()
        };

        let divider = || div().w_full().h(px(1.0)).bg(pal.divider).into_any_element();
        // Row 2: mod loader and loader version side by side.
        card_children.push(
            div()
                .w_full()
                .py(px(10.0))
                .flex()
                .items_start()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(field_label(&pal, t(lang, "mod_loader")))
                        .child(loader_dd),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(field_label(&pal, t(lang, "loader_version")))
                        .child(loader_version_el),
                )
                .into_any_element(),
        );
        card_children.push(divider());
        card_children.push(prereleases_row);
        card_children.push(divider());
        // Row 4: destination folder with a browse button.
        let weak_browse = weak.clone();
        let browse_btn = button(
            "create_browse",
            t(lang, "browse"),
            Some(Icon::Folder),
            ButtonVariant::Secondary,
            ButtonSize::Sm,
            &pal,
            !installing && !importing,
        )
        .on_click(move |_, window, cx| {
            let tx = weak_browse.update(cx, |app, _| app.bg_tx.clone()).ok();
            if let Some(tx) = tx {
                crate::pickers::pick_folder_async(
                    crate::pickers::hwnd(window) as usize,
                    t(lang, "folder").to_string(),
                    move |path| {
                        let _ = tx.send(BgMsg::FolderPicked {
                            kind: crate::events::FolderPickKind::CreateServer,
                            path,
                        });
                    },
                );
            }
        });
        card_children.push(
            div()
                .w_full()
                .py(px(10.0))
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_2))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(tokens::TITLE_DESC_GAP))
                        .child(
                            div()
                                .text_size(px(tokens::CAPTION_SIZE))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(pal.text_secondary)
                                .child(t(lang, "folder")),
                        )
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(tokens::CAPTION_SIZE))
                                .text_color(pal.text_tertiary)
                                .child(self.create_form.folder_preview()),
                        ),
                )
                .child(browse_btn)
                .into_any_element(),
        );

        let card = div()
            .w_full()
            .px(px(tokens::SPACE_5))
            .pb(px(tokens::SPACE_1))
            .flex()
            .flex_col()
            .opacity(if installing { 0.6 } else { 1.0 })
            .children(card_children);

        let header = div()
            .w_full()
            .flex()
            .items_center()
            .px(px(tokens::SPACE_5))
            .pt(px(tokens::SPACE_4))
            .pb(px(tokens::SPACE_2))
            .child(
                div()
                    .line_height(px(tokens::LINE_DISPLAY))
                    .text_size(px(tokens::DISPLAY_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(pal.text)
                    .child(t(lang, "create_server")),
            );

        let edge = pal.edge();
        let viewport = window.viewport_size();
        let max_h = (f32::from(viewport.height) - 2.0 * tokens::DIALOG_SCREEN_MARGIN).max(320.0);
        let max_w = (f32::from(viewport.width) - 2.0 * tokens::DIALOG_SCREEN_MARGIN).max(240.0);
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(pal.overlay)
                .child(
                    div()
                        .w(px(tokens::DIALOG_WIDTH_WIDE.min(max_w)))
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
                            scroll_area("create_scroll", &pal, cx.entity(), card)
                                .flex_1()
                                .min_h(px(0.0)),
                        )
                        .child(footer)
                        .with_animation(
                            gpui::ElementId::Name("create_dialog".into()),
                            gpui::Animation::new(crate::theme::MOTION_GENTLE)
                                .with_easing(crate::theme::ease_out),
                            |el, delta| el.opacity(delta),
                        ),
                )
                .into_any_element(),
        )
    }

    fn submit_create(&mut self, cx: &mut Context<Self>) {
        if self.create_form.install.is_some() || self.create_form.importing {
            return;
        }
        let lang = self.lang;
        let name = self.value("create_name").trim().to_string();
        let form = &self.create_form;
        let mc_version = form.mc_version.trim().to_string();
        let loader_type = form.loader_type();
        let loader_version = form.loader_version.trim().to_string();
        let custom_parent = form.custom_parent.clone();

        match server_ops::create_server(
            &mut self.servers,
            &name,
            &mc_version,
            loader_type,
            &loader_version,
            custom_parent.as_deref().map(std::path::Path::new),
        ) {
            Ok(server) => {
                let cancel = Arc::new(AtomicBool::new(false));
                self.create_form.error = None;
                self.create_form.install = Some(InstallUi {
                    server_id: server.id.clone(),
                    percent: 0.0,
                    status: t(lang, "starting_install").to_string(),
                    cancel: cancel.clone(),
                });
                let tx = self.bg_tx.clone();
                let client = self.http.clone();
                let config = self.config.clone();
                let srv = server.clone();
                let reporter = Reporter::new(tx.clone(), self.notify.clone(), lang);
                self.runtime.spawn(async move {
                    let res =
                        installer::install_server(&client, &config, &srv, &reporter, cancel).await;
                    let _ = tx.send(BgMsg::InstallDone(res));
                });
                cx.notify();
            }
            Err(key) => {
                self.create_form.error = Some(t(lang, key).to_string());
                cx.notify();
            }
        }
    }
}
