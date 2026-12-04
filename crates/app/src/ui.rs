//! The egui application: lists, quick add, editor, settings, reminder window, tray glue.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::thread::Thread;
use std::time::Duration;

use chrono::{Local, Weekday};
use eframe::egui::{self, Color32, Key, Modifiers, RichText, ViewportCommand};
use tasker_core::repo::{latest_backup, matches, NewTask};
use tasker_core::rrule::{Freq, Rule};
use tasker_core::schedule::{NotifyConfig, NotifyKind};
use tasker_core::time::Ts;
use tasker_core::{EventKind, Priority, Repo, Status, Task};

use crate::fmt::{end_of_day, week, weekday_key, Fmt};
use crate::hub::{Action, Hub, Msg, Notice};
use crate::i18n::{I18n, Lang};
use crate::paths::Paths;
use crate::platform::{self, ActionLabels, Platform, TrayTexts};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Today,
    Upcoming,
    Background,
    OnHold,
    Done,
    Settings,
}

const VIEWS: [(View, &str); 5] = [
    (View::Today, "view-today"),
    (View::Upcoming, "view-upcoming"),
    (View::Background, "view-background"),
    (View::OnHold, "view-onhold"),
    (View::Done, "view-done"),
];

pub fn status_key(s: Status) -> String {
    format!("status-{}", s.key())
}

fn priority_key(p: Option<Priority>) -> &'static str {
    match p {
        Some(Priority::High) => "priority-high",
        Some(Priority::Medium) => "priority-medium",
        Some(Priority::Low) => "priority-low",
        None => "priority-none",
    }
}

fn priority_color(p: Option<Priority>) -> Color32 {
    match p {
        Some(Priority::High) => Color32::from_rgb(0xE0, 0x3E, 0x3E),
        Some(Priority::Medium) => Color32::from_rgb(0xE8, 0x9B, 0x1A),
        Some(Priority::Low) => Color32::from_rgb(0x3E, 0x8E, 0xE0),
        None => Color32::TRANSPARENT,
    }
}

pub const OVERDUE: Color32 = Color32::from_rgb(0xE0, 0x3E, 0x3E);

/// Which list a task belongs to.
pub fn view_of(t: &Task, now: Ts) -> View {
    match t.status {
        Status::Done | Status::Cancelled => View::Done,
        Status::Waiting | Status::Paused | Status::Postponed => View::OnHold,
        Status::Todo | Status::InProgress => match t.due_at {
            None => View::Background,
            Some(d) if d < end_of_day(now) => View::Today,
            Some(_) => View::Upcoming,
        },
    }
}

/// Default order: overdue first, then due date, priority, creation time.
/// Background: priority (if any), then creation. Completed: newest first.
pub fn sort_tasks(v: &mut [&Task], view: View, now: Ts) {
    match view {
        View::Background => v.sort_by_key(|t| (t.priority.map(|p| p.as_i64()).unwrap_or(9), t.created_at, t.id)),
        View::Done => v.sort_by_key(|t| (std::cmp::Reverse(t.completed_at.unwrap_or(t.updated_at)), t.id)),
        _ => v.sort_by_key(|t| {
            (!t.is_overdue(now), t.due_at.unwrap_or(i64::MAX), t.priority.map(|p| p.as_i64()).unwrap_or(9), t.created_at, t.id)
        }),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    pub lang: String,
    pub sr_cyrillic: bool,
    pub first_sunday: bool,
    pub autostart: bool,
    pub pre_min: i64,
    pub repeat_every: i64,
    pub repeat_max: i64,
    pub hotkey: String,
    pub close_exits: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            lang: "system".into(),
            sr_cyrillic: false,
            first_sunday: false,
            autostart: true,
            pre_min: 10,
            repeat_every: 30,
            repeat_max: 3,
            hotkey: "ctrl+alt+KeyN".into(),
            close_exits: false,
        }
    }
}

impl Prefs {
    pub fn load(repo: &Repo<Local>) -> Prefs {
        let d = Prefs::default();
        let get = |k: &str| repo.setting(k).ok().flatten();
        let b = |k: &str, def: bool| get(k).map(|v| v == "1").unwrap_or(def);
        let n = |k: &str, def: i64| get(k).and_then(|v| v.parse().ok()).unwrap_or(def);
        Prefs {
            lang: get("lang").unwrap_or(d.lang),
            sr_cyrillic: b("sr_cyrillic", d.sr_cyrillic),
            first_sunday: b("first_sunday", d.first_sunday),
            autostart: b("autostart", d.autostart),
            pre_min: n("pre_remind_min", d.pre_min).clamp(0, 1440),
            repeat_every: n("repeat_every_min", d.repeat_every).clamp(1, 1440),
            repeat_max: n("repeat_max", d.repeat_max).clamp(0, 20),
            hotkey: get("hotkey").unwrap_or(d.hotkey),
            close_exits: b("close_exits", d.close_exits),
        }
    }

    pub fn save(&self, repo: &Repo<Local>) {
        let bit = |v: bool| if v { "1" } else { "0" };
        for (k, v) in [
            ("lang", self.lang.clone()),
            ("sr_cyrillic", bit(self.sr_cyrillic).into()),
            ("first_sunday", bit(self.first_sunday).into()),
            ("autostart", bit(self.autostart).into()),
            ("pre_remind_min", self.pre_min.to_string()),
            ("repeat_every_min", self.repeat_every.to_string()),
            ("repeat_max", self.repeat_max.to_string()),
            ("hotkey", self.hotkey.clone()),
            ("close_exits", bit(self.close_exits).into()),
        ] {
            if let Err(e) = repo.set_setting(k, &v) {
                tracing::error!("saving setting {k}: {e}");
            }
        }
    }

    pub fn notify_config(&self) -> NotifyConfig {
        NotifyConfig {
            pre_remind_min: (self.pre_min > 0).then_some(self.pre_min),
            repeat_every_min: self.repeat_every,
            repeat_max: self.repeat_max,
        }
    }

