use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::time::{Duration, Instant};

use crate::model::{AppConfig, JavaInstallation};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Extracts the major version from strings like `21.0.2` or `1.8.0_392`.
pub fn parse_java_major(version: &str) -> Option<u32> {
    let version = version.trim().trim_matches('"');
    let mut parts = version.split(|c: char| !c.is_ascii_digit());
    let first: u32 = parts.find(|s| !s.is_empty())?.parse().ok()?;
    if first == 1 {
        let second = parts.find(|s| !s.is_empty())?;
        second.parse().ok()
    } else {
        Some(first)
    }
}

/// Finds `version "..."` in `java -version` output and returns (version, major).
pub fn parse_java_version_output(output: &str) -> Option<(String, u32)> {
    let idx = output.find("version \"")?;
    let rest = &output[idx + "version \"".len()..];
    let end = rest.find('"')?;
    let version = rest[..end].to_string();
    let major = parse_java_major(&version)?;
    Some((version, major))
}

fn parse_mc_numeric(mc: &str) -> Option<(u32, u32, u32)> {
    let mut parts = mc.split('.');
    let a: u32 = parts.next()?.parse().ok()?;
    let b: u32 = parts.next().unwrap_or("0").parse().ok()?;
    let c: u32 = parts.next().unwrap_or("0").parse().ok()?;
    Some((a, b, c))
}

/// Required Java major version for a Minecraft version.
pub fn required_java_major(mc: &str) -> u32 {
    let Some((a, b, c)) = parse_mc_numeric(mc) else {
        return 21;
    };
    if a >= 26 {
        return 25;
    }
    if a == 1 && b >= 21 {
        return 21;
    }
    if a == 1 && b == 20 && c >= 5 {
        return 21;
    }
    if a == 1 && (18..=20).contains(&b) {
        return 17;
    }
    if a == 1 && b == 17 {
        return 16;
    }
    8
}

/// Runs `java -version` with a 10s timeout and no console window.
pub fn detect_java_version(java: &Path) -> Option<(String, u32)> {
    let mut child = Command::new(java)
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if started.elapsed() > Duration::from_secs(10) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => {
                let _ = child.kill();
                return None;
            }
        }
    }
    let output = child.wait_with_output().ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    parse_java_version_output(&text)
}

/// Prefers `javaw.exe` next to `java.exe` for launching (no console window).
pub fn resolve_preferred_java(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if name == "javaw.exe" {
        return path.to_path_buf();
    }
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    if name.is_empty() || name == "java.exe" {
        let javaw = dir.join("javaw.exe");
        if javaw.is_file() {
            return javaw;
        }
    }
    path.to_path_buf()
}

/// `javaw.exe` prints nothing on `-version`, so use the sibling `java.exe`.
pub fn version_check_executable(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if name == "javaw.exe" {
        let java = path.with_file_name("java.exe");
        if java.is_file() {
            return java;
        }
    }
    path.to_path_buf()
}

