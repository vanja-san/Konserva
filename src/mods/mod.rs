pub mod cache;
pub mod modrinth;
pub mod service;

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::i18n::{Lang, t};
use crate::model::ModLoaderType;

pub use service::ModUpdateInfo;

#[derive(Debug, Clone, Default)]
pub struct ModItem {
    pub name: String,
    pub version: String,
    pub file_name: String,
    pub file_path: String,
    pub file_size: u64,
    pub enabled: bool,
    pub update_available: bool,
    pub latest_version: Option<String>,
    pub is_updating: bool,
    pub update_succeeded: bool,
}

/// Modrinth loader names compatible with the given mod loader.
pub fn mod_loaders(loader: ModLoaderType) -> &'static [&'static str] {
    match loader {
        ModLoaderType::Fabric => &["fabric"],
        // Quilt can also load Fabric mods.
        ModLoaderType::Quilt => &["quilt", "fabric"],
        ModLoaderType::Forge => &["forge"],
        ModLoaderType::NeoForge => &["neoforge"],
        _ => &[],
    }
}

/// Modrinth loader names compatible with the given plugin loader.
pub fn plugin_loaders(loader: ModLoaderType) -> &'static [&'static str] {
    match loader {
        ModLoaderType::Paper => &["paper", "bukkit", "spigot"],
        _ => &[],
    }
}

pub fn supports_mods(loader: ModLoaderType) -> bool {
    !mod_loaders(loader).is_empty()
}

pub fn supports_plugins(loader: ModLoaderType) -> bool {
    !plugin_loaders(loader).is_empty()
}

pub fn supports_mod_updates(loader: ModLoaderType) -> bool {
    supports_mods(loader)
}

/// Strips a trailing `.disabled` so `.jar` and `.jar.disabled` share a cache key.
pub fn clean_file_name_key(file_name: &str) -> String {
    let suffix = ".disabled";
    if file_name.len() >= suffix.len()
        && file_name[file_name.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
    {
        file_name[..file_name.len() - suffix.len()].to_string()
    } else {
        file_name.to_string()
    }
}

pub fn parse_version(clean_name: &str, lang: Lang) -> String {
    let lower = clean_name.to_ascii_lowercase();
    let stem = if lower.ends_with(".jar") {
        &clean_name[..clean_name.len() - 4]
    } else {
        Path::new(clean_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(clean_name)
    };
    let parts: Vec<&str> = stem.split('-').collect();
    if parts.len() > 1 {
        parts[parts.len() - 1].to_string()
    } else {
        t(lang, "common_unknown").to_string()
    }
}

pub fn folder_exists(server_path: &str, sub_dir: &str) -> bool {
    PathBuf::from(server_path).join(sub_dir).is_dir()
}

pub fn scan_items(dir: &Path, lang: Lang) -> Vec<ModItem> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let lower = file_name.to_ascii_lowercase();
        if !(lower.ends_with(".jar") || lower.ends_with(".jar.disabled")) {
            continue;
        }
        let is_disabled = lower.ends_with(".disabled");
        let clean_name = clean_file_name_key(file_name);
        let stem = clean_name
            .strip_suffix(".jar")
            .or_else(|| clean_name.strip_suffix(".JAR"))
            .unwrap_or(&clean_name);
        let file_size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let name = stem.to_string();
        items.push(ModItem {
            name,
            version: parse_version(&clean_name, lang),
            file_name: clean_name,
            file_path: path.to_string_lossy().into_owned(),
            file_size,
            enabled: !is_disabled,
            update_available: false,
            latest_version: None,
            is_updating: false,
            update_succeeded: false,
        });
    }
    items.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });
    items
}

/// Renames the file behind `item` to enable or disable it.
pub fn toggle_item(item: &ModItem) -> io::Result<()> {
    let path = Path::new(&item.file_path);
    if item.enabled {
        if path.exists() {
            let disabled = format!("{}.disabled", item.file_path);
            fs::rename(path, disabled)?;
        }
    } else if path.exists() {
        let enabled = if item
            .file_path
            .len()
            >= ".disabled".len()
            && item.file_path[item.file_path.len() - ".disabled".len()..]
                .eq_ignore_ascii_case(".disabled")
        {
            &item.file_path[..item.file_path.len() - ".disabled".len()]
        } else {
            &item.file_path
        };
        fs::rename(path, enabled)?;
    }
    Ok(())
}

/// Enables all items when every item is disabled, otherwise disables them all.
pub fn toggle_all(items: &[ModItem]) -> bool {
    if items.is_empty() {
        return false;
    }
    let target_enabled = !items.iter().any(|i| i.enabled);
    for item in items {
        if item.enabled == target_enabled {
            continue;
        }
        if let Err(e) = toggle_item(item) {
            crate::log::warn(
                "mods",
                format!("failed to toggle {}: {e}", item.file_path),
            );
        }
    }
    target_enabled
}

pub fn delete_item(file_path: &str) -> io::Result<()> {
    let path = Path::new(file_path);
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

// Case-insensitive map helpers, matching the C# StringComparer.OrdinalIgnoreCase dictionaries.

pub fn map_get_ci<'a, V>(map: &'a HashMap<String, V>, key: &str) -> Option<&'a V> {
    if let Some(v) = map.get(key) {
        return Some(v);
    }
    map.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v)
}

pub fn map_get_ci_mut<'a, V>(map: &'a mut HashMap<String, V>, key: &str) -> Option<&'a mut V> {
    if map.contains_key(key) {
        return map.get_mut(key);
    }
    let found = map
        .keys()
        .find(|k| k.eq_ignore_ascii_case(key))
        .cloned()?;
    map.get_mut(&found)
}

