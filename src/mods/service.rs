//! Mod update checking and applying.
//!
//! Mirrors the original `ModUpdateService`: local files are hashed with SHA-512,
//! looked up on Modrinth (`/version_files`), then matched against the newest
//! compatible version (`/version_files/update`) with downgrade protection.
//! When the strict filter returns nothing, a per-project fallback with a soft
//! major.minor game version match is tried.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha512};

use crate::api;
use crate::i18n::{Lang, t};
use crate::log;
use crate::model::{ModLoaderType, UpdateChannel};
use crate::mods::{map_get_ci, map_insert_ci, mod_loaders, modrinth};

const HASH_BATCH_SIZE: usize = 250;
const MAX_FALLBACK_PROJECTS: usize = 40;

/// An update for a specific local mod file, serialized like the C# model.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct ModUpdateInfo {
    pub file_path: String,
    pub current_hash: String,
    pub current_version: Option<String>,
    pub version_id: String,
    pub project_id: String,
    pub latest_version: String,
    pub download_url: String,
    pub download_file_name: String,
    pub latest_hash: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModMetadata {
    pub title: String,
    pub version: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppliedUpdate {
    pub backup_path: Option<PathBuf>,
    pub new_file_name: String,
}

/// Update failure: either a localization key or a raw OS/network message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyError {
    pub key: Option<&'static str>,
    pub message: String,
}

impl ApplyError {
    fn key(key: &'static str) -> Self {
        Self {
            key: Some(key),
            message: String::new(),
        }
    }

    fn message(message: impl Into<String>) -> Self {
        Self {
            key: None,
            message: message.into(),
        }
    }

    pub fn localized(&self, lang: Lang) -> String {
        match self.key {
            Some(key) => t(lang, key).to_string(),
            None => self.message.clone(),
        }
    }
}

impl std::fmt::Display for ApplyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.key {
            Some(key) => write!(f, "{key}"),
            None => write!(f, "{}", self.message),
        }
    }
}

/// Lowercase hex encoding without extra dependencies.
pub fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(DIGITS[(b >> 4) as usize] as char);
        out.push(DIGITS[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn sha512_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha512::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(to_hex(&hasher.finalize()))
}

/// Maps lowercase SHA-512 -> local path for every existing jar.
pub fn compute_hashes(
    jar_paths: &[String],
    precomputed: &HashMap<String, String>,
) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for path in jar_paths {
        if path.trim().is_empty() || !Path::new(path).is_file() {
            continue;
        }
        let hash = match map_get_ci(precomputed, path).filter(|h| !h.trim().is_empty()) {
            Some(pre) => pre.trim().to_ascii_lowercase(),
            None => match sha512_file(Path::new(path)) {
                Ok(h) => h,
                Err(e) => {
                    log::warn("mods", format!("failed to hash {path}: {e}"));
                    continue;
                }
            },
        };
        out.insert(hash, path.clone());
    }
    out
}

/// Splits a Minecraft version into (major, minor), e.g. "1.20.1" -> (1, 20).
fn parse_mc_major_minor(version: &str) -> Option<(u32, u32)> {
    let mut parts = version.split('.');
    let major = parts.next()?.trim().parse::<u32>().ok()?;
    let minor = parts.next()?.trim().parse::<u32>().ok()?;
    Some((major, minor))
}

fn matches_game_version(version: &modrinth::ModrinthVersion, game_version: &str) -> bool {
    if version.game_versions.is_empty() {
        return false;
    }
    if version
        .game_versions
        .iter()
        .any(|g| g.eq_ignore_ascii_case(game_version))
    {
        return true;
    }
    // A mod tagged only with major.minor (e.g. "1.20") fits any patch of that line.
    if let Some((major, minor)) = parse_mc_major_minor(game_version) {
        return version.game_versions.iter().any(|g| {
            parse_mc_major_minor(g)
                .map(|(gm, gn)| gm == major && gn == minor)
                .unwrap_or(false)
        });
    }
    false
}

fn version_types(channel: UpdateChannel) -> Vec<&'static str> {
    channel.version_types().to_vec()
}

