//! Application self-update: checks the latest GitHub release, verifies the
//! asset's SHA-256 digest, downloads the new build into the application folder
//! and starts a temporary copy of this executable in helper mode. The helper
//! replaces the exe and restarts the app after it exits.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::api::{self, UPDATE_RELEASE_URL};
use crate::log;
use crate::model::APP_VERSION;
use crate::mods::service::to_hex;
use crate::paths::Paths;
use crate::store;
use crate::updater::{DOWNLOAD_FILE_NAME, HELPER_ACK, HELPER_ENV, UpdateRequest};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Prefix for the temporary copy of the app that runs in helper mode. A
/// running exe cannot replace itself, so the app stages a uniquely named copy
/// in the system temp folder and cleans stale copies up on the next start.
const TEMP_RUNNER_PREFIX: &str = "konserva-updater-run-";
const LEGACY_TEMP_RUNNER_NAME: &str = "konserva-updater-run.exe";
static HELPER_SEQ: AtomicU64 = AtomicU64::new(0);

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
struct Release {
    #[serde(rename = "tag_name")]
    tag_name: String,
    body: Option<String>,
    #[serde(rename = "html_url")]
    html_url: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
struct ReleaseAsset {
    name: String,
    #[serde(rename = "browser_download_url")]
    browser_download_url: String,
    digest: Option<String>,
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

const RELEASE_ASSET_NAME: &str = "konserva.exe";

fn parse_sha256_digest(text: &str) -> Option<String> {
    let (algo, value) = text.trim().split_once(':')?;
    if !algo.eq_ignore_ascii_case("sha256") || !is_valid_sha256(value) {
        return None;
    }
    Some(value.trim().to_ascii_lowercase())
}

fn evaluate_release(release: &Release) -> Result<Option<AvailableUpdate>, String> {
    if release.draft || release.prerelease {
        return Err("latest release is a draft or pre-release".to_string());
    }
    let latest = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    if latest.is_empty() || parse_version(&latest).is_none() {
        return Err("release tag is not a valid version".to_string());
    }
    if !is_newer_version(APP_VERSION, &latest) {
        log::info(
            "update",
            format!("no update: current {APP_VERSION} is up to date"),
        );
        return Ok(None);
    }
    let Some(asset) = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(RELEASE_ASSET_NAME))
    else {
        return Err(format!("release has no '{RELEASE_ASSET_NAME}' asset"));
    };
    if asset.browser_download_url.is_empty() {
        return Err("release asset has no download URL".to_string());
    }
    if !api::is_allowed_remote_url(&asset.browser_download_url) {
        return Err("release asset points to a disallowed download URL".to_string());
    }
    let Some(sha256) = parse_sha256_digest(asset.digest.as_deref().unwrap_or("")) else {
        return Err("release asset has no valid sha256 digest".to_string());
    };
    log::info(
        "update",
        format!(
            "update available: {latest} ({})",
            asset.browser_download_url
        ),
    );
    Ok(Some(AvailableUpdate {
        version: latest,
        asset_name: asset.name.clone(),
        url: asset.browser_download_url.clone(),
        sha256,
        changelog_url: release.html_url.clone(),
        release_notes: release.body.as_deref().unwrap_or("").trim().to_string(),
        required: false,
    }))
}

/// Checks the latest published GitHub release; returns `Ok(None)` when up to date.
pub async fn check(client: &reqwest::Client) -> Result<Option<AvailableUpdate>, String> {
    let text = tokio::time::timeout(
        Duration::from_secs(20),
        api::get_text(client, UPDATE_RELEASE_URL),
    )
    .await
    .map_err(|_| "update check timed out".to_string())?
    .map_err(|e| format!("update check failed: {e}"))?;
    let release: Release =
        serde_json::from_str(&text).map_err(|e| format!("invalid release response: {e}"))?;
    evaluate_release(&release)
}

fn cleanup_helpers_in(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let legacy = name.eq_ignore_ascii_case(LEGACY_TEMP_RUNNER_NAME);
        let staged = name.starts_with(TEMP_RUNNER_PREFIX) && name.ends_with(".exe");
        if legacy || staged {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Removes temporary updater copies and a leftover download from previous runs.
pub fn cleanup_stale_helper() {
    cleanup_helpers_in(&std::env::temp_dir());
    let root = Paths::get().root();
    let _ = fs::remove_file(root.join(DOWNLOAD_FILE_NAME));
    // Leftovers from older versions that staged updates in `downloads\` or
    // shipped a separate updater executable.
    let downloads = Paths::get().downloads_dir();
    let _ = fs::remove_dir_all(downloads.join("KonservaUpdate"));
    let _ = fs::remove_file(downloads.join("konserva-update-helper.exe"));
    let _ = fs::remove_file(root.join("konserva-updater.exe"));
}

fn unique_helper_path_in(dir: &Path) -> PathBuf {
    let seq = HELPER_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    dir.join(format!(
        "{TEMP_RUNNER_PREFIX}{}-{nanos:x}-{seq}.exe",
        std::process::id()
    ))
}

/// Copies this executable into an exclusive, uniquely named temp file.
fn stage_helper_in(dir: &Path, app_exe: &Path) -> io::Result<PathBuf> {
    let mut source = File::open(app_exe)?;
    for _ in 0..16 {
        let runner = unique_helper_path_in(dir);
        let mut dest = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&runner)
        {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let result = io::copy(&mut source, &mut dest).and_then(|_| dest.sync_all());
        if let Err(e) = result {
            drop(dest);
            let _ = fs::remove_file(&runner);
            return Err(e);
        }
        return Ok(runner);
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate a unique update helper file",
    ))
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
            "release asset has no valid sha256; refusing to install an unverified update"
                .to_string(),
        );
    }
    let app_dir = Paths::get().root().to_path_buf();
    let downloaded = app_dir.join(DOWNLOAD_FILE_NAME);
    let app_exe =
        std::env::current_exe().map_err(|e| format!("cannot locate current executable: {e}"))?;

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

