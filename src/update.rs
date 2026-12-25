//! Application self-update: checks `version.json`, verifies SHA-256, extracts
//! the archive and applies it with a batch script. Everything stays inside
//! `downloads\` next to the executable.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::api::{self, UPDATE_VERSION_URL};
use crate::log;
use crate::model::{APP_VERSION, UpdateAsset};
use crate::paths::Paths;
use crate::store;
use crate::mods::service::to_hex;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AvailableUpdate {
    pub version: String,
    pub asset_name: String,
    pub url: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub changelog_url: String,
    pub release_notes: String,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
struct Manifest {
    #[serde(rename = "latestVersion")]
    latest_version: String,
    downloads: HashMap<String, UpdateAsset>,
    #[serde(rename = "changelogUrl")]
    changelog_url: String,
    #[serde(rename = "releaseNotes")]
    release_notes: String,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            latest_version: String::new(),
            downloads: HashMap::new(),
            changelog_url: String::new(),
            release_notes: String::new(),
        }
    }
}

fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim().trim_start_matches(['v', 'V']);
    let mut parts = text.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// True when `latest` is strictly newer than `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_version(current), parse_version(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

/// Like the original: a big exe is the "full" build, a small one is "deps".
fn detect_build_type() -> &'static str {
    let size = std::env::current_exe()
        .ok()
        .and_then(|p| fs::metadata(p).ok())
        .map(|m| m.len())
        .unwrap_or(0);
    if size > 30_000_000 { "full" } else { "deps" }
}

pub fn is_valid_sha256(text: &str) -> bool {
    let text = text.trim();
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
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

/// Fetches the manifest; returns `Ok(None)` when the app is up to date.
pub async fn check(client: &reqwest::Client) -> Result<Option<AvailableUpdate>, String> {
    let text = tokio::time::timeout(Duration::from_secs(20), api::get_text(client, UPDATE_VERSION_URL))
        .await
        .map_err(|_| "update check timed out".to_string())?
        .map_err(|e| format!("update check failed: {e}"))?;
    let manifest: Manifest =
        serde_json::from_str(&text).map_err(|e| format!("invalid version manifest: {e}"))?;
    let latest = manifest.latest_version.trim().trim_start_matches(['v', 'V']).to_string();
    if latest.is_empty() {
        return Err("version manifest has no latestVersion".to_string());
    }
    if !is_newer_version(APP_VERSION, &latest) {
        log::info("update", format!("no update: current {APP_VERSION} is up to date"));
        return Ok(None);
    }
    let build_type = detect_build_type();
    let Some(asset) = manifest
        .downloads
        .get(build_type)
        .filter(|a| !a.url.is_empty())
        .or_else(|| manifest.downloads.values().find(|a| !a.url.is_empty()))
    else {
        log::warn("update", "version manifest has no download for this build");
        return Ok(None);
    };
    log::info("update", format!("update available: {latest} ({})", asset.url));
    Ok(Some(AvailableUpdate {
        version: latest,
        asset_name: asset.url.rsplit('/').next().unwrap_or("update.zip").to_string(),
        url: asset.url.clone(),
        size_bytes: asset.size_bytes,
        sha256: asset.sha256.clone(),
        changelog_url: manifest.changelog_url,
        release_notes: manifest.release_notes,
    }))
}

fn extract_zip(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| format!("cannot open archive: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("invalid archive: {e}"))?;
    fs::create_dir_all(dest).map_err(|e| format!("cannot create update folder: {e}"))?;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("cannot read archive entry: {e}"))?;
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            log::warn(
                "update",
                format!(
                    "skipping unsafe archive entry: {}",
                    entry.name().map(|n| n.to_string()).unwrap_or_default()
                ),
            );
            continue;
        };
        let out_path = dest.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| format!("cannot create folder: {e}"))?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("cannot create folder: {e}"))?;
        }
        let mut out = File::create(&out_path).map_err(|e| format!("cannot write file: {e}"))?;
        io::copy(&mut entry, &mut out).map_err(|e| format!("cannot extract file: {e}"))?;
    }
    Ok(())
}

