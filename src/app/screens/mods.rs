use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};

use gpui::{AnyElement, Context, FontWeight, IntoElement, Window, div, prelude::*, px};

use super::super::{App, ToastKind};
use crate::components::badge::BadgeTone;
use crate::components::button::{ButtonSize, ButtonVariant, button};
use crate::components::eid_n;
use crate::components::tokens;
use crate::components::{
    TileTone, badge, empty_state, scroll_area, spinner, tile, toggle, tooltip,
};
use crate::events::BgMsg;
use crate::i18n::{t, t_fmt};
use crate::icons::Icon;
use crate::model::{ModLoaderType, Server};
use crate::mods::cache::{self, ModMetadataCacheEntry, ModUpdateCacheEntry};
use crate::mods::service::{self, AppliedUpdate, ApplyError};
use crate::mods::{self, ModItem, ModUpdateInfo};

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
    /// Folder modification time of the last scan.
    pub dir_mtime: Option<std::time::SystemTime>,
}

#[derive(Clone)]
pub struct PendingModDelete {
    pub server_id: String,
    pub name: String,
    pub file_name: String,
    pub file_path: String,
    pub plugin: bool,
}

#[derive(Clone)]
pub struct PendingModUpdate {
    pub server_id: String,
    pub jobs: Vec<(ModItem, ModUpdateInfo)>,
    pub single_key: Option<String>,
}