    pub fn lang(&self) -> Lang {
        Lang::resolve(&self.lang, self.sr_cyrillic)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RuleKind {
    None,
    Daily,
    Weekdays,
    Weekly,
    Monthly,
    MonthlyLast,
    Yearly,
}

const RULE_KINDS: [(RuleKind, &str); 7] = [
    (RuleKind::None, "repeat-none"),
    (RuleKind::Daily, "repeat-daily"),
    (RuleKind::Weekdays, "repeat-weekdays"),
    (RuleKind::Weekly, "repeat-weekly"),
    (RuleKind::Monthly, "repeat-monthly"),
    (RuleKind::MonthlyLast, "repeat-monthly-last"),
    (RuleKind::Yearly, "repeat-yearly"),
];

struct Edit {
    id: i64,
    loaded_at: i64,
    title: String,
    desc: String,
    due: String,
    due_err: bool,
    defer: String,
    defer_err: bool,
    kind: RuleKind,
    interval: u32,
    days: [bool; 7], // Monday = 0
    rule_err: Option<String>,
}

impl Edit {
    fn from(t: &Task) -> Edit {
        let mut e = Edit {
            id: t.id,
            loaded_at: t.updated_at,
            title: t.title.clone(),
            desc: t.description.clone().unwrap_or_default(),
            due: String::new(),
            due_err: false,
            defer: String::new(),
            defer_err: false,
            kind: RuleKind::None,
            interval: 1,
            days: [false; 7],
            rule_err: None,
        };
        e.refresh(t);
        e
    }

    /// Reload everything except unsaved title/description edits.
    fn refresh(&mut self, t: &Task) {
        if self.loaded_at != t.updated_at {
            self.title = t.title.clone();
            self.desc = t.description.clone().unwrap_or_default();
        }
        self.loaded_at = t.updated_at;
        self.due = t.due_at.map(Fmt::editable).unwrap_or_default();
        self.defer = t.defer_until.map(Fmt::editable).unwrap_or_default();
        self.due_err = false;
        self.defer_err = false;
        self.kind = RuleKind::None;
        self.interval = 1;
        self.days = [false; 7];
        if let Some(r) = t.rrule.as_deref().and_then(|r| Rule::parse(r).ok()) {
            self.interval = r.interval;
            for d in &r.by_day {
                self.days[d.num_days_from_monday() as usize] = true;
            }
            self.kind = match r.freq {
                Freq::Daily => RuleKind::Daily,
                Freq::Weekly if r.interval == 1 && self.days == [true, true, true, true, true, false, false] => RuleKind::Weekdays,
                Freq::Weekly => RuleKind::Weekly,
                Freq::Monthly if r.by_month_day == Some(-1) => RuleKind::MonthlyLast,
                Freq::Monthly => RuleKind::Monthly,
                Freq::Yearly => RuleKind::Yearly,
            };
        }
    }

    fn rule(&self, due: Ts) -> Option<Rule> {
        let n = self.interval.max(1);
        let days: Vec<Weekday> = week(false).into_iter().filter(|d| self.days[d.num_days_from_monday() as usize]).collect();
        Some(match self.kind {
            RuleKind::None => return None,
            RuleKind::Daily => Rule::daily(n, due, &Local),
            RuleKind::Weekdays => Rule::weekdays(due, &Local),
            RuleKind::Weekly => Rule::weekly(n, days, due, &Local),
            RuleKind::Monthly => Rule::monthly(n, None, due, &Local),
            RuleKind::MonthlyLast => Rule::monthly(n, Some(-1), due, &Local),
            RuleKind::Yearly => Rule::yearly(n, due, &Local),
        })
    }
}

enum Op {
    Status(i64, Status),
    Priority(i64, Option<Priority>),
    Action(i64, Action),
    TitleDesc(i64, String, String),
    Due(i64, Option<Ts>),
    Rule(i64, Option<String>),
    Defer(i64, Option<Ts>),
    AskDelete(i64),
    Delete(i64),
}

struct Saved {
    was_visible: bool,
    inner: Option<egui::Rect>,
}

pub struct Boot {
    pub paths: Paths,
    pub hub: Hub,
    pub rx: Receiver<Msg>,
    pub start_hidden: bool,
    pub cli_add: Option<String>,
    pub screenshot: Option<(PathBuf, Option<View>)>,
    /// `--view reminder`: keep the reminder window for the screenshot.
    pub reminder_shot: bool,
    /// `--view editor`: open the first task of "Today" in the editor.
    pub select_first: bool,
}

pub struct TaskerApp {
    paths: Paths,
    hub: Hub,
    rx: Receiver<Msg>,
    repo: Option<Repo<Local>>,
    db_error: Option<String>,
    prefs: Prefs,
    cfg: Arc<Mutex<NotifyConfig>>,
    sched: Option<Thread>,
    platform: Platform,
    i: I18n,
    fmt: Fmt,
    tasks: Vec<Task>,
    view: View,
    search: String,
    quick: String,
    quick_err: Option<String>,
    focus_quick: bool,
    focus_search: bool,
    selected: Option<i64>,
    edit: Option<Edit>,
    confirm_delete: Option<i64>,
    reminders: Vec<Notice>,
    reminder: Option<Saved>,
    visible: bool,
    quitting: bool,
    title: String,
    overdue: usize,
    hotkey_text: String,
    hotkey_err: Option<String>,
    import_path: String,
    import_ok: bool,
    status_line: Option<String>,
    screenshot: Option<(PathBuf, Option<View>, u32)>,
    reminder_shot: bool,
    menu: crate::textmenu::Labels,
    frames: u64,
}

impl TaskerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, boot: Boot) -> TaskerApp {
        let ctx = &cc.egui_ctx;
        boot.hub.attach(ctx);
        crate::fonts::install_cjk_fallback(ctx);
        let (repo, db_error) = match open_db(&boot.paths) {
            Ok(r) => (Some(r), None),
            Err(e) => {
                tracing::error!("database: {e}");
                (None, Some(e))
            }
        };
        let prefs = repo.as_ref().map(Prefs::load).unwrap_or_default();
        let i = I18n::new(prefs.lang());
        let platform = Platform::init(&boot.hub, TrayTexts::new(&i, 0));
        let mut app = TaskerApp {
            paths: boot.paths,
            hub: boot.hub,
            rx: boot.rx,
            repo,
            db_error,
            cfg: Arc::new(Mutex::new(prefs.notify_config())),
            hotkey_text: prefs.hotkey.clone(),
            prefs,
            sched: None,
            platform,
            i,
            fmt: Fmt::system(),
            tasks: vec![],
            view: View::Today,
            search: String::new(),
            quick: String::new(),
            quick_err: None,
            focus_quick: !boot.start_hidden,
            focus_search: false,
            selected: None,
            edit: None,
            confirm_delete: None,
            reminders: vec![],
            reminder: None,
            visible: !boot.start_hidden,
            quitting: false,
            title: String::new(),
            overdue: 0,
            hotkey_err: None,
            import_path: String::new(),
            import_ok: false,
            status_line: None,
            screenshot: boot.screenshot.map(|(p, v)| (p, v, 0)),
            reminder_shot: boot.reminder_shot,
            frames: 0,
            menu: Default::default(),
        };
        if let Some((_, Some(v), _)) = &app.screenshot {
            app.view = *v;
        }
        app.after_db_open();
        if boot.select_first {
            let now = app.now();
            let mut today: Vec<&Task> = app.tasks.iter().filter(|t| view_of(t, now) == View::Today).collect();
            sort_tasks(&mut today, View::Today, now);
            if let Some(id) = today.first().map(|t| t.id) {
                app.select(id);
            }
        }
        if let Some(text) = boot.cli_add {
            if let Some(repo) = app.repo.as_mut() {
                if let Err(e) = crate::add_from_text(repo, &text) {
                    app.quick_err = Some(e);
                }
            }
            app.changed();
        }
        app
    }