/// Checks every jar for a newer compatible version on Modrinth.
/// The returned map is keyed by the local file path (as in the C# service).
pub async fn check_for_updates(
    client: &reqwest::Client,
    jar_paths: &[String],
    loader: ModLoaderType,
    game_version: &str,
    channel: UpdateChannel,
    precomputed_hashes: &HashMap<String, String>,
) -> Result<HashMap<String, ModUpdateInfo>, String> {
    let mut result = HashMap::new();
    let loaders = mod_loaders(loader);
    if loaders.is_empty() {
        log::info(
            "mods",
            "mod loader does not support mod updates; check skipped",
        );
        return Ok(result);
    }
    if game_version.trim().is_empty() {
        log::warn(
            "mods",
            "Minecraft version is empty; mod update check skipped",
        );
        return Ok(result);
    }

    let types = version_types(channel);
    let hash_to_path = compute_hashes(jar_paths, precomputed_hashes);
    if hash_to_path.is_empty() {
        return Ok(result);
    }

    let all_hashes: Vec<String> = hash_to_path.keys().cloned().collect();
    let mut current_versions: HashMap<String, modrinth::ModrinthVersion> = HashMap::new();
    let mut latest_versions: HashMap<String, modrinth::ModrinthVersion> = HashMap::new();

    for chunk in all_hashes.chunks(HASH_BATCH_SIZE) {
        let current = modrinth::get_current_versions(client, chunk).await?;
        for (hash, version) in current {
            current_versions.insert(hash.to_ascii_lowercase(), version);
        }
        let latest =
            modrinth::get_latest_versions(client, chunk, loaders, game_version, &types).await?;
        for (hash, version) in latest {
            latest_versions.insert(hash.to_ascii_lowercase(), version);
        }
    }

    for (hash, path) in &hash_to_path {
        let Some(latest) = latest_versions.get(hash) else {
            continue;
        };
        let Some(file) = latest.primary_file() else {
            continue;
        };
        let Some(latest_hash) = file.hashes.sha512.as_deref().filter(|h| !h.is_empty()) else {
            continue;
        };
        if latest_hash.eq_ignore_ascii_case(hash) {
            continue;
        }
        // Downgrade protection: the latest compatible version is not newer than the local one.
        if let Some(local) = current_versions.get(hash)
            && latest.published_utc() <= local.published_utc()
        {
            continue;
        }
        result.insert(
            path.clone(),
            ModUpdateInfo {
                file_path: path.clone(),
                current_hash: hash.clone(),
                current_version: current_versions.get(hash).map(|v| v.version_number.clone()),
                version_id: latest.id.clone(),
                project_id: latest.project_id.clone(),
                latest_version: latest.version_number.clone(),
                download_url: file.url.clone(),
                download_file_name: file.filename.clone(),
                latest_hash: latest_hash.to_string(),
            },
        );
    }

    apply_project_fallback(
        &hash_to_path,
        &current_versions,
        &latest_versions,
        loaders,
        game_version,
        &types,
        &mut result,
        client,
    )
    .await;

    Ok(result)
}

#[allow(clippy::too_many_arguments)]
async fn apply_project_fallback(
    hash_to_path: &HashMap<String, String>,
    current_versions: &HashMap<String, modrinth::ModrinthVersion>,
    latest_versions: &HashMap<String, modrinth::ModrinthVersion>,
    loaders: &[&str],
    game_version: &str,
    types: &[&str],
    result: &mut HashMap<String, ModUpdateInfo>,
    client: &reqwest::Client,
) {
    let mut pending: Vec<&String> = hash_to_path
        .keys()
        .filter(|hash| {
            !latest_versions.contains_key(*hash)
                && current_versions
                    .get(*hash)
                    .map(|local| !local.project_id.trim().is_empty())
                    .unwrap_or(false)
        })
        .collect();
    if pending.is_empty() {
        return;
    }
    pending.sort();

    let mut project_ids: Vec<String> = Vec::new();
    for hash in &pending {
        let pid = &current_versions[*hash].project_id;
        if !project_ids.iter().any(|p| p.eq_ignore_ascii_case(pid)) {
            project_ids.push(pid.clone());
        }
        if project_ids.len() >= MAX_FALLBACK_PROJECTS {
            break;
        }
    }

    let mut by_project: HashMap<String, Vec<modrinth::ModrinthVersion>> = HashMap::new();
    for project_id in &project_ids {
        let versions =
            modrinth::get_project_versions(client, project_id, loaders, &[game_version], types)
                .await;
        if !versions.is_empty() {
            map_insert_ci(&mut by_project, project_id, versions);
        }
    }

    for hash in pending {
        let local = &current_versions[hash];
        let Some(versions) = map_get_ci(&by_project, &local.project_id) else {
            continue;
        };
        let candidate = versions
            .iter()
            .filter_map(|v| {
                let file = v.primary_file()?;
                let sha = file.hashes.sha512.as_deref().filter(|h| !h.is_empty())?;
                if file.url.trim().is_empty()
                    || sha.eq_ignore_ascii_case(hash)
                    || v.published_utc() <= local.published_utc()
                    || !matches_game_version(v, game_version)
                {
                    return None;
                }
                Some((v, sha))
            })
            .max_by_key(|(v, _)| v.published_utc());
        let Some((candidate, sha)) = candidate else {
            continue;
        };
        let Some(file) = candidate.primary_file() else {
            continue;
        };
        let Some(path) = hash_to_path.get(hash) else {
            continue;
        };
        result.insert(
            path.clone(),
            ModUpdateInfo {
                file_path: path.clone(),
                current_hash: hash.clone(),
                current_version: Some(local.version_number.clone()),
                version_id: candidate.id.clone(),
                project_id: candidate.project_id.clone(),
                latest_version: candidate.version_number.clone(),
                download_url: file.url.clone(),
                download_file_name: file.filename.clone(),
                latest_hash: sha.to_string(),
            },
        );
    }
}