/// Escapes characters that are special inside a batch script path.
fn sanitize_for_batch(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '%' => out.push_str("%%"),
            '^' => out.push_str("^^"),
            '&' => out.push_str("^&"),
            '|' => out.push_str("^|"),
            '<' => out.push_str("^<"),
            '>' => out.push_str("^>"),
            '(' => out.push_str("^("),
            ')' => out.push_str("^)"),
            '!' => out.push_str("^!"),
            _ => out.push(c),
        }
    }
    out
}

fn write_update_script(
    extracted: &Path,
    app_dir: &Path,
    temp_dir: &Path,
    batch_path: &Path,
) -> Result<(), String> {
    let extracted = sanitize_for_batch(&extracted.to_string_lossy());
    let app = sanitize_for_batch(&app_dir.to_string_lossy());
    let temp = sanitize_for_batch(&temp_dir.to_string_lossy());
    let content = format!(
        "@echo off\r\n\
chcp 65001 >nul\r\n\
setlocal enabledelayedexpansion\r\n\
timeout /t 2 /nobreak >nul\r\n\
for /D %%%%D in (\"{extracted}\\*\") do (\r\n\
    set \"folderName=%%%%~nxD\"\r\n\
    if /i not \"!folderName!\"==\"servers\" if /i not \"!folderName!\"==\"logs\" if /i not \"!folderName!\"==\"downloads\" if /i not \"!folderName!\"==\"cache\" if /i not \"!folderName!\"==\"i18n\" (\r\n\
        xcopy \"%%%%D\" \"{app}\\%%%%~nxD\\\" /E /Y /I /Q >nul\r\n\
    )\r\n\
)\r\n\
for %%%%F in (\"{extracted}\\*.*\") do (\r\n\
    set \"fileName=%%%%~nxF\"\r\n\
    if /i not \"!fileName!\"==\"konserva.json\" if /i not \"!fileName!\"==\"config.json\" if /i not \"!fileName!\"==\"servers.json\" (\r\n\
        copy /y \"%%%%F\" \"{app}\\\" >nul\r\n\
    )\r\n\
)\r\n\
timeout /t 1 /nobreak >nul\r\n\
if exist \"{temp}\" rd /s /q \"{temp}\"\r\n\
start \"\" \"{app}\\Konserva.exe\"\r\n\
(goto) 2>nul & del \"%%~f0\"\r\n\
endlocal\r\nexit\r\n",
        extracted = extracted,
        app = app,
        temp = temp,
    );
    fs::write(batch_path, content.as_bytes()).map_err(|e| format!("cannot write update script: {e}"))
}

