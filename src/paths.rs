use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// All application files live next to the executable (portable layout).
pub struct Paths {
    root: PathBuf,
}

static PATHS: OnceLock<Paths> = OnceLock::new();

impl Paths {
    pub fn init() -> &'static Paths {
        PATHS.get_or_init(|| {
            let root = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            Paths { root }
        })
    }

    pub fn get() -> &'static Paths {
        Self::init()
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn config_file(&self) -> PathBuf {
        self.root.join("konserva.json")
    }

    pub fn servers_dir(&self) -> PathBuf {
        self.root.join("servers")
    }

    pub fn servers_file(&self) -> PathBuf {
        self.servers_dir().join("servers.json")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn log_file(&self) -> PathBuf {
        self.logs_dir().join("konserva.log")
    }

    pub fn downloads_dir(&self) -> PathBuf {
        self.root.join("downloads")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.root.join("cache")
    }

    pub fn versions_cache_file(&self) -> PathBuf {
        self.cache_dir().join("versions_cache.json")
    }

    pub fn server_dir(&self, name: &str) -> PathBuf {
        self.servers_dir().join(name)
    }

    pub fn ensure_dirs(&self) -> io::Result<()> {
        fs::create_dir_all(self.root())?;
        fs::create_dir_all(self.servers_dir())?;
        fs::create_dir_all(self.logs_dir())?;
        fs::create_dir_all(self.downloads_dir())?;
        fs::create_dir_all(self.cache_dir())?;
        Ok(())
    }

    /// True when `path` resolves to an existing location strictly inside `servers\`.
    pub fn is_inside_servers(&self, path: &Path) -> bool {
        let Ok(servers) = fs::canonicalize(self.servers_dir()) else {
            return false;
        };
        let Ok(target) = fs::canonicalize(path) else {
            return false;
        };
        target != servers && target.starts_with(&servers)
    }
}
