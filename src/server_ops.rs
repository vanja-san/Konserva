use std::fs;
use std::path::{Path, PathBuf};

use crate::log;
use crate::model::{
    self, ModLoader, ModLoaderType, Server, validate_loader_version, validate_mc_version,
    validate_server_name,
};
use crate::paths::Paths;
use crate::store;

fn same_path(a: &str, b: &str) -> bool {
    let a = a.replace('/', "\\");
    let b = b.replace('/', "\\");
    a.trim_end_matches('\\')
        .eq_ignore_ascii_case(b.trim_end_matches('\\'))
}

/// Validates name rules and rejects a name already used by another server.
pub fn check_new_name(
    servers: &[Server],
    name: &str,
    exclude_id: Option<&str>,
) -> Result<(), &'static str> {
    validate_server_name(name)?;
    let lower = name.trim().to_lowercase();
    if servers
        .iter()
        .any(|s| Some(s.id.as_str()) != exclude_id && s.name.trim().to_lowercase() == lower)
    {
        return Err("err_duplicate_name");
    }
    Ok(())
}

/// Creates the server folder and appends a new entry to `servers.json`.
pub fn create_server(
    servers: &mut Vec<Server>,
    name: &str,
    mc_version: &str,
    loader_type: ModLoaderType,
    loader_version: &str,
    parent_dir: Option<&Path>,
) -> Result<Server, &'static str> {
    let name = name.trim();
    check_new_name(servers, name, None)?;
    if !validate_mc_version(mc_version.trim()) {
        return Err("err_invalid_version");
    }
    let loader_version = loader_version.trim();
    if loader_type != ModLoaderType::Vanilla
        && !loader_version.is_empty()
        && !validate_loader_version(loader_version)
    {
        return Err("err_invalid_version");
    }

    let paths = Paths::get();
    let folder = match parent_dir {
        Some(parent) => parent.join(name),
        None => paths.server_dir(name),
    };
    let folder_str = folder.to_string_lossy().to_string();
    if servers.iter().any(|s| same_path(&s.path, &folder_str)) {
        return Err("err_duplicate_folder");
    }
    if folder.exists() {
        return Err("err_folder_exists");
    }
    if let Err(e) = fs::create_dir_all(&folder) {
        log::error(
            "server_ops",
            format!("failed to create {}: {e}", folder.display()),
        );
        return Err("err_folder_create");
    }

    let loader = ModLoader {
        loader_type,
        version: mc_version.trim().to_string(),
        loader_version: if loader_type == ModLoaderType::Vanilla || loader_version.is_empty() {
            None
        } else {
            Some(loader_version.to_string())
        },
    };
    let mut server = Server::new(name, folder_str, mc_version.trim(), loader);
    server.id = model::new_server_id(servers);

    servers.push(server.clone());
    if let Err(e) = store::save_servers(servers) {
        log::error("server_ops", format!("failed to save servers.json: {e}"));
        servers.pop();
        let _ = fs::remove_dir_all(&folder);
        return Err("err_save_servers");
    }
    log::info(
        "server_ops",
        format!("created server '{}' at {}", name, folder.display()),
    );
    Ok(server)
}

/// Removes an entry and its folder after a failed or cancelled installation.
pub fn discard_failed_install(servers: &mut Vec<Server>, id: &str) {
    let Some(idx) = servers.iter().position(|s| s.id == id) else {
        return;
    };
    let server = servers[idx].clone();
    let mut updated = servers.clone();
    updated.remove(idx);
    // Save first: if persistence fails, keep the in-memory entry and folder in sync.
    if let Err(e) = store::save_servers(&updated) {
        log::error("server_ops", format!("failed to save servers.json: {e}"));
        return;
    }
    *servers = updated;
    let folder = Path::new(&server.path);
    let inside = Paths::get().is_inside_servers(folder);
    remove_failed_install_folder(folder, inside);
    log::info("server_ops", format!("discarded failed install '{id}'"));
}

