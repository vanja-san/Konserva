use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::model::{ModLoader, ModLoaderType, ServerLaunchType};

/// Java class name: dot-separated Java identifiers.
pub fn validate_main_class(class: &str) -> bool {
    if class.is_empty() || class.len() > 255 {
        return false;
    }
    class.split('.').all(|part| {
        let mut chars = part.chars();
        match chars.next() {
            Some(c) if c.is_ascii_alphabetic() || c == '_' || c == '$' => {}
            _ => return false,
        }
        chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
    })
}

/// Class path must stay relative to the server folder.
pub fn validate_classpath(classpath: &str) -> bool {
    if classpath.trim().is_empty() {
        return false;
    }
    classpath.split(';').all(|entry| {
        let entry = entry.trim();
        if entry.is_empty() {
            return false;
        }
        let bytes = entry.as_bytes();
        if bytes.len() >= 2 && bytes[1] == b':' {
            return false;
        }
        if entry.starts_with('/') || entry.starts_with('\\') {
            return false;
        }
        !entry.split(['/', '\\']).any(|seg| seg == "..")
    })
}

const MAX_MANIFEST_BYTES: u64 = 64 * 1024;

/// Reads `Main-Class` from the jar manifest.
pub fn jar_has_main_class(path: &Path) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return false;
    };
    let Ok(manifest) = archive.by_name("META-INF/MANIFEST.MF") else {
        return false;
    };
    let mut text = String::new();
    if manifest
        .take(MAX_MANIFEST_BYTES + 1)
        .read_to_string(&mut text)
        .is_err()
        || text.len() as u64 > MAX_MANIFEST_BYTES
    {
        return false;
    }
    text.lines().any(|line| {
        line.strip_prefix("Main-Class:")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
    })
}

fn dir_names(dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                names.push(name.to_lowercase());
            }
        }
    }
    names
}

pub fn detect_launch_type(dir: &Path) -> ServerLaunchType {
    let names = dir_names(dir);
    let has = |pred: &dyn Fn(&str) -> bool| names.iter().any(|n| pred(n));
    if has(&|n| n == ".neoforge-launch.json" || (n.starts_with("neoforge-") && n.ends_with(".jar")))
    {
        return ServerLaunchType::NeoForge;
    }
    if has(&|n| n == "fabric-server-launch.jar") {
        return ServerLaunchType::Fabric;
    }
    if has(&|n| n.starts_with("quilt-server-") && n.ends_with(".jar")) {
        return ServerLaunchType::Quilt;
    }
    if has(&|n| (n.starts_with("forge-") && n.ends_with(".jar")) || n.ends_with("-shim.jar")) {
        return ServerLaunchType::Forge;
    }
    ServerLaunchType::Standard
}

/// Finds the runnable server jar; modern Forge/NeoForge have none.
pub fn find_launch_jar(dir: &Path) -> Option<PathBuf> {
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                names.push(name.to_string());
            }
        }
    }
    names.sort_by_key(|n| n.to_lowercase());

    // Fabric installs keep vanilla server.jar beside the launcher; prefer the launcher.
    for exact in ["fabric-server-launch.jar", "paper.jar", "server.jar"] {
        if let Some(name) = names.iter().find(|n| n.eq_ignore_ascii_case(exact)) {
            return Some(dir.join(name));
        }
    }
    if let Some(name) = names.iter().find(|n| {
        n.to_lowercase().starts_with("quilt-server-") && n.to_lowercase().ends_with(".jar")
    }) {
        return Some(dir.join(name));
    }
    for name in &names {
        let lower = name.to_lowercase();
        if (lower.starts_with("paper-") || lower.starts_with("minecraft_server"))
            && lower.ends_with(".jar")
        {
            let p = dir.join(name);
            if jar_has_main_class(&p) {
                return Some(p);
            }
        }
    }
    for name in &names {
        let lower = name.to_lowercase();
        if lower.starts_with("forge-") && lower.ends_with(".jar") {
            let p = dir.join(name);
            if jar_has_main_class(&p) {
                return Some(p);
            }
        }
    }
    for name in &names {
        let lower = name.to_lowercase();
        if lower.ends_with("-shim.jar") {
            let p = dir.join(name);
            if jar_has_main_class(&p) {
                return Some(p);
            }
        }
    }
    None
}