/// Downloads, verifies, extracts and launches the update script.
/// On success the caller should close the application.
pub async fn apply<F: FnMut(f32, String)>(
    client: &reqwest::Client,
    update: &AvailableUpdate,
    mut progress: F,
) -> Result<(), String> {
    if !is_valid_sha256(&update.sha256) {
        return Err(
            "version.json has no valid sha256 for this build; refusing to install an unverified update"
                .to_string(),
        );
    }
    let downloads = Paths::get().downloads_dir();
    let temp_dir = downloads.join("KonservaUpdate");
    let zip_path = temp_dir.join("update.zip");
    let extracted = temp_dir.join("extracted");

    progress(5.0, "Preparing update".to_string());
    if temp_dir.exists() {
        fs::remove_dir_all(&temp_dir).map_err(|e| format!("cannot clean update folder: {e}"))?;
    }
    fs::create_dir_all(&temp_dir).map_err(|e| format!("cannot create update folder: {e}"))?;

    progress(10.0, "Downloading update".to_string());
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let res = api::download_file(
        client,
        &update.url,
        &zip_path,
        |done, total| {
            let total = total.filter(|t| *t > 0).or(if update.size_bytes > 0 {
                Some(update.size_bytes)
            } else {
                None
            });
            if let Some(total) = total {
                let pct = (done as f32 / total as f32).clamp(0.0, 1.0);
                progress(10.0 + pct * 70.0, format!("Downloading update ({:.0}%)", pct * 100.0));
            }
        },
        &cancel,
    )
    .await;
    if let Err(e) = res {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(e);
    }

    progress(82.0, "Verifying SHA-256".to_string());
    let actual = sha256_file(&zip_path).map_err(|e| format!("cannot hash update: {e}"))?;
    if !actual.eq_ignore_ascii_case(update.sha256.trim()) {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err("update SHA-256 mismatch".to_string());
    }
    if update.size_bytes > 0 {
        let size = fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0);
        if size != update.size_bytes {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(format!(
                "update size mismatch: expected {} bytes, got {size}",
                update.size_bytes
            ));
        }
    }

    progress(88.0, "Extracting archive".to_string());
    if let Err(e) = extract_zip(&zip_path, &extracted) {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(e);
    }

    progress(96.0, "Creating update script".to_string());
    let app_dir = Paths::get().root().to_path_buf();
    let stamp = chrono::Local::now().format("%Y%m%d%H%M%S");
    let batch_path = downloads.join(format!("KonservaUpdate_{stamp}.bat"));
    write_update_script(&extracted, &app_dir, &temp_dir, &batch_path)?;

    progress(100.0, "Launching update script".to_string());
    let mut cmd = Command::new("cmd");
    cmd.arg("/C")
        .arg(&batch_path)
        .current_dir(downloads)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn().map_err(|e| format!("cannot launch update script: {e}"))?;
    log::info("update", format!("update script launched: {}", batch_path.display()));
    Ok(())
}

/// Stores the last successful check time in `konserva.json`.
pub fn record_check(config: &mut crate::model::AppConfig) {
    config.last_update_check = Some(chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string());
    if let Err(e) = store::save_config(config) {
        log::warn("update", format!("failed to save last update check: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison() {
        assert!(is_newer_version("1.20.2", "1.20.3"));
        assert!(is_newer_version("1.20.2", "1.21"));
        assert!(is_newer_version("1.9.9", "1.10.0"));
        assert!(!is_newer_version("1.20.2", "1.20.2"));
        assert!(!is_newer_version("1.20.2", "1.20.1"));
        assert!(is_newer_version("1.20.2", "v1.20.3"));
        assert!(!is_newer_version("1.20.2", "garbage"));
    }

    #[test]
    fn sha256_validation() {
        assert!(is_valid_sha256(&"a".repeat(64)));
        assert!(!is_valid_sha256(&"a".repeat(63)));
        assert!(!is_valid_sha256(&"g".repeat(64)));
        assert!(!is_valid_sha256(""));
    }

    #[test]
    fn batch_paths_are_escaped() {
        assert_eq!(sanitize_for_batch("C:\\A&B\\100%"), "C:\\A^&B\\100%%");
        assert_eq!(sanitize_for_batch("C:\\plain"), "C:\\plain");
    }

    #[test]
    fn manifest_parsing() {
        let json = r#"{
            "latestVersion": "1.21.0",
            "downloads": {
                "full": {"url": "https://example.invalid/full.zip", "sizeBytes": 10, "sha256": "abc"},
                "deps": {"url": "https://example.invalid/deps.zip", "sizeBytes": 5, "sha256": "def"}
            },
            "changelogUrl": "https://example.invalid/log"
        }"#;
        let manifest: Manifest = serde_json::from_str(json).unwrap();
        assert_eq!(manifest.latest_version, "1.21.0");
        assert_eq!(manifest.downloads["deps"].size_bytes, 5);
        assert_eq!(manifest.changelog_url, "https://example.invalid/log");
    }
}