fn remove_failed_install_folder(folder: &Path, inside_servers: bool) {
    if !folder.exists() {
        return;
    }
    if inside_servers {
        if let Err(e) = fs::remove_dir_all(folder) {
            log::warn(
                "server_ops",
                format!("failed to remove {}: {e}", folder.display()),
            );
        }
        return;
    }
    // Outside `servers\` only remove the folder when the failed install left it empty.
    if let Err(e) = fs::remove_dir(folder)
        && e.kind() != std::io::ErrorKind::NotFound
        && e.kind() != std::io::ErrorKind::DirectoryNotEmpty
    {
        log::warn(
            "server_ops",
            format!("failed to remove empty {}: {e}", folder.display()),
        );
    }
}

/// Removes the server entry and its folder. Returns the kept folder path when
/// it lies outside `servers\` so the UI can notify the user.
pub fn delete_server(servers: &mut Vec<Server>, id: &str) -> Result<Option<PathBuf>, &'static str> {
    let Some(idx) = servers.iter().position(|s| s.id == id) else {
        return Err("err_server_not_found");
    };
    let folder = PathBuf::from(&servers[idx].path);
    let mut updated = servers.clone();
    updated.remove(idx);
    store::save_servers(&updated).map_err(|e| {
        log::error("server_ops", format!("failed to save servers.json: {e}"));
        "err_save_servers"
    })?;
    *servers = updated;
    let paths = Paths::get();
    if paths.is_inside_servers(&folder) {
        if folder.exists()
            && let Err(e) = fs::remove_dir_all(&folder)
        {
            log::warn(
                "server_ops",
                format!("failed to delete {}: {e}", folder.display()),
            );
        }
        log::info("server_ops", format!("deleted server {id}"));
        return Ok(None);
    }
    log::warn(
        "server_ops",
        format!(
            "skipping folder removal outside servers dir: {}",
            folder.display()
        ),
    );
    log::info("server_ops", format!("deleted server {id}"));
    Ok(folder.exists().then_some(folder))
}

/// Renames the entry and, when it lives inside `servers\`, its folder too.
pub fn rename_server(
    servers: &mut Vec<Server>,
    id: &str,
    new_name: &str,
) -> Result<(), &'static str> {
    let new_name = new_name.trim();
    check_new_name(servers, new_name, Some(id))?;
    let Some(idx) = servers.iter().position(|s| s.id == id) else {
        return Err("err_server_not_found");
    };

    let paths = Paths::get();
    let old_path = servers[idx].path.clone();
    let old = Path::new(&old_path);
    let new_path = paths.server_dir(new_name);
    let new_path_str = new_path.to_string_lossy().to_string();

    let mut folder_renamed = false;
    let target_path = if paths.is_inside_servers(old) {
        if servers
            .iter()
            .enumerate()
            .any(|(i, s)| i != idx && same_path(&s.path, &new_path_str))
        {
            return Err("err_duplicate_folder");
        }
        if !same_path(&old_path, &new_path_str) && old.exists() {
            if new_path.exists() {
                return Err("err_folder_exists");
            }
            if let Err(e) = fs::rename(old, &new_path) {
                log::error(
                    "server_ops",
                    format!(
                        "failed to rename {} -> {}: {e}",
                        old.display(),
                        new_path.display()
                    ),
                );
                return Err("err_folder_rename");
            }
            folder_renamed = true;
        }
        new_path_str
    } else {
        log::info(
            "server_ops",
            format!("keeping folder outside servers dir: {}", old.display()),
        );
        old_path.clone()
    };

    let mut updated = servers.clone();
    updated[idx].name = new_name.to_string();
    updated[idx].path = target_path;
    if let Err(e) = store::save_servers(&updated) {
        log::error("server_ops", format!("failed to save servers.json: {e}"));
        if folder_renamed {
            let _ = fs::rename(&new_path, old);
        }
        return Err("err_save_servers");
    }
    *servers = updated;
    log::info("server_ops", format!("renamed server {id} to '{new_name}'"));
    Ok(())
}

