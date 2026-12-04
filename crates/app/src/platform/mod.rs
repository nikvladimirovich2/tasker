//! Platform layer behind one interface: tray, OS notifications, autostart, global hotkey.
//! `windows.rs` and `linux.rs` implement the OS-specific parts.

use crate::hub::{Action, Hub};
use crate::i18n::I18n;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as imp;
#[cfg(windows)]
use windows as imp;

/// An OS notification. `task` = clicking / action buttons refer to this task.
pub struct OsNote {
    pub title: String,
    pub body: String,
    pub task: Option<i64>,
}

pub struct TrayTexts {
    pub show: String,
    pub add: String,
    pub quit: String,
    pub tooltip: String,
    pub overdue: bool,
}

impl TrayTexts {
    pub fn new(i18n: &I18n, overdue: usize) -> TrayTexts {
        let name = app_name();
        let tooltip = if overdue > 0 { format!("{name} — {}", i18n.tn("overdue-count", overdue as i64)) } else { name.to_string() };
        TrayTexts { show: i18n.t("tray-show"), add: i18n.t("tray-add"), quit: i18n.t("tray-quit"), tooltip, overdue: overdue > 0 }
    }
}

pub struct ActionLabels {
    pub open: String,
    pub done: String,
    pub snooze15: String,
    pub snooze60: String,
    pub tomorrow: String,
}

impl ActionLabels {
    pub fn new(i18n: &I18n) -> ActionLabels {
        ActionLabels {
            open: i18n.t("action-open"),
            done: i18n.t("action-done"),
            snooze15: i18n.t("action-snooze-15"),
            snooze60: i18n.t("action-snooze-60"),
            tomorrow: i18n.t("action-snooze-tomorrow"),
        }
    }
    pub fn pairs(&self) -> [(Action, &str); 4] {
        [
            (Action::Done, self.done.as_str()),
            (Action::Snooze15, self.snooze15.as_str()),
            (Action::Snooze60, self.snooze60.as_str()),
            (Action::Tomorrow, self.tomorrow.as_str()),
        ]
    }
}

pub struct Platform {
    inner: imp::Native,
    hotkey: Option<global_hotkey::GlobalHotKeyManager>,
    registered: Option<global_hotkey::hotkey::HotKey>,
}

impl Platform {
    /// Must be called on the main (UI) thread after the event loop exists.
    pub fn init(hub: &Hub, texts: TrayTexts) -> Platform {
        let inner = if disabled("tray") { imp::Native::none() } else { imp::Native::init(hub, texts) };
        tracing::info!("tray ready: {}", inner.tray_available());
        let hotkey = if hotkeys_supported() && !disabled("hotkey") {
            match global_hotkey::GlobalHotKeyManager::new() {
                Ok(m) => {
                    let hub = hub.clone();
                    global_hotkey::GlobalHotKeyEvent::set_event_handler(Some(move |e: global_hotkey::GlobalHotKeyEvent| {
                        if e.state == global_hotkey::HotKeyState::Pressed {
                            hub.send(crate::hub::Msg::FocusQuickAdd);
                        }
                    }));
                    Some(m)
                }
                Err(e) => {
                    tracing::warn!("global hotkeys unavailable: {e}");
                    None
                }
            }
        } else {
            None
        };
        tracing::info!("hotkeys available: {}", hotkey.is_some());
        Platform { inner, hotkey, registered: None }
    }

    pub fn tray_available(&self) -> bool {
        self.inner.tray_available()
    }

    pub fn set_tray(&mut self, texts: TrayTexts) {
        self.inner.set_tray(texts);
    }

    /// Whether OS notifications can carry our buttons (if not, the reminder window is used).
    pub fn notifications_have_actions(&self) -> bool {
        self.inner.notifications_have_actions()
    }

    pub fn notify(&self, note: OsNote, labels: &ActionLabels, hub: &Hub) {
        self.inner.notify(note, labels, hub);
    }

    pub fn hotkey_available(&self) -> bool {
        self.hotkey.is_some()
    }