/// Picks the java executable inside a `bin` folder: javaw.exe first, then java.exe.
fn java_exe_in_bin(bin: &Path) -> Option<PathBuf> {
    for name in ["javaw.exe", "java.exe"] {
        let candidate = bin.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn java_name_for(path: &Path, major: u32) -> String {
    let text = path.to_string_lossy().to_ascii_lowercase();
    if text.contains("microsoft") {
        "Microsoft Java".to_string()
    } else if text.contains("adoptium") || text.contains("eclipse") || text.contains("temurin") {
        "Eclipse Adoptium".to_string()
    } else if text.contains("oracle") || text.contains("javasoft") {
        "Oracle Java".to_string()
    } else if text.contains("amazon") || text.contains("corretto") {
        "Amazon Corretto".to_string()
    } else if text.contains("jetbrains") {
        "JetBrains Runtime".to_string()
    } else if text.contains("zulu") {
        "Azul Zulu".to_string()
    } else if text.contains("bellsoft") || text.contains("liberica") {
        "BellSoft Liberica".to_string()
    } else {
        format!("Java {major}")
    }
}

fn new_java_id(path: &Path) -> String {
    let nanos = chrono::Local::now().timestamp_nanos_opt().unwrap_or(0) as u32;
    let hash = path
        .to_string_lossy()
        .to_ascii_lowercase()
        .bytes()
        .fold(2166136261u32, |acc, b| (acc ^ b as u32).wrapping_mul(16777619));
    format!("{:08x}", nanos ^ hash)
}

/// Picks the Java executable used for running installers.
pub fn default_java_executable(config: &AppConfig) -> PathBuf {
    if let Some(id) = &config.default_java_id {
        if let Some(inst) = config.java_installations.iter().find(|j| &j.id == id) {
            let p = PathBuf::from(&inst.path);
            if p.exists() {
                return p;
            }
        }
    }
    if !config.default_java_path.trim().is_empty() {
        PathBuf::from(config.default_java_path.trim())
    } else {
        PathBuf::from("java")
    }
}

pub fn validate_java_for_server(
    java: &Path,
    required_major: u32,
) -> Result<(String, u32), String> {
    let (version, major) =
        detect_java_version(&version_check_executable(java)).ok_or_else(|| "err_java_not_found".to_string())?;
    if major < required_major {
        return Err(format!(
            "Java {required_major}+ is required, but Java {major} ({version}) was found"
        ));
    }
    Ok((version, major))
}

/// Builds a `JavaInstallation` record from a path, if `java -version` succeeds.
pub fn inspect_java(path: &Path, name: Option<String>) -> Option<JavaInstallation> {
    let mut input = path.to_path_buf();
    if !input.is_file() {
        let with_ext = PathBuf::from(format!("{}.exe", input.display()));
        if with_ext.is_file() {
            input = with_ext;
        } else {
            return None;
        }
    }
    let preferred = resolve_preferred_java(&input);
    let check = version_check_executable(&preferred);
    let (version, major) = detect_java_version(&check)?;
    Some(JavaInstallation {
        id: new_java_id(&preferred),
        name: name.unwrap_or_else(|| java_name_for(&preferred, major)),
        path: preferred.to_string_lossy().to_string(),
        version,
        major_version: major,
        is_default: false,
        added_date: chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string(),
    })
}

// ---------- Scanning ----------

#[cfg(windows)]
unsafe fn registry_query_string(
    hkey: windows_sys::Win32::System::Registry::HKEY,
    name: &str,
) -> Option<String> {
    use windows_sys::Win32::System::Registry::{REG_SZ, RegQueryValueExW};
    unsafe {
        let wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut kind = 0u32;
        let mut size = 0u32;
        let status = RegQueryValueExW(
            hkey,
            wide_name.as_ptr(),
            std::ptr::null(),
            &mut kind,
            std::ptr::null_mut(),
            &mut size,
        );
        if status != 0 || size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let status = RegQueryValueExW(
            hkey,
            wide_name.as_ptr(),
            std::ptr::null(),
            &mut kind,
            buf.as_mut_ptr(),
            &mut size,
        );
        if status != 0 || kind != REG_SZ {
            return None;
        }
        let units: Vec<u16> = buf
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let len = units.iter().position(|&c| c == 0).unwrap_or(units.len());
        Some(String::from_utf16_lossy(&units[..len]))
    }
}

#[cfg(windows)]
unsafe fn collect_java_homes(
    key: windows_sys::Win32::System::Registry::HKEY,
    depth: u32,
    out: &mut Vec<PathBuf>,
) {
    use windows_sys::Win32::System::Registry::{KEY_READ, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW};
    unsafe {
        if let Some(home) = registry_query_string(key, "JavaHome") {
            if let Some(exe) = java_exe_in_bin(&PathBuf::from(home).join("bin")) {
                out.push(exe);
            }
        }
        if depth >= 6 {
            return;
        }
        let mut index = 0u32;
        loop {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            let status = RegEnumKeyExW(
                key,
                index,
                name.as_mut_ptr(),
                &mut len,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            if status != 0 {
                break;
            }
            index += 1;
            let sub_name: Vec<u16> = name[..len as usize]
                .iter()
                .copied()
                .chain(std::iter::once(0))
                .collect();
            let mut sub = std::ptr::null_mut();
            if RegOpenKeyExW(key, sub_name.as_ptr(), 0, KEY_READ, &mut sub) == 0 {
                collect_java_homes(sub, depth + 1, out);
                RegCloseKey(sub);
            }
        }
    }
}

#[cfg(windows)]
fn registry_java_paths() -> Vec<PathBuf> {
    use windows_sys::Win32::System::Registry::HKEY;
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
        RegCloseKey, RegOpenKeyExW,
    };
    let roots: [(HKEY, &str); 6] = [
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\JavaSoft"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\IBM\\Java"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\Azul Zulu"),
        (HKEY_CURRENT_USER, "SOFTWARE\\JavaSoft"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\JDK"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\Amazon Corretto"),
    ];
    let views = [KEY_WOW64_64KEY, KEY_WOW64_32KEY];
    let mut out = Vec::new();
    for view in views {
        for (hive, subkey) in roots {
            let wide: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
            let mut key = std::ptr::null_mut();
            let opened = unsafe {
                RegOpenKeyExW(hive, wide.as_ptr(), 0, KEY_READ | view, &mut key)
            };
            if opened != 0 {
                continue;
            }
            unsafe {
                collect_java_homes(key, 0, &mut out);
                RegCloseKey(key);
            }
        }
    }
    out
}

/// All viable Java executables found through PATH, JAVA_HOME and the registry.
pub fn scan_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            if dir.as_os_str().is_empty() {
                continue;
            }
            if let Some(exe) = java_exe_in_bin(&dir) {
                candidates.push(exe);
            }
        }
    }
    if let Ok(home) = std::env::var("JAVA_HOME") {
        if !home.trim().is_empty() {
            if let Some(exe) = java_exe_in_bin(&PathBuf::from(home.trim()).join("bin")) {
                candidates.push(exe);
            }
        }
    }
    #[cfg(windows)]
    candidates.extend(registry_java_paths());
    candidates
}