pub fn open_folder(path: &str) -> std::io::Result<()> {
    // explorer.exe lives in the Windows root, unlike System32 tools such as taskkill.
    let explorer = std::env::var_os("SystemRoot")
        .or_else(|| std::env::var_os("WINDIR"))
        .map(|root| PathBuf::from(root).join("explorer.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("explorer.exe"));
    std::process::Command::new(explorer)
        .arg(path)
        .spawn()
        .map(|_| ())
}

fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &dst.join(entry.file_name()))?;
        }
    } else {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(src, dst)?;
    }
    Ok(())
}

/// Copies an existing server folder into `servers\<Name>` and builds its entry.
/// The caller is responsible for pushing the returned server and saving the list.
pub fn import_server(servers: &[Server], source: &Path) -> Result<Server, &'static str> {
    if !source.is_dir() {
        return Err("err_import_not_folder");
    }
    let name = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("err_name_invalid_chars")?
        .trim()
        .to_string();
    check_new_name(servers, &name, None)?;

    let paths = Paths::get();
    let target = paths.server_dir(&name);
    let target_str = target.to_string_lossy().to_string();
    if servers.iter().any(|s| same_path(&s.path, &target_str)) {
        return Err("err_duplicate_folder");
    }
    if target.exists() {
        return Err("err_folder_exists");
    }

    let (mc_version, mut loader) = crate::launch::detect_import(source);
    let Some(mc_version) = mc_version else {
        return Err("err_version_not_detected");
    };
    if !validate_mc_version(&mc_version) {
        return Err("err_invalid_version");
    }
    loader.version = mc_version.clone();

    if let Err(e) = copy_recursive(source, &target) {
        log::error("server_ops", format!("failed to copy imported server: {e}"));
        let _ = fs::remove_dir_all(&target);
        return Err("err_import_copy");
    }

    let mut server = Server::new(&name, target_str, &mc_version, loader);
    server.id = model::new_server_id(servers);
    log::info(
        "server_ops",
        format!("imported '{}' from {}", name, source.display()),
    );
    Ok(server)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn srv(id: &str, name: &str, path: &str) -> Server {
        Server {
            id: id.into(),
            name: name.into(),
            path: path.into(),
            ..Server::default()
        }
    }

    #[test]
    fn duplicate_name_is_case_insensitive() {
        let list = vec![srv("a", "FancyWorld", "C:\\x\\FancyWorld")];
        assert_eq!(
            check_new_name(&list, "fancyworld", None),
            Err("err_duplicate_name")
        );
        assert!(check_new_name(&list, "Other", None).is_ok());
        // Renaming the same server keeps its own name valid.
        assert!(check_new_name(&list, "FancyWorld", Some("a")).is_ok());
    }

    #[test]
    fn path_comparison_normalizes_slashes_and_case() {
        assert!(same_path("C:/Servers/Test/", "c:\\servers\\test"));
        assert!(!same_path("C:\\Servers\\A", "C:\\Servers\\B"));
    }

    #[test]
    fn failed_install_removes_empty_external_folder_only() {
        let base = std::env::temp_dir().join(format!(
            "konserva-discard-test-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let empty = base.join("empty");
        let full = base.join("full");
        let managed = base.join("managed");
        fs::create_dir_all(&empty).unwrap();
        fs::create_dir_all(&full).unwrap();
        fs::create_dir_all(&managed).unwrap();
        fs::write(full.join("server.jar"), b"x").unwrap();
        fs::write(managed.join("server.jar"), b"x").unwrap();

        remove_failed_install_folder(&empty, false);
        remove_failed_install_folder(&full, false);
        remove_failed_install_folder(&managed, true);

        assert!(!empty.exists());
        assert!(full.exists());
        assert!(!managed.exists());
        let _ = fs::remove_dir_all(&base);
    }
}
