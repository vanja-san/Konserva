//! Self-update helper built into the main executable.
//!
//! The running app copies itself to the system temp folder and starts that
//! copy with `KONSERVA_UPDATE_HELPER=1` and a JSON request on stdin. The copy
//! waits for the main process to exit, replaces `konserva.exe`, removes the
//! downloaded file and restarts the app.
//!
//! There are no command-line switches. A direct launch has no environment
//! flag and starts the normal GUI. A forged flag still fails the parent
//! process check, because the parent must be `konserva.exe` from the app
//! folder.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Temporary file in the application folder that holds the downloaded update.
pub const DOWNLOAD_FILE_NAME: &str = "konserva.update";
/// Environment flag that tells the temporary copy to run in helper mode.
pub const HELPER_ENV: &str = "KONSERVA_UPDATE_HELPER";
/// Byte written to stdout once the helper accepts the update request.
pub const HELPER_ACK: u8 = b'1';

/// Request written by the main app to the helper's stdin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateRequest {
    pub downloaded: PathBuf,
    pub app_dir: PathBuf,
    pub app_exe: PathBuf,
}

/// Returns `true` when this process was started as the update helper and
/// should exit instead of opening the GUI.
pub fn run_if_requested() -> bool {
    if std::env::var(HELPER_ENV).as_deref() != Ok("1") {
        return false;
    }
    run_helper();
    true
}

fn run_helper() {
    let Some(request) = read_request() else {
        return;
    };
    let Some((parent_pid, parent_exe)) = parent_process() else {
        return;
    };
    if !same_existing_path(&parent_exe, &request.app_exe) {
        return;
    }

    let mut stdout = std::io::stdout();
    if stdout
        .write_all(&[HELPER_ACK])
        .and_then(|_| stdout.flush())
        .is_err()
    {
        return;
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
    if let Err(e) = replace_executable(&request) {
        // Keep the downloaded file for recovery and do not relaunch a half-updated app.
        crate::log::error("update", format!("failed to apply update: {e}"));
        return;
    }
    let _ = fs::remove_file(&request.downloaded);
    if let Err(e) = Command::new(&request.app_exe)
        .current_dir(&request.app_dir)
        .env_remove(HELPER_ENV)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        crate::log::error("update", format!("failed to restart app: {e}"));
    }
}

const REPLACE_ATTEMPTS: u32 = 8;

fn replace_executable(request: &UpdateRequest) -> Result<(), String> {
    if !request.downloaded.is_file() {
        return Err(format!(
            "update file {} is missing",
            request.downloaded.display()
        ));
    }
    let mut last_err = None;
    for attempt in 0..REPLACE_ATTEMPTS {
        match fs::rename(&request.downloaded, &request.app_exe) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                if attempt + 1 < REPLACE_ATTEMPTS {
                    let delay = 100 * (attempt + 1).min(5) as u64;
                    std::thread::sleep(Duration::from_millis(delay));
                }
            }
        }
    }
    let rename_err = last_err
        .map(|e| e.to_string())
        .unwrap_or_else(|| "rename failed".to_string());

    if !request.app_exe.is_file() {
        return Err(format!(
            "cannot replace {}: {rename_err}",
            request.app_exe.display()
        ));
    }

    let mut backup = request.app_exe.as_os_str().to_os_string();
    backup.push(".konserva-old");
    let backup = PathBuf::from(backup);
    let _ = fs::remove_file(&backup);
    fs::rename(&request.app_exe, &backup)
        .map_err(|e| format!("cannot move {} aside: {e}", request.app_exe.display()))?;

    let installed = fs::rename(&request.downloaded, &request.app_exe)
        .or_else(|_| fs::copy(&request.downloaded, &request.app_exe).map(|_| ()));
    match installed {
        Ok(()) => {
            let _ = fs::remove_file(&backup);
            Ok(())
        }
        Err(e) => {
            let _ = fs::remove_file(&request.app_exe);
            match fs::rename(&backup, &request.app_exe) {
                Ok(()) => Err(format!("cannot install update: {e}")),
                Err(restore_err) => Err(format!(
                    "cannot install update: {e}; restoring the previous executable failed: {restore_err} (backup at {})",
                    backup.display()
                )),
            }
        }
    }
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
    validate_request(request)
}

