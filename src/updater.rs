//! Self-update helper shared by the main application and the
//! `konserva-updater.exe` binary.
//!
//! The updater never accepts command-line arguments. It reads one JSON
//! request from stdin and starts work only when its parent process is the
//! main `konserva.exe` located in the application folder. A direct launch
//! (Explorer, terminal, script) exits without doing anything.

// The module is linked into both binaries: the main app uses the request type
// and constants, the updater binary uses the process logic.
#![allow(dead_code)]

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub const UPDATER_EXE_NAME: &str = "konserva-updater.exe";
/// Temporary file in the application folder that holds the downloaded update.
pub const DOWNLOAD_FILE_NAME: &str = "konserva.update";

const SKIP_DIRS: [&str; 5] = ["servers", "logs", "downloads", "cache", "i18n"];
const SKIP_FILES: [&str; 3] = ["konserva.json", "config.json", "servers.json"];
const STAGING_DIR_NAME: &str = ".konserva-update";
const MAX_ARCHIVE_ENTRIES: usize = 5000;
const MAX_EXTRACTED_BYTES: u64 = 512 * 1024 * 1024;

/// Request written by the main app to the updater's stdin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateRequest {
    pub downloaded: PathBuf,
    pub app_dir: PathBuf,
    pub app_exe: PathBuf,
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

/// Copies every file from `extracted` into `app_dir`, skipping user data.
pub fn apply_update_files(extracted: &Path, app_dir: &Path) -> io::Result<()> {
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

fn looks_like_zip(path: &Path) -> bool {
    let mut magic = [0u8; 4];
    File::open(path)
        .and_then(|mut f| f.read_exact(&mut magic))
        .is_ok()
        && magic == *b"PK\x03\x04"
}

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
            crate::log::warn("update", "skipping symlink archive entry");
            continue;
        }
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            crate::log::warn(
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

/// Parent process ID and full executable path of this process.
#[cfg(windows)]
fn parent_process() -> Option<(u32, PathBuf)> {
    unsafe {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        };
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        };
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot.is_null() || snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let self_pid = std::process::id();
        let mut parent_pid = 0u32;
        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                if entry.th32ProcessID == self_pid {
                    parent_pid = entry.th32ParentProcessID;
                    break;
                }
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
        if parent_pid == 0 {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, parent_pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 || len == 0 {
            return None;
        }
        Some((
            parent_pid,
            PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])),
        ))
    }
}

#[cfg(not(windows))]
fn parent_process() -> Option<(u32, PathBuf)> {
    None
}

fn same_existing_path(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy()),
        _ => false,
    }
}

/// Reads the request from stdin. Returns `None` when nothing arrives in time.
fn read_request() -> Option<UpdateRequest> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = std::io::stdin().read_to_string(&mut text);
        let _ = tx.send(text);
    });
    let text = rx.recv_timeout(Duration::from_secs(3)).ok()?;
    let request: UpdateRequest = serde_json::from_str(text.trim()).ok()?;
    let app_dir = fs::canonicalize(&request.app_dir).ok()?;
    let downloaded = fs::canonicalize(&request.downloaded).ok()?;
    let app_exe = fs::canonicalize(&request.app_exe).ok()?;
    if downloaded.parent() != Some(app_dir.as_path())
        || app_exe.parent() != Some(app_dir.as_path())
        || !app_exe
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("konserva.exe"))
    {
        return None;
    }
    Some(UpdateRequest {
        downloaded: request.downloaded,
        app_dir: request.app_dir,
        app_exe: request.app_exe,
    })
}

/// Entry point of `konserva-updater.exe`. Exits silently unless the main app
/// started this process and sent a valid request.
pub fn main_entry() {
    let Some(request) = read_request() else {
        std::process::exit(0);
    };
    let Some((parent_pid, parent_exe)) = parent_process() else {
        std::process::exit(0);
    };
    if !same_existing_path(&parent_exe, &request.app_exe) {
        std::process::exit(0);
    }

    let logs = request.app_dir.join("logs");
    let _ = fs::create_dir_all(&logs);
    crate::log::init(&logs.join("konserva.log"));
    crate::log::info(
        "update",
        format!("update helper waiting for pid {parent_pid}"),
    );
    wait_for_process(parent_pid);

    crate::log::info(
        "update",
        format!("applying update from {}", request.downloaded.display()),
    );
    let result = apply_download(&request);
    if let Err(e) = result {
        // Keep the downloaded file for recovery and do not relaunch a half-updated app.
        crate::log::error("update", format!("failed to apply update: {e}"));
        std::process::exit(1);
    }
    let _ = fs::remove_file(&request.downloaded);
    if let Err(e) = Command::new(&request.app_exe)
        .current_dir(&request.app_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        crate::log::error("update", format!("failed to restart app: {e}"));
    }
    std::process::exit(0);
}