/// Stable `'static` id for a per-row control.
fn row_id(prefix: &str, server_id: &str, idx: usize) -> &'static str {
    static IDS: OnceLock<Mutex<HashMap<String, &'static str>>> = OnceLock::new();
    let map = IDS.get_or_init(|| Mutex::new(HashMap::new()));
    let key = format!("{prefix}:{server_id}:{idx}");
    let mut guard = map
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(id) = guard.get(&key) {
        return id;
    }
    let leaked: &'static str = Box::leak(key.into_boxed_str());
    guard.insert(leaked.to_string(), leaked);
    leaked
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
        self.mods_ui.dir_mtime = std::fs::metadata(&dir).and_then(|m| m.modified()).ok();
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
    fn mods_tab_open(&mut self, cx: &mut Context<Self>, server: &Server) {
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
        self.mods_ui.dir_mtime = std::fs::metadata(&dir).and_then(|m| m.modified()).ok();
        self.mods_ui.items = mods::scan_items(&dir, self.lang);

        let cached = cache::load_cache(&server.id).unwrap_or_default();
        let mut uncached = Vec::new();
        for item in &self.mods_ui.items {
            let key = clean_key(&item.file_name);
            let mut have_title = false;
            if let Some(entry) = mods::map_get_ci(&cached.titles, &key)
                && entry.file_size == item.file_size as i64
            {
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
            if !have_title {
                uncached.push(item.file_path.clone());
            }
            if let Some(entry) = mods::map_get_ci(&cached.updates, &key)
                && entry.file_size == item.file_size as i64
                && let Some(update) = &entry.update
            {
                let mut update = update.clone();
                update.file_path = item.file_path.clone();
                self.mods_ui.updates.insert(key.clone(), update);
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
        self.spawn_mods_refresh(cx, server, uncached, auto_check, auto_check);
    }

    /// Resolves metadata for `resolve_paths` and optionally checks updates for all items.
    fn spawn_mods_refresh(
        &mut self,
        _cx: &mut Context<Self>,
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
                mods::map_get_ci(&self.mods_ui.hashes, &path_key(p)).map(|h| (p.clone(), h.clone()))
            })
            .collect();
        let tx = self.bg_tx.clone();
        let client = self.http.clone();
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
            let path_hashes: HashMap<String, String> = computed
                .iter()
                .map(|(hash, path)| (path.clone(), hash.clone()))
                .collect();
            if !ui_hashes.is_empty() {
                let mut dto: HashMap<String, crate::events::ModMetadataDto> = HashMap::new();
                if !resolve_paths.is_empty() {
                    let metadata =
                        service::resolve_metadata(&client, &resolve_paths, &path_hashes).await;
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
            }

            if check_updates {
                let result = if mods::supports_mod_updates(loader) {
                    service::check_for_updates(
                        &client,
                        &all_paths,
                        loader,
                        &mc_version,
                        channel,
                        &path_hashes,
                    )
                    .await
                } else {
                    Err("mods_update_not_supported".to_string())
                };
                let _ = tx.send(BgMsg::ModsChecked { server_id, result });
            }
        });
    }

    pub(crate) fn on_mods_metadata(
        &mut self,
        cx: &mut Context<Self>,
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
        cx.notify();
    }

    pub(crate) fn on_mods_checked(
        &mut self,
        cx: &mut Context<Self>,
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
                    let now = self.now();
                    self.mods_ui.check_ok_until = now + 1.2;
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
                    self.push_toast(cx, ToastKind::Error, msg);
                }
            }
        }
        cx.notify();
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
        _cx: &mut Context<Self>,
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
                    format!(
                        "failed to create mod backup folder '{}': {e}",
                        dir.display()
                    ),
                );
            }
            dir
        } else {
            PathBuf::new()
        };
        let mods_dir =
            PathBuf::from(&server.path).join(Self::mods_folder_name(server.loader_type()));
        let tx = self.bg_tx.clone();
        let client = self.http.clone();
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
                let result =
                    service::apply_update(&client, &update, &mods_dir, &backup_dir, &cancel).await;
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
            }
            let _ = tx.send(BgMsg::ModsUpdateDone {
                server_id,
                success_count,
                total,
            });
        });
    }

    fn request_update_all(
        &mut self,
        cx: &mut Context<Self>,
        server: &Server,
        jobs: Vec<(ModItem, ModUpdateInfo)>,
    ) {
        if jobs.is_empty() || self.mods_ui.updating || self.mods_ui.pending_update_all.is_some() {
            return;
        }
        if self.processes.is_active(&server.id) {
            self.pending_mod_update = Some(PendingModUpdate {
                server_id: server.id.clone(),
                jobs,
                single_key: None,
            });
            cx.notify();
        } else {
            self.spawn_mods_update(cx, server, jobs);
        }
    }

    pub(crate) fn confirm_mods_update(&mut self, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_mod_update.take() else {
            return;
        };
        let Some(server) = self
            .servers
            .iter()
            .find(|s| s.id == pending.server_id)
            .cloned()
        else {
            return;
        };
        if pending.single_key.is_some() {
            self.mods_ui.updating_key = pending.single_key.clone();
            if let Some((_, upd)) = pending.jobs.first() {
                self.mods_ui.status_text = format!(
                    "{} {}",
                    t(self.lang, "mods_updating"),
                    upd.download_file_name
                );
            }
        }
        if self.processes.is_active(&server.id) {
            self.mods_ui.pending_update_all = Some(pending.jobs);
            let id = server.id.clone();
            self.stop_server(&id);
        } else {
            self.spawn_mods_update(cx, &server, pending.jobs);
        }
        cx.notify();
    }

    /// Starts a queued "update all" once its server has stopped.
    pub(crate) fn maybe_start_pending_mods_update_all(&mut self, cx: &mut Context<Self>) {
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
            return;
        }
        let Some(jobs) = self.mods_ui.pending_update_all.take() else {
            return;
        };
        self.spawn_mods_update(cx, &server, jobs);
    }

    pub(crate) fn on_mod_update_result(
        &mut self,
        cx: &mut Context<Self>,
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
                    let now = self.now();
                    self.mods_ui.updated_until.insert(new_key, now + 3.0);
                }
            }
            Err(err) => {
                if single {
                    let msg = t_fmt(self.lang, "modupdate_prefix", &[&err.localized(self.lang)]);
                    self.push_toast(cx, ToastKind::Warning, msg);
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn on_mods_update_done(
        &mut self,
        cx: &mut Context<Self>,
        server_id: &str,
        success_count: usize,
        total: usize,
    ) {
        if self.mods_ui.server_id.as_deref() != Some(server_id) {
            return;
        }
        let was_all = self.mods_ui.updating_key.is_none();
        if was_all && success_count < total {
            let msg = t(self.lang, "mods_update_error");
            self.push_toast(cx, ToastKind::Warning, msg);
        }
        self.mods_ui.updating = false;
        self.mods_ui.updating_key = None;
        self.mods_ui.progress = None;
        let Some(server) = self.servers.iter().find(|s| s.id == server_id).cloned() else {
            return;
        };
        if was_all {
            self.mods_ui.updates.clear();
            self.mods_ui.status_text = t_fmt(
                self.lang,
                "mods_update_complete",
                &[&success_count.to_string()],
            );
            let now = self.now();
            self.mods_ui.update_all_ok_until = now + 1.2;
        } else {
            self.mods_ui.status_text.clear();
        }
        self.scan_mods_folder(&server);
        self.save_mods_cache(server_id, false);
        let uncached = self.uncached_paths();
        if !uncached.is_empty() {
            self.spawn_mods_refresh(cx, &server, uncached, false, true);
        }
        cx.notify();
    }

    pub(crate) fn confirm_delete_mod(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let _ = window;
        let Some(pending) = self.pending_mod_delete.clone() else {
            return;
        };
        self.pending_mod_delete = None;
        let lang = self.lang;
        match mods::delete_item(&pending.file_path) {
            Ok(()) => {
                if let Some(server) = self
                    .servers
                    .iter()
                    .find(|s| s.id == pending.server_id)
                    .cloned()
                {
                    self.scan_mods_folder(&server);
                    self.mods_ui.updates.remove(&clean_key(&pending.file_name));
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
                self.push_toast(cx, ToastKind::Error, msg);
            }
        }
        cx.notify();
    }

    fn mods_toggle_item(&mut self, cx: &mut Context<Self>, file_path: &str) {
        if self.mods_ui.updating {
            return;
        }
        let Some(item) = self
            .mods_ui
            .items
            .iter()
            .find(|i| i.file_path == file_path)
            .cloned()
        else {
            return;
        };
        let is_plugin = self
            .servers
            .iter()
            .find(|s| Some(&s.id) == self.mods_ui.server_id.as_ref())
            .map(|s| s.loader_type() == ModLoaderType::Paper)
            .unwrap_or(false);
        match mods::toggle_item(&item) {
            Ok(()) => {
                if let Some(server) = self
                    .servers
                    .iter()
                    .find(|s| s.id == item_server_id(&self.mods_ui))
                    .cloned()
                {
                    self.scan_mods_folder(&server);
                    self.save_mods_cache(&server.id, false);
                }
            }
            Err(e) => {
                crate::log::warn("mods", format!("failed to toggle {}: {e}", item.file_path));
                let key = if is_plugin {
                    "plugin_toggle_error"
                } else {
                    "mod_toggle_error"
                };
                let msg = format!("{}: {e}", t(self.lang, key));
                self.push_toast(cx, ToastKind::Error, msg);
            }
        }
        cx.notify();
    }

    fn mods_update_single(&mut self, cx: &mut Context<Self>, server_id: &str, file_path: &str) {
        if self.mods_ui.updating
            || self.mods_ui.checking
            || self.mods_ui.pending_update_all.is_some()
        {
            return;
        }
        let Some(server) = self.servers.iter().find(|s| s.id == server_id).cloned() else {
            return;
        };
        let Some(item) = self
            .mods_ui
            .items
            .iter()
            .find(|i| i.file_path == file_path)
            .cloned()
        else {
            return;
        };
        let key = clean_key(&item.file_name);
        let Some(upd) = self.mods_ui.updates.get(&key).cloned() else {
            return;
        };
        let name = upd.download_file_name.clone();
        let jobs = vec![(item, upd)];
        if self.processes.is_active(&server.id) {
            self.pending_mod_update = Some(PendingModUpdate {
                server_id: server.id.clone(),
                jobs,
                single_key: Some(key),
            });
            cx.notify();
            return;
        }
        self.mods_ui.updating_key = Some(key);
        self.mods_ui.status_text = format!("{} {}", t(self.lang, "mods_updating"), name);
        self.spawn_mods_update(cx, &server, jobs);
        cx.notify();
    }

    pub(crate) fn mods_tab(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
        server: &Server,
    ) -> AnyElement {
        let pal = self.palette;
        let lang = self.lang;
        let is_plugin = server.loader_type() == ModLoaderType::Paper;
        let supports_updates = mods::supports_mod_updates(server.loader_type());

        self.mods_tab_open(cx, server);
        let dir = Path::new(&server.path).join(Self::mods_folder_name(server.loader_type()));
        let mtime = std::fs::metadata(&dir).and_then(|m| m.modified()).ok();
        if self.mods_ui.server_id.as_deref() == Some(server.id.as_str())
            && mtime != self.mods_ui.dir_mtime
        {
            self.scan_mods_folder(server);
            self.save_mods_cache(&server.id, false);
        }

        let now = self.now();
        let folder = self.mods_ui.folder.clone();
        let folder_dir = Path::new(&server.path).join(&folder);
        let items = self.mods_ui.items.clone();
        let updates = self.mods_ui.updates.clone();
        let meta = self.mods_ui.meta.clone();
        let list_icon = if is_plugin { Icon::Plug } else { Icon::Cube };
        let weak = cx.entity().downgrade();

        // ---------- Header ----------
        let mut left = div()
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_2))
            .child(crate::icons::icon(list_icon, 20.0, pal.text_secondary, 1.8).into_any_element())
            .child(
                div()
                    .text_size(px(tokens::HEADING_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(pal.text)
                    .child(t(
                        lang,
                        if is_plugin {
                            "plugins_list"
                        } else {
                            "mods_list"
                        },
                    )),
            );
        if !items.is_empty() {
            left = left.child(
                badge(items.len().to_string(), BadgeTone::Neutral, &pal)
                    .id("mods_count_badge")
                    .tooltip(tooltip(t(lang, "mods_count_tooltip"), &pal)),
            );
        }
        if !is_plugin && !updates.is_empty() {
            left = left.child(
                badge(updates.len().to_string(), BadgeTone::Warning, &pal)
                    .id("mods_updates_badge")
                    .tooltip(tooltip(t(lang, "mods_updates_count_tooltip"), &pal)),
            );
        }

        let mut actions = div()
            .ml_auto()
            .flex()
            .items_center()
            .gap(px(tokens::ACTION_GAP));

        // Folder button.
        {
            let weak_open = weak.clone();
            let server_id = server.id.clone();
            let folder_dir = folder_dir.clone();
            actions = actions.child(
                button(
                    "mods_open_folder",
                    "",
                    Some(Icon::Folder),
                    ButtonVariant::Icon,
                    ButtonSize::Md,
                    &pal,
                    true,
                )
                .tooltip(tooltip(
                    t(
                        lang,
                        if is_plugin {
                            "plugins_open_folder"
                        } else {
                            "mods_open_folder"
                        },
                    ),
                    &pal,
                ))
                .on_click(move |_, _, cx| {
                    let folder_dir = folder_dir.clone();
                    let _ = weak_open.update(cx, |app, cx| {
                        let is_plugin = app
                            .servers
                            .iter()
                            .find(|s| s.id == server_id)
                            .map(|s| s.loader_type() == ModLoaderType::Paper)
                            .unwrap_or(false);
                        if folder_dir.is_dir() {
                            if crate::server_ops::open_folder(&folder_dir.to_string_lossy())
                                .is_err()
                            {
                                let msg = t(app.lang, "err_open_folder");
                                app.push_toast(cx, ToastKind::Error, msg);
                            }
                        } else {
                            let key = if is_plugin {
                                "plugins_folder_not_found"
                            } else {
                                "mods_folder_not_found"
                            };
                            let msg = t(app.lang, key);
                            app.push_toast(cx, ToastKind::Info, msg);
                        }
                    });
                }),
            );
        }

        // Toggle all.
        if is_plugin {
            let any_enabled = items.iter().any(|i| i.enabled);
            let label = t(
                lang,
                if any_enabled {
                    "plugins_toggle_all_disable"
                } else {
                    "plugins_toggle_all_enable"
                },
            );
            let weak_toggle_all = weak.clone();
            let server_id = server.id.clone();
            actions = actions.child(
                button(
                    "mods_toggle_all",
                    label,
                    None,
                    ButtonVariant::Secondary,
                    ButtonSize::Md,
                    &pal,
                    !items.is_empty(),
                )
                .tooltip(tooltip(t(lang, "plugins_toggle_all"), &pal))
                .on_click(move |_, _, cx| {
                    let server_id = server_id.clone();
                    let _ = weak_toggle_all.update(cx, |app, cx| {
                        let items = app.mods_ui.items.clone();
                        if items.is_empty() {
                            return;
                        }
                        mods::toggle_all(&items);
                        if let Some(server) =
                            app.servers.iter().find(|s| s.id == server_id).cloned()
                        {
                            app.scan_mods_folder(&server);
                            app.save_mods_cache(&server.id, false);
                        }
                        cx.notify();
                    });
                }),
            );
        } else {
            let weak_toggle_all = weak.clone();
            let server_id = server.id.clone();
            let toggle_tip = t(
                lang,
                if items.iter().any(|i| i.enabled) {
                    "mods_toggle_all_disable"
                } else {
                    "mods_toggle_all_enable"
                },
            );
            actions = actions.child(
                button(
                    "mods_toggle_all",
                    "",
                    Some(Icon::ToggleAll),
                    ButtonVariant::Icon,
                    ButtonSize::Md,
                    &pal,
                    !items.is_empty(),
                )
                .tooltip(tooltip(toggle_tip, &pal))
                .on_click(move |_, _, cx| {
                    let server_id = server_id.clone();
                    let _ = weak_toggle_all.update(cx, |app, cx| {
                        let items = app.mods_ui.items.clone();
                        if items.is_empty() {
                            return;
                        }
                        mods::toggle_all(&items);
                        if let Some(server) =
                            app.servers.iter().find(|s| s.id == server_id).cloned()
                        {
                            app.scan_mods_folder(&server);
                            app.save_mods_cache(&server.id, false);
                        }
                        cx.notify();
                    });
                }),
            );

            if supports_updates {
                let updating_all = self.mods_ui.updating && self.mods_ui.updating_key.is_none();
                let show_all_ok = !updating_all && self.mods_ui.update_all_ok_until > now;
                if updating_all {
                    actions = actions.child(spinner("mods_check", 18.0, &pal));
                } else if show_all_ok {
                    actions = actions.child(
                        div()
                            .size(px(tokens::ICON_BUTTON_SIZE))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                crate::icons::icon(
                                    Icon::Check,
                                    tokens::ICON_SIZE,
                                    pal.success,
                                    2.0,
                                )
                                .into_any_element(),
                            ),
                    );
                } else if !updates.is_empty() {
                    let enabled = !self.mods_ui.checking
                        && !self.mods_ui.updating
                        && self.mods_ui.pending_update_all.is_none();
                    let weak_upd_all = weak.clone();
                    let server_id = server.id.clone();
                    actions = actions.child(
                        button(
                            "mods_update_all",
                            "",
                            Some(Icon::ArrowUp),
                            ButtonVariant::Icon,
                            ButtonSize::Md,
                            &pal,
                            enabled,
                        )
                        .tooltip(tooltip(t(lang, "mods_update_all_tooltip"), &pal))
                        .on_click(move |_, _, cx| {
                            let server_id = server_id.clone();
                            let _ = weak_upd_all.update(cx, |app, cx| {
                                let Some(server) =
                                    app.servers.iter().find(|s| s.id == server_id).cloned()
                                else {
                                    return;
                                };
                                let items = app.mods_ui.items.clone();
                                let updates = app.mods_ui.updates.clone();
                                let jobs: Vec<(ModItem, ModUpdateInfo)> = items
                                    .iter()
                                    .filter_map(|item| {
                                        let key = clean_key(&item.file_name);
                                        updates.get(&key).map(|u| (item.clone(), u.clone()))
                                    })
                                    .collect();
                                app.request_update_all(cx, &server, jobs);
                                cx.notify();
                            });
                        }),
                    );
                }

                if self.mods_ui.checking {
                    actions = actions.child(spinner("mods_check", 18.0, &pal));
                } else if self.mods_ui.check_ok_until > now {
                    actions = actions.child(
                        div()
                            .size(px(tokens::ICON_BUTTON_SIZE))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                crate::icons::icon(
                                    Icon::Check,
                                    tokens::ICON_SIZE,
                                    pal.success,
                                    2.0,
                                )
                                .into_any_element(),
                            ),
                    );
                } else {
                    let enabled =
                        !self.mods_ui.updating && self.mods_ui.pending_update_all.is_none();
                    let weak_check = weak.clone();
                    let server_id = server.id.clone();
                    actions = actions.child(
                        button(
                            "mods_check_updates",
                            "",
                            Some(Icon::Refresh),
                            ButtonVariant::Icon,
                            ButtonSize::Md,
                            &pal,
                            enabled,
                        )
                        .tooltip(tooltip(t(lang, "mods_check_updates_tooltip"), &pal))
                        .on_click(move |_, _, cx| {
                            let server_id = server_id.clone();
                            let _ = weak_check.update(cx, |app, cx| {
                                let Some(server) =
                                    app.servers.iter().find(|s| s.id == server_id).cloned()
                                else {
                                    return;
                                };
                                let supports = mods::supports_mod_updates(server.loader_type());
                                if app.processes.is_active(&server.id) {
                                    let msg = t(app.lang, "mods_server_must_be_stopped");
                                    app.push_toast(cx, ToastKind::Info, msg);
                                } else if !supports {
                                    let msg = t(app.lang, "mods_update_not_supported");
                                    app.push_toast(cx, ToastKind::Info, msg);
                                } else if !app.mods_ui.checking && !app.mods_ui.updating {
                                    app.spawn_mods_refresh(cx, &server, Vec::new(), true, false);
                                }
                                cx.notify();
                            });
                        }),
                    );
                }
            }
        }

        let header = div()
            .w_full()
            .px(px(tokens::SPACE_3))
            .pt(px(tokens::SPACE_2))
            .pb(px(tokens::SPACE_2))
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_2))
            .child(left)
            .when(!items.is_empty(), |d| d.child(actions));

        // ---------- Progress / status line ----------
        let checking = self.mods_ui.checking;
        let updating = self.mods_ui.updating;
        let status_text = self.mods_ui.status_text.clone();
        let progress = self.mods_ui.progress.clone();
        let mut status_line: Option<AnyElement> = None;
        if checking || updating {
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
            status_line = Some(
                div()
                    .w_full()
                    .px(px(tokens::SPACE_3))
                    .pt(px(tokens::SPACE_1))
                    .flex()
                    .items_center()
                    .gap(px(tokens::ACTION_GAP))
                    .child(spinner("mods_status", 14.0, &pal))
                    .child(
                        div()
                            .text_size(px(tokens::CAPTION_SIZE))
                            .text_color(pal.text_secondary)
                            .child(text),
                    )
                    .into_any_element(),
            );
        } else if !status_text.is_empty() {
            status_line = Some(
                div()
                    .w_full()
                    .px(px(tokens::SPACE_3))
                    .pt(px(tokens::SPACE_1))
                    .child(
                        div()
                            .text_size(px(tokens::CAPTION_SIZE))
                            .text_color(pal.text_secondary)
                            .child(status_text.clone()),
                    )
                    .into_any_element(),
            );
        }

        // ---------- Empty states / list ----------
        let body: AnyElement = if !self.mods_ui.folder_exists {
            let key = if is_plugin {
                "plugins_folder_not_found"
            } else {
                "mods_folder_not_found"
            };
            div()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .flex()
                .flex_col()
                .child(empty_state(&pal, Icon::Folder, t(lang, key), ""))
                .into_any_element()
        } else if items.is_empty() {
            let key = if is_plugin {
                "plugins_no_items"
            } else {
                "mods_no_items"
            };
            div()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .flex()
                .flex_col()
                .child(empty_state(&pal, list_icon, t(lang, key), ""))
                .into_any_element()
        } else {
            let server_id = server.id.clone();
            let mut cards: Vec<AnyElement> = Vec::with_capacity(items.len());
            for (idx, item) in items.iter().enumerate() {
                let key = clean_key(&item.file_name);
                let (meta_title, meta_version) = meta.get(&key).cloned().unwrap_or_default();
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
                let update = updates.get(&key).cloned();
                let dim = if item.enabled { 1.0 } else { 0.55 };
                let success_show = self
                    .mods_ui
                    .updated_until
                    .get(&key)
                    .map(|until| *until > now)
                    .unwrap_or(false);
                let show_update = supports_updates && update.is_some();
                let success_text = t(lang, "mods_update_complete_single");

                let mut text_col = div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(tokens::TITLE_DESC_GAP))
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(tokens::SUBHEADING_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(pal.text)
                            .opacity(dim)
                            .child(title),
                    );
                if !is_plugin {
                    let sub = if let Some(upd) = &update {
                        let from = upd
                            .current_version
                            .clone()
                            .unwrap_or_else(|| current_version.clone());
                        format!("{from} → {}", upd.latest_version)
                    } else {
                        current_version
                    };
                    text_col = text_col.child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(tokens::CAPTION_SIZE))
                            .text_color(pal.text_tertiary)
                            .opacity(dim)
                            .child(sub),
                    );
                }

                // The toggle stays at the right edge; hover-revealed actions
                // sit to its left so they never leave a gap beside the toggle.
                let mut right = div().flex().items_center().gap(px(tokens::SPACE_2));
                {
                    let weak_del = weak.clone();
                    let sid = server_id.clone();
                    let item = item.clone();
                    let display_title = meta
                        .get(&key)
                        .map(|(t, _)| t.clone())
                        .filter(|t| !t.trim().is_empty())
                        .unwrap_or_else(|| item.name.clone());
                    let trash = button(
                        eid_n("mod_trash", idx),
                        "",
                        Some(Icon::Trash),
                        ButtonVariant::IconDanger,
                        ButtonSize::Md,
                        &pal,
                        true,
                    )
                    .tooltip(tooltip(t(lang, "delete"), &pal))
                    .on_click(move |_, _, cx| {
                        let sid = sid.clone();
                        let display_title = display_title.clone();
                        let item = item.clone();
                        let _ = weak_del.update(cx, |app, cx| {
                            app.pending_mod_delete = Some(PendingModDelete {
                                server_id: sid,
                                name: display_title,
                                file_name: item.file_name.clone(),
                                file_path: item.file_path.clone(),
                                plugin: is_plugin,
                            });
                            cx.notify();
                        });
                    });
                    right = right.child(
                        div()
                            .opacity(0.0)
                            .group_hover("mod-card", |s| s.opacity(1.0))
                            .child(trash),
                    );
                }
                if success_show {
                    right = right.child(
                        div()
                            .text_size(px(tokens::CAPTION_SIZE))
                            .text_color(pal.success)
                            .child(success_text),
                    );
                }
                if show_update {
                    let item_updating = self.mods_ui.updating_key.as_deref() == Some(key.as_str());
                    let update_tip = update
                        .as_ref()
                        .map(|u| format!("{} v{}", t(lang, "mods_update_to"), u.latest_version))
                        .unwrap_or_default();
                    if item_updating {
                        right = right.child(spinner("mods_item", 16.0, &pal));
                    } else {
                        let can_update = !self.mods_ui.updating
                            && !self.mods_ui.checking
                            && self.mods_ui.pending_update_all.is_none();
                        let weak_upd = weak.clone();
                        let sid = server_id.clone();
                        let fpath = item.file_path.clone();
                        right = right.child(
                            button(
                                eid_n("mod_update", idx),
                                "",
                                Some(Icon::ArrowUp),
                                ButtonVariant::Icon,
                                ButtonSize::Md,
                                &pal,
                                can_update,
                            )
                            .tooltip(tooltip(update_tip, &pal))
                            .on_click(move |_, _, cx| {
                                let sid = sid.clone();
                                let fpath = fpath.clone();
                                let _ = weak_upd.update(cx, |app, cx| {
                                    app.mods_update_single(cx, &sid, &fpath);
                                });
                            }),
                        );
                    }
                }
                {
                    let weak_toggle = weak.clone();
                    let fpath = item.file_path.clone();
                    let id = row_id("mod_toggle", &server_id, idx);
                    let toggle_tip = t(lang, if item.enabled { "disable" } else { "enable" });
                    right = right.child(
                        toggle(id, item.enabled, &pal, move |_next, _, _, cx| {
                            let fpath = fpath.clone();
                            let _ = weak_toggle.update(cx, |app, cx| {
                                app.mods_toggle_item(cx, &fpath);
                            });
                        })
                        .tooltip(tooltip(toggle_tip, &pal)),
                    );
                }

                cards.push(
                    div()
                        .id(eid_n("mod-card", idx))
                        .group("mod-card")
                        .w_full()
                        .h(px(tokens::LIST_ITEM_HEIGHT))
                        .mb(px(tokens::SPACE_1_5))
                        .px(px(tokens::LIST_PADDING_X))
                        .flex()
                        .items_center()
                        .gap(px(tokens::LIST_TILE_GAP))
                        .rounded(px(tokens::RADIUS_LG))
                        .bg(pal.card)
                        .border_1()
                        .border_color(pal.card)
                        .hover(move |s| s.bg(pal.card_hover).border_color(pal.border))
                        .child(tile(TileTone::Neutral, list_icon, 32.0, 17.0, &pal))
                        .child(text_col)
                        .child(right)
                        .into_any_element(),
                );
            }
            scroll_area(
                format!("mods_scroll_{}", server.id),
                &pal,
                cx.entity(),
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .px(px(tokens::SPACE_3))
                    .pt(px(tokens::SPACE_1))
                    .pb(px(tokens::SPACE_2))
                    .children(cards),
            )
            .flex_1()
            .min_h(px(0.0))
            .into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .mx(px(tokens::PAGE_PADDING_X))
                    .mb(px(tokens::SPACE_3))
                    .flex()
                    .flex_col()
                    .rounded(px(tokens::RADIUS_LG))
                    .bg(pal.console_bg)
                    .border_1()
                    .border_color(pal.border)
                    .child(header)
                    .children(status_line)
                    .child(body),
            )
            .into_any_element()
    }
}

fn item_server_id(ui: &ModsUi) -> String {
    ui.server_id.clone().unwrap_or_default()
}