pub fn map_insert_ci<V>(map: &mut HashMap<String, V>, key: &str, value: V) {
    if map.contains_key(key) {
        map.insert(key.to_string(), value);
        return;
    }
    if let Some(existing) = map.keys().find(|k| k.eq_ignore_ascii_case(key)).cloned() {
        map.insert(existing, value);
    } else {
        map.insert(key.to_string(), value);
    }
}

pub fn map_remove_ci<V>(map: &mut HashMap<String, V>, key: &str) -> Option<V> {
    if let Some(v) = map.remove(key) {
        return Some(v);
    }
    let found = map
        .keys()
        .find(|k| k.eq_ignore_ascii_case(key))
        .cloned()?;
    map.remove(&found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "konserva_mods_test_{label}_{}_{}",
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parse_version_takes_last_dash_part() {
        assert_eq!(parse_version("sodium-fabric-0.5.3.jar", Lang::En), "0.5.3");
        assert_eq!(parse_version("mod.jar", Lang::En), "Unknown");
        assert_eq!(parse_version("mod.jar", Lang::Ru), "Неизвестно");
        assert_eq!(parse_version("mod-1.0-beta.jar", Lang::En), "beta");
    }

    #[test]
    fn clean_key_strips_disabled() {
        assert_eq!(clean_file_name_key("mod.jar.disabled"), "mod.jar");
        assert_eq!(clean_file_name_key("mod.JAR.DISABLED"), "mod.JAR");
        assert_eq!(clean_file_name_key("mod.jar"), "mod.jar");
    }

    #[test]
    fn scan_sorts_and_marks_disabled() {
        let dir = temp_dir("scan");
        fs::write(dir.join("zeta-2.0.jar"), b"12345").unwrap();
        fs::write(dir.join("alpha-1.0.jar.disabled"), b"12").unwrap();
        fs::write(dir.join("readme.txt"), b"x").unwrap();
        let items = scan_items(&dir, Lang::En);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "alpha-1.0");
        assert_eq!(items[0].version, "1.0");
        assert!(!items[0].enabled);
        assert_eq!(items[0].file_name, "alpha-1.0.jar");
        assert_eq!(items[0].file_size, 2);
        assert_eq!(items[1].name, "zeta-2.0");
        assert_eq!(items[1].version, "2.0");
        assert!(items[1].enabled);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn toggle_and_toggle_all_rename_files() {
        let dir = temp_dir("toggle");
        let p1 = dir.join("a-1.jar");
        let p2 = dir.join("b-1.jar.disabled");
        fs::write(&p1, b"a").unwrap();
        fs::write(&p2, b"b").unwrap();
        let mut items = scan_items(&dir, Lang::En);
        assert_eq!(items.len(), 2);
        toggle_item(&items[0]).unwrap();
        assert!(!dir.join("a-1.jar").exists());
        assert!(dir.join("a-1.jar.disabled").exists());
        items = scan_items(&dir, Lang::En);
        assert!(items.iter().all(|i| !i.enabled));
        assert!(toggle_all(&items));
        items = scan_items(&dir, Lang::En);
        assert!(items.iter().all(|i| i.enabled));
        assert!(dir.join("a-1.jar").exists());
        assert!(dir.join("b-1.jar").exists());
        assert!(!toggle_all(&items));
        items = scan_items(&dir, Lang::En);
        assert!(items.iter().all(|i| !i.enabled));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_removes_existing_file() {
        let dir = temp_dir("delete");
        let p = dir.join("x-1.jar");
        fs::write(&p, b"x").unwrap();
        delete_item(&p.to_string_lossy()).unwrap();
        assert!(!p.exists());
        delete_item(&p.to_string_lossy()).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn loader_maps() {
        assert_eq!(mod_loaders(ModLoaderType::Fabric), &["fabric"]);
        assert_eq!(mod_loaders(ModLoaderType::Quilt), &["quilt", "fabric"]);
        assert_eq!(mod_loaders(ModLoaderType::Forge), &["forge"]);
        assert_eq!(mod_loaders(ModLoaderType::NeoForge), &["neoforge"]);
        assert!(mod_loaders(ModLoaderType::Vanilla).is_empty());
        assert!(mod_loaders(ModLoaderType::Paper).is_empty());
        assert_eq!(
            plugin_loaders(ModLoaderType::Paper),
            &["paper", "bukkit", "spigot"]
        );
        assert!(plugin_loaders(ModLoaderType::Fabric).is_empty());
        assert!(supports_mods(ModLoaderType::Fabric));
        assert!(supports_mod_updates(ModLoaderType::NeoForge));
        assert!(!supports_mods(ModLoaderType::Paper));
        assert!(supports_plugins(ModLoaderType::Paper));
        assert!(!supports_plugins(ModLoaderType::Fabric));
    }

    #[test]
    fn case_insensitive_map_helpers() {
        let mut map: HashMap<String, i32> = HashMap::new();
        map_insert_ci(&mut map, "Alpha", 1);
        assert_eq!(map_get_ci(&map, "alpha"), Some(&1));
        map_insert_ci(&mut map, "ALPHA", 2);
        assert_eq!(map.len(), 1);
        assert_eq!(map_get_ci(&map, "alpha"), Some(&2));
        *map_get_ci_mut(&mut map, "aLpHa").unwrap() = 3;
        assert_eq!(map_get_ci(&map, "Alpha"), Some(&3));
        assert_eq!(map_remove_ci(&mut map, "alpha"), Some(3));
        assert!(map.is_empty());
    }
}