fn apply_download(request: &UpdateRequest) -> Result<(), String> {
    if looks_like_zip(&request.downloaded) {
        let staging = request.app_dir.join(STAGING_DIR_NAME);
        let _ = fs::remove_dir_all(&staging);
        let result = extract_zip(&request.downloaded, &staging).and_then(|_| {
            apply_update_files(&staging, &request.app_dir)
                .map_err(|e| format!("failed to apply update files: {e}"))
        });
        let _ = fs::remove_dir_all(&staging);
        result
    } else {
        // Bare executable update: replace the main binary in one step.
        let staging = request.app_dir.join(STAGING_DIR_NAME);
        let _ = fs::remove_dir_all(&staging);
        let result = (|| -> Result<(), String> {
            fs::create_dir_all(&staging)
                .map_err(|e| format!("cannot create update folder: {e}"))?;
            let exe_name = request
                .app_exe
                .file_name()
                .unwrap_or_else(|| std::ffi::OsStr::new("konserva.exe"));
            fs::copy(&request.downloaded, staging.join(exe_name))
                .map_err(|e| format!("cannot stage executable: {e}"))?;
            apply_update_files(&staging, &request.app_dir)
                .map_err(|e| format!("failed to replace executable: {e}"))
        })();
        let _ = fs::remove_dir_all(&staging);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "konserva-updater-{tag}-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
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
        let base = temp_dir("apply");
        let extracted = base.join("extracted");
        let app_dir = base.join("app");
        fs::create_dir_all(extracted.join("mods")).unwrap();
        fs::create_dir_all(extracted.join("servers")).unwrap();
        fs::create_dir_all(&app_dir).unwrap();
        fs::write(extracted.join("konserva.exe"), b"new").unwrap();
        fs::write(extracted.join("konserva-updater.exe"), b"upd").unwrap();
        fs::write(extracted.join("mods/lib.jar"), b"lib").unwrap();
        fs::write(extracted.join("servers/evil.json"), b"evil").unwrap();
        fs::write(extracted.join("konserva.json"), b"evil").unwrap();
        fs::write(app_dir.join("konserva.json"), b"keep").unwrap();
        apply_update_files(&extracted, &app_dir).unwrap();
        assert_eq!(fs::read(app_dir.join("konserva.exe")).unwrap(), b"new");
        assert_eq!(
            fs::read(app_dir.join("konserva-updater.exe")).unwrap(),
            b"upd"
        );
        assert_eq!(fs::read(app_dir.join("mods/lib.jar")).unwrap(), b"lib");
        assert_eq!(fs::read(app_dir.join("konserva.json")).unwrap(), b"keep");
        assert!(!app_dir.join("servers/evil.json").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn bare_executable_update_replaces_main_binary() {
        let base = temp_dir("bare");
        let app_dir = base.join("app");
        fs::create_dir_all(&app_dir).unwrap();
        fs::write(app_dir.join("konserva.exe"), b"old").unwrap();
        fs::write(app_dir.join("konserva.json"), b"keep").unwrap();
        let downloaded = app_dir.join(DOWNLOAD_FILE_NAME);
        fs::write(&downloaded, b"MZnew-exe").unwrap();
        let request = UpdateRequest {
            downloaded,
            app_dir: app_dir.clone(),
            app_exe: app_dir.join("konserva.exe"),
        };
        apply_download(&request).unwrap();
        assert_eq!(
            fs::read(app_dir.join("konserva.exe")).unwrap(),
            b"MZnew-exe"
        );
        assert_eq!(fs::read(app_dir.join("konserva.json")).unwrap(), b"keep");
        assert!(!app_dir.join(STAGING_DIR_NAME).exists());
        let _ = fs::remove_dir_all(&base);
    }
}