    fn after_db_open(&mut self) {
        let Some(repo) = self.repo.as_mut() else { return };
        self.prefs = Prefs::load(repo);
        if let Err(e) = repo.set_config(self.prefs.notify_config()) {
            tracing::error!("{e}");
        }
        match repo.daily_backup(&self.paths.backups, 7) {
            Ok(Some(p)) => tracing::info!("backup {}", p.display()),
            Ok(None) => {}
            Err(e) => tracing::error!("backup failed: {e}"),
        }
        if repo.setting("autostart").ok().flatten().is_none() {
            self.prefs.save(repo); // first run: persist defaults (autostart on)
        }
        if self.prefs.autostart && self.screenshot.is_none() && std::env::var_os("TASKER_NO_AUTOSTART").is_none() {
            if let Err(e) = platform::set_autostart(true) {
                tracing::warn!("autostart: {e}");
            }
        }
        if let Err(e) = self.platform.set_hotkey(&self.prefs.hotkey) {
            self.hotkey_err = Some(e);
        }
        *self.cfg.lock().unwrap() = self.prefs.notify_config();
        self.i = I18n::new(self.prefs.lang());
        self.menu = Self::menu_labels(&self.i);
        tracing::info!("database ready, {} tasks", self.repo.as_ref().and_then(|r| r.list().ok()).map(|l| l.len()).unwrap_or(0));
        if self.sched.is_none() && !platform::disabled("scheduler") {
            match crate::scheduler::spawn(self.paths.db.clone(), self.cfg.clone(), self.hub.clone()) {
                Ok(t) => self.sched = Some(t),
                Err(e) => tracing::error!("scheduler: {e}"),
            }
        }
        self.reload();
    }

    fn menu_labels(i: &I18n) -> crate::textmenu::Labels {
        crate::textmenu::Labels {
            cut: i.t("edit-cut"),
            copy: i.t("edit-copy"),
            paste: i.t("edit-paste"),
            select_all: i.t("edit-select-all"),
        }
    }

    fn now(&self) -> Ts {
        tasker_core::time::now()
    }

    fn reload(&mut self) {
        let Some(repo) = &self.repo else { return };
        match repo.list() {
            Ok(t) => self.tasks = t,
            Err(e) => tracing::error!("list: {e}"),
        }
        let now = self.now();
        self.overdue = self.tasks.iter().filter(|t| t.is_overdue(now)).count();
        self.platform.set_tray(TrayTexts::new(&self.i, self.overdue));
        if let Some(id) = self.selected {
            match self.tasks.iter().find(|t| t.id == id) {
                Some(t) => match &mut self.edit {
                    Some(e) if e.id == id => e.refresh(t),
                    _ => self.edit = Some(Edit::from(t)),
                },
                None => {
                    self.selected = None;
                    self.edit = None;
                }
            }
        }
    }

    /// After any data change: reload lists and wake the scheduler.
    fn changed(&mut self) {
        self.reload();
        if let Some(t) = &self.sched {
            t.unpark();
        }
    }

    fn task(&self, id: i64) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    fn select(&mut self, id: i64) {
        self.selected = Some(id);
        if let Some(t) = self.task(id).cloned() {
            self.edit = Some(Edit::from(&t));
            if self.view != View::Settings && self.search.trim().is_empty() {
                self.view = view_of(&t, self.now());
            }
        }
    }

    fn apply(&mut self, ops: Vec<Op>) {
        if ops.is_empty() {
            return;
        }
        let Some(repo) = self.repo.as_mut() else { return };
        for op in ops {
            let r = match op {
                Op::Status(id, s) => repo.set_status(id, s),
                Op::Priority(id, p) => repo.set_priority(id, p),
                Op::Action(id, a) => {
                    self.reminders.retain(|n| !matches!(n, Notice::Task { id: nid, .. } if *nid == id));
                    match a {
                        Action::Done => repo.set_status(id, Status::Done),
                        Action::Snooze15 => repo.snooze_minutes(id, 15),
                        Action::Snooze60 => repo.snooze_minutes(id, 60),
                        Action::Tomorrow => repo.snooze_tomorrow(id),
                    }
                }
                Op::TitleDesc(id, t, d) => repo.set_title_description(id, &t, Some(&d)),
                Op::Due(id, due) => {
                    // An explicit due-date edit re-anchors the repeat rule's time of day.
                    let res = repo.set_due(id, due);
                    if let (Ok(()), Some(d), Ok(t)) = (&res, due, repo.get(id)) {
                        if let Some(mut rule) = t.rrule.as_deref().and_then(|r| Rule::parse(r).ok()) {
                            let l = tasker_core::time::to_local(d, &Local);
                            use chrono::Timelike;
                            rule.hour = l.hour();
                            rule.minute = l.minute();
                            let _ = repo.set_rrule(id, Some(rule.to_string()));
                        }
                    }
                    res
                }
                Op::Rule(id, r) => repo.set_rrule(id, r),
                Op::Defer(id, d) => repo.set_defer_until(id, d),
                Op::AskDelete(id) => {
                    self.confirm_delete = Some(id);
                    Ok(())
                }
                Op::Delete(id) => {
                    self.confirm_delete = None;
                    repo.delete(id)
                }
            };
            if let Err(e) = r {
                self.status_line = Some(self.i.ta("settings-error", &[("msg", e.to_string().into())]));
                if let Some(ed) = &mut self.edit {
                    ed.rule_err = Some(e.to_string());
                }
            }
        }
        self.changed();
    }

    // ---- window management ------------------------------------------------------------------

    fn show_window(&mut self, ctx: &egui::Context) {
        if self.reminder.is_some() {
            self.leave_reminder(ctx, true);
        }
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        self.visible = true;
    }

