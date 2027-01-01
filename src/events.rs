use std::collections::HashMap;
use std::path::PathBuf;

use crate::model::{JavaInstallation, ModLoaderType, Server, VersionEntry};
use crate::mods::ModUpdateInfo;
use crate::mods::service::{AppliedUpdate, ApplyError};
use crate::update::AvailableUpdate;

/// Messages sent from background tasks back to the UI thread.
#[derive(Debug)]
pub enum BgMsg {
    McVersions(Result<Vec<VersionEntry>, String>),
    LoaderVersions {
        loader: ModLoaderType,
        mc: String,
        result: Result<Vec<String>, String>,
    },
    InstallProgress {
        line: String,
        percent: Option<f32>,
    },
    InstallDone(Result<(), String>),
    ImportDone(Result<Server, String>),
    ProcReady {
        id: String,
        pid: u32,
    },
    ProcError {
        id: String,
        pid: u32,
        key: &'static str,
    },
    ProcPlayers {
        id: String,
        pid: u32,
        players: u32,
    },
    ProcExited {
        id: String,
        pid: u32,
        code: Option<i32>,
        error_lines: Vec<crate::process::LaunchIssue>,
    },
    AutoRestart {
        id: String,
    },
    /// Mod metadata (titles/versions from Modrinth) resolved for a server.
    ModsMetadata {
        server_id: String,
        metadata: HashMap<String, ModMetadataDto>,
        hashes: HashMap<String, String>,
    },
    /// Result of a mod update check.
    ModsChecked {
        server_id: String,
        result: Result<HashMap<String, ModUpdateInfo>, String>,
    },
    ModsUpdateProgress {
        server_id: String,
        current: usize,
        total: usize,
        name: String,
    },
    /// Outcome of applying one mod update (emitted for every item in a run).
    ModUpdateResult {
        server_id: String,
        old_file_name: String,
        old_file_path: String,
        update: ModUpdateInfo,
        result: Result<AppliedUpdate, ApplyError>,
    },
    ModsUpdateDone {
        server_id: String,
        success_count: usize,
        total: usize,
    },
    JavaScanDone(Result<Vec<JavaInstallation>, String>),
    JavaAdded(Result<JavaInstallation, String>),
    UpdateCheckDone(Result<Option<AvailableUpdate>, String>),
    UpdateProgress {
        percent: f32,
        message: String,
    },
    UpdateApplyDone(Result<(), String>),
    UpnpResult {
        server_id: String,
        kind: UpnpCheckKind,
        result: Result<String, String>,
    },
    UpnpTaskFailed(String),
    /// Result of a native folder dialog, sent from the picker thread.
    FolderPicked {
        kind: FolderPickKind,
        path: Option<PathBuf>,
    },
    /// Result of the native Java executable dialog, sent from the picker thread.
    JavaFilePicked(Option<PathBuf>),
    /// All managed servers have stopped or been killed; the app may exit.
    ShutdownDone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderPickKind {
    /// Import an existing server from the chosen folder.
    ImportServer,
    /// Destination root for a new server.
    CreateServer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpnpCheckKind {
    Available,
    Port,
}

#[derive(Debug, Clone, Default)]
pub struct ModMetadataDto {
    pub title: String,
    pub version: String,
}
