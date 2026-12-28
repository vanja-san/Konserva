//! Application self-update: checks `version.json`, verifies SHA-256, extracts
//! the archive and applies it through a native helper process. Everything stays
//! inside `downloads\` next to the executable.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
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

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const HELPER_FLAG: &str = "--apply-update";
const HELPER_EXE_NAME: &str = "konserva-update-helper.exe";
const SKIP_DIRS: [&str; 5] = ["servers", "logs", "downloads", "cache", "i18n"];
const SKIP_FILES: [&str; 3] = ["konserva.json", "config.json", "servers.json"];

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

const MAX_ARCHIVE_ENTRIES: usize = 5000;
const MAX_EXTRACTED_BYTES: u64 = 512 * 1024 * 1024;

fn extract_zip(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| format!("cannot open archive: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("invalid archive: {e}"))?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err("update archive has too many entries".to_string());
    }
    fs::create_dir_all(dest).map_err(|e| format!("cannot create update folder: {e}"))?;
    let mut total: u64 = 0;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("cannot read archive entry: {e}"))?;
        if entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            log::warn("update", "skipping symlink archive entry");
            continue;
        }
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
        let remaining = MAX_EXTRACTED_BYTES.saturating_sub(total);
        let mut limited = (&mut entry).take(remaining + 1);
        let written =
            io::copy(&mut limited, &mut out).map_err(|e| format!("cannot extract file: {e}"))?;
        if written > remaining {
            return Err("update archive exceeds extraction size limit".to_string());
        }
        total += written;
    }
    Ok(())
}

fn looks_like_zip(path: &Path) -> bool {
    let mut magic = [0u8; 4];
    File::open(path)
        .and_then(|mut f| f.read_exact(&mut magic))
        .is_ok()
        && magic == *b"PK\x03\x04"
}

/// Accepts either a zip archive or a bare replacement executable.
fn extract_update(archive: &Path, dest: &Path, exe_name: &OsStr) -> Result<(), String> {
    if looks_like_zip(archive) {
        return extract_zip(archive, dest);
    }
    fs::create_dir_all(dest).map_err(|e| format!("cannot create update folder: {e}"))?;
    fs::copy(archive, dest.join(exe_name)).map_err(|e| format!("cannot stage executable: {e}"))?;
    Ok(())
}

struct HelperArgs {
    parent_pid: u32,
    extracted: PathBuf,
    app_dir: PathBuf,
    temp_dir: PathBuf,
    app_exe: PathBuf,
}

fn is_skipped_top_dir(name: &str) -> bool {
    SKIP_DIRS.iter().any(|s| name.eq_ignore_ascii_case(s))
}

fn is_skipped_top_file(name: &str) -> bool {
    SKIP_FILES.iter().any(|s| name.eq_ignore_ascii_case(s))
}

fn copy_dir_all(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            copy_dir_all(&src_path, &dst_path)?;
        } else if file_type.is_file() {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

fn apply_update_files(extracted: &Path, app_dir: &Path) -> io::Result<()> {
    for entry in fs::read_dir(extracted)? {
        let entry = entry?;
        let name = entry.file_name();
        let name_text = name.to_string_lossy();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            if is_skipped_top_dir(&name_text) {
                continue;
            }
            copy_dir_all(&entry.path(), &app_dir.join(&name))?;
        } else if file_type.is_file() {
            if is_skipped_top_file(&name_text) {
                continue;
            }
            fs::copy(entry.path(), app_dir.join(&name))?;
        }
    }
    Ok(())
}

#[cfg(windows)]
fn wait_for_process(pid: u32) {
    unsafe {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
        };
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !handle.is_null() {
            WaitForSingleObject(handle, INFINITE);
            CloseHandle(handle);
        }
    }
}

#[cfg(not(windows))]
fn wait_for_process(_pid: u32) {
    std::thread::sleep(Duration::from_millis(1500));
}

fn run_helper(args: HelperArgs) {
    let logs = args.app_dir.join("logs");
    let _ = fs::create_dir_all(&logs);
    log::init(&logs.join("konserva.log"));
    log::info(
        "update",
        format!("update helper waiting for pid {}", args.parent_pid),
    );
    wait_for_process(args.parent_pid);
    log::info(
        "update",
        format!("applying update from {}", args.extracted.display()),
    );
    if let Err(e) = apply_update_files(&args.extracted, &args.app_dir) {
        // Keep the extracted files for recovery and do not relaunch a half-updated app.
        log::error("update", format!("failed to apply update files: {e}"));
        return;
    }
    let _ = fs::remove_dir_all(&args.temp_dir);
    if let Err(e) = Command::new(&args.app_exe)
        .current_dir(&args.app_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        log::error("update", format!("failed to restart app: {e}"));
    }
}

/// Runs the update helper mode when started with the helper flag.
/// Returns `true` when the process should exit instead of starting the GUI.
pub fn run_helper_if_requested() -> bool {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(OsStr::new(HELPER_FLAG)) {
        return false;
    }
    let parsed = (|| {
        let parent_pid = args.next()?.to_string_lossy().parse::<u32>().ok()?;
        Some(HelperArgs {
            parent_pid,
            extracted: PathBuf::from(args.next()?),
            app_dir: PathBuf::from(args.next()?),
            temp_dir: PathBuf::from(args.next()?),
            app_exe: PathBuf::from(args.next()?),
        })
    })();
    if let Some(args) = parsed {
        run_helper(args);
    }
    true
}