/// Resolves Modrinth titles and version numbers for local jars (keyed by path).
pub async fn resolve_metadata(
    client: &reqwest::Client,
    jar_paths: &[String],
    precomputed_hashes: &HashMap<String, String>,
) -> HashMap<String, ModMetadata> {
    let mut result = HashMap::new();
    let hash_to_path = compute_hashes(jar_paths, precomputed_hashes);
    if hash_to_path.is_empty() {
        return result;
    }

    let mut current_versions: HashMap<String, modrinth::ModrinthVersion> = HashMap::new();
    for chunk in hash_to_path
        .keys()
        .cloned()
        .collect::<Vec<_>>()
        .chunks(HASH_BATCH_SIZE)
    {
        if let Ok(current) = modrinth::get_current_versions(client, chunk).await {
            for (hash, version) in current {
                current_versions.insert(hash.to_ascii_lowercase(), version);
            }
        }
    }
    if current_versions.is_empty() {
        return result;
    }

    let mut project_ids: Vec<String> = Vec::new();
    for version in current_versions.values() {
        if !version.project_id.trim().is_empty()
            && !project_ids
                .iter()
                .any(|p| p.eq_ignore_ascii_case(&version.project_id))
        {
            project_ids.push(version.project_id.clone());
        }
    }
    let projects = modrinth::get_projects(client, &project_ids).await;

    for (hash, path) in &hash_to_path {
        let Some(local) = current_versions.get(hash) else {
            continue;
        };
        let title = map_get_ci(&projects, &local.project_id)
            .map(|p| p.title.clone())
            .unwrap_or_default();
        result.insert(
            path.clone(),
            ModMetadata {
                title,
                version: local.version_number.clone(),
            },
        );
    }
    result
}

const MAX_FILE_NAME_LEN: usize = 255;

fn is_reserved_windows_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}

/// Returns a bare file name from API data, or `None` when it contains path parts.
pub fn safe_file_name(name: &str) -> Option<String> {
    if name.is_empty() || name == "." || name == ".." || name.len() > MAX_FILE_NAME_LEN {
        return None;
    }
    if name.ends_with([' ', '.'])
        || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || name.chars().any(|c| c.is_control())
    {
        return None;
    }
    let base = Path::new(name).file_name()?.to_str()?;
    if base != name || is_reserved_windows_name(name) {
        return None;
    }
    Some(name.to_string())
}

fn unique_suffix() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}-{}", std::process::id(), n)
}

