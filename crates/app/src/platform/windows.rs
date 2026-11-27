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
        if shortcut_installed() {
            n.app_id(AUMID);
        }
        if let Err(e) = n.show() {
            tracing::warn!("toast failed: {e}");
        }
    }
}