    fn hide_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        self.visible = false;
    }

    fn enter_reminder(&mut self, ctx: &egui::Context) {
        if self.reminder.is_some() {
            return;
        }
        let (inner, monitor) = ctx.input(|i| (i.viewport().inner_rect, i.viewport().monitor_size));
        self.reminder = Some(Saved { was_visible: self.visible, inner: if self.visible { inner } else { None } });
        let size = egui::vec2(440.0, 210.0);
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        if let Some(m) = monitor {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(m.x - size.x - 24.0, m.y - size.y - 90.0)));
        }
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
        self.visible = true;
    }

    fn leave_reminder(&mut self, ctx: &egui::Context, show_main: bool) {
        let Some(s) = self.reminder.take() else { return };
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        match s.inner {
            Some(r) => {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(r.size()));
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(r.min - egui::vec2(0.0, 30.0)));
            }
            None => ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(1000.0, 640.0))),
        }
        if !(show_main || s.was_visible) {
            self.hide_window(ctx);
        }
    }

    // ---- messages from other threads --------------------------------------------------------

    fn drain(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Show => self.show_window(ctx),
                Msg::FocusQuickAdd => {
                    self.show_window(ctx);
                    if self.view == View::Settings {
                        self.view = View::Today;
                    }
                    self.focus_quick = true;
                }
                Msg::OpenTask(id) => {
                    self.show_window(ctx);
                    self.reload();
                    self.search.clear();
                    self.select(id);
                }
                Msg::Notices(list) => self.on_notices(ctx, list),
                Msg::Action(id, a) => self.apply(vec![Op::Action(id, a)]),
                Msg::DataChanged => self.changed(),
                Msg::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }

    fn on_notices(&mut self, ctx: &egui::Context, list: Vec<Notice>) {
        self.reload();
        if self.screenshot.is_some() && !self.reminder_shot {
            return; // screenshots of the main window: no pop-ups
        }
        let labels = ActionLabels::new(&self.i);
        let buttons_in_os = self.platform.notifications_have_actions();
        for n in list {
            let note = crate::notify::os_note(&self.i, &self.fmt, &n, self.prefs.pre_min);
            self.platform.notify(note, &labels, &self.hub);
            let wants_window = match &n {
                Notice::Task { kind: NotifyKind::Return, .. } => false,
                Notice::Task { .. } => !buttons_in_os,
                Notice::Summary { .. } => true,
            };
            if wants_window {
                if let Notice::Task { id, .. } = &n {
                    self.reminders.retain(|o| !matches!(o, Notice::Task { id: oid, .. } if oid == id));
                }
                self.reminders.push(n);
            }
        }
        if !self.reminders.is_empty() {
            self.enter_reminder(ctx);
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = if self.overdue > 0 {
            format!("{} — {}", platform::app_name(), self.i.tn("overdue-count", self.overdue as i64))
        } else {
            platform::app_name().to_string()
        };
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    // ---- screens ----------------------------------------------------------------------------

    fn ui_db_broken(&mut self, ui: &mut egui::Ui) {
        let msg = self.db_error.clone().unwrap_or_default();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(RichText::new(self.i.t("db-broken-title")).color(OVERDUE));
            ui.label(self.i.ta("db-broken-text", &[("msg", msg.clone().into())]));
            ui.label(RichText::new(self.paths.db.display().to_string()).monospace());
            ui.add_space(12.0);
            let backup = latest_backup(&self.paths.backups);
            let mut retry = false;
            match &backup {
                Some(b) => {
                    let name = b.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    if ui.button(self.i.ta("db-restore", &[("file", name.into())])).clicked() {
                        set_aside_broken(&self.paths);
                        if let Err(e) = std::fs::copy(b, &self.paths.db) {
                            self.db_error = Some(e.to_string());
                        } else {
                            retry = true;
                        }
                    }
                }
                None => {
                    ui.label(self.i.t("db-no-backup"));
                }
            }
            if ui.button(self.i.t("db-start-empty")).clicked() {
                set_aside_broken(&self.paths);
                retry = true;
            }
            if ui.button(self.i.t("settings-open-folder")).clicked() {
                platform::open_folder(&self.paths.data);
            }
            if retry {
                match open_db(&self.paths) {
                    Ok(r) => {
                        self.repo = Some(r);
                        self.db_error = None;
                        self.after_db_open();
                    }
                    Err(e) => self.db_error = Some(e),
                }
            }
        });
    }

    fn ui_reminder(&mut self, ui: &mut egui::Ui) {
        let mut ops = vec![];
        let mut open: Option<Option<i64>> = None;
        let mut dismiss = false;
        let total = self.reminders.len();
        egui::CentralPanel::default().show(ui, |ui| {
            let Some(n) = self.reminders.first().cloned() else { return };
            if total > 1 {
                ui.small(self.i.ta("reminder-counter", &[("i", 1.into()), ("n", (total as i64).into())]));
            }
            match n {
                Notice::Task { id, title, kind, due_at } => {
                    let overdue = due_at.is_some_and(|d| d < self.now());
                    ui.heading(RichText::new(&title).strong().color(if overdue { OVERDUE } else { ui.visuals().text_color() }));
                    let mut line = crate::notify::kind_text(&self.i, kind, self.prefs.pre_min);
                    if let Some(d) = due_at {
                        line = format!("{line} · {}", self.fmt.due_label(&self.i, d));
                    }
                    ui.label(line);
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        for (a, label) in ActionLabels::new(&self.i).pairs() {
                            if ui.button(label).clicked() {
                                ops.push(Op::Action(id, a));
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button(self.i.t("action-open")).clicked() {
                            open = Some(Some(id));
                        }
                        if ui.button(self.i.t("action-dismiss")).clicked() {
                            dismiss = true;
                        }
                    });
                }
                Notice::Summary { titles } => {
                    ui.heading(RichText::new(self.i.tn("notify-summary-title", titles.len() as i64)).color(OVERDUE));
                    for t in titles.iter().take(4) {
                        ui.label(format!("• {t}"));
                    }
                    if titles.len() > 4 {
                        ui.weak(format!("… +{}", titles.len() - 4));
                    }
                    ui.horizontal(|ui| {
                        if ui.button(self.i.t("action-open")).clicked() {
                            open = Some(None);
                        }
                        if ui.button(self.i.t("action-dismiss")).clicked() {
                            dismiss = true;
                        }
                    });
                }
            }
        });
        let ctx = ui.ctx().clone();
        if dismiss && !self.reminders.is_empty() {
            self.reminders.remove(0);
        }
        if let Some(target) = open {
            self.reminders.clear();
            self.leave_reminder(&ctx, true);
            self.show_window(&ctx);
            match target {
                Some(id) => self.select(id),
                None => self.view = View::Today,
            }
        }
        self.apply(ops);
        if self.reminders.is_empty() && self.reminder.is_some() {
            self.leave_reminder(&ctx, false);
        }
    }

    fn quick_add(&mut self) {
        let text = self.quick.trim().to_string();
        if text.is_empty() {
            return;
        }
        let Some(repo) = self.repo.as_mut() else { return };
        let kw = self.i.keywords();
        match tasker_core::parse::parse(&text, &kw, repo.now(), &Local) {
            Ok(p) => {
                let r = repo.create(NewTask { title: p.title, priority: p.priority, due_at: p.due_at, ..Default::default() });
                match r {
                    Ok(t) => {
                        self.quick.clear();
                        self.quick_err = None;
                        let id = t.id;
                        self.changed();
                        self.search.clear();
                        self.select(id);
                    }
                    Err(e) => self.quick_err = Some(e.to_string()),
                }
            }
            Err(tasker_core::parse::ParseError::EmptyTitle) => self.quick_err = Some(self.i.t("quick-add-error-title")),
            Err(tasker_core::parse::ParseError::BadDate(expr)) => {
                self.quick_err = Some(self.i.ta("quick-add-error-date", &[("expr", expr.into())]))
            }
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) -> Vec<Op> {
        let mut ops = vec![];
        let typing = ctx.egui_wants_keyboard_input();
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND, Key::N) {
                self.focus_quick = true;
            }
            if i.consume_key(Modifiers::COMMAND, Key::F) {
                self.focus_search = true;
            }
            let Some(id) = self.selected else { return };
            if typing {
                return;
            }
            if i.consume_key(Modifiers::COMMAND, Key::D) {
                ops.push(Op::Action(id, Action::Done));
            }
            for (k, p) in [
                (Key::Num1, Some(Priority::High)),
                (Key::Num2, Some(Priority::Medium)),
                (Key::Num3, Some(Priority::Low)),
                (Key::Num0, None),
            ] {
                if i.consume_key(Modifiers::COMMAND, k) {
                    ops.push(Op::Priority(id, p));
                }
            }
            if i.consume_key(Modifiers::NONE, Key::Delete) {
                ops.push(Op::AskDelete(id));
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                self.selected = None;
                self.edit = None;
            }
        });
        ops
    }

    fn ui_main(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut ops = self.shortcuts(&ctx);
        let now = self.now();

        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let search_w = 220.0;
                let w = (ui.available_width() - search_w - 16.0).max(200.0);
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.quick).hint_text(self.i.t("quick-add-hint")).desired_width(w).char_limit(400),
                );
                crate::textmenu::attach(&r, &mut self.quick, &self.menu, false);
                if self.focus_quick {
                    r.request_focus();
                    self.focus_quick = false;
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.quick_add();
                    r.request_focus();
                }
                let s = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(self.i.t("search-hint")).desired_width(search_w));
                crate::textmenu::attach(&s, &mut self.search, &self.menu, false);
                if self.focus_search {
                    s.request_focus();
                    self.focus_search = false;
                }
            });
            if let Some(e) = &self.quick_err {
                ui.colored_label(OVERDUE, e);
            }
            ui.add_space(4.0);
        });

        egui::Panel::left("views").resizable(false).default_size(190.0).show(ui, |ui| {
            ui.add_space(6.0);
            for (v, key) in VIEWS {
                let n = self.tasks.iter().filter(|t| view_of(t, now) == v).count();
                let mut text = RichText::new(format!("{}  {}", self.i.t(key), if n > 0 { n.to_string() } else { String::new() }));
                if v == View::Today && self.overdue > 0 {
                    text = RichText::new(format!("{}  {}", self.i.t(key), n)).color(OVERDUE).strong();
                }
                if ui.add(egui::Button::selectable(self.view == v && self.search.trim().is_empty(), text)).clicked() {
                    self.view = v;
                    self.search.clear();
                }
            }
            ui.separator();
            if ui.add(egui::Button::selectable(self.view == View::Settings, self.i.t("view-settings"))).clicked() {
                self.view = View::Settings;
            }
            if self.overdue > 0 {
                ui.add_space(12.0);
                ui.colored_label(OVERDUE, self.i.tn("overdue-count", self.overdue as i64));
            }
        });

        let show_editor = self.view != View::Settings && self.edit.is_some();
        if show_editor {
            egui::Panel::right("editor").resizable(true).default_size(360.0).show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.ui_editor(ui, &mut ops));
            });
        }

        egui::CentralPanel::default().show(ui, |ui| {
            if self.view == View::Settings && self.search.trim().is_empty() {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.ui_settings(ui));
            } else {
                self.ui_list(ui, now, &mut ops);
            }
        });

        if let Some(id) = self.confirm_delete {
            let title = self.task(id).map(|t| t.title.clone()).unwrap_or_default();
            egui::Modal::new(egui::Id::new("confirm-delete")).show(&ctx, |ui| {
                ui.label(RichText::new(title).strong());
                ui.label(self.i.t("action-delete-confirm"));
                ui.horizontal(|ui| {
                    if ui.button(RichText::new(self.i.t("action-delete")).color(OVERDUE)).clicked() {
                        ops.push(Op::Delete(id));
                    }
                    if ui.button(self.i.t("action-cancel")).clicked() {
                        self.confirm_delete = None;
                    }
                });
            });
        }
        self.apply(ops);
    }

    fn ui_list(&mut self, ui: &mut egui::Ui, now: Ts, ops: &mut Vec<Op>) {
        let searching = !self.search.trim().is_empty();
        let mut rows: Vec<&Task> = if searching {
            self.tasks.iter().filter(|t| matches(t, &self.search)).collect()
        } else {
            self.tasks.iter().filter(|t| view_of(t, now) == self.view).collect()
        };
        sort_tasks(&mut rows, if searching { View::Upcoming } else { self.view }, now);
        if rows.is_empty() {
            ui.add_space(20.0);
            ui.weak(self.i.t("view-empty"));
            return;
        }
        let mut select = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for t in rows {
                let overdue = t.is_overdue(now);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("●").color(priority_color(t.priority)));
                    let mut title = RichText::new(&t.title);
                    if overdue {
                        title = title.color(OVERDUE).strong();
                    }
                    if t.status.is_closed() {
                        title = title.strikethrough().weak();
                    }
                    let resp = ui.add(egui::Button::selectable(self.selected == Some(t.id), title).truncate());
                    if resp.clicked() {
                        select = Some(t.id);
                    }
                    resp.context_menu(|ui| self.task_menu(ui, t, ops));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(d) = t.due_at {
                            let label = if overdue {
                                format!("{} · {}", self.i.t("due-overdue"), self.fmt.due_label(&self.i, d))
                            } else {
                                self.fmt.due_label(&self.i, d)
                            };
                            ui.label(RichText::new(label).color(if overdue { OVERDUE } else { ui.visuals().weak_text_color() }));
                        }
                        if t.rrule.is_some() {
                            ui.weak(self.i.t("field-repeat"));
                        }
                        if !matches!(t.status, Status::Todo) {
                            ui.weak(self.i.t(&status_key(t.status)));
                        }
                    });
                });
            }
        });
        if let Some(id) = select {
            self.selected = Some(id);
            if let Some(t) = self.task(id).cloned() {
                self.edit = Some(Edit::from(&t));
            }
        }
    }

    fn task_menu(&self, ui: &mut egui::Ui, t: &Task, ops: &mut Vec<Op>) {
        if t.status != Status::Done && ui.button(self.i.t("action-done")).clicked() {
            ops.push(Op::Action(t.id, Action::Done));
            ui.close();
        }
        ui.menu_button(self.i.t("action-set-status"), |ui| {
            for s in Status::ALL {
                if ui.add(egui::Button::selectable(t.status == s, self.i.t(&status_key(s)))).clicked() {
                    ops.push(Op::Status(t.id, s));
                    ui.close();
                }
            }
        });
        ui.menu_button(self.i.t("action-set-priority"), |ui| {
            for p in [Some(Priority::High), Some(Priority::Medium), Some(Priority::Low), None] {
                if ui.add(egui::Button::selectable(t.priority == p, self.i.t(priority_key(p)))).clicked() {
                    ops.push(Op::Priority(t.id, p));
                    ui.close();
                }
            }
        });
        ui.separator();
        for (a, label) in [
            (Action::Snooze15, self.i.t("action-snooze-15")),
            (Action::Snooze60, self.i.t("action-snooze-60")),
            (Action::Tomorrow, self.i.t("action-snooze-tomorrow")),
        ] {
            if ui.button(label).clicked() {
                ops.push(Op::Action(t.id, a));
                ui.close();
            }
        }
        ui.separator();
        if ui.button(RichText::new(self.i.t("action-delete")).color(OVERDUE)).clicked() {
            ops.push(Op::AskDelete(t.id));
            ui.close();
        }
    }

    fn ui_editor(&mut self, ui: &mut egui::Ui, ops: &mut Vec<Op>) {
        let Some(id) = self.selected else { return };
        let Some(task) = self.task(id).cloned() else { return };
        let i = &self.i;
        let fmt = self.fmt.clone();
        let first_sunday = self.prefs.first_sunday;
        let menu = &self.menu;
        let Some(e) = self.edit.as_mut() else { return };
        ui.horizontal(|ui| {
            ui.strong(i.t("field-title"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("×").on_hover_text(i.t("action-close")).clicked() {
                    self.selected = None;
                }
            });
        });
        let r = ui.add(egui::TextEdit::singleline(&mut e.title).desired_width(f32::INFINITY).char_limit(200));
        crate::textmenu::attach(&r, &mut e.title, menu, false);
        ui.label(i.t("field-description"));
        let r = ui.add(egui::TextEdit::multiline(&mut e.desc).desired_width(f32::INFINITY).desired_rows(4));
        crate::textmenu::attach(&r, &mut e.desc, menu, true);
        let dirty = e.title.trim() != task.title || e.desc != task.description.clone().unwrap_or_default();
        if ui.add_enabled(dirty, egui::Button::new(i.t("action-save"))).clicked() {
            ops.push(Op::TitleDesc(id, e.title.clone(), e.desc.clone()));
        }
        ui.separator();

        egui::Grid::new("fields").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label(i.t("field-status"));
            let mut st = task.status;
            egui::ComboBox::from_id_salt("status").selected_text(i.t(&status_key(st))).show_ui(ui, |ui| {
                for s in Status::ALL {
                    ui.selectable_value(&mut st, s, i.t(&status_key(s)));
                }
            });
            if st != task.status {
                ops.push(Op::Status(id, st));
            }
            ui.end_row();

            ui.label(i.t("field-priority"));
            let mut pr = task.priority;
            egui::ComboBox::from_id_salt("priority").selected_text(i.t(priority_key(pr))).show_ui(ui, |ui| {
                for p in [Some(Priority::High), Some(Priority::Medium), Some(Priority::Low), None] {
                    ui.selectable_value(&mut pr, p, i.t(priority_key(p)));
                }
            });
            if pr != task.priority {
                ops.push(Op::Priority(id, pr));
            }
            ui.end_row();

            ui.label(i.t("field-due"));
            ui.vertical(|ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut e.due).hint_text(i.t("field-due-hint")).desired_width(200.0));
                crate::textmenu::attach(&r, &mut e.due, menu, false);
                let enter = r.lost_focus() && ui.input(|inp| inp.key_pressed(Key::Enter));
                ui.horizontal(|ui| {
                    if enter || ui.small_button(i.t("action-save")).clicked() {
                        if e.due.trim().is_empty() {
                            ops.push(Op::Due(id, None));
                        } else {
                            match tasker_core::parse::parse_date(&e.due, &i.keywords(), tasker_core::time::now(), &Local) {
                                Some(t) => ops.push(Op::Due(id, Some(t))),
                                None => e.due_err = true,
                            }
                        }
                    }
                    if task.due_at.is_some() && ui.small_button(i.t("due-clear")).clicked() {
                        ops.push(Op::Due(id, None));
                    }
                });
                if e.due_err {
                    ui.colored_label(OVERDUE, i.t("due-invalid"));
                } else if let Some(d) = task.due_at {
                    ui.weak(fmt.due_label(i, d));
                } else {
                    ui.weak(i.t("due-none"));
                }
            });
            ui.end_row();

            if task.status == Status::Postponed {
                ui.label(i.t("field-return"));
                ui.vertical(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut e.defer).hint_text(i.t("field-due-hint")).desired_width(200.0));
                    crate::textmenu::attach(&r, &mut e.defer, menu, false);
                    if r.lost_focus() && ui.input(|inp| inp.key_pressed(Key::Enter)) {
                        if e.defer.trim().is_empty() {
                            ops.push(Op::Defer(id, None));
                        } else {
                            match tasker_core::parse::parse_date(&e.defer, &i.keywords(), tasker_core::time::now(), &Local) {
                                Some(t) => ops.push(Op::Defer(id, Some(t))),
                                None => e.defer_err = true,
                            }
                        }
                    }
                    if e.defer_err {
                        ui.colored_label(OVERDUE, i.t("due-invalid"));
                    } else if let Some(d) = task.defer_until {
                        ui.weak(fmt.date_time(d));
                    }
                });
                ui.end_row();
            }
        });

        ui.separator();
        ui.strong(i.t("field-repeat"));
        let before = (e.kind, e.interval, e.days);
        egui::ComboBox::from_id_salt("rule")
            .selected_text(i.t(RULE_KINDS.iter().find(|(k, _)| *k == e.kind).map(|(_, s)| *s).unwrap_or("repeat-none")))
            .show_ui(ui, |ui| {
                for (k, key) in RULE_KINDS {
                    ui.selectable_value(&mut e.kind, k, i.t(key));
                }
            });
        let unit = match e.kind {
            RuleKind::Daily => Some("day"),
            RuleKind::Weekly => Some("week"),
            RuleKind::Monthly | RuleKind::MonthlyLast => Some("month"),
            RuleKind::Yearly => Some("year"),
            _ => None,
        };
        if let Some(unit) = unit {
            ui.horizontal(|ui| {
                ui.label(i.t("repeat-interval"));
                ui.add(egui::DragValue::new(&mut e.interval).range(1..=365));
                ui.label(i.ta("repeat-unit", &[("unit", unit.into()), ("n", (e.interval as i64).into())]));
            });
        }
        if e.kind == RuleKind::Weekly {
            ui.horizontal_wrapped(|ui| {
                for d in week(first_sunday) {
                    let idx = d.num_days_from_monday() as usize;
                    ui.checkbox(&mut e.days[idx], i.t(weekday_key(d)));
                }
            });
        }
        let rule_changed = (e.kind, e.interval, e.days) != before;
        if rule_changed {
            e.rule_err = None;
        }
        let current = task.rrule.clone();
        let wanted = task.due_at.and_then(|d| e.rule(d)).map(|r| r.to_string());
        let differs = if e.kind == RuleKind::None { current.is_some() } else { wanted != current };
        if differs {
            if task.due_at.is_none() && e.kind != RuleKind::None {
                ui.colored_label(OVERDUE, i.t("repeat-needs-due"));
            } else if ui.button(i.t("repeat-apply")).clicked() {
                ops.push(Op::Rule(id, wanted));
            }
        }
        if let Some(err) = &e.rule_err {
            ui.colored_label(OVERDUE, err);
        }

        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (a, label) in ActionLabels::new(i).pairs() {
                if ui.button(label).clicked() {
                    ops.push(Op::Action(id, a));
                }
            }
        });
        ui.separator();
        ui.weak(format!("{}: {}", i.t("field-created"), fmt.date_time(task.created_at)));
        ui.weak(format!("{}: {}", i.t("field-updated"), fmt.date_time(task.updated_at)));
        if let Some(c) = task.completed_at {
            ui.weak(format!("{}: {}", i.t("field-completed"), fmt.date_time(c)));
        }
        if let Some(repo) = &self.repo {
            egui::CollapsingHeader::new(i.t("field-history")).id_salt("history").show(ui, |ui| {
                for ev in repo.events(id).unwrap_or_default().iter().rev() {
                    let show = |v: &Option<String>| -> String {
                        let Some(v) = v else { return "—".into() };
                        match ev.kind {
                            EventKind::Status => Status::from_key(v).map(|s| i.t(&status_key(s))).unwrap_or(v.clone()),
                            EventKind::Due | EventKind::OccurrenceDone => v.parse().map(|t| fmt.date_time(t)).unwrap_or(v.clone()),
                            EventKind::Priority => i.t(priority_key(v.parse().ok().and_then(Priority::from_i64))),
                            _ => v.clone(),
                        }
                    };
                    let what = match ev.kind {
                        EventKind::Created => i.t("event-created"),
                        EventKind::Edited => i.t("event-edited"),
                        EventKind::Status => i.t("event-status"),
                        EventKind::Due => i.t("event-due"),
                        EventKind::Priority => i.t("event-priority"),
                        EventKind::OccurrenceDone => i.t("event-occurrence_done"),
                    };
                    let detail = match ev.kind {
                        EventKind::Created => String::new(),
                        _ => format!(": {} → {}", show(&ev.old_val), show(&ev.new_val)),
                    };
                    ui.small(format!("{} — {what}{detail}", fmt.date_time(ev.at)));
                }
            });
        }
        ui.add_space(8.0);
        if ui.button(RichText::new(i.t("action-delete")).color(OVERDUE)).clicked() {
            ops.push(Op::AskDelete(id));
        }
        if self.selected.is_none() {
            self.edit = None;
        }
    }

    fn ui_settings(&mut self, ui: &mut egui::Ui) {
        let mut p = self.prefs.clone();
        let i = &self.i;
        ui.heading(i.t("view-settings"));
        ui.add_space(6.0);
        egui::Grid::new("settings").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
            ui.label(i.t("settings-language"));
            let langs = [
                ("system", i.t("settings-language-system")),
                ("en", Lang::En.native_name().into()),
                ("ru", Lang::Ru.native_name().into()),
                ("sr", Lang::SrLatn.native_name().into()),
                ("zh", Lang::Zh.native_name().into()),
            ];
            let current = langs.iter().find(|(k, _)| *k == p.lang).map(|(_, n)| n.clone()).unwrap_or_default();
            egui::ComboBox::from_id_salt("lang").selected_text(current).show_ui(ui, |ui| {
                for (k, name) in &langs {
                    ui.selectable_value(&mut p.lang, k.to_string(), name.as_str());
                }
            });
            ui.end_row();

            ui.label(i.t("settings-serbian-script"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut p.sr_cyrillic, false, i.t("settings-script-latin"));
                ui.radio_value(&mut p.sr_cyrillic, true, i.t("settings-script-cyrillic"));
            });
            ui.end_row();

            ui.label(i.t("settings-first-day"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut p.first_sunday, false, i.t("settings-week-monday"));
                ui.radio_value(&mut p.first_sunday, true, i.t("settings-week-sunday"));
            });
            ui.end_row();

            ui.label("");
            ui.vertical(|ui| {
                ui.checkbox(&mut p.autostart, i.t("settings-autostart"));
                if platform::package().is_some() {
                    // Store version: Windows owns the switch once the user has touched it there
                    ui.horizontal_wrapped(|ui| {
                        ui.weak(i.t("settings-autostart-windows"));
                        if ui.small_button(i.t("settings-autostart-open")).clicked() {
                            platform::open_startup_settings();
                        }
                    });
                }
            });
            ui.end_row();

            ui.label(i.t("settings-pre-remind"));
            ui.horizontal(|ui| {
                let mut on = p.pre_min > 0;
                if ui.checkbox(&mut on, "").changed() {
                    p.pre_min = if on { 10 } else { 0 };
                }
                if on {
                    ui.add(egui::DragValue::new(&mut p.pre_min).range(1..=1440));
                    ui.label(i.t("settings-pre-remind-minutes"));
                }
            });
            ui.end_row();

            ui.label(i.t("settings-repeat-every"));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut p.repeat_every).range(1..=1440).suffix(format!(" {}", i.t("settings-minutes"))));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut p.repeat_max).range(0..=20));
                ui.label(i.t("settings-repeat-max"));
            });
            ui.end_row();

            ui.label(i.t("settings-hotkey"));
            ui.vertical(|ui| {
                if self.platform.hotkey_available() {
                    ui.horizontal(|ui| {
                        let r = ui.add(egui::TextEdit::singleline(&mut self.hotkey_text).desired_width(160.0));
                        crate::textmenu::attach(&r, &mut self.hotkey_text, &self.menu, false);
                        if ui.button(i.t("action-save")).clicked() {
                            match self.platform.set_hotkey(&self.hotkey_text) {
                                Ok(()) => {
                                    p.hotkey = self.hotkey_text.trim().to_string();
                                    self.hotkey_err = None;
                                }
                                Err(e) => {
                                    self.hotkey_err = Some(format!("{} ({e})", i.t("settings-hotkey-invalid")));
                                    let _ = self.platform.set_hotkey(&p.hotkey);
                                }
                            }
                        }
                    });
                    if let Some(e) = &self.hotkey_err {
                        ui.colored_label(OVERDUE, e);
                    }
                } else {
                    ui.label(i.t("settings-hotkey-unavailable"));
                }
            });
            ui.end_row();

            ui.label("");
            ui.vertical(|ui| {
                ui.checkbox(&mut p.close_exits, i.t("settings-close-exits"));
                if !self.platform.tray_available() {
                    ui.weak(i.t("settings-no-tray"));
                }
            });
            ui.end_row();
        });

        ui.add_space(12.0);
        ui.heading(self.i.t("settings-data"));
        let mut msg = None;
        let (l_exp, l_bak, l_open) = (self.i.t("settings-export"), self.i.t("settings-backup-now"), self.i.t("settings-open-folder"));
        ui.horizontal_wrapped(|ui| {
            if ui.button(l_exp).clicked() {
                msg = Some(self.export());
            }
            if ui.button(l_bak).clicked() {
                msg = Some(self.backup_now());
            }
            if ui.button(l_open).clicked() {
                platform::open_folder(&self.paths.data);
            }
        });
        ui.add_space(6.0);
        ui.label(self.i.t("settings-import-path"));
        let r = ui.add(egui::TextEdit::singleline(&mut self.import_path).desired_width(f32::INFINITY));
        crate::textmenu::attach(&r, &mut self.import_path, &self.menu, false);
        ui.checkbox(&mut self.import_ok, self.i.t("settings-import-confirm"));
        if ui.add_enabled(self.import_ok && !self.import_path.trim().is_empty(), egui::Button::new(self.i.t("settings-import"))).clicked() {
            msg = Some(self.import());
        }
        if let Some(m) = msg {
            self.status_line = Some(m);
        }
        if let Some(s) = &self.status_line {
            ui.add_space(6.0);
            ui.label(s);
        }
        ui.add_space(12.0);
        ui.weak(format!("{} {} · GPL-3.0-or-later · {}", platform::app_name(), env!("CARGO_PKG_VERSION"), self.paths.db.display()));

        if p != self.prefs {
            self.apply_prefs(p);
        }
    }

    fn apply_prefs(&mut self, p: Prefs) {
        let old = std::mem::replace(&mut self.prefs, p);
        if let Some(repo) = self.repo.as_mut() {
            self.prefs.save(repo);
            if old.notify_config() != self.prefs.notify_config() {
                *self.cfg.lock().unwrap() = self.prefs.notify_config();
                let _ = repo.set_config(self.prefs.notify_config());
            }
        }
        if old.autostart != self.prefs.autostart {
            match platform::set_autostart(self.prefs.autostart) {
                Ok(()) => {}
                Err(e) if e == platform::AUTOSTART_BLOCKED => {
                    self.status_line = Some(self.i.t("settings-autostart-blocked"));
                    self.prefs.autostart = false;
                    if let Some(repo) = self.repo.as_mut() {
                        self.prefs.save(repo);
                    }
                }
                Err(e) => self.status_line = Some(self.i.ta("settings-error", &[("msg", e.into())])),
            }
        }
        if old.lang() != self.prefs.lang() {
            self.i = I18n::new(self.prefs.lang());
            self.menu = Self::menu_labels(&self.i);
            self.title.clear();
        }
        self.changed();
    }

    fn export(&mut self) -> String {
        let Some(repo) = &self.repo else { return String::new() };
        let name = format!("tasker-export-{}.json", tasker_core::time::to_local(repo.now(), &Local).format("%Y%m%d-%H%M"));
        let path = self.paths.exports.join(name);
        let r = repo.export_json().map_err(|e| e.to_string()).and_then(|j| std::fs::write(&path, j).map_err(|e| e.to_string()));
        match r {
            Ok(()) => {
                self.import_path = path.display().to_string();
                self.i.ta("settings-exported", &[("path", path.display().to_string().into())])
            }
            Err(e) => self.i.ta("settings-error", &[("msg", e.into())]),
        }
    }

    fn backup_now(&mut self) -> String {
        let Some(repo) = &self.repo else { return String::new() };
        let path =
            self.paths.backups.join(format!("manual-{}.db", tasker_core::time::to_local(repo.now(), &Local).format("%Y%m%d-%H%M%S")));
        match repo.backup_to(&path) {
            Ok(()) => self.i.ta("settings-backed-up", &[("path", path.display().to_string().into())]),
            Err(e) => self.i.ta("settings-error", &[("msg", e.to_string().into())]),
        }
    }

    fn import(&mut self) -> String {
        let path = PathBuf::from(self.import_path.trim().trim_matches('"'));
        let json = match std::fs::read_to_string(&path) {
            Ok(j) => j,
            Err(e) => return self.i.ta("settings-error", &[("msg", e.to_string().into())]),
        };
        let backup = self.backup_now();
        tracing::info!("before import: {backup}");
        let Some(repo) = self.repo.as_mut() else { return String::new() };
        let r = repo.import_json(&json);
        self.import_ok = false;
        self.selected = None;
        self.edit = None;
        self.changed();
        match r {
            Ok(n) => self.i.tn("settings-imported", n as i64),
            Err(e) => self.i.ta("settings-error", &[("msg", e.to_string().into())]),
        }
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some((path, _, frames)) = &mut self.screenshot else { return };
        *frames += 1;
        if *frames == 1 {
            if let Some(t) = crate::STARTED.get() {
                println!("first frame after {} ms", t.elapsed().as_millis());
            }
        }
        if *frames == 12 {
            let path = path.clone();
            let hub = self.hub.clone();
            ctx.request_screenshot(move |img| {
                let [w, h] = img.size;
                let mut rgba = Vec::with_capacity(w * h * 4);
                for p in &img.pixels {
                    rgba.extend(p.to_array());
                }
                let png = crate::icon::png_rect(w as u32, h as u32, &rgba);
                if let Err(e) = std::fs::write(&path, png) {
                    eprintln!("screenshot: {e}");
                }
                println!("screenshot written: {}", path.display());
                hub.send(Msg::Quit);
            });
        }
        if *frames < 40 {
            ctx.request_repaint();
        }
    }
}

