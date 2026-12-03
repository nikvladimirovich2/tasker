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

/// Data folder of the installer / portable version on Windows.
#[cfg(windows)]
fn installer_data_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Tasker"))
}

/// Store version, first start: take over the tasks of a Tasker installed with the setup.exe.
/// A consistent SQLite copy (online backup) into the package folder; the old folder is untouched.
pub fn adopt_installer_data(paths: &Paths) {
    #[cfg(windows)]
    {
        if crate::platform::package().is_none() || std::env::var_os("TASKER_DATA_DIR").is_some() || paths.db.exists() {
            return;
        }
        let Some(old) = installer_data_dir().map(|d| d.join("tasker.db")).filter(|d| d.exists()) else { return };
        let r = tasker_core::Repo::open(&old, chrono::Local)
            .map_err(|e| e.to_string())
            .and_then(|r| r.backup_to(&paths.db).map_err(|e| e.to_string()));
        match r {
            Ok(()) => tracing::info!("copied the tasks of the installed Tasker from {}", old.display()),
            Err(e) => tracing::warn!("could not copy {}: {e}", old.display()),
        }
    }
    #[cfg(not(windows))]
    let _ = paths;
}

fn default_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        // MSIX (Microsoft Store): the package's own LocalState. %APPDATA% writes of a packaged app
        // are redirected to a hidden copy, so "Open data folder" in Explorer would show stale data.
        if let (Some(family), Some(local)) = (crate::platform::package(), std::env::var_os("LOCALAPPDATA")) {
            return PathBuf::from(local).join("Packages").join(family).join("LocalState");
        }
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("Tasker");
        }
    }
    directories::ProjectDirs::from("", "", "tasker").map(|d| d.data_dir().to_path_buf()).unwrap_or_else(|| PathBuf::from(".tasker"))
}
