use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use egui::{Color32, CornerRadius, Id, Pos2, Rect, RichText, ScrollArea, Sense, Ui, Vec2};

use super::super::{App, ToastKind};
use crate::components::{self, tokens, BadgeTone, ButtonVariant, TileTone};
use crate::events::BgMsg;
use crate::i18n::{t, t_fmt};
use crate::icons::{self, Icon};
use crate::model::{ModLoaderType, Server};
use crate::mods::cache::{self, ModMetadataCacheEntry, ModUpdateCacheEntry};
use crate::mods::service::{self, AppliedUpdate, ApplyError};
use crate::mods::{self, ModItem, ModUpdateInfo};
use crate::theme;

/// Key used for maps/caches: clean file name (no `.disabled`) in lowercase.
pub fn clean_key(file_name: &str) -> String {
    mods::clean_file_name_key(file_name).to_ascii_lowercase()
}

fn path_key(path: &str) -> String {
    path.to_ascii_lowercase()
}

#[derive(Default)]
pub struct ModsUi {
    pub server_id: Option<String>,
    /// `mods` or `plugins`.
    pub folder: String,
    pub items: Vec<ModItem>,
    pub folder_exists: bool,
    /// clean key -> (title, version) from Modrinth.
    pub meta: HashMap<String, (String, String)>,
    /// lowercase path -> SHA-512.
    pub hashes: HashMap<String, String>,
    /// clean key -> available update.
    pub updates: HashMap<String, ModUpdateInfo>,
    pub checking: bool,
    /// Auto/background check: do not toast its failure.
    pub quiet_check: bool,
    pub updating: bool,
    /// Clean key of the mod being updated individually (None during "update all").
    pub updating_key: Option<String>,
    /// (current, total, file name) of the running update.
    pub progress: Option<(usize, usize, String)>,
    /// Updates waiting for the server to stop before an "update all" run.
    pub pending_update_all: Option<Vec<(ModItem, ModUpdateInfo)>>,
    pub status_text: String,
    pub check_ok_until: f64,
    pub update_all_ok_until: f64,
    /// clean key -> time until which the "Mod updated" label stays visible.
    pub updated_until: HashMap<String, f64>,
}

#[derive(Clone)]
pub struct PendingModDelete {
    pub server_id: String,
    pub name: String,
    pub file_name: String,
    pub file_path: String,
    pub plugin: bool,
}

#[derive(Clone, Copy)]
enum ModsAction {
    Toggle,
    Delete,
    Update,
}

fn spinner_in(ui: &mut Ui, pal: &theme::Palette, rect: Rect, size: f32) {
    let inner = Rect::from_center_size(rect.center(), Vec2::splat(size));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    components::spinner(&mut child, pal, size);
}

fn painted_icon_button(
    ui: &mut Ui,
    pal: &theme::Palette,
    icon: Icon,
    color: Option<Color32>,
    enabled: bool,
) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(tokens::ICON_BUTTON_SIZE), sense);
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(tokens::RADIUS_MD), pal.hover);
    }
    let c = color.unwrap_or(if hovered { pal.text } else { pal.text_secondary });
    icons::draw(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(tokens::ICON_SIZE)),
        icon,
        c.gamma_multiply(if enabled { 1.0 } else { 0.42 }),
        1.7,
    );
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

