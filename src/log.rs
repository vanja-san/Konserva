use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const MAX_LOG_SIZE: u64 = 2 * 1024 * 1024;

struct FileLog {
    path: PathBuf,
    file: Option<File>,
    size: u64,
    max_size: u64,
}

impl FileLog {
    fn open(path: PathBuf, max_size: u64) -> Self {
        let mut log = Self {
            path,
            file: None,
            size: 0,
            max_size,
        };
        log.reopen();
        log
    }

    fn reopen(&mut self) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .ok();
        self.size = self
            .file
            .as_ref()
            .and_then(|f| f.metadata().ok())
            .map(|m| m.len())
            .unwrap_or(0);
    }

    fn rotate_if_oversized(&mut self) {
        if self.size > self.max_size {
            self.rotate();
        }
    }

    fn rotate(&mut self) {
        // Drop the handle first: Windows cannot rename an open file.
        self.file = None;
        let old = self.path.with_extension("log.old");
        let _ = fs::remove_file(&old);
        if fs::rename(&self.path, &old).is_err() {
            let _ = fs::remove_file(&self.path);
        }
        self.reopen();
    }

    fn write_line(&mut self, line: &str) {
        if self.file.is_none() {
            self.reopen();
        }
        if self.size.saturating_add(line.len() as u64) > self.max_size {
            self.rotate();
        }
        if let Some(file) = self.file.as_mut()
            && file.write_all(line.as_bytes()).is_ok()
        {
            let _ = file.flush();
            self.size = self.size.saturating_add(line.len() as u64);
        }
    }
}

static LOGGER: OnceLock<Mutex<FileLog>> = OnceLock::new();

pub fn init(path: &Path) {
    let mut log = FileLog::open(path.to_path_buf(), MAX_LOG_SIZE);
    log.rotate_if_oversized();
    let _ = LOGGER.set(Mutex::new(log));
}

fn write(level: &str, module: &str, message: &str) {
    let line = format!(
        "[{}] [{}] [{}] {}\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        level,
        module,
        message
    );
    if let Some(lock) = LOGGER.get()
        && let Ok(mut log) = lock.lock()
    {
        log.write_line(&line);
    }
}

pub fn info(module: &str, message: impl AsRef<str>) {
    write("INFO", module, message.as_ref());
}

pub fn warn(module: &str, message: impl AsRef<str>) {
    write("WARN", module, message.as_ref());
}

pub fn error(module: &str, message: impl AsRef<str>) {
    write("ERROR", module, message.as_ref());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_log_rotates_when_limit_is_exceeded() {
        let dir = std::env::temp_dir().join(format!(
            "konserva-log-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("konserva.log");
        let mut log = FileLog::open(path.clone(), 40);
        log.write_line("first line\n");
        log.write_line("second line\n");
        log.write_line("third line is long enough to rotate\n");
        assert!(path.exists());
        assert!(path.with_extension("log.old").exists());
        assert!(fs::metadata(&path).unwrap().len() <= 40);
        let _ = fs::remove_dir_all(&dir);
    }
}