/// Downloads, verifies (SHA-512), backs up and replaces the mod file.
pub async fn apply_update(
    client: &reqwest::Client,
    update: &ModUpdateInfo,
    mods_directory: &Path,
    backup_directory: &Path,
    cancel: &Arc<AtomicBool>,
) -> Result<AppliedUpdate, ApplyError> {
    let old_path = update.file_path.trim();
    if old_path.is_empty() {
        return Err(ApplyError::key("err_mod_file_path_missing"));
    }
    let directory = std::fs::canonicalize(mods_directory)
        .map_err(|_| ApplyError::key("err_mod_path_out_of_mods"))?;
    if !directory.is_dir() {
        return Err(ApplyError::key("err_mod_path_out_of_mods"));
    }
    let raw_old = PathBuf::from(old_path);
    let Some(old_name) = raw_old
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(safe_file_name)
    else {
        return Err(ApplyError::key("err_mod_path_out_of_mods"));
    };
    if raw_old.is_file() {
        let canonical_old = std::fs::canonicalize(&raw_old)
            .map_err(|_| ApplyError::key("err_mod_path_out_of_mods"))?;
        if canonical_old.parent() != Some(directory.as_path()) {
            return Err(ApplyError::key("err_mod_path_out_of_mods"));
        }
    }
    let old = directory.join(&old_name);
    let is_disabled = old_name.to_ascii_lowercase().ends_with(".disabled");

    let Some(name) = safe_file_name(update.download_file_name.trim()) else {
        log::error(
            "mods",
            format!(
                "rejected unsafe mod file name from API: '{}'",
                update.download_file_name
            ),
        );
        return Err(ApplyError::key("err_mod_file_name_unsafe"));
    };
    let new_file_name = if is_disabled {
        format!("{name}.disabled")
    } else {
        name
    };
    if new_file_name.is_empty() {
        return Err(ApplyError::key("err_mod_file_name_missing"));
    }

    let target = directory.join(&new_file_name);
    let temp_name = format!(".{new_file_name}.{}.tmp", unique_suffix());
    let temp = directory.join(&temp_name);

    // Belt and braces: the names are bare file names, but confirm both paths stay put.
    if safe_file_name(&new_file_name).is_none()
        || safe_file_name(&temp_name).is_none()
        || target.parent() != Some(directory.as_path())
        || temp.parent() != Some(directory.as_path())
    {
        log::error(
            "mods",
            format!("rejected update target outside '{}'", directory.display()),
        );
        return Err(ApplyError::key("err_mod_path_out_of_mods"));
    }

    let result: Result<AppliedUpdate, ApplyError> = async {
        api::download_file(client, &update.download_url, &temp, |_, _| {}, cancel)
            .await
            .map_err(ApplyError::message)?;

        let temp_hash = temp.clone();
        let actual_hash = tokio::task::spawn_blocking(move || sha512_file(&temp_hash))
            .await
            .map_err(|e| ApplyError::message(format!("hash task failed: {e}")))?
            .map_err(|e| ApplyError::message(format!("cannot hash download: {e}")))?;
        if !actual_hash.eq_ignore_ascii_case(update.latest_hash.trim()) {
            log::warn(
                "mods",
                format!("SHA-512 mismatch for {}", update.download_file_name),
            );
            return Err(ApplyError::key("err_mod_checksum_mismatch"));
        }

        let mut backup_path = None;
        if old.is_file() && !backup_directory.as_os_str().is_empty() {
            std::fs::create_dir_all(backup_directory)
                .map_err(|e| ApplyError::message(format!("cannot create backup folder: {e}")))?;
            let file_name = old
                .file_name()
                .map(|n| n.to_os_string())
                .unwrap_or_else(|| std::ffi::OsString::from("mod.jar"));
            let backup = backup_directory.join(file_name);
            std::fs::copy(&old, &backup)
                .map_err(|e| ApplyError::message(format!("failed to back up mod: {e}")))?;
            backup_path = Some(backup);
        }

        // MoveFileExW replaces an existing target in one step, so a failed
        // rename never leaves the folder without a mod file.
        if let Err(first_err) = std::fs::rename(&temp, &target) {
            if target.exists() {
                let displaced = directory.join(format!(".{new_file_name}.{}.old", unique_suffix()));
                std::fs::rename(&target, &displaced)
                    .map_err(|e| ApplyError::message(format!("failed to replace mod: {e}")))?;
                if let Err(e) = std::fs::rename(&temp, &target) {
                    let _ = std::fs::rename(&displaced, &target);
                    return Err(ApplyError::message(format!("failed to move new mod: {e}")));
                }
                let _ = std::fs::remove_file(&displaced);
            } else {
                return Err(ApplyError::message(format!(
                    "failed to move new mod: {first_err}"
                )));
            }
        }
        if !old_name.eq_ignore_ascii_case(&new_file_name) && old.is_file() {
            let _ = std::fs::remove_file(&old);
        }
        log::info(
            "mods",
            format!(
                "updated mod {} -> {} ({})",
                old.file_name()
                    .map(|n| n.to_string_lossy())
                    .unwrap_or_default(),
                new_file_name,
                update.latest_version
            ),
        );
        Ok(AppliedUpdate {
            backup_path,
            new_file_name,
        })
    }
    .await;

    if result.is_err() && temp.exists() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_encoding_is_lowercase() {
        assert_eq!(to_hex(&[0x00, 0x0f, 0xa5, 0xff]), "000fa5ff");
    }

    #[test]
    fn sha512_matches_known_vector() {
        let dir = std::env::temp_dir().join(format!("konserva-sha512-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("abc.txt");
        std::fs::write(&file, b"abc").unwrap();
        let hash = sha512_file(&file).unwrap();
        assert!(
            hash.starts_with("ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a")
        );
        assert_eq!(hash.len(), 128);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_name_validation_rejects_traversal() {
        assert_eq!(
            safe_file_name("sodium-0.5.jar").as_deref(),
            Some("sodium-0.5.jar")
        );
        assert!(safe_file_name("").is_none());
        assert!(safe_file_name("..").is_none());
        assert!(safe_file_name("..\\evil.jar").is_none());
        assert!(safe_file_name("a/b.jar").is_none());
        assert!(safe_file_name("C:\\evil.jar").is_none());
        assert!(safe_file_name("..\\..\\Startup\\evil.jar").is_none());
        assert!(safe_file_name("CON").is_none());
        assert!(safe_file_name("con.jar").is_none());
        assert!(safe_file_name("NUL.txt").is_none());
        assert!(safe_file_name("com1.jar").is_none());
        assert!(safe_file_name("trailing.jar ").is_none());
        assert!(safe_file_name("trailing.jar.").is_none());
        assert!(safe_file_name("bad\u{0001}name.jar").is_none());
        assert!(safe_file_name(&"a".repeat(256)).is_none());
        assert!(safe_file_name(&"a".repeat(255)).is_some());
    }

    #[test]
    fn mc_version_matching_is_soft_on_minor() {
        let version = modrinth::ModrinthVersion {
            game_versions: vec!["1.20".to_string()],
            ..Default::default()
        };
        assert!(matches_game_version(&version, "1.20.1"));
        assert!(!matches_game_version(&version, "1.21"));
        let exact = modrinth::ModrinthVersion {
            game_versions: vec!["1.21.1".to_string()],
            ..Default::default()
        };
        assert!(matches_game_version(&exact, "1.21.1"));
        // Same major.minor line, like C# McVersionHelper.TryParseMcVersion soft matching.
        assert!(matches_game_version(&exact, "1.21.4"));
        assert!(!matches_game_version(&exact, "1.20.4"));
        assert!(!matches_game_version(
            &modrinth::ModrinthVersion::default(),
            "1.21.1"
        ));
    }

    #[test]
    fn channel_maps_to_modrinth_version_types() {
        assert_eq!(version_types(UpdateChannel::Release), vec!["release"]);
        assert_eq!(version_types(UpdateChannel::BetaOnly), vec!["beta"]);
        assert_eq!(version_types(UpdateChannel::AlphaOnly), vec!["alpha"]);
        assert_eq!(
            version_types(UpdateChannel::All),
            vec!["release", "beta", "alpha"]
        );
    }

    #[test]
    fn update_info_serializes_pascal_case() {
        let info = ModUpdateInfo {
            file_path: "C:/srv/mods/a.jar".into(),
            current_hash: "aa".into(),
            current_version: Some("1.0".into()),
            version_id: "v2".into(),
            project_id: "p1".into(),
            latest_version: "2.0".into(),
            download_url: "https://example.invalid/a.jar".into(),
            download_file_name: "a-2.0.jar".into(),
            latest_hash: "bb".into(),
        };
        let text = serde_json::to_string(&info).unwrap();
        assert!(text.contains("\"FilePath\""));
        assert!(text.contains("\"CurrentVersion\":\"1.0\""));
        assert!(text.contains("\"LatestHash\":\"bb\""));
        let parsed: ModUpdateInfo = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed, info);
    }
}