/// Runs `java -version` on every candidate; invalid entries are skipped.
pub fn scan_installed_java() -> Vec<JavaInstallation> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for candidate in scan_candidates() {
        let key = candidate.to_string_lossy().to_ascii_lowercase();
        if !seen.insert(key) {
            continue;
        }
        if let Some(inst) = inspect_java(&candidate, None) {
            out.push(inst);
        }
    }
    out.sort_by(|a, b| {
        b.major_version
            .cmp(&a.major_version)
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanOutcome {
    pub found: usize,
    pub added: usize,
}

/// Merges scan results into the config: drops missing entries, adds new ones,
/// keeps the default selection consistent.
pub fn scan_and_merge(config: &mut AppConfig) -> ScanOutcome {
    let found = scan_installed_java();
    config
        .java_installations
        .retain(|j| Path::new(&j.path).is_file());

    let mut added = 0;
    for java in &found {
        if config
            .java_installations
            .iter()
            .any(|j| j.path.eq_ignore_ascii_case(&java.path))
        {
            continue;
        }
        let mut fresh = java.clone();
        if let Some(existing) = config
            .java_installations
            .iter()
            .find(|j| j.id == fresh.id)
        {
            // Extremely unlikely id collision: regenerate against the new path.
            let _ = existing;
            fresh.id = new_java_id(Path::new(&format!("{}{}", fresh.path, added)));
        }
        config.java_installations.push(fresh);
        added += 1;
    }

    // Ensure DefaultJavaId points at an existing entry.
    let valid_default = config
        .default_java_id
        .as_ref()
        .map(|id| config.java_installations.iter().any(|j| &j.id == id))
        .unwrap_or(false);
    if !valid_default {
        config.default_java_id = config.java_installations.first().map(|j| j.id.clone());
    }
    for java in &mut config.java_installations {
        java.is_default = Some(&java.id) == config.default_java_id.as_ref();
    }

    ScanOutcome {
        found: found.len(),
        added,
    }
}

/// Adds one Java executable chosen by the user.
pub fn add_java(config: &mut AppConfig, path: &Path) -> Result<JavaInstallation, &'static str> {
    let Some(java) = inspect_java(path, None) else {
        return Err("err_java_invalid");
    };
    if config
        .java_installations
        .iter()
        .any(|j| j.path.eq_ignore_ascii_case(&java.path))
    {
        return Err("err_java_already_added");
    }
    let mut java = java;
    let is_first = config.java_installations.is_empty();
    if is_first {
        java.is_default = true;
        config.default_java_id = Some(java.id.clone());
    }
    config.java_installations.push(java.clone());
    Ok(java)
}

pub fn remove_java(config: &mut AppConfig, id: &str) -> bool {
    let before = config.java_installations.len();
    config.java_installations.retain(|j| j.id != id);
    if config.java_installations.len() == before {
        return false;
    }
    if config.default_java_id.as_deref() == Some(id) {
        config.default_java_id = config.java_installations.first().map(|j| j.id.clone());
    }
    for java in &mut config.java_installations {
        java.is_default = Some(&java.id) == config.default_java_id.as_ref();
    }
    true
}

pub fn set_default_java(config: &mut AppConfig, id: &str) -> bool {
    if !config.java_installations.iter().any(|j| j.id == id) {
        return false;
    }
    config.default_java_id = Some(id.to_string());
    for java in &mut config.java_installations {
        java.is_default = java.id == id;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_major_parsing() {
        assert_eq!(parse_java_major("21.0.2"), Some(21));
        assert_eq!(parse_java_major("1.8.0_392"), Some(8));
        assert_eq!(parse_java_major("17"), Some(17));
        assert_eq!(parse_java_major("1.7.0_80"), Some(7));
    }

    #[test]
    fn version_output_parsing() {
        let out = "openjdk version \"21.0.2\" 2024-01-16\nOpenJDK Runtime Environment";
        assert_eq!(
            parse_java_version_output(out),
            Some(("21.0.2".to_string(), 21))
        );
        let out8 = "java version \"1.8.0_392\"\nJava(TM) SE Runtime Environment";
        assert_eq!(
            parse_java_version_output(out8),
            Some(("1.8.0_392".to_string(), 8))
        );
        assert_eq!(parse_java_version_output("garbage"), None);
    }

    #[test]
    fn required_java_rules() {
        assert_eq!(required_java_major("1.16.5"), 8);
        assert_eq!(required_java_major("1.17"), 16);
        assert_eq!(required_java_major("1.17.1"), 16);
        assert_eq!(required_java_major("1.18"), 17);
        assert_eq!(required_java_major("1.20.4"), 17);
        assert_eq!(required_java_major("1.20.5"), 21);
        assert_eq!(required_java_major("1.20.6"), 21);
        assert_eq!(required_java_major("1.21"), 21);
        assert_eq!(required_java_major("1.21.1"), 21);
        assert_eq!(required_java_major("26.1"), 25);
    }

    #[test]
    fn java_names_follow_vendor() {
        assert_eq!(java_name_for(Path::new("C:/Program Files/Eclipse Adoptium/jdk-21/bin/javaw.exe"), 21), "Eclipse Adoptium");
        assert_eq!(java_name_for(Path::new("C:/x/Microsoft/jdk/bin/java.exe"), 21), "Microsoft Java");
        assert_eq!(java_name_for(Path::new("C:/tools/jdk/bin/javaw.exe"), 17), "Java 17");
    }

    #[test]
    fn add_remove_and_default_java() {
        let mut config = AppConfig::default();
        let a = JavaInstallation {
            id: "a".into(),
            path: "Z:/missing-a/javaw.exe".into(),
            ..Default::default()
        };
        let b = JavaInstallation {
            id: "b".into(),
            path: "Z:/missing-b/javaw.exe".into(),
            ..Default::default()
        };
        config.java_installations = vec![a, b];
        assert!(set_default_java(&mut config, "b"));
        assert_eq!(config.default_java_id.as_deref(), Some("b"));
        assert!(config.java_installations[1].is_default);
        assert!(!config.java_installations[0].is_default);
        assert!(remove_java(&mut config, "b"));
        assert_eq!(config.default_java_id.as_deref(), Some("a"));
        assert!(config.java_installations[0].is_default);
        assert!(!remove_java(&mut config, "nope"));
        assert!(!set_default_java(&mut config, "nope"));
    }
}