fn file_name_eq(path: &Path, name: &str) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case(name))
}

fn validate_request(request: UpdateRequest) -> Option<UpdateRequest> {
    let app_dir = fs::canonicalize(&request.app_dir).ok()?;
    let downloaded = fs::canonicalize(&request.downloaded).ok()?;
    let app_exe = fs::canonicalize(&request.app_exe).ok()?;
    if !downloaded.is_file() || !app_exe.is_file() {
        return None;
    }
    if downloaded.parent() != Some(app_dir.as_path())
        || app_exe.parent() != Some(app_dir.as_path())
        || !file_name_eq(&downloaded, DOWNLOAD_FILE_NAME)
        || !file_name_eq(&app_exe, "konserva.exe")
    {
        return None;
    }
    let mut magic = [0u8; 2];
    fs::File::open(&downloaded)
        .and_then(|mut file| file.read_exact(&mut magic))
        .ok()?;
    if &magic != b"MZ" {
        return None;
    }
    Some(UpdateRequest {
        downloaded,
        app_dir,
        app_exe,
    })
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
        replace_executable(&request).unwrap();
        assert_eq!(
            fs::read(app_dir.join("konserva.exe")).unwrap(),
            b"MZnew-exe"
        );
        assert_eq!(fs::read(app_dir.join("konserva.json")).unwrap(), b"keep");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn request_validation_checks_names_location_and_exe_magic() {
        let base = temp_dir("validate");
        let app_dir = base.join("app");
        fs::create_dir_all(&app_dir).unwrap();
        fs::write(app_dir.join("konserva.exe"), b"MZold").unwrap();
        let downloaded = app_dir.join(DOWNLOAD_FILE_NAME);
        fs::write(&downloaded, b"MZnew-exe").unwrap();

        let valid = validate_request(UpdateRequest {
            downloaded: downloaded.clone(),
            app_dir: app_dir.clone(),
            app_exe: app_dir.join("konserva.exe"),
        });
        assert!(valid.is_some());

        fs::write(app_dir.join("other.update"), b"MZnew-exe").unwrap();
        let wrong_name = validate_request(UpdateRequest {
            downloaded: app_dir.join("other.update"),
            app_dir: app_dir.clone(),
            app_exe: app_dir.join("konserva.exe"),
        });
        assert!(wrong_name.is_none());

        fs::write(&downloaded, b"not-an-exe").unwrap();
        let wrong_magic = validate_request(UpdateRequest {
            downloaded: downloaded.clone(),
            app_dir: app_dir.clone(),
            app_exe: app_dir.join("konserva.exe"),
        });
        assert!(wrong_magic.is_none());

        fs::write(&downloaded, b"MZnew-exe").unwrap();
        let outside = base.join("outside.update");
        fs::write(&outside, b"MZnew-exe").unwrap();
        let escaped = validate_request(UpdateRequest {
            downloaded: outside,
            app_dir: app_dir.clone(),
            app_exe: app_dir.join("konserva.exe"),
        });
        assert!(escaped.is_none());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn missing_update_keeps_existing_executable() {
        let base = temp_dir("missing");
        let app_dir = base.join("app");
        fs::create_dir_all(&app_dir).unwrap();
        fs::write(app_dir.join("konserva.exe"), b"old").unwrap();
        let request = UpdateRequest {
            downloaded: app_dir.join(DOWNLOAD_FILE_NAME),
            app_dir: app_dir.clone(),
            app_exe: app_dir.join("konserva.exe"),
        };
        assert!(replace_executable(&request).is_err());
        assert_eq!(fs::read(app_dir.join("konserva.exe")).unwrap(), b"old");
        let _ = fs::remove_dir_all(&base);
    }
}
