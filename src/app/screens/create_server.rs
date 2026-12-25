use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use egui::{Id, RichText, ScrollArea, Ui};

use super::super::{App, Screen, ToastKind};
use crate::api;
use crate::events::{BgMsg, InstallOutcome};
use crate::i18n::t;
use crate::icons::Icon;
use crate::installer::{self, Reporter};
use crate::model::{ModLoaderType, Server, VersionEntry};
use crate::paths::Paths;
use crate::server_ops;
use crate::components::{self, tokens, ButtonVariant};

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
        let name = self.name.trim();
        if name.is_empty() {
            Paths::get().servers_dir().to_string_lossy().to_string()
        } else {
            Paths::get().server_dir(name).to_string_lossy().to_string()
        }
    }
}

fn field_label(ui: &mut Ui, pal: &crate::theme::Palette, text: &str) {
    ui.label(
        RichText::new(text)
            .font(tokens::caption_medium())
            .color(pal.text_secondary),
    );
    ui.add_space(4.0);
}

impl App {
    fn request_mc_versions(&mut self, ctx: &egui::Context) {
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
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let res = api::fetch_mc_versions(&client, source).await;
            if let Ok(list) = &res {
                api::save_cached_mc_versions(list);
            }
            let _ = tx.send(BgMsg::McVersions(res));
            ctx.request_repaint();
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

    fn request_loader_versions(&mut self, ctx: &egui::Context) {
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
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let result: Result<Vec<String>, String> = match loader {
                ModLoaderType::Paper => api::fetch_paper_builds(&client, &mc)
                    .await
                    .map(|builds| {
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
            ctx.request_repaint();
        });
    }

    pub(crate) fn finish_install(&mut self, ctx: &egui::Context, result: Result<InstallOutcome, String>) {
        let Some(install) = self.create_form.install.take() else {
            return;
        };
        let lang = self.lang;
        match result {
            Ok(outcome) => {
                if let Err(key) = server_ops::apply_install_outcome(&mut self.servers, &install.server_id, &outcome) {
                    self.create_form.error = Some(t(lang, key).to_string());
                }
                self.create_form.reset();
                self.detail_tab = 0;
                self.screen = Screen::ServerDetail(install.server_id);
                self.push_toast(ctx, ToastKind::Success, t(lang, "server_installed"));
            }
            Err(err) => {
                // Remove the half-created server so the list stays clean.
                let _ = server_ops::delete_server(&mut self.servers, &install.server_id);
                let msg = if err.starts_with("err_") {
                    t(lang, &err).to_string()
                } else {
                    err
                };
                self.create_form.install = None;
                self.create_form.error = Some(msg);
            }
        }
    }

    pub(crate) fn finish_import(&mut self, ctx: &egui::Context, result: Result<Server, String>) {
        self.create_form.importing = false;
        let lang = self.lang;
        match result {
            Ok(server) => {
                let id = server.id.clone();
                self.servers.push(server);
                if let Err(e) = crate::store::save_servers(&self.servers) {
                    crate::log::error("store", format!("failed to save servers.json: {e}"));
                    self.push_toast(ctx, ToastKind::Error, t(lang, "err_save_servers"));
                }
                self.create_form.reset();
                self.detail_tab = 0;
                self.screen = Screen::ServerDetail(id);
                self.push_toast(ctx, ToastKind::Success, t(lang, "server_created"));
            }
            Err(err) => {
                let msg = if err.starts_with("err_") {
                    t(lang, &err).to_string()
                } else {
                    err
                };
                self.create_form.error = Some(msg);
            }
        }
    }

    fn start_import(&mut self, ctx: &egui::Context, folder: std::path::PathBuf) {
        self.create_form.importing = true;
        self.create_form.error = None;
        let tx = self.bg_tx.clone();
        let ctx = ctx.clone();
        let snapshot = self.servers.clone();
        self.runtime.spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                server_ops::import_server(&snapshot, &folder).map_err(|k| k.to_string())
            })
            .await
            .unwrap_or_else(|e| Err(format!("import task failed: {e}")));
            let _ = tx.send(BgMsg::ImportDone(res));
            ctx.request_repaint();
        });
    }

    pub(super) fn create_server_screen(&mut self, ui: &mut Ui) {
        let pal = self.palette;
        let lang = self.lang;
        let ctx = ui.ctx().clone();

        self.request_mc_versions(&ctx);
        if self.create_form.loader_type() != ModLoaderType::Vanilla {
            self.request_loader_versions(&ctx);
        }

        let installing = self.create_form.install.is_some();
        let importing = self.create_form.importing;
        let install_view = self
            .create_form
            .install
            .as_ref()
            .map(|i| (i.status.clone(), i.percent, i.cancel.clone()));
        let mut cancel_clicked = false;

        components::footer_bar(ui, "create_footer", &pal, |ui| {
            if let Some((status, percent, _cancel)) = &install_view {
                if components::button(
                    ui,
                    &pal,
                    t(lang, "cancel"),
                    None,
                    ButtonVariant::Secondary,
                )
                .clicked()
                {
                    cancel_clicked = true;
                }
                ui.add_space(tokens::SPACE_2);
                components::progress_bar(ui, &pal, percent / 100.0, 150.0);
                ui.add_space(tokens::SPACE_2);
                ui.label(
                    RichText::new(format!("{:.0}%", percent))
                        .font(tokens::caption())
                        .color(pal.text_secondary),
                );
                ui.add_space(tokens::SPACE_3);
                ui.label(
                    RichText::new(status)
                        .font(tokens::caption())
                        .color(pal.text_secondary),
                );
                ui.add_space(tokens::SPACE_2);
                components::spinner(ui, &pal, 18.0);
            } else {
                if components::button(
                    ui,
                    &pal,
                    t(lang, "create"),
                    Some(Icon::Check),
                    ButtonVariant::Primary,
                )
                .clicked()
                    && !importing
                {
                    self.submit_create(&ctx);
                }
                ui.add_space(tokens::SPACE_2);
                if components::button(
                    ui,
                    &pal,
                    t(lang, "import"),
                    None,
                    ButtonVariant::Secondary,
                )
                .clicked()
                    && !importing
                {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.start_import(&ctx, folder);
                    }
                }
                if importing {
                    ui.add_space(tokens::SPACE_2);
                    components::spinner(ui, &pal, 16.0);
                    ui.label(
                        RichText::new(t(lang, "importing"))
                            .font(tokens::caption())
                            .color(pal.text_secondary),
                    );
                }
                if let Some(err) = &self.create_form.error {
                    ui.add_space(tokens::SPACE_3);
                    ui.label(
                        RichText::new(err)
                            .font(tokens::caption())
                            .color(pal.danger),
                    );
                }
            }
        });

        if cancel_clicked {
            if let Some(inst) = self.create_form.install.as_mut() {
                inst.cancel.store(true, Ordering::Relaxed);
                inst.status = t(lang, "cancelling").to_string();
            }
        }

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(tokens::PAGE_PADDING_TOP);
                components::page(ui, |ui| {
                        let width = ui.available_width();
                        ui.spacing_mut().item_spacing.y = 6.0;

                        // Card content width: page width minus both card paddings and borders.
                        let card_w =
                            width - 2.0 * (tokens::CARD_PADDING_X + tokens::CARD_BORDER);
                        components::card(ui, &pal, |ui| {
                            ui.set_width(card_w);
                            ui.add_enabled_ui(!installing, |ui| {
                                field_label(ui, &pal, t(lang, "name"));
                                components::text_input(
                                    ui,
                                    &pal,
                                    Id::unique("create_name"),
                                    &mut self.create_form.name,
                                    "My Server",
                                    card_w,
                                );
                                ui.add_space(8.0);

                                field_label(ui, &pal, t(lang, "mc_version"));
                                if self.create_form.versions_loading {
                                    components::dropdown_loading(
                                        ui,
                                        &pal,
                                        t(lang, "loading_versions"),
                                        card_w,
                                    );
                                } else if self.create_form.mc_versions.is_empty() {
                                    components::text_input(
                                        ui,
                                        &pal,
                                        Id::unique("create_mc_version"),
                                        &mut self.create_form.mc_version,
                                        "1.21.1",
                                        card_w,
                                    );
                                } else {
                                    let items: Vec<String> = self
                                        .create_form
                                        .mc_versions
                                        .iter()
                                        .filter(|v| {
                                            self.create_form.show_prereleases || v.kind == "release"
                                        })
                                        .take(150)
                                        .map(|v| v.id.clone())
                                        .collect();
                                    let current = if self.create_form.mc_version.is_empty() {
                                        t(lang, "select_version").to_string()
                                    } else {
                                        self.create_form.mc_version.clone()
                                    };
                                    if let Some(i) = components::dropdown(
                                        ui,
                                        &pal,
                                        Id::unique("create_mc_version_dd"),
                                        &current,
                                        card_w,
                                        &items,
                                    ) {
                                        self.create_form.mc_version = items[i].clone();
                                        self.create_form.reset_loader_versions();
                                    }
                                }
                                ui.add_space(6.0);

                                ui.horizontal(|ui| {
                                    let mut show_pre = self.create_form.show_prereleases;
                                    let resp = components::toggle(ui, &pal, &mut show_pre);
                                    if resp.changed() {
                                        self.create_form.show_prereleases = show_pre;
                                    }
                                    ui.label(
                                        RichText::new(t(lang, "show_prereleases"))
                                            .font(tokens::caption())
                                            .color(pal.text_secondary),
                                    );
                                });
                                ui.add_space(8.0);

                                let loader_items: Vec<String> = ModLoaderType::ALL
                                    .iter()
                                    .map(|l| l.display_name().to_string())
                                    .collect();
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        field_label(ui, &pal, t(lang, "mod_loader"));
                                        let current = &loader_items[self
                                            .create_form
                                            .loader_idx
                                            .min(loader_items.len() - 1)];
                                        if let Some(i) = components::dropdown(
                                            ui,
                                            &pal,
                                            Id::unique("create_loader"),
                                            current,
                                            160.0,
                                            &loader_items,
                                        ) {
                                            self.create_form.loader_idx = i;
                                            self.create_form.reset_loader_versions();
                                        }
                                    });
                                    ui.add_space(12.0);
                                    ui.vertical(|ui| {
                                        field_label(ui, &pal, t(lang, "loader_version"));
                                        let loader = self.create_form.loader_type();
                                        if loader == ModLoaderType::Vanilla {
                                            ui.add_enabled_ui(false, |ui| {
                                                components::text_input(
                                                    ui,
                                                    &pal,
                                                    Id::unique("create_loader_version"),
                                                    &mut self.create_form.loader_version,
                                                    "-",
                                                    170.0,
                                                );
                                            });
                                        } else if self.create_form.loader_loading {
                                            components::dropdown_loading(
                                                ui,
                                                &pal,
                                                t(lang, "loading_versions"),
                                                170.0,
                                            );
                                        } else if self.create_form.loader_versions.is_empty() {
                                            components::text_input(
                                                ui,
                                                &pal,
                                                Id::unique("create_loader_version"),
                                                &mut self.create_form.loader_version,
                                                t(lang, "latest"),
                                                170.0,
                                            );
                                        } else {
                                            let current = self.create_form.loader_version.clone();
                                            if let Some(i) = components::dropdown(
                                                ui,
                                                &pal,
                                                Id::unique("create_loader_version_dd"),
                                                &current,
                                                170.0,
                                                &self.create_form.loader_versions,
                                            ) {
                                                self.create_form.loader_version =
                                                    self.create_form.loader_versions[i].clone();
                                            }
                                        }
                                    });
                                });
                                ui.add_space(8.0);

                                field_label(ui, &pal, t(lang, "folder"));
                                let folder = self.create_form.folder_preview();
                                ui.label(
                                    RichText::new(folder)
                                        .font(tokens::caption())
                                        .color(pal.text_tertiary),
                                );
                                ui.add_space(4.0);
                            });
                        });
                        ui.add_space(tokens::SPACE_3);
                });
            });
    }

    fn submit_create(&mut self, ctx: &egui::Context) {
        let lang = self.lang;
        let form = &self.create_form;
        let name = form.name.trim().to_string();
        let mc_version = form.mc_version.trim().to_string();
        let loader_type = form.loader_type();
        let loader_version = form.loader_version.trim().to_string();

        match server_ops::create_server(
            &mut self.servers,
            &name,
            &mc_version,
            loader_type,
            &loader_version,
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
                let reporter = Reporter::new(tx.clone(), ctx.clone());
                let ctx_bg = ctx.clone();
                self.runtime.spawn(async move {
                    let res =
                        installer::install_server(&client, &config, &srv, &reporter, cancel).await;
                    let _ = tx.send(BgMsg::InstallDone(res));
                    ctx_bg.request_repaint();
                });
            }
            Err(key) => {
                self.create_form.error = Some(t(lang, key).to_string());
            }
        }
    }
}
