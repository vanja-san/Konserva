use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

// ---------- Enums ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    #[serde(rename = "System", alias = "system", alias = "SYSTEM")]
    System,
    #[serde(rename = "Dark", alias = "dark", alias = "DARK")]
    Dark,
    #[serde(rename = "Light", alias = "light", alias = "LIGHT")]
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    #[serde(rename = "System", alias = "system", alias = "SYSTEM")]
    System,
    #[serde(
        rename = "English",
        alias = "english",
        alias = "EN",
        alias = "en",
        alias = "En"
    )]
    English,
    #[serde(
        rename = "Russian",
        alias = "russian",
        alias = "RU",
        alias = "ru",
        alias = "Ru"
    )]
    Russian,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MinimizeToTrayMode {
    #[default]
    #[serde(rename = "None")]
    None,
    #[serde(rename = "OnClose")]
    OnClose,
    #[serde(rename = "OnMinimize")]
    OnMinimize,
    #[serde(rename = "Always")]
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DownloadSource {
    #[default]
    #[serde(rename = "VanillaApi", alias = "vanillaapi", alias = "VANILLAAPI")]
    VanillaApi,
    #[serde(rename = "BMCLAPI", alias = "bmclapi", alias = "Bmclapi")]
    Bmclapi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr, Default)]
#[repr(u8)]
pub enum ModLoaderType {
    #[default]
    Vanilla = 0,
    Forge = 1,
    NeoForge = 2,
    Fabric = 3,
    Quilt = 4,
    Paper = 5,
}

impl ModLoaderType {
    pub const ALL: [ModLoaderType; 6] = [
        Self::Vanilla,
        Self::Forge,
        Self::NeoForge,
        Self::Fabric,
        Self::Quilt,
        Self::Paper,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Forge => "Forge",
            Self::NeoForge => "NeoForge",
            Self::Fabric => "Fabric",
            Self::Quilt => "Quilt",
            Self::Paper => "Paper",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ServerStatus {
    #[default]
    Stopped,
    Starting,
    Running,
    Stopping,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr, Default)]
#[repr(u8)]
pub enum UpdateChannel {
    #[default]
    Release = 0,
    BetaOnly = 1,
    AlphaOnly = 2,
    All = 3,
}

impl UpdateChannel {
    pub const ALL: [UpdateChannel; 4] = [Self::Release, Self::BetaOnly, Self::AlphaOnly, Self::All];

