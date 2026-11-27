//! Messages from background threads (scheduler, IPC, tray, hotkey, notification actions) to the UI.

use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, OnceLock};

use eframe::egui;
use tasker_core::schedule::NotifyKind;
use tasker_core::time::Ts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Done,
    Snooze15,
    Snooze60,
    Tomorrow,
}

impl Action {
    pub fn key(self) -> &'static str {
        match self {
            Action::Done => "done",
            Action::Snooze15 => "snooze15",
            Action::Snooze60 => "snooze60",
            Action::Tomorrow => "tomorrow",
        }
    }
    pub fn from_key(s: &str) -> Option<Action> {
        [Action::Done, Action::Snooze15, Action::Snooze60, Action::Tomorrow].into_iter().find(|a| a.key() == s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Task {
        id: i64,
        title: String,
        kind: NotifyKind,
        due_at: Option<Ts>,
    },
    /// Missed while the app was closed / the PC slept: one summary instead of many.
    Summary {
        titles: Vec<String>,
    },
}

#[derive(Debug)]
pub enum Msg {
    Show,
    FocusQuickAdd,
    OpenTask(i64),
    Notices(Vec<Notice>),
    Action(i64, Action),
    DataChanged,
    Quit,
}

#[derive(Clone)]
pub struct Hub {
    tx: Sender<Msg>,
    ctx: Arc<OnceLock<egui::Context>>,
}

impl Hub {
    pub fn new() -> (Hub, Receiver<Msg>) {
        let (tx, rx) = std::sync::mpsc::channel();
        (Hub { tx, ctx: Arc::new(OnceLock::new()) }, rx)
    }

    pub fn attach(&self, ctx: &egui::Context) {
        let _ = self.ctx.set(ctx.clone());
        ctx.request_repaint();
    }

    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        if let Some(c) = self.ctx.get() {
            c.request_repaint();
        }
    }
}
