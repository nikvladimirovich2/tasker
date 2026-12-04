//! Windows: tray-icon in the winit event loop thread, toasts via notify-rust (WinRT).
//!
//! Toast buttons for an unpackaged exe are unreliable (ADR-002), so toasts are informational and
//! the action buttons live in Tasker's own always-on-top reminder window.

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::{ActionLabels, OsNote, TrayTexts};
use crate::hub::{Hub, Msg};

/// Matches the AppUserModelID the installer puts on the Start-menu shortcut.
pub const AUMID: &str = "Nikvladimirovic.Tasker";

pub struct Native {
    tray: Option<(TrayIcon, MenuItem, MenuItem, MenuItem)>,
    badge: bool,
}

fn icon(badge: bool) -> Option<Icon> {
    Icon::from_rgba(crate::icon::rgba(32, badge), 32, 32).ok()
}

/// `Application Id` in packaging/msix/AppxManifest.xml; toasts of the Store version use `<family>!Tasker`.
const PACKAGE_APP_ID: &str = "Tasker";
/// `desktop:StartupTask TaskId` in packaging/msix/AppxManifest.xml.
const STARTUP_TASK_ID: &str = "TaskerStartup";

/// Package family name when Tasker runs from its MSIX package (Microsoft Store); `None` for the
/// installer / portable exe.
pub fn package_family_name() -> Option<&'static str> {
    static PFN: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    PFN.get_or_init(|| {
        use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
        use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
        let mut len: u32 = 0;
        // SAFETY: a null buffer with length 0 only asks for the required length.
        let rc = unsafe { GetCurrentPackageFamilyName(&mut len, std::ptr::null_mut()) };
        if rc != ERROR_INSUFFICIENT_BUFFER || len == 0 {
            return None; // APPMODEL_ERROR_NO_PACKAGE: not packaged
        }
        let mut buf = vec![0u16; len as usize];
        // SAFETY: `buf` holds `len` UTF-16 units, as the first call asked for.
        let rc = unsafe { GetCurrentPackageFamilyName(&mut len, buf.as_mut_ptr()) };
        if rc != ERROR_SUCCESS {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    })
    .as_deref()
}

fn winrt_err(e: windows::core::Error) -> String {
    format!("{e}")
}

/// WinRT calls run on their own thread: it joins the MTA, the UI thread stays an untouched STA.
fn on_mta<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    std::thread::spawn(f).join().ok()
}

fn startup_task() -> Result<windows::ApplicationModel::StartupTask, String> {
    windows::ApplicationModel::StartupTask::GetAsync(&windows::core::HSTRING::from(STARTUP_TASK_ID))
        .and_then(|op| op.join())
        .map_err(winrt_err)
}

/// State of the package's startup task: 0 disabled, 1 disabled by the user, 2 enabled,
/// 3 disabled by policy, 4 enabled by policy (`StartupTaskState`).
pub fn startup_task_state() -> Result<i32, String> {
    on_mta(|| startup_task().and_then(|t| t.State().map(|s| s.0).map_err(winrt_err))).unwrap_or_else(|| Err("thread".into()))
}

/// MSIX: autostart is the package's startup task (the HKCU Run key is private to the package
/// and Windows ignores it). Once the user switched it off in Windows settings, only they can
/// switch it back on there: that case returns [`super::AUTOSTART_BLOCKED`].
pub fn set_startup_task(enable: bool) -> Result<(), String> {
    on_mta(move || {
        use windows::ApplicationModel::StartupTaskState as S;
        let task = startup_task()?;
        let state = task.State().map_err(winrt_err)?;
        let on = |s: S| s == S::Enabled || s == S::EnabledByPolicy;
        if enable {
            if on(state) {
                return Ok(());
            }
            if state == S::DisabledByUser || state == S::DisabledByPolicy {
                return Err(super::AUTOSTART_BLOCKED.to_string());
            }
            let now = task.RequestEnableAsync().and_then(|op| op.join()).map_err(winrt_err)?;
            if on(now) {
                Ok(())
            } else {
                Err(super::AUTOSTART_BLOCKED.to_string())
            }
        } else {
            if state == S::Enabled {
                task.Disable().map_err(winrt_err)?;
            }
            Ok(())
        }
    })
    .unwrap_or_else(|| Err("startup task thread failed".into()))
}