fn open_db(paths: &Paths) -> Result<Repo<Local>, String> {
    let r = Repo::open(&paths.db, Local).map_err(|e| e.to_string())?;
    if !r.integrity_ok() {
        return Err("PRAGMA quick_check failed".into());
    }
    Ok(r)
}

/// Keep a damaged database next to the new one instead of deleting it.
fn set_aside_broken(paths: &Paths) {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    for suffix in ["", "-wal", "-shm"] {
        let f = PathBuf::from(format!("{}{suffix}", paths.db.display()));
        if f.exists() {
            let _ = std::fs::rename(&f, format!("{}.broken-{stamp}{suffix}", paths.db.display()));
        }
    }
}

impl eframe::App for TaskerApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frames += 1;
        if matches!(self.frames, 1 | 2 | 10 | 100) {
            tracing::info!("frame {} at {} ms", self.frames, crate::STARTED.get().map(|t| t.elapsed().as_millis()).unwrap_or(0));
        }
        self.drain(ctx);
        self.update_title(ctx);
        if self.visible {
            // overdue highlighting follows the clock
            ctx.request_repaint_after(Duration::from_secs(30));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            if self.reminder.is_some() {
                self.reminders.clear();
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.leave_reminder(&ctx, false);
            } else if !self.prefs.close_exits {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.hide_window(&ctx);
            }
        }
        if self.db_error.is_some() {
            self.ui_db_broken(ui);
        } else if self.reminder.is_some() && !self.reminders.is_empty() {
            self.ui_reminder(ui);
        } else {
            if self.reminder.is_some() {
                self.leave_reminder(&ctx, false);
            }
            self.ui_main(ui);
        }
        self.handle_screenshot(&ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: i64, status: Status, due: Option<Ts>, pr: Option<Priority>) -> Task {
        Task {
            id,
            title: format!("t{id}"),
            description: None,
            status,
            priority: pr,
            due_at: due,
            defer_until: None,
            rrule: None,
            notified_cnt: 0,
            pre_notified: false,
            next_notify_at: None,
            created_at: id,
            updated_at: id,
            completed_at: None,
        }
    }

    #[test]
    fn views_and_sorting() {
        let now = tasker_core::time::now();
        let tasks = [
            t(1, Status::Todo, Some(now + 30 * 86_400), None),
            t(2, Status::Todo, Some(now - 3600), Some(Priority::Low)),
            t(3, Status::InProgress, None, Some(Priority::High)),
            t(4, Status::Todo, None, None),
            t(5, Status::Waiting, Some(now - 10), None),
            t(6, Status::Done, None, None),
            t(7, Status::Todo, Some(now - 7200), Some(Priority::High)),
        ];
        let views: Vec<View> = tasks.iter().map(|x| view_of(x, now)).collect();
        assert_eq!(views, [View::Upcoming, View::Today, View::Background, View::Background, View::OnHold, View::Done, View::Today]);
        let mut today: Vec<&Task> = tasks.iter().filter(|x| view_of(x, now) == View::Today).collect();
        sort_tasks(&mut today, View::Today, now);
        assert_eq!(today.iter().map(|x| x.id).collect::<Vec<_>>(), [7, 2], "overdue, then by due date");
        let mut bg: Vec<&Task> = tasks.iter().filter(|x| view_of(x, now) == View::Background).collect();
        sort_tasks(&mut bg, View::Background, now);
        assert_eq!(bg.iter().map(|x| x.id).collect::<Vec<_>>(), [3, 4], "priority first");
    }

    #[test]
    fn prefs_roundtrip_through_settings_table() {
        let repo = Repo::open_in_memory(Local).unwrap();
        assert_eq!(Prefs::load(&repo), Prefs::default());
        let p = Prefs { lang: "zh".into(), sr_cyrillic: true, pre_min: 0, repeat_max: 5, close_exits: true, ..Prefs::default() };
        p.save(&repo);
        let back = Prefs::load(&repo);
        assert_eq!(back, p);
        assert_eq!(back.notify_config().pre_remind_min, None);
        assert_eq!(back.lang(), Lang::Zh);
    }

    #[test]
    fn edit_state_reads_rules_back() {
        let due = tasker_core::time::now();
        let mut task = t(1, Status::Todo, Some(due), None);
        task.rrule = Some(Rule::weekdays(due, &Local).to_string());
        assert_eq!(Edit::from(&task).kind, RuleKind::Weekdays);
        task.rrule = Some(Rule::monthly(2, Some(-1), due, &Local).to_string());
        let e = Edit::from(&task);
        assert_eq!((e.kind, e.interval), (RuleKind::MonthlyLast, 2));
        assert_eq!(e.rule(due).unwrap().to_string(), task.rrule.clone().unwrap());
    }
}