    /// `spec` like "ctrl+alt+KeyN"; empty = disabled.
    pub fn set_hotkey(&mut self, spec: &str) -> Result<(), String> {
        let Some(m) = &self.hotkey else { return Ok(()) };
        if let Some(old) = self.registered.take() {
            let _ = m.unregister(old);
        }
        if spec.trim().is_empty() {
            return Ok(());
        }
        let hk: global_hotkey::hotkey::HotKey = spec.trim().parse().map_err(|e| format!("{e}"))?;
        m.register(hk).map_err(|e| e.to_string())?;
        self.registered = Some(hk);
        Ok(())
    }
}

/// Diagnostics: `TASKER_DISABLE=tray,hotkey,scheduler` switches parts off.
pub fn disabled(part: &str) -> bool {
    std::env::var("TASKER_DISABLE").map(|v| v.split(',').any(|p| p.trim() == part)).unwrap_or(false)
}

pub fn hotkeys_supported() -> bool {
    if cfg!(windows) {
        return true;
    }
    let wayland = std::env::var("XDG_SESSION_TYPE").map(|s| s.eq_ignore_ascii_case("wayland")).unwrap_or(false)
        || (std::env::var_os("WAYLAND_DISPLAY").is_some() && std::env::var_os("DISPLAY").is_none());
    !wayland && std::env::var_os("DISPLAY").is_some()
}

/// Product name shown in the window title and the tray: the Store version is listed as
/// "Tasks schedule" (the name "Tasker" is taken in the Microsoft Store), the rest stays "Tasker".
pub fn app_name() -> &'static str {
    if package().is_some() {
        "Tasks schedule"
    } else {
        "Tasker"
    }
}

/// `set_autostart` error: the user switched Tasker off in Windows' startup apps (Store version).
pub const AUTOSTART_BLOCKED: &str = "autostart-blocked-by-user";

/// Package family name when running from the MSIX package (Microsoft Store version).
pub fn package() -> Option<&'static str> {
    #[cfg(windows)]
    {
        imp::package_family_name()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Started automatically at sign-in in a way that cannot pass `--minimized` (MSIX startup task).
pub fn launched_at_logon() -> bool {
    #[cfg(windows)]
    {
        package().is_some() && imp::launched_by_startup_task()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Windows Settings → Apps → Startup (where the user controls the Store version's autostart).
pub fn open_startup_settings() {
    let _ = std::process::Command::new("explorer").arg("ms-settings:startupapps").spawn();
}

/// `tasker --diag <file>`: packaging facts for CI and bug reports.
pub fn diag() -> String {
    let mut out = format!("version={}\npackage={}\n", env!("CARGO_PKG_VERSION"), package().unwrap_or("-"));
    #[cfg(windows)]
    if package().is_some() {
        out +=
            &format!("startup_task_state={}\n", imp::startup_task_state().map(|s| s.to_string()).unwrap_or_else(|e| format!("error {e}")));
        out += &format!("launched_at_logon={}\n", launched_at_logon());
        // CI: switch the startup task on and off again, as the Settings checkbox does
        if std::env::var_os("TASKER_DIAG_AUTOSTART").is_some() {
            let state = || imp::startup_task_state().map(|s| s.to_string()).unwrap_or_else(|e| format!("error {e}"));
            out += &format!("autostart_on={:?} state={}\n", set_autostart(true), state());
            out += &format!("autostart_off={:?} state={}\n", set_autostart(false), state());
        }
    }
    out
}

pub fn set_autostart(enable: bool) -> Result<(), String> {
    #[cfg(windows)]
    if package().is_some() {
        return imp::set_startup_task(enable);
    }
    let exe = std::env::var("APPIMAGE").ok().map(std::path::PathBuf::from).or_else(|| std::env::current_exe().ok()).ok_or("no exe path")?;
    let exe = exe.to_string_lossy().to_string();
    let al = auto_launch::AutoLaunchBuilder::new()
        .set_app_name("Tasker")
        .set_app_path(&exe)
        .set_args(&["--minimized"])
        .set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser)
        .build()
        .map_err(|e| e.to_string())?;
    if enable {
        al.enable().map_err(|e| e.to_string())
    } else if al.is_enabled().unwrap_or(false) {
        al.disable().map_err(|e| e.to_string())
    } else {
        Ok(())
    }
}

pub fn open_folder(path: &std::path::Path) {
    let prog = if cfg!(windows) { "explorer" } else { "xdg-open" };
    let _ = std::process::Command::new(prog).arg(path).spawn();
}