    progress(96.0, "update_preparing_helper".to_string());
    let runner = match stage_helper_in(&std::env::temp_dir(), &app_exe) {
        Ok(path) => path,
        Err(e) => {
            let _ = fs::remove_file(&downloaded);
            return Err(format!("cannot stage update helper: {e}"));
        }
    };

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
    cmd.env(HELPER_ENV, "1")
        .current_dir(&app_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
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
    let mut helper_stdout = child.stdout.take();
    let (ack_tx, ack_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut byte = [0u8; 1];
        let accepted = helper_stdout
            .as_mut()
            .is_some_and(|out| out.read_exact(&mut byte).is_ok() && byte[0] == HELPER_ACK);
        let _ = ack_tx.send(accepted);
    });
    if !ack_rx
        .recv_timeout(Duration::from_secs(10))
        .unwrap_or(false)
    {
        let _ = child.kill();
        let _ = child.wait();
        let _ = fs::remove_file(&runner);
        let _ = fs::remove_file(&downloaded);
        return Err("update helper rejected the request".to_string());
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
    fn cleanup_helpers_removes_only_our_temp_copies() {
        let dir = std::env::temp_dir().join(format!(
            "konserva-cleanup-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        let staged = dir.join("konserva-updater-run-123-abc.exe");
        let legacy = dir.join(LEGACY_TEMP_RUNNER_NAME);
        let other = dir.join("other.exe");
        fs::write(&staged, b"x").unwrap();
        fs::write(&legacy, b"x").unwrap();
        fs::write(&other, b"x").unwrap();
        cleanup_helpers_in(&dir);
        assert!(!staged.exists());
        assert!(!legacy.exists());
        assert!(other.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stage_helper_creates_unique_private_copies() {
        let dir = std::env::temp_dir().join(format!(
            "konserva-stage-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        let app_exe = dir.join("app.exe");
        fs::write(&app_exe, b"MZhelper").unwrap();
        let first = stage_helper_in(&dir, &app_exe).unwrap();
        let second = stage_helper_in(&dir, &app_exe).unwrap();
        assert_ne!(first, second);
        assert_eq!(fs::read(&first).unwrap(), b"MZhelper");
        assert_eq!(fs::read(&second).unwrap(), b"MZhelper");
        assert!(
            first
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(TEMP_RUNNER_PREFIX)
        );
        let _ = fs::remove_file(&first);
        let _ = fs::remove_file(&second);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn release_selects_only_the_exe_asset() {
        let release = Release {
            tag_name: "v99.0.0".to_string(),
            html_url: "https://example.invalid/release".to_string(),
            body: Some("Notes".to_string()),
            assets: vec![
                ReleaseAsset {
                    name: "other.zip".to_string(),
                    browser_download_url: "https://example.invalid/other.zip".to_string(),
                    digest: Some(format!("sha256:{}", "a".repeat(64))),
                },
                ReleaseAsset {
                    name: "konserva.exe".to_string(),
                    browser_download_url: "https://example.invalid/konserva.exe".to_string(),
                    digest: Some(format!("sha256:{}", "B".repeat(64))),
                },
            ],
            ..Default::default()
        };
        let update = evaluate_release(&release).unwrap().unwrap();
        assert_eq!(update.version, "99.0.0");
        assert_eq!(update.url, "https://example.invalid/konserva.exe");
        assert_eq!(update.asset_name, "konserva.exe");
        assert_eq!(update.sha256, "b".repeat(64));
        assert!(!update.required);
        assert_eq!(update.changelog_url, "https://example.invalid/release");
        assert_eq!(update.release_notes, "Notes");
    }

    #[test]
    fn release_rejects_missing_asset_bad_digest_and_prerelease() {
        let mut release = Release {
            tag_name: "v99.0.0".to_string(),
            ..Default::default()
        };
        assert!(evaluate_release(&release).is_err());

        let valid = ReleaseAsset {
            name: "konserva.exe".to_string(),
            browser_download_url: "https://example.invalid/konserva.exe".to_string(),
            digest: Some(format!("sha256:{}", "a".repeat(64))),
        };
        let mut bad_digest = valid.clone();
        bad_digest.digest = Some("sha256:abc".to_string());
        release.assets = vec![bad_digest];
        assert!(evaluate_release(&release).is_err());

        // A digest-less asset must fail closed rather than install unverified bytes.
        let mut no_digest = valid.clone();
        no_digest.digest = None;
        release.assets = vec![no_digest];
        assert!(evaluate_release(&release).is_err());

        let bad_url = ReleaseAsset {
            browser_download_url: "http://example.invalid/konserva.exe".to_string(),
            ..valid.clone()
        };
        release.assets = vec![bad_url];
        assert!(evaluate_release(&release).is_err());

        release.assets = vec![valid];
        release.prerelease = true;
        assert!(evaluate_release(&release).is_err());
        release.prerelease = false;
        release.tag_name = "not-a-version".to_string();
        assert!(evaluate_release(&release).is_err());
    }

    #[test]
    fn release_parsing_and_up_to_date() {
        let json = r#"{
            "tag_name": "v1.0.0",
            "html_url": "https://example.invalid/release",
            "body": "  notes  ",
            "assets": [
                {
                    "name": "konserva.exe",
                    "browser_download_url": "https://example.invalid/konserva.exe",
                    "digest": "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                }
            ]
        }"#;
        let release: Release = serde_json::from_str(json).unwrap();
        assert_eq!(release.tag_name, "v1.0.0");
        assert_eq!(release.body.as_deref(), Some("  notes  "));
        assert!(evaluate_release(&release).unwrap().is_none());

        let nulls = r#"{"tag_name":"v1.0.0","body":null,"assets":[{"name":"konserva.exe","browser_download_url":"https://example.invalid/konserva.exe","digest":null}]}"#;
        let release: Release = serde_json::from_str(nulls).unwrap();
        assert_eq!(release.body, None);
        assert!(evaluate_release(&release).unwrap().is_none());
    }

    #[test]
    fn digest_parsing_requires_sha256_prefix() {
        let hash = "a".repeat(64);
        assert_eq!(
            parse_sha256_digest(&format!("sha256:{hash}")),
            Some(hash.clone())
        );
        assert_eq!(
            parse_sha256_digest(&format!("SHA256:{}", hash.to_uppercase())),
            Some(hash.clone())
        );
        assert_eq!(parse_sha256_digest(&format!("md5:{hash}")), None);
        assert_eq!(parse_sha256_digest(&hash), None);
        assert_eq!(parse_sha256_digest(""), None);
    }
}