    pub fn version_types(self) -> &'static [&'static str] {
        match self {
            Self::Release => &["release"],
            Self::BetaOnly => &["beta"],
            Self::AlphaOnly => &["alpha"],
            Self::All => &["release", "beta", "alpha"],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ServerLaunchType {
    #[default]
    Standard,
    Forge,
    NeoForge,
    Fabric,
    Quilt,
}

// ---------- Helpers ----------

pub fn default_java_args() -> Vec<String> {
    [
        "-XX:+UseG1GC",
        "-XX:MaxGCPauseMillis=200",
        "-XX:+ParallelRefProcEnabled",
        "-XX:+UnlockExperimentalVMOptions",
        "-XX:+DisableExplicitGC",
        "-XX:+AlwaysPreTouch",
        "-XX:G1NewSizePercent=30",
        "-XX:G1MaxNewSizePercent=40",
        "-XX:G1HeapRegionSize=8M",
        "-XX:G1ReservePercent=20",
        "-XX:G1HeapWastePercent=5",
        "-XX:G1MixedGCCountTarget=4",
        "-XX:InitiatingHeapOccupancyPercent=15",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

fn default_ram_min() -> u32 {
    1024
}

fn default_ram_max() -> u32 {
    4096
}

fn default_cpu_cores() -> u32 {
    std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(4)
}

fn default_port() -> u16 {
    25565
}

fn default_java_path() -> String {
    "java".to_string()
}

fn default_update_interval() -> u32 {
    24
}

fn default_auto_restart_delay() -> u32 {
    5
}

fn now_string() -> String {
    Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

// ---------- Config ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AppConfig {
    pub theme: ThemeMode,
    pub language: Language,
    pub java_installations: Vec<JavaInstallation>,
    pub default_java_id: Option<String>,
    pub default_java_path: String,
    pub default_ram_min: u32,
    pub default_ram_max: u32,
    pub check_updates: bool,
    pub update_check_interval_hours: u32,
    pub minimize_to_tray_mode: MinimizeToTrayMode,
    pub download_source: DownloadSource,
    pub console_auto_scroll: bool,
    pub console_word_wrap: bool,
    pub last_update_check: Option<String>,
    pub recent_servers: Vec<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            language: Language::System,
            java_installations: Vec::new(),
            default_java_id: None,
            default_java_path: default_java_path(),
            default_ram_min: default_ram_min(),
            default_ram_max: default_ram_max(),
            check_updates: false,
            update_check_interval_hours: default_update_interval(),
            minimize_to_tray_mode: MinimizeToTrayMode::None,
            download_source: DownloadSource::VanillaApi,
            console_auto_scroll: true,
            console_word_wrap: false,
            last_update_check: None,
            recent_servers: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct JavaInstallation {
    pub id: String,
    pub name: String,
    pub path: String,
    pub version: String,
    pub major_version: u32,
    pub is_default: bool,
    pub added_date: String,
}

impl Default for JavaInstallation {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            path: String::new(),
            version: String::new(),
            major_version: 0,
            is_default: false,
            added_date: now_string(),
        }
    }
}

// ---------- Servers ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct ModLoader {
    #[serde(rename = "Type")]
    pub loader_type: ModLoaderType,
    pub version: String,
    pub loader_version: Option<String>,
}

impl Default for ModLoader {
    fn default() -> Self {
        Self {
            loader_type: ModLoaderType::Vanilla,
            version: String::new(),
            loader_version: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct ServerSettings {
    pub ram_min: u32,
    pub ram_max: u32,
    pub cpu_cores: u32,
    pub java_id: Option<String>,
    pub java_auto_select: bool,
    pub java_args: Vec<String>,
    pub auto_restart: bool,
    pub auto_restart_delay: u32,
    pub enable_upnp: bool,
    pub enable_update_notification: bool,
    pub mod_backup_enabled: bool,
    pub update_channel: UpdateChannel,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            ram_min: default_ram_min(),
            ram_max: default_ram_max(),
            cpu_cores: default_cpu_cores(),
            java_id: None,
            java_auto_select: true,
            java_args: default_java_args(),
            auto_restart: false,
            auto_restart_delay: default_auto_restart_delay(),
            enable_upnp: false,
            enable_update_notification: true,
            mod_backup_enabled: true,
            update_channel: UpdateChannel::Release,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Server {
    pub id: String,
    pub name: String,
    pub path: String,
    pub mc_version: String,
    pub mod_loader: ModLoader,
    pub settings: ServerSettings,
    pub last_played: Option<String>,
    pub created_at: String,
    pub port: u16,
    pub auto_start: bool,
    pub server_build: Option<String>,
    pub error_dialog_shown: bool,
}

impl Default for Server {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            path: String::new(),
            mc_version: String::new(),
            mod_loader: ModLoader::default(),
            settings: ServerSettings::default(),
            last_played: None,
            created_at: now_string(),
            port: default_port(),
            auto_start: false,
            server_build: None,
            error_dialog_shown: false,
        }
    }
}

impl Server {
    pub fn new(name: &str, path: String, mc_version: &str, loader: ModLoader) -> Self {
        Self {
            id: new_server_id(&[]),
            name: name.to_string(),
            path,
            mc_version: mc_version.to_string(),
            mod_loader: loader,
            ..Self::default()
        }
    }

    pub fn loader_type(&self) -> ModLoaderType {
        self.mod_loader.loader_type
    }
}

/// Generates `yyyyMMdd-XXXX` where XXXX continues past the highest loaded id for today.
pub fn new_server_id(existing: &[Server]) -> String {
    let date = Local::now().format("%Y%m%d").to_string();
    let prefix = format!("{date}-");
    let max = existing
        .iter()
        .filter_map(|s| s.id.strip_prefix(&prefix))
        .filter_map(|tail| u32::from_str_radix(tail, 16).ok())
        .max()
        .unwrap_or(0);
    format!("{prefix}{:04X}", max.saturating_add(1))
}

// ---------- Java / API DTOs ----------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub release_time: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateAsset {
    #[serde(default)]
    pub url: String,
    #[serde(default, rename = "sizeBytes")]
    pub size_bytes: u64,
    #[serde(default)]
    pub sha256: String,
}

// ---------- Validation ----------

pub const MAX_NAME_LEN: usize = 50;
pub const MIN_RAM: u32 = 256;
pub const MAX_RAM: u32 = 65536;

/// Returns a user-facing error key when the server name is invalid.
pub fn validate_server_name(name: &str) -> Result<(), &'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("err_name_empty");
    }
    if trimmed.chars().count() > MAX_NAME_LEN {
        return Err("err_name_too_long");
    }
    if trimmed
        .chars()
        .any(|c| matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err("err_name_invalid_chars");
    }
    if trimmed == "." || trimmed == ".." {
        return Err("err_name_invalid_chars");
    }
    if trimmed.ends_with('.') {
        return Err("err_name_invalid_chars");
    }
    let stem = trimmed
        .split('.')
        .next()
        .unwrap_or(trimmed)
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'));
    if reserved {
        return Err("err_name_invalid_chars");
    }
    Ok(())
}

pub fn validate_ram(min: u32, max: u32) -> Result<(), &'static str> {
    if min < MIN_RAM || max > MAX_RAM || min > max {
        return Err("err_ram_range");
    }
    Ok(())
}

/// Minecraft versions end up in URLs and command lines, so keep them strict.
pub fn validate_mc_version(version: &str) -> bool {
    if version.is_empty() || version.len() > 64 {
        return false;
    }
    let mut chars = version.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// Loader versions appear in URLs and file names, so keep them as strict as MC versions.
pub fn validate_loader_version(version: &str) -> bool {
    let version = version.trim();
    if version.is_empty() || version.len() > 64 {
        return false;
    }
    let mut chars = version.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults_fill_missing_fields() {
        let cfg: AppConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(cfg.theme, ThemeMode::System);
        assert_eq!(cfg.language, Language::System);
        assert_eq!(cfg.default_ram_min, 1024);
        assert_eq!(cfg.default_ram_max, 4096);
        assert_eq!(cfg.default_java_path, "java");
        assert!(cfg.console_auto_scroll);
    }

    #[test]
    fn language_accepts_short_aliases() {
        let en: AppConfig = serde_json::from_str(r#"{"Language":"en"}"#).unwrap();
        let ru: AppConfig = serde_json::from_str(r#"{"Language":"ru"}"#).unwrap();
        assert_eq!(en.language, Language::English);
        assert_eq!(ru.language, Language::Russian);
        assert_eq!(
            serde_json::to_string(&Language::Russian).unwrap(),
            "\"Russian\""
        );
    }

    #[test]
    fn java_args_missing_vs_empty() {
        let missing: ServerSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(missing.java_args.len(), 13);
        let empty: ServerSettings = serde_json::from_str(r#"{"JavaArgs":[]}"#).unwrap();
        assert!(empty.java_args.is_empty());
    }

    #[test]
    fn server_roundtrip_pascal_case() {
        let json = r#"{
            "Id": "20261222-0001", "Name": "FancyWorld", "Path": "C:\\x",
            "McVersion": "1.21.1",
            "ModLoader": {"Type": 3, "Version": "1.21.1", "LoaderVersion": "0.16.0"},
            "Settings": {"RamMin": 1024, "RamMax": 4096, "UpdateChannel": 3},
            "Port": 25566, "ServerBuild": null, "Exists": true, "DisplayName": "ignored"
        }"#;
        let s: Server = serde_json::from_str(json).unwrap();
        assert_eq!(s.mod_loader.loader_type, ModLoaderType::Fabric);
        assert_eq!(s.settings.update_channel, UpdateChannel::All);
        assert_eq!(s.port, 25566);
        assert_eq!(s.loader_type(), ModLoaderType::Fabric);
        let out = serde_json::to_value(&s).unwrap();
        assert_eq!(out["ModLoader"]["Type"], 3);
        assert!(out.get("Exists").is_none());
    }

    #[test]
    fn server_id_increments_hex() {
        let mut list = Vec::new();
        let first = new_server_id(&list);
        list.push(Server {
            id: first.clone(),
            ..Server::default()
        });
        let second = new_server_id(&list);
        assert_ne!(first, second);
        assert_eq!(first.len(), 13);
        assert_eq!(first.as_bytes()[8], b'-');
    }

    #[test]
    fn validation_rules() {
        assert!(validate_server_name("My Server").is_ok());
        assert!(validate_server_name("").is_err());
        assert!(validate_server_name("bad/name").is_err());
        assert!(validate_server_name("..").is_err());
        assert!(validate_server_name("CON").is_err());
        assert!(validate_server_name("nul.txt").is_err());
        assert!(validate_server_name("COM1").is_err());
        assert!(validate_server_name("trailing.").is_err());
        assert!(validate_loader_version("47.2.0"));
        assert!(validate_loader_version("0.16.0-beta.1"));
        assert!(!validate_loader_version("../evil"));
        assert!(!validate_loader_version("1.0/../x"));
        assert!(validate_ram(1024, 4096).is_ok());
        assert!(validate_ram(4096, 1024).is_err());
        assert!(validate_ram(128, 1024).is_err());
        assert!(validate_mc_version("1.21.1"));
        assert!(!validate_mc_version("1.21; rm -rf"));
        assert!(!validate_mc_version("../x"));
    }
}
