use std::collections::HashMap;

use crate::model::{JavaInstallation, ModLoaderType, Server, VersionEntry};
use crate::mods::ModUpdateInfo;
use crate::mods::service::{AppliedUpdate, ApplyError};
use crate::update::AvailableUpdate;

#[derive(Debug, Clone, Default)]
pub struct InstallOutcome {
    pub server_build: Option<String>,
    pub loader_version: Option<String>,
}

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
    InstallDone(Result<InstallOutcome, String>),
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
        error_lines: Vec<String>,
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
