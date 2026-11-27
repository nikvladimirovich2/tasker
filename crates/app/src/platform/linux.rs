//! Linux: StatusNotifierItem tray (ksni, no GTK) and freedesktop notifications over D-Bus.
//! Without an SNI host (plain GNOME) there is no tray; without action support in the
//! notification server Tasker falls back to its reminder window.

use ksni::blocking::{Handle, TrayMethods};

use super::{ActionLabels, OsNote, TrayTexts};
use crate::hub::{Action, Hub, Msg};

struct KTray {
    hub: Hub,
    t: TrayTexts,
}

fn argb(badge: bool) -> ksni::Icon {
    let size = 32;
    let rgba = crate::icon::rgba(size, badge);
    let mut data = Vec::with_capacity(rgba.len());
    for p in rgba.chunks(4) {
        data.extend([p[3], p[0], p[1], p[2]]);
    }
    ksni::Icon { width: size as i32, height: size as i32, data }
}

impl ksni::Tray for KTray {
    fn id(&self) -> String {
        "tasker".into()
    }
    fn title(&self) -> String {
        "Tasker".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![argb(self.t.overdue)]
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: self.t.tooltip.clone(), ..Default::default() }
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        self.hub.send(Msg::Show);
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem { label: self.t.show.clone(), activate: Box::new(|t: &mut Self| t.hub.send(Msg::Show)), ..Default::default() }
                .into(),
            StandardItem {
                label: self.t.add.clone(),
                activate: Box::new(|t: &mut Self| t.hub.send(Msg::FocusQuickAdd)),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem { label: self.t.quit.clone(), activate: Box::new(|t: &mut Self| t.hub.send(Msg::Quit)), ..Default::default() }
                .into(),
        ]
    }
}

pub struct Native {
    tray: Option<Handle<KTray>>,
    actions: bool,
}

impl Native {
    pub fn none() -> Native {
        Native { tray: None, actions: false }
    }

    pub fn init(hub: &Hub, t: TrayTexts) -> Native {
        let tray = match (KTray { hub: hub.clone(), t }).spawn() {
            Ok(h) => Some(h),
            Err(e) => {
                tracing::warn!("no tray (StatusNotifierItem host missing?): {e}");
                None
            }
        };
        let actions = match notify_rust::get_capabilities() {
            Ok(caps) => caps.iter().any(|c| c == "actions"),
            Err(e) => {
                tracing::warn!("notification server: {e}");
                false
            }
        };
        tracing::info!("tray: {}, notification actions: {actions}", tray.is_some());
        Native { tray, actions }
    }

    pub fn tray_available(&self) -> bool {
        self.tray.is_some()
    }

    pub fn set_tray(&mut self, t: TrayTexts) {
        if let Some(h) = &self.tray {
            h.update(move |k: &mut KTray| k.t = t);
        }
    }

    pub fn notifications_have_actions(&self) -> bool {
        self.actions
    }

    pub fn notify(&self, note: OsNote, labels: &ActionLabels, hub: &Hub) {
        let mut n = notify_rust::Notification::new();
        n.appname("Tasker").summary(&note.title).body(&note.body).icon("tasker");
        if self.actions {
            n.action("default", &labels.open);
            if note.task.is_some() {
                for (a, label) in labels.pairs() {
                    n.action(a.key(), label);
                }
            }
        }
        match n.show() {
            Ok(handle) if self.actions => {
                let hub = hub.clone();
                let task = note.task;
                let _ = std::thread::Builder::new().name("notification".into()).spawn(move || {
                    handle.wait_for_action(|key| match (key, task) {
                        ("default", Some(id)) => hub.send(Msg::OpenTask(id)),
                        ("default", None) => hub.send(Msg::Show),
                        (k, Some(id)) => {
                            if let Some(a) = Action::from_key(k) {
                                hub.send(Msg::Action(id, a));
                            }
                        }
                        _ => {}
                    });
                });
            }
            Ok(_) => {}
            Err(e) => tracing::warn!("notification failed: {e}"),
        }
    }
}