/// First token in a file name that looks like a Minecraft version (`1.x` / `1.x.y`).
pub fn version_from_filename(name: &str) -> Option<String> {
    for token in name.split(|c: char| !(c.is_ascii_digit() || c == '.')) {
        let token = token.trim_matches('.');
        if !token.starts_with("1.") {
            continue;
        }
        let parts: Vec<&str> = token.split('.').collect();
        if parts.len() >= 2 && parts[1].parse::<u32>().is_ok() {
            return Some(token.to_string());
        }
    }
    None
}

fn read_version_json(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join("version.json")).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    for key in ["id", "name", "minecraftVersion", "mcVersion", "version"] {
        if let Some(s) = value.get(key).and_then(|v| v.as_str())
            && !s.is_empty()
        {
            return Some(s.to_string());
        }
    }
    None
}

fn detect_mc_from_log(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join("logs").join("latest.log")).ok()?;
    for line in text.lines().take(200) {
        let lower = line.to_lowercase();
        for marker in [
            "starting minecraft server version ",
            "minecraft server version ",
        ] {
            if let Some(idx) = lower.find(marker) {
                let tail = &line[idx + marker.len()..];
                let version: String = tail
                    .chars()
                    .take_while(|c| {
                        c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_'
                    })
                    .collect();
                let version = version.trim().to_string();
                if !version.is_empty() {
                    return Some(version);
                }
            }
        }
    }
    None
}

/// Numeric key so `21.1.9` sorts before `21.1.72` (plain string order lies).
fn version_sort_key(name: &str) -> Vec<u64> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<u64>().ok())
        .collect()
}

fn first_matching_dir(base: &Path, prefix: &str) -> Option<String> {
    let mut entries: Vec<String> = fs::read_dir(base)
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
        .filter(|n| n.starts_with(prefix))
        .collect();
    entries.sort_by_key(|n| version_sort_key(n));
    entries.pop()
}