/// Removes the previous helper once it exits; the restarted app may race it.
pub fn cleanup_stale_helper() {
    let path = Paths::get().downloads_dir().join(HELPER_EXE_NAME);
    for _ in 0..20 {
        match fs::remove_file(&path) {
            Ok(()) => break,
            Err(e) if e.kind() == io::ErrorKind::NotFound => break,
            Err(_) => std::thread::sleep(Duration::from_millis(25)),
        }
    }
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

    progress(5.0, "update_preparing".to_string());
    if temp_dir.exists() {
        fs::remove_dir_all(&temp_dir).map_err(|e| format!("cannot clean update folder: {e}"))?;
    }
    fs::create_dir_all(&temp_dir).map_err(|e| format!("cannot create update folder: {e}"))?;

    progress(10.0, "update_downloading".to_string());
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let res = api::download_file(
        client,
        &update.url,
        &zip_path,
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
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(e);
    }

    progress(82.0, "update_verifying".to_string());
    let actual = sha256_file(&zip_path).map_err(|e| format!("cannot hash update: {e}"))?;
    if !actual.eq_ignore_ascii_case(update.sha256.trim()) {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err("update SHA-256 mismatch".to_string());
    }

    progress(88.0, "update_extracting".to_string());
    let app_exe =
        std::env::current_exe().map_err(|e| format!("cannot locate current executable: {e}"))?;
    let exe_name = app_exe
        .file_name()
        .unwrap_or_else(|| OsStr::new("konserva.exe"));
    if let Err(e) = extract_update(&zip_path, &extracted, exe_name) {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(e);
    }

    progress(96.0, "update_preparing_helper".to_string());
    let downloads = Paths::get().downloads_dir();
    let app_dir = Paths::get().root().to_path_buf();
    let helper_path = downloads.join(HELPER_EXE_NAME);
    if let Err(e) = fs::remove_file(&helper_path)
        && e.kind() != io::ErrorKind::NotFound
    {
        log::warn("update", format!("cannot remove stale update helper: {e}"));
    }
    if let Err(e) = fs::copy(&app_exe, &helper_path) {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(format!("cannot copy update helper: {e}"));
    }

    progress(100.0, "update_launching_helper".to_string());
    let mut cmd = Command::new(&helper_path);
    cmd.arg(HELPER_FLAG)
        .arg(std::process::id().to_string())
        .arg(&extracted)
        .arg(&app_dir)
        .arg(&temp_dir)
        .arg(&app_exe)
        .current_dir(&downloads)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    if let Err(e) = cmd.spawn() {
        let _ = fs::remove_file(&helper_path);
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(format!("cannot launch update helper: {e}"));
    }
    log::info(
        "update",
        format!("update helper launched: {}", helper_path.display()),
    );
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
    fn skipped_entries_are_case_insensitive() {
        assert!(is_skipped_top_dir("Servers"));
        assert!(is_skipped_top_dir("LOGS"));
        assert!(is_skipped_top_dir("downloads"));
        assert!(!is_skipped_top_dir("mods"));
        assert!(is_skipped_top_file("Konserva.json"));
        assert!(is_skipped_top_file("servers.json"));
        assert!(!is_skipped_top_file("konserva.exe"));
    }

    #[test]
    fn apply_update_files_copies_while_preserving_user_data() {
        let base = std::env::temp_dir().join(format!(
            "konserva_update_test_{}_{}",
            std::process::id(),
            chrono::Local::now().format("%H%M%S%.f")
        ));
        let extracted = base.join("extracted");
        let app_dir = base.join("app");
        fs::create_dir_all(extracted.join("mods")).unwrap();
        fs::create_dir_all(extracted.join("servers")).unwrap();
        fs::create_dir_all(&app_dir).unwrap();
        fs::write(extracted.join("konserva.exe"), b"new").unwrap();
        fs::write(extracted.join("mods/lib.jar"), b"lib").unwrap();
        fs::write(extracted.join("servers/evil.json"), b"evil").unwrap();
        fs::write(extracted.join("konserva.json"), b"evil").unwrap();
        fs::write(app_dir.join("konserva.json"), b"keep").unwrap();
        apply_update_files(&extracted, &app_dir).unwrap();
        assert_eq!(fs::read(app_dir.join("konserva.exe")).unwrap(), b"new");
        assert_eq!(fs::read(app_dir.join("mods/lib.jar")).unwrap(), b"lib");
        assert_eq!(fs::read(app_dir.join("konserva.json")).unwrap(), b"keep");
        assert!(!app_dir.join("servers/evil.json").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn bare_executable_update_is_staged_under_app_name() {
        let base = std::env::temp_dir().join(format!(
            "konserva_update_bare_test_{}_{}",
            std::process::id(),
            chrono::Local::now().format("%H%M%S%.f")
        ));
        let archive = base.join("update.zip");
        let dest = base.join("extracted");
        fs::create_dir_all(&base).unwrap();
        fs::write(&archive, b"MZnew-exe").unwrap();
        extract_update(&archive, &dest, OsStr::new("konserva.exe")).unwrap();
        assert_eq!(fs::read(dest.join("konserva.exe")).unwrap(), b"MZnew-exe");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn manifest_parsing() {
        let json = r#"{
            "latestVersion": "1.21.0",
            "minRequiredVersion": "1.5.0",
            "downloads": {
                "exe": {"url": "https://example.invalid/Konserva.exe", "sha256": "abc"}
            },
            "changelogUrl": "https://example.invalid/log"
        }"#;
        let manifest: Manifest = serde_json::from_str(json).unwrap();
        assert_eq!(manifest.latest_version, "1.21.0");
        assert_eq!(manifest.min_required_version, "1.5.0");
        assert_eq!(
            manifest.downloads["exe"].url,
            "https://example.invalid/Konserva.exe"
        );
        assert_eq!(manifest.changelog_url, "https://example.invalid/log");
        assert!(is_newer_version(
            APP_VERSION,
            &manifest.min_required_version
        ));
    }
}
