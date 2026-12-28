use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::log;
use crate::model::{AppConfig, Server};
use crate::paths::Paths;

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn create_temp_file(path: &Path) -> io::Result<(PathBuf, fs::File)> {
    for _ in 0..16 {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let suffix = format!(".tmp.{}.{seq}", std::process::id());
        let tmp = with_suffix(path, &suffix);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
        {
            Ok(file) => return Ok((tmp, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not create a unique temporary file",
    ))
}

/// Writes `text` atomically: unique temp -> flush to disk -> rename over `<file>`.
/// Rename is retried briefly: on Windows an antivirus scan can lock the target.
pub fn write_text_atomic(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let (tmp, mut file) = create_temp_file(path)?;
    let write_result = {
        use std::io::Write;
        file.write_all(text.as_bytes())
            .and_then(|_| file.sync_all())
    };
    drop(file);
    if let Err(e) = write_result {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    let mut last_err = None;
    for attempt in 0..5 {
        match fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                if attempt < 4 {
                    std::thread::sleep(std::time::Duration::from_millis(25 * (attempt + 1)));
                }
            }
        }
    }
    let _ = fs::remove_file(&tmp);
    Err(last_err.unwrap_or_else(|| io::Error::other("rename failed")))
}

/// Writes JSON atomically: copy current to `<file>.bak`, then rename a temp over `<file>`.
pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let bak = with_suffix(path, ".bak");
    if path.exists()
        && let Ok(current) = fs::read_to_string(path)
    {
        let _ = write_text_atomic(&bak, &current);
    }
    write_text_atomic(path, &text)
}

fn with_suffix(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    std::path::PathBuf::from(name)
}

/// Reads JSON; if the file is missing or broken, tries the `.bak` copy.
pub fn read_json_with_backup<T: DeserializeOwned + Default>(path: &Path, module: &str) -> T {
    let primary = fs::read_to_string(path);
    match primary {
        Ok(text) => match serde_json::from_str::<T>(&text) {
            Ok(value) => return value,
            Err(e) => log::warn(module, format!("failed to parse {}: {e}", path.display())),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => return T::default(),
        Err(e) => log::warn(module, format!("failed to read {}: {e}", path.display())),
    }

    let bak = with_suffix(path, ".bak");
    match fs::read_to_string(&bak) {
        Ok(text) => match serde_json::from_str::<T>(&text) {
            Ok(value) => {
                if let Err(e) = write_text_atomic(path, &text) {
                    log::warn(
                        module,
                        format!(
                            "recovered {} from backup but could not repair it: {e}",
                            path.display()
                        ),
                    );
                } else {
                    log::info(module, format!("restored {} from backup", path.display()));
                }
                return value;
            }
            Err(e) => log::warn(
                module,
                format!("failed to parse backup {}: {e}", bak.display()),
            ),
        },
        Err(e) => log::warn(
            module,
            format!("failed to read backup {}: {e}", bak.display()),
        ),
    }
    T::default()
}

pub fn load_config() -> AppConfig {
    read_json_with_backup(&Paths::get().config_file(), "store")
}

pub fn save_config(config: &AppConfig) -> io::Result<()> {
    write_json_atomic(&Paths::get().config_file(), config)
}

pub fn load_servers() -> Vec<Server> {
    read_json_with_backup(&Paths::get().servers_file(), "store")
}

pub fn save_servers(servers: &[Server]) -> io::Result<()> {
    write_json_atomic(&Paths::get().servers_file(), &servers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ModLoaderType;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "konserva-test-{tag}-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn assert_no_temp_files(dir: &Path) {
        let leftovers: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| name.contains(".tmp."))
            .collect();
        assert!(
            leftovers.is_empty(),
            "temporary files left behind: {leftovers:?}"
        );
    }

    #[test]
    fn atomic_write_creates_backup_and_roundtrips() {
        let dir = temp_dir("store");
        let file = dir.join("servers.json");
        let first = vec![Server {
            id: "a".into(),
            name: "One".into(),
            ..Server::default()
        }];
        write_json_atomic(&file, &first).unwrap();
        assert!(file.exists());
        assert_no_temp_files(&dir);

        let second = vec![Server {
            id: "b".into(),
            name: "Two".into(),
            mod_loader: crate::model::ModLoader {
                loader_type: ModLoaderType::Paper,
                version: "1.21.1".into(),
                loader_version: None,
            },
            ..Server::default()
        }];
        write_json_atomic(&file, &second).unwrap();
        assert!(with_suffix(&file, ".bak").exists());
        assert_no_temp_files(&dir);

        let loaded: Vec<Server> = read_json_with_backup(&file, "test");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "Two");
        assert_eq!(loaded[0].loader_type(), ModLoaderType::Paper);

        // Corrupt the primary file: the backup (holding `first`) must be restored
        // and copied back so the next save cannot rotate the corrupt copy over it.
        fs::write(&file, "{ not json").unwrap();
        let recovered: Vec<Server> = read_json_with_backup(&file, "test");
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0].name, "One");
        let repaired = fs::read_to_string(&file).unwrap();
        assert!(serde_json::from_str::<Vec<Server>>(&repaired).is_ok());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_returns_default() {
        let dir = temp_dir("missing");
        let file = dir.join("nope.json");
        let cfg: AppConfig = read_json_with_backup(&file, "test");
        assert_eq!(cfg.default_ram_max, 4096);
        let _ = fs::remove_dir_all(&dir);
    }
}