/// MSIX: started by the startup task at sign-in (it cannot pass `--minimized`).
pub fn launched_by_startup_task() -> bool {
    use windows::ApplicationModel::Activation::ActivationKind;
    use windows::ApplicationModel::AppInstance;
    on_mta(|| AppInstance::GetActivatedEventArgs().and_then(|a| a.Kind()).map(|k| k == ActivationKind::StartupTask).unwrap_or(false))
        .unwrap_or(false)
}

fn shortcut_installed() -> bool {
    let rel = r"Microsoft\Windows\Start Menu\Programs\Tasker.lnk";
    ["APPDATA", "ProgramData"].iter().any(|v| std::env::var_os(v).is_some_and(|d| std::path::Path::new(&d).join(rel).exists()))
}

impl Native {
    pub fn none() -> Native {
        Native { tray: None, badge: false }
    }

    pub fn init(hub: &Hub, t: TrayTexts) -> Native {
        let show = MenuItem::new(&t.show, true, None);
        let add = MenuItem::new(&t.add, true, None);
        let quit = MenuItem::new(&t.quit, true, None);
        let menu = Menu::new();
        let ok = menu.append(&show).is_ok()
            && menu.append(&add).is_ok()
            && menu.append(&PredefinedMenuItem::separator()).is_ok()
            && menu.append(&quit).is_ok();
        let mut b = TrayIconBuilder::new().with_menu(Box::new(menu)).with_tooltip(&t.tooltip);
        if let Some(i) = icon(t.overdue) {
            b = b.with_icon(i);
        }
        let tray = match (ok, b.build()) {
            (true, Ok(tray)) => Some(tray),
            (_, Err(e)) => {
                tracing::warn!("tray: {e}");
                None
            }
            _ => None,
        };
        let (show_id, add_id, quit_id) = (show.id().clone(), add.id().clone(), quit.id().clone());
        let h = hub.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if e.id == show_id {
                h.send(Msg::Show);
            } else if e.id == add_id {
                h.send(Msg::FocusQuickAdd);
            } else if e.id == quit_id {
                h.send(Msg::Quit);
            }
        })));
        let h = hub.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| match e {
            TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }
            | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => h.send(Msg::Show),
            _ => {}
        }));
        Native { tray: tray.map(|tr| (tr, show, add, quit)), badge: t.overdue }
    }

    pub fn tray_available(&self) -> bool {
        self.tray.is_some()
    }

    pub fn set_tray(&mut self, t: TrayTexts) {
        if let Some((tray, show, add, quit)) = &self.tray {
            show.set_text(&t.show);
            add.set_text(&t.add);
            quit.set_text(&t.quit);
            let _ = tray.set_tooltip(Some(&t.tooltip));
            if self.badge != t.overdue {
                let _ = tray.set_icon(icon(t.overdue));
                self.badge = t.overdue;
            }
        }
    }

    pub fn notifications_have_actions(&self) -> bool {
        false
    }

    pub fn notify(&self, note: OsNote, _labels: &ActionLabels, _hub: &Hub) {
        let mut n = notify_rust::Notification::new();
        n.summary(&note.title).body(&note.body);
        if let Some(family) = package_family_name() {
            n.app_id(&format!("{family}!{PACKAGE_APP_ID}"));
        } else if shortcut_installed() {
            n.app_id(AUMID);
        }
        if let Err(e) = n.show() {
            tracing::warn!("toast failed: {e}");
        }
    }
}