impl App {
    fn mods_folder_name(loader: ModLoaderType) -> &'static str {
        if loader == ModLoaderType::Paper {
            "plugins"
        } else {
            "mods"
        }
    }

    /// Scans the add-on folder of the server and keeps metadata/updates for files
    /// whose name is still present.
    fn scan_mods_folder(&mut self, server: &Server) {
        let folder = Self::mods_folder_name(server.loader_type());
        let dir = Path::new(&server.path).join(folder);
        let items = mods::scan_items(&dir, self.lang);
        self.mods_ui.folder_exists = dir.is_dir();
        self.mods_ui.items = items;
        self.mods_ui.folder = folder.to_string();
        let valid: HashSet<String> = self
            .mods_ui
            .items
            .iter()
            .map(|i| clean_key(&i.file_name))
            .collect();
        self.mods_ui.updates.retain(|k, _| valid.contains(k));
        self.mods_ui.meta.retain(|k, _| valid.contains(k));
        self.mods_ui.updated_until.retain(|k, _| valid.contains(k));
    }

    fn uncached_paths(&self) -> Vec<String> {
        self.mods_ui
            .items
            .iter()
            .filter(|i| !self.mods_ui.meta.contains_key(&clean_key(&i.file_name)))
            .map(|i| i.file_path.clone())
            .collect()
    }

    /// Opens the mods/plugins tab for `server`: resets state when the server
    /// changed, loads the cached data and starts a background refresh.
    pub(super) fn mods_tab_open(&mut self, ctx: &egui::Context, server: &Server) {
        if self.mods_ui.server_id.as_deref() == Some(server.id.as_str()) {
            return;
        }
        self.mods_ui = ModsUi {
            server_id: Some(server.id.clone()),
            ..ModsUi::default()
        };
        let folder = Self::mods_folder_name(server.loader_type());
        let dir = Path::new(&server.path).join(folder);
        self.mods_ui.folder = folder.to_string();
        self.mods_ui.folder_exists = dir.is_dir();
        self.mods_ui.items = mods::scan_items(&dir, self.lang);

        let cached = cache::load_cache(&server.id).unwrap_or_default();
        let mut uncached = Vec::new();
        for item in &self.mods_ui.items {
            let key = clean_key(&item.file_name);
            let mut have_title = false;
            if let Some(entry) = mods::map_get_ci(&cached.titles, &key) {
                if entry.file_size == item.file_size as i64 {
                    have_title = true;
                    if !entry.sha512.trim().is_empty() {
                        self.mods_ui.hashes.insert(
                            path_key(&item.file_path),
                            entry.sha512.trim().to_ascii_lowercase(),
                        );
                    }
                    if !entry.title.is_empty() || !entry.version.is_empty() {
                        self.mods_ui
                            .meta
                            .insert(key.clone(), (entry.title.clone(), entry.version.clone()));
                    }
                }
            }
            if !have_title {
                uncached.push(item.file_path.clone());
            }
            if let Some(entry) = mods::map_get_ci(&cached.updates, &key) {
                if entry.file_size == item.file_size as i64 {
                    if let Some(update) = &entry.update {
                        let mut update = update.clone();
                        update.file_path = item.file_path.clone();
                        self.mods_ui.updates.insert(key.clone(), update);
                    }
                }
            }
        }

        let supports_updates = mods::supports_mod_updates(server.loader_type());
        let active = self.processes.is_active(&server.id);
        let auto_check = supports_updates
            && !active
            && !self.mods_ui.items.is_empty()
            && cache::should_auto_check(&cached, &self.mods_ui.items, chrono::Utc::now());

        if uncached.is_empty() && !auto_check {
            return;
        }
        self.spawn_mods_refresh(ctx, server, uncached, auto_check, auto_check);
    }

    /// Resolves metadata for `resolve_paths` and optionally checks updates for all items.
    fn spawn_mods_refresh(
        &mut self,
        ctx: &egui::Context,
        server: &Server,
        resolve_paths: Vec<String>,
        check_updates: bool,
        quiet_check: bool,
    ) {
        let all_paths: Vec<String> = self
            .mods_ui
            .items
            .iter()
            .map(|i| i.file_path.clone())
            .collect();
        if all_paths.is_empty() {
            return;
        }
        if check_updates {
            if self.mods_ui.checking || self.mods_ui.updating {
                return;
            }
            self.mods_ui.checking = true;
            self.mods_ui.quiet_check = quiet_check;
            self.mods_ui.updates.clear();
            self.mods_ui.status_text.clear();
        }
        let precomputed: HashMap<String, String> = all_paths
            .iter()
            .filter_map(|p| {
                mods::map_get_ci(&self.mods_ui.hashes, &path_key(p))
                    .map(|h| (p.clone(), h.clone()))
            })
            .collect();
        let tx = self.bg_tx.clone();
        let client = self.http.clone();
        let ctx = ctx.clone();
        let server_id = server.id.clone();
        let loader = server.loader_type();
        let mc_version = server.mc_version.clone();
        let channel = server.settings.update_channel;

        self.runtime.spawn(async move {
            let hash_inputs = all_paths.clone();
            let computed = tokio::task::spawn_blocking(move || {
                service::compute_hashes(&hash_inputs, &precomputed)
            })
            .await
            .unwrap_or_default();

            let ui_hashes: HashMap<String, String> = computed
                .iter()
                .map(|(hash, path)| (path_key(path), hash.clone()))
                .collect();
            if !ui_hashes.is_empty() {
                let mut dto: HashMap<String, crate::events::ModMetadataDto> = HashMap::new();
                if !resolve_paths.is_empty() {
                    let metadata = service::resolve_metadata(&client, &resolve_paths, &computed).await;
                    for (path, meta) in metadata {
                        dto.insert(
                            path,
                            crate::events::ModMetadataDto {
                                title: meta.title,
                                version: meta.version,
                            },
                        );
                    }
                }
                let _ = tx.send(BgMsg::ModsMetadata {
                    server_id: server_id.clone(),
                    metadata: dto,
                    hashes: ui_hashes,
                });
                ctx.request_repaint();
            }

            if check_updates {
                let result = if mods::supports_mod_updates(loader) {
                    let updates = service::check_for_updates(
                        &client,
                        &all_paths,
                        loader,
                        &mc_version,
                        channel,
                        &computed,
                    )
                    .await;
                    Ok(updates)
                } else {
                    Err("mods_update_not_supported".to_string())
                };
                let _ = tx.send(BgMsg::ModsChecked {
                    server_id,
                    result,
                });
                ctx.request_repaint();
            }
        });
    }

    pub(crate) fn on_mods_metadata(
        &mut self,
        _ctx: &egui::Context,
        server_id: &str,
        metadata: HashMap<String, crate::events::ModMetadataDto>,
        hashes: HashMap<String, String>,
    ) {
        if self.mods_ui.server_id.as_deref() != Some(server_id) {
            return;
        }
        self.mods_ui.hashes.extend(hashes);
        for (path, dto) in metadata {
            let Some(name) = Path::new(&path).file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let key = clean_key(name);
            let item = self
                .mods_ui
                .items
                .iter()
                .find(|i| path_key(&i.file_path) == path_key(&path));
            let fallback_title = item.map(|i| i.name.clone()).unwrap_or_default();
            let fallback_version = item.map(|i| i.version.clone()).unwrap_or_default();
            let old_title = self
                .mods_ui
                .meta
                .get(&key)
                .map(|(title, _)| title.clone())
                .unwrap_or_default();
            let title = if dto.title.trim().is_empty() {
                if old_title.is_empty() {
                    fallback_title
                } else {
                    old_title
                }
            } else {
                dto.title
            };
            let version = if dto.version.trim().is_empty() {
                fallback_version
            } else {
                dto.version
            };
            self.mods_ui.meta.insert(key, (title, version));
        }
        self.save_mods_cache(server_id, false);
    }

    pub(crate) fn on_mods_checked(
        &mut self,
        ctx: &egui::Context,
        server_id: &str,
        result: Result<HashMap<String, ModUpdateInfo>, String>,
    ) {
        if self.mods_ui.server_id.as_deref() != Some(server_id) {
            return;
        }
        self.mods_ui.checking = false;
        let quiet = self.mods_ui.quiet_check;
        self.mods_ui.quiet_check = false;
        match result {
            Ok(map) => {
                self.mods_ui.updates.clear();
                for (path, update) in map {
                    if let Some(name) = Path::new(&path).file_name().and_then(|n| n.to_str()) {
                        self.mods_ui.updates.insert(clean_key(name), update);
                    }
                }
                let count = self.mods_ui.updates.len();
                self.mods_ui.status_text = if count > 0 {
                    t_fmt(self.lang, "mods_updates_found", &[&count.to_string()])
                } else {
                    String::new()
                };
                self.save_mods_cache(server_id, true);
                if !quiet && count == 0 {
                    let now = ctx.input(|i| i.time);
                    self.mods_ui.check_ok_until = now + 1.2;
                    ctx.request_repaint_after(Duration::from_millis(1250));
                }
            }
            Err(err) => {
                crate::log::warn("mods", format!("update check failed: {err}"));
                if !quiet {
                    let msg = if err.starts_with("err_") || err.starts_with("mods_") {
                        t(self.lang, &err).to_string()
                    } else {
                        format!("{}: {err}", t(self.lang, "mods_check_updates_error"))
                    };
                    self.push_toast(ctx, ToastKind::Error, msg);
                }
            }
        }
    }

    fn save_mods_cache(&mut self, server_id: &str, checked_ok: bool) {
        if self.mods_ui.server_id.as_deref() != Some(server_id) {
            return;
        }
        let mut data = cache::load_cache(server_id).unwrap_or_default();
        data.mod_files.clear();
        data.titles.clear();
        data.updates.clear();
        for item in &self.mods_ui.items {
            let key = clean_key(&item.file_name);
            data.mod_files.insert(key.clone(), item.file_size as i64);
            if let Some((title, version)) = self.mods_ui.meta.get(&key) {
                let sha512 = self
                    .mods_ui
                    .hashes
                    .get(&path_key(&item.file_path))
                    .cloned()
                    .unwrap_or_default();
                data.titles.insert(
                    key.clone(),
                    ModMetadataCacheEntry {
                        file_size: item.file_size as i64,
                        title: if title.trim().is_empty() {
                            item.name.clone()
                        } else {
                            title.clone()
                        },
                        version: if version.trim().is_empty() {
                            item.version.clone()
                        } else {
                            version.clone()
                        },
                        sha512,
                    },
                );
            }
            if let Some(update) = self.mods_ui.updates.get(&key) {
                let mut update = update.clone();
                update.file_path = item.file_path.clone();
                data.updates.insert(
                    key,
                    ModUpdateCacheEntry {
                        file_size: item.file_size as i64,
                        update: Some(update),
                    },
                );
            }
        }
        if checked_ok {
            data.last_updates_check_utc = Some(chrono::Utc::now());
        }
        cache::save_cache(server_id, &data);
    }

    fn spawn_mods_update(
        &mut self,
        ctx: &egui::Context,
        server: &Server,
        jobs: Vec<(ModItem, ModUpdateInfo)>,
    ) {
        if jobs.is_empty() || self.mods_ui.updating {
            return;
        }
        self.mods_ui.updating = true;
        self.mods_ui.progress = Some((0, jobs.len(), jobs[0].1.download_file_name.clone()));
        let backup_dir = if server.settings.mod_backup_enabled {
            let dir = PathBuf::from(&server.path).join("backups").join("mods");
            if let Err(e) = std::fs::create_dir_all(&dir) {
                crate::log::warn(
                    "mods",
                    format!("failed to create mod backup folder '{}': {e}", dir.display()),
                );
            }
            dir
        } else {
            PathBuf::new()
        };
        let tx = self.bg_tx.clone();
        let client = self.http.clone();
        let ctx_bg = ctx.clone();
        let server_id = server.id.clone();
        self.runtime.spawn(async move {
            let cancel = Arc::new(AtomicBool::new(false));
            let total = jobs.len();
            let mut success_count = 0usize;
            for (idx, (item, update)) in jobs.into_iter().enumerate() {
                let _ = tx.send(BgMsg::ModsUpdateProgress {
                    server_id: server_id.clone(),
                    current: idx + 1,
                    total,
                    name: update.download_file_name.clone(),
                });
                ctx_bg.request_repaint();
                let result = service::apply_update(&client, &update, &backup_dir, &cancel).await;
                match &result {
                    Ok(_) => success_count += 1,
                    Err(e) => crate::log::warn(
                        "mods",
                        format!("failed to update {}: {e}", item.file_name),
                    ),
                }
                let _ = tx.send(BgMsg::ModUpdateResult {
                    server_id: server_id.clone(),
                    old_file_name: item.file_name.clone(),
                    old_file_path: item.file_path.clone(),
                    update,
                    result,
                });
                ctx_bg.request_repaint();
            }
            let _ = tx.send(BgMsg::ModsUpdateDone {
                server_id,
                success_count,
                total,
            });
            ctx_bg.request_repaint();
        });
    }

    fn request_update_all(
        &mut self,
        ctx: &egui::Context,
        server: &Server,
        jobs: Vec<(ModItem, ModUpdateInfo)>,
    ) {
        if jobs.is_empty() || self.mods_ui.updating || self.mods_ui.pending_update_all.is_some() {
            return;
        }
        if self.processes.is_active(&server.id) {
            self.mods_ui.pending_update_all = Some(jobs);
            self.stop_server(&server.id);
            ctx.request_repaint_after(Duration::from_millis(200));
        } else {
            self.spawn_mods_update(ctx, server, jobs);
        }
    }

    /// Starts a queued "update all" once its server has stopped.
    pub(crate) fn maybe_start_pending_mods_update_all(&mut self, ctx: &egui::Context) {
        if self.mods_ui.pending_update_all.is_none() {
            return;
        }
        let Some(server_id) = self.mods_ui.server_id.clone() else {
            self.mods_ui.pending_update_all = None;
            return;
        };
        let Some(server) = self.servers.iter().find(|s| s.id == server_id).cloned() else {
            self.mods_ui.pending_update_all = None;
            return;
        };
        if self.processes.is_active(&server.id) || self.mods_ui.updating {
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        }
        let Some(jobs) = self.mods_ui.pending_update_all.take() else {
            return;
        };
        self.spawn_mods_update(ctx, &server, jobs);
    }

    pub(crate) fn on_mod_update_result(
        &mut self,
        ctx: &egui::Context,
        server_id: &str,
        old_file_name: &str,
        old_file_path: &str,
        update: &ModUpdateInfo,
        result: &Result<AppliedUpdate, ApplyError>,
    ) {
        if self.mods_ui.server_id.as_deref() != Some(server_id) {
            return;
        }
        let old_key = clean_key(old_file_name);
        let single = self.mods_ui.updating_key.is_some();
        match result {
            Ok(applied) => {
                self.mods_ui.updates.remove(&old_key);
                let old_title = self
                    .mods_ui
                    .meta
                    .get(&old_key)
                    .map(|(title, _)| title.clone())
                    .unwrap_or_default();
                if old_title.trim().is_empty() || applied.new_file_name.trim().is_empty() {
                    return;
                }
                let Some(dir) = Path::new(old_file_path).parent() else {
                    return;
                };
                let new_path = dir.join(&applied.new_file_name);
                if std::fs::metadata(&new_path).is_err() {
                    return;
                }
                let new_key = clean_key(&applied.new_file_name);
                self.mods_ui
                    .meta
                    .insert(new_key.clone(), (old_title, update.latest_version.clone()));
                self.mods_ui.hashes.insert(
                    path_key(&new_path.to_string_lossy()),
                    update.latest_hash.trim().to_ascii_lowercase(),
                );
                if single {
                    let now = ctx.input(|i| i.time);
                    self.mods_ui.updated_until.insert(new_key, now + 3.0);
                    ctx.request_repaint_after(Duration::from_millis(3100));
                }
            }
            Err(err) => {
                if single {
                    let msg =
                        t_fmt(self.lang, "modupdate_prefix", &[&err.localized(self.lang)]);
                    self.push_toast(ctx, ToastKind::Warning, msg);
                }
            }
        }
    }

    pub(crate) fn on_mods_update_done(
        &mut self,
        ctx: &egui::Context,
        server_id: &str,
        success_count: usize,
        _total: usize,
    ) {
        if self.mods_ui.server_id.as_deref() != Some(server_id) {
            return;
        }
        let was_all = self.mods_ui.updating_key.is_none();
        self.mods_ui.updating = false;
        self.mods_ui.updating_key = None;
        self.mods_ui.progress = None;
        let Some(server) = self.servers.iter().find(|s| s.id == server_id).cloned() else {
            return;
        };
        if was_all {
            self.mods_ui.updates.clear();
            self.mods_ui.status_text =
                t_fmt(self.lang, "mods_update_complete", &[&success_count.to_string()]);
            let now = ctx.input(|i| i.time);
            self.mods_ui.update_all_ok_until = now + 1.2;
            ctx.request_repaint_after(Duration::from_millis(1250));
        } else {
            self.mods_ui.status_text.clear();
        }
        self.scan_mods_folder(&server);
        self.save_mods_cache(server_id, false);
        // Resolve metadata for files that were never cached (renamed or unknown mods).
        let uncached = self.uncached_paths();
        if !uncached.is_empty() {
            self.spawn_mods_refresh(ctx, &server, uncached, false, true);
        }
    }

    pub(crate) fn pending_mod_delete_modal(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending_mod_delete.clone() else {
            return;
        };
        let pal = self.palette;
        let lang = self.lang;
        let title = if pending.plugin {
            t(lang, "delete_plugin_title")
        } else {
            t(lang, "delete_mod_title")
        };
        let template = if pending.plugin {
            t(lang, "delete_plugin_confirm")
        } else {
            t(lang, "delete_mod_confirm")
        };
        let message = template
            .replacen("{}", &pending.name, 1)
            .replacen("{}", &pending.file_name, 1);
        let result = components::confirm_dialog(
            ctx,
            &pal,
            title,
            &message,
            t(lang, "delete"),
            t(lang, "cancel"),
            true,
        );
        match result {
            Some(true) => {
                self.pending_mod_delete = None;
                match mods::delete_item(&pending.file_path) {
                    Ok(()) => {
                        if let Some(server) = self
                            .servers
                            .iter()
                            .find(|s| s.id == pending.server_id)
                            .cloned()
                        {
                            self.scan_mods_folder(&server);
                            self.mods_ui
                                .updates
                                .remove(&clean_key(&pending.file_name));
                            self.save_mods_cache(&pending.server_id, false);
                        }
                    }
                    Err(e) => {
                        crate::log::warn(
                            "mods",
                            format!("failed to delete {}: {e}", pending.file_path),
                        );
                        let key = if pending.plugin {
                            "plugin_delete_error"
                        } else {
                            "mod_delete_error"
                        };
                        let msg = format!("{}: {e}", t(lang, key));
                        self.push_toast(ctx, ToastKind::Error, msg);
                    }
                }
            }
            Some(false) => self.pending_mod_delete = None,
            None => {}
        }
    }

    pub(super) fn mods_tab(&mut self, ui: &mut Ui, server: &Server) {
        let pal = self.palette;
        let lang = self.lang;
        let ctx = ui.ctx().clone();
        let is_plugin = server.loader_type() == ModLoaderType::Paper;
        let supports_updates = mods::supports_mod_updates(server.loader_type());

        self.mods_tab_open(&ctx, server);

        let now = ctx.input(|i| i.time);
        let folder = self.mods_ui.folder.clone();
        let folder_dir = Path::new(&server.path).join(&folder);
        let items = self.mods_ui.items.clone();
        let updates = self.mods_ui.updates.clone();
        let meta = self.mods_ui.meta.clone();
        let list_icon = if is_plugin { Icon::Plug } else { Icon::Cube };

        // ---------- Header ----------
        ui.add_space(tokens::PAGE_PADDING_TOP);
        let mut toggle_all_clicked = false;
        let mut open_folder_clicked = false;
        let mut check_clicked = false;
        let mut update_all_clicked = false;
        components::align_items::row(ui, tokens::SPACE_2, |ui| {
            ui.add_space(tokens::PAGE_PADDING_X);
            let list_icon = if is_plugin { Icon::Plug } else { Icon::Cube };
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
            icons::draw(ui.painter(), ir, list_icon, pal.text_secondary, 1.8);
            let list_key = if is_plugin { "plugins_list" } else { "mods_list" };
            ui.label(
                RichText::new(t(lang, list_key))
                    .font(tokens::heading())
                    .color(pal.text),
            );
            if !items.is_empty() {
                components::badge(ui, &pal, &items.len().to_string(), BadgeTone::Neutral)
                    .on_hover_text(t(lang, "mods_count_tooltip"));
            }
            if !is_plugin && !updates.is_empty() {
                components::badge(ui, &pal, &updates.len().to_string(), BadgeTone::Warning)
                    .on_hover_text(t(lang, "mods_updates_count_tooltip"));
            }

            // Items are added right to left: folder, toggle-all, update-all, check.
            components::align_items::trailing(ui, tokens::ACTION_GAP, |ui| {
                ui.add_space(tokens::PAGE_PADDING_X);
                let folder_tip = t(
                    lang,
                    if is_plugin {
                        "plugins_open_folder"
                    } else {
                        "mods_open_folder"
                    },
                );
                if painted_icon_button(ui, &pal, Icon::Folder, None, true)
                    .on_hover_text(folder_tip)
                    .clicked()
                {
                    open_folder_clicked = true;
                }

                if is_plugin {
                    let any_enabled = items.iter().any(|i| i.enabled);
                    let label = if any_enabled {
                        t(lang, "plugins_toggle_all_disable")
                    } else {
                        t(lang, "plugins_toggle_all_enable")
                    };
                    ui.add_enabled_ui(!items.is_empty(), |ui| {
                        if components::button(ui, &pal, label, None, ButtonVariant::Secondary)
                            .on_hover_text(t(lang, "plugins_toggle_all"))
                            .clicked()
                        {
                            toggle_all_clicked = true;
                        }
                    });
                } else {
                    let toggle_tip = t(
                        lang,
                        if items.iter().any(|i| i.enabled) {
                            "mods_toggle_all_disable"
                        } else {
                            "mods_toggle_all_enable"
                        },
                    );
                    if painted_icon_button(ui, &pal, Icon::ToggleAll, None, !items.is_empty())
                        .on_hover_text(toggle_tip)
                        .clicked()
                    {
                        toggle_all_clicked = true;
                    }

                    if supports_updates {
                        let updating_all =
                            self.mods_ui.updating && self.mods_ui.updating_key.is_none();
                        let show_all_ok = !updating_all && self.mods_ui.update_all_ok_until > now;
                        if updating_all {
                            let (r, _) = ui.allocate_exact_size(
                                Vec2::splat(tokens::ICON_BUTTON_SIZE),
                                Sense::hover(),
                            );
                            spinner_in(ui, &pal, r, 18.0);
                        } else if show_all_ok {
                            let (r, _) = ui.allocate_exact_size(
                                Vec2::splat(tokens::ICON_BUTTON_SIZE),
                                Sense::hover(),
                            );
                            icons::draw(
                                ui.painter(),
                                Rect::from_center_size(
                                    r.center(),
                                    Vec2::splat(tokens::ICON_SIZE),
                                ),
                                Icon::Check,
                                pal.success,
                                2.0,
                            );
                        } else if !updates.is_empty() {
                            let enabled = !self.mods_ui.checking
                                && !self.mods_ui.updating
                                && self.mods_ui.pending_update_all.is_none();
                            if painted_icon_button(ui, &pal, Icon::ArrowUp, None, enabled)
                                .on_hover_text(t(lang, "mods_update_all_tooltip"))
                                .clicked()
                            {
                                update_all_clicked = true;
                            }
                        }

                        if self.mods_ui.checking {
                            let (r, _) = ui.allocate_exact_size(
                                Vec2::splat(tokens::ICON_BUTTON_SIZE),
                                Sense::hover(),
                            );
                            spinner_in(ui, &pal, r, 18.0);
                        } else if self.mods_ui.check_ok_until > now {
                            let (r, _) = ui.allocate_exact_size(
                                Vec2::splat(tokens::ICON_BUTTON_SIZE),
                                Sense::hover(),
                            );
                            icons::draw(
                                ui.painter(),
                                Rect::from_center_size(
                                    r.center(),
                                    Vec2::splat(tokens::ICON_SIZE),
                                ),
                                Icon::Check,
                                pal.success,
                                2.0,
                            );
                        } else {
                            let enabled = !self.mods_ui.updating
                                && self.mods_ui.pending_update_all.is_none();
                            if painted_icon_button(ui, &pal, Icon::Refresh, None, enabled)
                                .on_hover_text(t(lang, "mods_check_updates_tooltip"))
                                .clicked()
                            {
                                check_clicked = true;
                            }
                        }
                    }
                }
            });
        });
        ui.add_space(tokens::SPACE_3);

        if open_folder_clicked {
            if folder_dir.is_dir() {
                if crate::server_ops::open_folder(&folder_dir.to_string_lossy()).is_err() {
                    self.push_toast(&ctx, ToastKind::Error, t(lang, "err_open_folder"));
                }
            } else {
                let key = if is_plugin {
                    "plugins_folder_not_found"
                } else {
                    "mods_folder_not_found"
                };
                self.push_toast(&ctx, ToastKind::Info, t(lang, key));
            }
        }
        if toggle_all_clicked && !items.is_empty() {
            mods::toggle_all(&items);
            if let Some(server) = self.servers.iter().find(|s| s.id == server.id).cloned() {
                self.scan_mods_folder(&server);
                self.save_mods_cache(&server.id, false);
            }
        }
        if check_clicked {
            if self.processes.is_active(&server.id) {
                self.push_toast(
                    &ctx,
                    ToastKind::Info,
                    t(lang, "mods_server_must_be_stopped"),
                );
            } else if !supports_updates {
                self.push_toast(&ctx, ToastKind::Info, t(lang, "mods_update_not_supported"));
            } else if !self.mods_ui.checking && !self.mods_ui.updating {
                self.spawn_mods_refresh(&ctx, server, Vec::new(), true, false);
            }
        }
        if update_all_clicked {
            let jobs: Vec<(ModItem, ModUpdateInfo)> = items
                .iter()
                .filter_map(|item| {
                    let key = clean_key(&item.file_name);
                    updates.get(&key).map(|u| (item.clone(), u.clone()))
                })
                .collect();
            self.request_update_all(&ctx, server, jobs);
        }

        // ---------- Progress / status line ----------
        let checking = self.mods_ui.checking;
        let updating = self.mods_ui.updating;
        let status_text = self.mods_ui.status_text.clone();
        let progress = self.mods_ui.progress.clone();
        if checking || updating {
            ui.horizontal(|ui| {
                ui.add_space(tokens::PAGE_PADDING_X);
                components::spinner(ui, &pal, 14.0);
                ui.add_space(2.0);
                let text = if checking {
                    t(lang, "mods_checking_updates").to_string()
                } else if self.mods_ui.updating_key.is_none() {
                    match progress {
                        Some((cur, total, name)) => t_fmt(
                            lang,
                            "mods_updating_progress",
                            &[&cur.to_string(), &total.to_string(), &name],
                        ),
                        None => t(lang, "mods_updating").to_string(),
                    }
                } else if status_text.is_empty() {
                    t(lang, "mods_updating").to_string()
                } else {
                    status_text.clone()
                };
                ui.label(
                    RichText::new(text)
                        .font(tokens::caption())
                        .color(pal.text_secondary),
                );
            });
            ui.add_space(4.0);
        } else if !status_text.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(tokens::PAGE_PADDING_X);
                ui.label(
                    RichText::new(&status_text)
                        .font(tokens::caption())
                        .color(pal.text_secondary),
                );
            });
            ui.add_space(4.0);
        }

        // Keep repainting while a timed icon/label is visible or a run is queued.
        if self.mods_ui.pending_update_all.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        let mut deadline: Option<f64> = None;
        for until in [self.mods_ui.check_ok_until, self.mods_ui.update_all_ok_until]
            .into_iter()
            .chain(self.mods_ui.updated_until.values().copied())
        {
            if until > now && deadline.map(|d| until < d).unwrap_or(true) {
                deadline = Some(until);
            }
        }
        if let Some(until) = deadline {
            ctx.request_repaint_after(Duration::from_secs_f64((until - now).max(0.01)));
        }

        // ---------- Empty states ----------
        if !self.mods_ui.folder_exists {
            let key = if is_plugin {
                "plugins_folder_not_found"
            } else {
                "mods_folder_not_found"
            };
            components::empty_state(ui, &pal, Icon::Folder, t(lang, key), "");
            return;
        }
        if items.is_empty() {
            let key = if is_plugin {
                "plugins_no_items"
            } else {
                "mods_no_items"
            };
            components::empty_state(ui, &pal, list_icon, t(lang, key), "");
            return;
        }

        // ---------- List ----------
        let mut action: Option<(usize, ModsAction)> = None;
        ScrollArea::vertical()
            .id_salt(("mods_scroll", server.id.as_str()))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(2.0);
                for (idx, item) in items.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add_space(tokens::PAGE_PADDING_X);
                        let width = (ui.available_width() - tokens::PAGE_PADDING_X).max(100.0);
                        let card = components::list_card(ui, &pal, width, 66.0);
                        let rect = card.rect;
                        let row_hovered = card.hovered;
                        let key = clean_key(&item.file_name);
                        let (meta_title, meta_version) =
                            meta.get(&key).cloned().unwrap_or_default();
                        let title = if meta_title.trim().is_empty() {
                            item.name.clone()
                        } else {
                            meta_title
                        };
                        let current_version = if meta_version.trim().is_empty() {
                            item.version.clone()
                        } else {
                            meta_version
                        };
                        let update = updates.get(&key);
                        let dim = if item.enabled { 1.0 } else { 0.55 };

                        let tile = Rect::from_center_size(
                            Pos2::new(
                                rect.left() + tokens::LIST_PADDING_X + 18.0,
                                rect.center().y,
                            ),
                            Vec2::splat(36.0),
                        );
                        components::paint_tile(
                            ui.painter(),
                            tile,
                            &pal,
                            TileTone::Neutral,
                            list_icon,
                            19.0,
                        );

                        let success_show = self
                            .mods_ui
                            .updated_until
                            .get(&key)
                            .map(|until| *until > now)
                            .unwrap_or(false);
                        let show_update = supports_updates && update.is_some();
                        let success_text = t(lang, "mods_update_complete_single");
                        let success_w = if success_show {
                            components::align_text::width(
                                ui.painter(),
                                success_text,
                                tokens::caption(),
                            ) + tokens::SPACE_2
                        } else {
                            0.0
                        };
                        let update_slot_w = if show_update {
                            tokens::ICON_BUTTON_SIZE + tokens::SPACE_2
                        } else {
                            0.0
                        };
                        let reserve = tokens::ICON_BUTTON_SIZE
                            + 4.0
                            + crate::components::toggle::TOGGLE_WIDTH
                            + tokens::SPACE_2
                            + update_slot_w
                            + success_w;
                        let text_x = rect.left()
                            + tokens::LIST_PADDING_X
                            + 36.0
                            + tokens::LIST_TILE_GAP;
                        let text_right =
                            (rect.right() - tokens::LIST_PADDING_X - reserve).max(text_x + 40.0);

                        let title_rect = Rect::from_min_max(
                            Pos2::new(text_x, rect.top() + 13.0),
                            Pos2::new(text_right, rect.top() + 35.0),
                        );
                        components::align_text::paint_truncated_in(
                            ui.painter(),
                            title_rect,
                            &title,
                            tokens::subheading(),
                            pal.text.gamma_multiply(dim),
                            components::TextAnchor::Left,
                        );

                        if !is_plugin {
                            let sub_rect = Rect::from_min_max(
                                Pos2::new(text_x, rect.top() + 35.0),
                                Pos2::new(text_right, rect.top() + 55.0),
                            );
                            if let Some(upd) = update {
                                let from = upd
                                    .current_version
                                    .clone()
                                    .unwrap_or_else(|| current_version.clone());
                                let text = format!("{from} → {}", upd.latest_version);
                                components::align_text::paint_truncated_in(
                                    ui.painter(),
                                    sub_rect,
                                    &text,
                                    tokens::caption(),
                                    pal.text_tertiary.gamma_multiply(dim),
                                    components::TextAnchor::Left,
                                );
                            } else {
                                components::align_text::paint_truncated_in(
                                    ui.painter(),
                                    sub_rect,
                                    &current_version,
                                    tokens::caption(),
                                    pal.text_tertiary.gamma_multiply(dim),
                                    components::TextAnchor::Left,
                                );
                            }
                        }

                        let cy = rect.center().y;
                        let edge = rect.right() - tokens::LIST_PADDING_X;
                        let trash_rect = Rect::from_center_size(
                            Pos2::new(edge - tokens::ICON_BUTTON_SIZE / 2.0, cy),
                            Vec2::splat(tokens::ICON_BUTTON_SIZE),
                        );
                        let toggle_w = crate::components::toggle::TOGGLE_WIDTH;
                        let toggle_h = crate::components::toggle::TOGGLE_HEIGHT;
                        let toggle_rect = Rect::from_center_size(
                            Pos2::new(
                                trash_rect.left() - tokens::SPACE_2 - toggle_w / 2.0,
                                cy,
                            ),
                            Vec2::new(toggle_w, toggle_h),
                        );
                        let mut update_rect = None;
                        if show_update {
                            update_rect = Some(Rect::from_center_size(
                                Pos2::new(
                                    toggle_rect.left()
                                        - tokens::SPACE_2
                                        - tokens::ICON_BUTTON_SIZE / 2.0,
                                    cy,
                                ),
                                Vec2::splat(tokens::ICON_BUTTON_SIZE),
                            ));
                        }
                        if success_show {
                            let right_x = update_rect
                                .map(|r| r.left() - tokens::SPACE_2)
                                .unwrap_or(toggle_rect.left() - tokens::SPACE_2);
                            components::align_text::paint_right(
                                ui.painter(),
                                right_x,
                                cy,
                                success_text,
                                tokens::caption(),
                                pal.success,
                            );
                        }

                        let trash_resp = ui.interact(
                            trash_rect,
                            Id::unique(("mod_trash", server.id.as_str(), idx)),
                            Sense::click(),
                        );
                        if trash_resp.hovered() {
                            ui.painter().rect_filled(
                                trash_rect,
                                CornerRadius::same(theme::RADIUS_MD),
                                pal.hover,
                            );
                        }
                        if row_hovered || trash_resp.hovered() {
                            icons::draw(
                                ui.painter(),
                                Rect::from_center_size(
                                    trash_rect.center(),
                                    Vec2::splat(tokens::ICON_SIZE),
                                ),
                                Icon::Trash,
                                if trash_resp.hovered() {
                                    pal.danger
                                } else {
                                    pal.text_tertiary.gamma_multiply(dim)
                                },
                                1.7,
                            );
                        }

                        let toggled = components::toggle_painted(
                            ui,
                            &pal,
                            toggle_rect,
                            item.enabled,
                            Id::unique(("mod_toggle", server.id.as_str(), idx)),
                        );
                        if toggled && !self.mods_ui.updating {
                            action = Some((idx, ModsAction::Toggle));
                        }

                        if let (Some(r), Some(upd)) = (update_rect, update) {
                            let item_updating =
                                self.mods_ui.updating_key.as_deref() == Some(key.as_str());
                            if item_updating {
                                spinner_in(ui, &pal, r, 16.0);
                            } else {
                                let can_update = !self.mods_ui.updating
                                    && !self.mods_ui.checking
                                    && self.mods_ui.pending_update_all.is_none();
                                let sense = if can_update {
                                    Sense::click()
                                } else {
                                    Sense::hover()
                                };
                                let resp = ui.interact(
                                    r,
                                    Id::unique(("mod_update", server.id.as_str(), idx)),
                                    sense,
                                );
                                if can_update && resp.hovered() {
                                    ui.painter().rect_filled(
                                        r,
                                        CornerRadius::same(theme::RADIUS_MD),
                                        pal.warning.gamma_multiply(0.16),
                                    );
                                }
                                icons::draw(
                                    ui.painter(),
                                    Rect::from_center_size(
                                        r.center(),
                                        Vec2::splat(tokens::ICON_SIZE),
                                    ),
                                    Icon::ArrowUp,
                                    if can_update && resp.hovered() {
                                        pal.warning
                                    } else {
                                        pal.text_secondary
                                            .gamma_multiply(if can_update { dim } else { 0.42 })
                                    },
                                    1.7,
                                );
                                let tip = format!(
                                    "{} v{}",
                                    t(lang, "mods_update_to"),
                                    upd.latest_version
                                );
                                if can_update && resp.on_hover_text(tip).clicked() {
                                    action = Some((idx, ModsAction::Update));
                                }
                            }
                        }

                        if trash_resp.clicked() && !self.mods_ui.updating {
                            action = Some((idx, ModsAction::Delete));
                        }
                    });
                    ui.add_space(8.0);
                }
                ui.add_space(10.0);
            });

        if let Some((idx, act)) = action {
            let Some(item) = items.get(idx).cloned() else {
                return;
            };
            match act {
                ModsAction::Toggle => match mods::toggle_item(&item) {
                    Ok(()) => {
                        if let Some(server) =
                            self.servers.iter().find(|s| s.id == server.id).cloned()
                        {
                            self.scan_mods_folder(&server);
                            self.save_mods_cache(&server.id, false);
                        }
                    }
                    Err(e) => {
                        crate::log::warn(
                            "mods",
                            format!("failed to toggle {}: {e}", item.file_path),
                        );
                        let key = if is_plugin {
                            "plugin_toggle_error"
                        } else {
                            "mod_toggle_error"
                        };
                        let msg = format!("{}: {e}", t(lang, key));
                        self.push_toast(&ctx, ToastKind::Error, msg);
                    }
                },
                ModsAction::Delete => {
                    self.pending_mod_delete = Some(PendingModDelete {
                        server_id: server.id.clone(),
                        name: meta
                            .get(&clean_key(&item.file_name))
                            .map(|(title, _)| title.clone())
                            .filter(|t| !t.trim().is_empty())
                            .unwrap_or_else(|| item.name.clone()),
                        file_name: item.file_name.clone(),
                        file_path: item.file_path.clone(),
                        plugin: is_plugin,
                    });
                }
                ModsAction::Update => {
                    let key = clean_key(&item.file_name);
                    if let Some(upd) = updates.get(&key).cloned() {
                        if !self.mods_ui.updating && !self.mods_ui.checking {
                            self.mods_ui.updating_key = Some(key);
                            self.mods_ui.status_text = format!(
                                "{} {}",
                                t(lang, "mods_updating"),
                                upd.download_file_name
                            );
                            self.spawn_mods_update(&ctx, server, vec![(item, upd)]);
                        }
                    }
                }
            }
        }
    }
}