fn detect_loader_versions(dir: &Path, loader: ModLoaderType) -> (Option<String>, Option<String>) {
    // Returns (loader_version, paper_build).
    match loader {
        ModLoaderType::Forge => {
            let base = dir
                .join("libraries")
                .join("net")
                .join("minecraftforge")
                .join("forge");
            let names: Vec<String> = fs::read_dir(&base)
                .ok()
                .map(|rd| {
                    rd.flatten()
                        .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let max_name = names.into_iter().max_by_key(|name| version_sort_key(name));
            if let Some(name) = max_name {
                // Folder name is `<mc>-<loader>`.
                let ver = name
                    .split_once('-')
                    .map(|(_, v)| v.to_string())
                    .unwrap_or(name);
                return (Some(ver), None);
            }
            if let Some(jar) = first_matching_dir(dir, "forge-") {
                let trimmed = jar
                    .strip_prefix("forge-")
                    .unwrap_or(&jar)
                    .strip_suffix(".jar")
                    .unwrap_or(&jar)
                    .to_string();
                let ver = trimmed
                    .split_once('-')
                    .map(|(_, v)| v.to_string())
                    .unwrap_or(trimmed);
                return (Some(ver), None);
            }
            (None, None)
        }
        ModLoaderType::NeoForge => {
            for artifact in ["neoforge", "forge"] {
                let base = dir
                    .join("libraries")
                    .join("net")
                    .join("neoforged")
                    .join(artifact);
                if let Some(ver) = first_matching_dir(&base, "") {
                    return (Some(ver), None);
                }
            }
            (None, None)
        }
        ModLoaderType::Paper => {
            let names = dir_names(dir);
            for n in names {
                if let Some(rest) = n.strip_prefix("paper-")
                    && let Some(build) = rest.strip_suffix(".jar").and_then(|r| r.split('-').nth(1))
                {
                    return (None, Some(build.to_string()));
                }
            }
            (None, None)
        }
        _ => (None, None),
    }
}

/// Best-effort detection of MC version and loader when importing a folder.
pub fn detect_import(dir: &Path) -> (Option<String>, ModLoader) {
    let launch = detect_launch_type(dir);
    let loader_type = match launch {
        ServerLaunchType::Fabric => ModLoaderType::Fabric,
        ServerLaunchType::Quilt => ModLoaderType::Quilt,
        ServerLaunchType::Forge => ModLoaderType::Forge,
        ServerLaunchType::NeoForge => ModLoaderType::NeoForge,
        ServerLaunchType::Standard => {
            let names = dir_names(dir);
            if names.iter().any(|n| n == "paper.jar") {
                ModLoaderType::Paper
            } else {
                ModLoaderType::Vanilla
            }
        }
    };

    let mc_version = read_version_json(dir)
        .or_else(|| {
            let jar = find_launch_jar(dir);
            jar.as_ref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .and_then(version_from_filename)
        })
        .or_else(|| detect_mc_from_log(dir))
        .or_else(|| dir_names(dir).iter().find_map(|n| version_from_filename(n)));

    let (loader_version, paper_build) = detect_loader_versions(dir, loader_type);
    let mod_loader = ModLoader {
        loader_type,
        version: mc_version.clone().unwrap_or_default(),
        loader_version,
    };
    let _ = paper_build;
    (mc_version, mod_loader)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_class_validation() {
        assert!(validate_main_class("net.minecraft.server.Main"));
        assert!(validate_main_class("a.b_c$D"));
        assert!(!validate_main_class(""));
        assert!(!validate_main_class("bad class"));
        assert!(!validate_main_class("1abc.D"));
        assert!(!validate_main_class("a..b"));
    }

    #[test]
    fn classpath_validation() {
        assert!(validate_classpath("libraries/a.jar;libraries/b.jar"));
        assert!(validate_classpath("libraries\\a.jar"));
        assert!(!validate_classpath("C:\\libraries\\a.jar"));
        assert!(!validate_classpath("/abs/path.jar"));
        assert!(!validate_classpath("libraries/../secret.jar"));
        assert!(!validate_classpath(""));
    }

    #[test]
    fn filename_version_detection() {
        assert_eq!(
            version_from_filename("minecraft_server.1.21.1.jar"),
            Some("1.21.1".to_string())
        );
        assert_eq!(
            version_from_filename("paper-1.21.1-131.jar"),
            Some("1.21.1".to_string())
        );
        assert_eq!(
            version_from_filename("forge-1.20.1-47.2.0.jar"),
            Some("1.20.1".to_string())
        );
        assert_eq!(
            version_from_filename("fabric-server-mc.1.21.1-loader.0.16.0-launcher.1.0.1.jar"),
            Some("1.21.1".to_string())
        );
        assert_eq!(
            version_from_filename("forge-1.20.1-47.2.0-universal.jar"),
            Some("1.20.1".to_string())
        );
        assert_eq!(version_from_filename("server.jar"), None);
    }

    #[test]
    fn fabric_launcher_wins_over_vanilla_server_jar() {
        let dir = std::env::temp_dir().join(format!(
            "konserva-launch-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("server.jar"), b"vanilla").unwrap();
        fs::write(dir.join("fabric-server-launch.jar"), b"fabric").unwrap();
        let jar = find_launch_jar(&dir).unwrap();
        assert_eq!(jar.file_name().unwrap(), "fabric-server-launch.jar");
        let _ = fs::remove_dir_all(&dir);
    }
}
