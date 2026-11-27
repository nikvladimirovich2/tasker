//! Windows: %APPDATA%\Tasker\tasker.db. Linux (XDG): ~/.local/share/tasker/tasker.db, logs and
//! backups next to it; settings live in the same DB (`settings` table), the XDG config dir only
//! holds nothing in the MVP but is created so users find it where the spec says.

use std::path::PathBuf;

pub struct Paths {
    pub data: PathBuf,
    pub db: PathBuf,
    pub backups: PathBuf,
    pub logs: PathBuf,
    pub exports: PathBuf,
}

impl Paths {
    pub fn detect() -> Paths {
        let data = std::env::var_os("TASKER_DATA_DIR").map(PathBuf::from).unwrap_or_else(default_data_dir);
        let exports =
            directories::UserDirs::new().and_then(|u| u.document_dir().map(|d| d.to_path_buf())).unwrap_or_else(|| data.join("exports"));
        Paths { db: data.join("tasker.db"), backups: data.join("backups"), logs: data.join("logs"), exports, data }
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.data)?;
        std::fs::create_dir_all(&self.backups)?;
        std::fs::create_dir_all(&self.logs)?;
        #[cfg(target_os = "linux")]
        if let Some(cfg) = directories::ProjectDirs::from("", "", "tasker") {
            let _ = std::fs::create_dir_all(cfg.config_dir());
        }
        Ok(())
    }
}

fn default_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("Tasker");
        }
    }
    directories::ProjectDirs::from("", "", "tasker").map(|d| d.data_dir().to_path_buf()).unwrap_or_else(|| PathBuf::from(".tasker"))
}
