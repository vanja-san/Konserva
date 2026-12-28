//! Application self-update: checks `version.json`, verifies SHA-256, downloads
//! the new build into the application folder and starts `konserva-updater.exe`.
//! The updater replaces the files and restarts the app after it exits.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::api::{self, UPDATE_VERSION_URL};
use crate::log;
use crate::model::{APP_VERSION, UpdateAsset};
use crate::mods::service::to_hex;
use crate::paths::Paths;
use crate::store;
use crate::updater::{DOWNLOAD_FILE_NAME, UPDATER_EXE_NAME, UpdateRequest};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Temporary copy of the updater in the system temp folder. The updater cannot
/// replace itself while it runs from the application folder, so the app runs
/// a short-lived copy and cleans it up on the next start.
const TEMP_RUNNER_NAME: &str = "konserva-updater-run.exe";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AvailableUpdate {
    pub version: String,
    pub asset_name: String,
    pub url: String,
    pub sha256: String,
    pub changelog_url: String,
    pub release_notes: String,
    pub required: bool,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct Manifest {
    #[serde(rename = "latestVersion")]
    latest_version: String,
    #[serde(rename = "minRequiredVersion")]
    min_required_version: String,
    downloads: HashMap<String, UpdateAsset>,
    #[serde(rename = "changelogUrl")]
    changelog_url: String,
    #[serde(rename = "releaseNotes")]
    release_notes: String,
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
    let text = tokio::time::timeout(
        Duration::from_secs(20),
        api::get_text(client, UPDATE_VERSION_URL),
    )
    .await
    .map_err(|_| "update check timed out".to_string())?
    .map_err(|e| format!("update check failed: {e}"))?;
    let manifest: Manifest =
        serde_json::from_str(&text).map_err(|e| format!("invalid version manifest: {e}"))?;
    let latest = manifest
        .latest_version
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    if latest.is_empty() {
        return Err("version manifest has no latestVersion".to_string());
    }
    if !is_newer_version(APP_VERSION, &latest) {
        log::info(
            "update",
            format!("no update: current {APP_VERSION} is up to date"),
        );
        return Ok(None);
    }
    let required = is_newer_version(APP_VERSION, manifest.min_required_version.trim());
    let Some(asset) = manifest.downloads.values().find(|a| !a.url.is_empty()) else {
        log::warn("update", "version manifest has no download");
        return Ok(None);
    };
    if !api::is_allowed_remote_url(&asset.url) {
        return Err("update manifest points to a disallowed download URL".to_string());
    }
    log::info(
        "update",
        format!("update available: {latest} ({})", asset.url),
    );
    Ok(Some(AvailableUpdate {
        version: latest,
        asset_name: asset
            .url
            .rsplit('/')
            .next()
            .unwrap_or("update.zip")
            .to_string(),
        url: asset.url.clone(),
        sha256: asset.sha256.clone(),
        changelog_url: manifest.changelog_url,
        release_notes: manifest.release_notes,
        required,
    }))
}

/// Removes the temporary updater copy and leftover download from a previous run.
pub fn cleanup_stale_helper() {
    let runner = std::env::temp_dir().join(TEMP_RUNNER_NAME);
    for _ in 0..20 {
        match fs::remove_file(&runner) {
            Ok(()) => break,
            Err(e) if e.kind() == io::ErrorKind::NotFound => break,
            Err(_) => std::thread::sleep(Duration::from_millis(25)),
        }
    }
    let root = Paths::get().root();
    let _ = fs::remove_file(root.join(DOWNLOAD_FILE_NAME));
    // Leftovers from older versions that staged updates in `downloads\`.
    let downloads = Paths::get().downloads_dir();
    let _ = fs::remove_dir_all(downloads.join("KonservaUpdate"));
    let _ = fs::remove_file(downloads.join("konserva-update-helper.exe"));
}

/// Downloads the update into the application folder, verifies SHA-256 and
/// starts `konserva-updater.exe`. On success the caller should close the app.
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
    let app_dir = Paths::get().root().to_path_buf();
    let downloaded = app_dir.join(DOWNLOAD_FILE_NAME);
    let app_exe =
        std::env::current_exe().map_err(|e| format!("cannot locate current executable: {e}"))?;
    let updater = app_dir.join(UPDATER_EXE_NAME);

    progress(5.0, "update_preparing".to_string());
    if downloaded.exists() {
        fs::remove_file(&downloaded).map_err(|e| format!("cannot clean update file: {e}"))?;
    }

    progress(10.0, "update_downloading".to_string());
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let res = api::download_file(
        client,
        &update.url,
        &downloaded,
        |done, total| {
            if let Some(total) = total.filter(|t| *t > 0) {
                let pct = (done as f32 / total as f32).clamp(0.0, 1.0);
                progress(
                    10.0 + pct * 70.0,
                    format!("update_downloading|{:.0}", pct * 100.0),
                );
            }
        },
        &cancel,
    )
    .await;
    if let Err(e) = res {
        let _ = fs::remove_file(&downloaded);
        return Err(e);
    }

    progress(82.0, "update_verifying".to_string());
    let actual = match sha256_file(&downloaded) {
        Ok(hash) => hash,
        Err(e) => {
            let _ = fs::remove_file(&downloaded);
            return Err(format!("cannot hash update: {e}"));
        }
    };
    if !actual.eq_ignore_ascii_case(update.sha256.trim()) {
        let _ = fs::remove_file(&downloaded);
        return Err("update SHA-256 mismatch".to_string());
    }

    if !updater.is_file() {
        let _ = fs::remove_file(&downloaded);
        return Err(format!(
            "{UPDATER_EXE_NAME} is missing next to the application; restore it from the release archive to enable updates"
        ));
    }

    progress(96.0, "update_preparing_helper".to_string());
    let runner = std::env::temp_dir().join(TEMP_RUNNER_NAME);
    let _ = fs::remove_file(&runner);
    if let Err(e) = fs::copy(&updater, &runner) {
        let _ = fs::remove_file(&downloaded);
        return Err(format!("cannot stage update helper: {e}"));
    }

    let request = UpdateRequest {
        downloaded: downloaded.clone(),
        app_dir: app_dir.clone(),
        app_exe,
    };
    let payload = match serde_json::to_vec(&request) {
        Ok(payload) => payload,
        Err(e) => {
            let _ = fs::remove_file(&runner);
            let _ = fs::remove_file(&downloaded);
            return Err(format!("cannot encode update request: {e}"));
        }
    };

    progress(100.0, "update_launching_helper".to_string());
    let mut cmd = Command::new(&runner);
    cmd.current_dir(&app_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            let _ = fs::remove_file(&runner);
            let _ = fs::remove_file(&downloaded);
            return Err(format!("cannot launch update helper: {e}"));
        }
    };
    if let Some(mut stdin) = child.stdin.take() {
        let sent = stdin.write_all(&payload).and_then(|_| stdin.flush());
        drop(stdin);
        if sent.is_err() {
            let _ = child.wait();
            let _ = fs::remove_file(&runner);
            let _ = fs::remove_file(&downloaded);
            return Err("cannot send the update request to the helper".to_string());
        }
    }
    log::info("update", "update helper launched");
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
    fn manifest_parsing() {
        let json = r#"{
            "latestVersion": "1.21.0",
            "minRequiredVersion": "1.5.0",
            "downloads": {
                "zip": {"url": "https://example.invalid/konserva-v1.21.0.zip", "sha256": "abc"}
            },
            "changelogUrl": "https://example.invalid/log"
        }"#;
        let manifest: Manifest = serde_json::from_str(json).unwrap();
        assert_eq!(manifest.latest_version, "1.21.0");
        assert_eq!(manifest.min_required_version, "1.5.0");
        assert_eq!(
            manifest.downloads["zip"].url,
            "https://example.invalid/konserva-v1.21.0.zip"
        );
        assert_eq!(manifest.changelog_url, "https://example.invalid/log");
        assert!(is_newer_version(
            APP_VERSION,
            &manifest.min_required_version
        ));
    }
}
