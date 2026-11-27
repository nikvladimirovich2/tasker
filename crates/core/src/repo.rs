//! SQLite storage: one file, WAL, schema versioned with `PRAGMA user_version`.

use std::path::{Path, PathBuf};

use chrono::{Duration, NaiveDateTime, TimeZone};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::model::{EventKind, Priority, Status, Task, TaskEvent};
use crate::rrule::Rule;
use crate::schedule::{next_notify, pre_reminder_spent, NotifyConfig, NotifyKind};
use crate::time::{from_local, to_local, Ts};

#[derive(Debug, thiserror::Error)]
pub enum RepoError {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("task {0} not found")]
    NotFound(i64),
    #[error("a repeating task needs a due date")]
    RecurringNeedsDue,
    #[error("invalid repeat rule: {0}")]
    BadRule(String),
    #[error("title must not be empty")]
    EmptyTitle,
    #[error("import file: {0}")]
    Import(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, RepoError>;

const SCHEMA_VERSION: i64 = 1;

const MIGRATION_1: &str = "
CREATE TABLE tasks (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    description TEXT,
    status TEXT NOT NULL DEFAULT 'todo',
    priority INTEGER,
    due_at INTEGER,
    defer_until INTEGER,
    rrule TEXT,
    notified_cnt INTEGER NOT NULL DEFAULT 0,
    pre_notified INTEGER NOT NULL DEFAULT 0,
    next_notify_at INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    completed_at INTEGER
);
CREATE INDEX idx_tasks_notify ON tasks(next_notify_at) WHERE next_notify_at IS NOT NULL;
CREATE TABLE task_events (
    id INTEGER PRIMARY KEY,
    task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    old_val TEXT,
    new_val TEXT
);
CREATE INDEX idx_events_task ON task_events(task_id);
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

const COLS: &str = "id, title, description, status, priority, due_at, defer_until, rrule, notified_cnt, \
                    pre_notified, next_notify_at, created_at, updated_at, completed_at";

fn row_task(r: &Row<'_>) -> rusqlite::Result<Task> {
    let status: String = r.get(3)?;
    Ok(Task {
        id: r.get(0)?,
        title: r.get(1)?,
        description: r.get(2)?,
        status: Status::from_key(&status).unwrap_or(Status::Todo),
        priority: r.get::<_, Option<i64>>(4)?.and_then(Priority::from_i64),
        due_at: r.get(5)?,
        defer_until: r.get(6)?,
        rrule: r.get(7)?,
        notified_cnt: r.get(8)?,
        pre_notified: r.get::<_, i64>(9)? != 0,
        next_notify_at: r.get(10)?,
        created_at: r.get(11)?,
        updated_at: r.get(12)?,
        completed_at: r.get(13)?,
    })
}

#[derive(Debug, Clone, Default)]
pub struct NewTask {
    pub title: String,
    pub description: Option<String>,
    pub status: Option<Status>,
    pub priority: Option<Priority>,
    pub due_at: Option<Ts>,
    pub rrule: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Export {
    pub format: String,
    pub version: i64,
    pub exported_at: Ts,
    pub tasks: Vec<Task>,
    pub events: Vec<TaskEvent>,
}

pub struct Repo<Tz: TimeZone> {
    conn: Connection,
    tz: Tz,
    cfg: NotifyConfig,
    clock: Box<dyn Fn() -> Ts + Send>,
}

impl<Tz: TimeZone> Repo<Tz> {
    pub fn open(path: &Path, tz: Tz) -> Result<Self> {
        Self::init(Connection::open(path)?, tz)
    }

    pub fn open_in_memory(tz: Tz) -> Result<Self> {
        Self::init(Connection::open_in_memory()?, tz)
    }

    fn init(conn: Connection, tz: Tz) -> Result<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        let _mode: String = conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=NORMAL;")?;
        let mut repo = Repo { conn, tz, cfg: NotifyConfig::default(), clock: Box::new(crate::time::now) };
        repo.migrate()?;
        Ok(repo)
    }

    fn migrate(&mut self) -> Result<()> {
        let v: i64 = self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if v < 1 {
            let tx = self.conn.transaction()?;
            tx.execute_batch(MIGRATION_1)?;
            tx.execute_batch("PRAGMA user_version = 1")?;
            tx.commit()?;
        }
        // future: if v < 2 { ... PRAGMA user_version = 2 }
        Ok(())
    }

    pub fn schema_version(&self) -> Result<i64> {
        Ok(self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    pub const SCHEMA_VERSION: i64 = SCHEMA_VERSION;

    /// `PRAGMA quick_check` == "ok".
    pub fn integrity_ok(&self) -> bool {
        self.conn.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0)).map(|s| s == "ok").unwrap_or(false)
    }

    pub fn set_clock(&mut self, clock: impl Fn() -> Ts + Send + 'static) {
        self.clock = Box::new(clock);
    }

    pub fn now(&self) -> Ts {
        (self.clock)()
    }

    pub fn tz(&self) -> &Tz {
        &self.tz
    }

    pub fn config(&self) -> NotifyConfig {
        self.cfg
    }

    /// Use these notification settings for future calculations without touching stored tasks
    /// (the scheduler's connection; the UI connection calls [`Repo::set_config`]).
    pub fn use_config(&mut self, cfg: NotifyConfig) {
        self.cfg = cfg;
    }

    /// Apply new notification settings and recompute every task's next notification.
    pub fn set_config(&mut self, cfg: NotifyConfig) -> Result<()> {
        self.cfg = cfg;
        let ids: Vec<i64> = self.conn.prepare("SELECT id FROM tasks")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        for id in ids {
            self.refresh_notify(id)?;
        }
        Ok(())
    }

    // ---- settings ----------------------------------------------------------------------------

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ---- reading -----------------------------------------------------------------------------

    pub fn get(&self, id: i64) -> Result<Task> {
        self.conn.query_row(&format!("SELECT {COLS} FROM tasks WHERE id = ?1"), [id], row_task).optional()?.ok_or(RepoError::NotFound(id))
    }

    pub fn list(&self) -> Result<Vec<Task>> {
        let mut st = self.conn.prepare(&format!("SELECT {COLS} FROM tasks ORDER BY id"))?;
        let rows = st.query_map([], row_task)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn events(&self, task_id: i64) -> Result<Vec<TaskEvent>> {
        let mut st =
            self.conn.prepare("SELECT id, task_id, at, kind, old_val, new_val FROM task_events WHERE task_id = ?1 ORDER BY at, id")?;
        let rows = st
            .query_map([task_id], |r| {
                let kind: String = r.get(3)?;
                Ok(TaskEvent {
                    id: r.get(0)?,
                    task_id: r.get(1)?,
                    at: r.get(2)?,
                    kind: EventKind::from_key(&kind).unwrap_or(EventKind::Edited),
                    old_val: r.get(4)?,
                    new_val: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    fn all_events(&self) -> Result<Vec<TaskEvent>> {
        let ids: Vec<i64> = self.list()?.into_iter().map(|t| t.id).collect();
        let mut out = Vec::new();
        for id in ids {
            out.extend(self.events(id)?);
        }
        Ok(out)
    }

    // ---- writing -----------------------------------------------------------------------------

    fn event(&self, task_id: i64, kind: EventKind, old: Option<String>, new: Option<String>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO task_events(task_id, at, kind, old_val, new_val) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![task_id, self.now(), kind.key(), old, new],
        )?;
        Ok(())
    }

    fn touch(&self, id: i64) -> Result<()> {
        self.conn.execute("UPDATE tasks SET updated_at = ?2 WHERE id = ?1", params![id, self.now()])?;
        Ok(())
    }

    fn refresh_notify(&self, id: i64) -> Result<()> {
        let t = self.get(id)?;
        let next = next_notify(&t, &self.cfg).map(|(at, _)| at);
        self.conn.execute("UPDATE tasks SET next_notify_at = ?2 WHERE id = ?1", params![id, next])?;
        Ok(())
    }

    fn validate_rule(rrule: &Option<String>, due: Option<Ts>) -> Result<Option<String>> {
        match rrule.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            None => Ok(None),
            Some(r) => {
                Rule::parse(r).map_err(|e| RepoError::BadRule(e.to_string()))?;
                if due.is_none() {
                    return Err(RepoError::RecurringNeedsDue);
                }
                Ok(Some(r.to_string()))
            }
        }
    }

    pub fn create(&mut self, new: NewTask) -> Result<Task> {
        let title: String = new.title.trim().chars().take(200).collect();
        if title.is_empty() {
            return Err(RepoError::EmptyTitle);
        }
        let rrule = Self::validate_rule(&new.rrule, new.due_at)?;
        let now = self.now();
        let status = new.status.unwrap_or(Status::Todo);
        let completed = status.is_closed().then_some(now);
        let pre_spent = pre_reminder_spent(new.due_at, now, &self.cfg);
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO tasks(title, description, status, priority, due_at, rrule, pre_notified, created_at, updated_at, completed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)",
            params![
                title,
                new.description.filter(|d| !d.trim().is_empty()),
                status.key(),
                new.priority.map(Priority::as_i64),
                new.due_at,
                rrule,
                pre_spent as i64,
                now,
                completed
            ],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        self.event(id, EventKind::Created, None, Some(title))?;
        self.refresh_notify(id)?;
        self.get(id)
    }

    pub fn set_title_description(&mut self, id: i64, title: &str, description: Option<&str>) -> Result<()> {
        let t = self.get(id)?;
        let title: String = title.trim().chars().take(200).collect();
        if title.is_empty() {
            return Err(RepoError::EmptyTitle);
        }
        let desc = description.map(str::to_string).filter(|d| !d.trim().is_empty());
        if title == t.title && desc == t.description {
            return Ok(());
        }
        self.conn.execute("UPDATE tasks SET title = ?2, description = ?3 WHERE id = ?1", params![id, title, desc])?;
        if title != t.title {
            self.event(id, EventKind::Edited, Some(t.title), Some(title))?;
        }
        self.touch(id)
    }

    pub fn set_priority(&mut self, id: i64, p: Option<Priority>) -> Result<()> {
        let t = self.get(id)?;
        if t.priority == p {
            return Ok(());
        }
        self.conn.execute("UPDATE tasks SET priority = ?2 WHERE id = ?1", params![id, p.map(Priority::as_i64)])?;
        let s = |p: Option<Priority>| p.map(|p| p.as_i64().to_string());
        self.event(id, EventKind::Priority, s(t.priority), s(p))?;
        self.touch(id)
    }

    /// Changes the due date (also used by every snooze button). Removing the due date also
    /// removes the repeat rule (a repeating task needs a due date).
    pub fn set_due(&mut self, id: i64, due: Option<Ts>) -> Result<()> {
        let t = self.get(id)?;
        if t.due_at == due {
            return Ok(());
        }
        let pre_spent = pre_reminder_spent(due, self.now(), &self.cfg);
        let rrule = if due.is_none() { None } else { t.rrule.clone() };
        self.conn.execute(
            "UPDATE tasks SET due_at = ?2, rrule = ?3, notified_cnt = 0, pre_notified = ?4 WHERE id = ?1",
            params![id, due, rrule, pre_spent as i64],
        )?;
        self.event(id, EventKind::Due, t.due_at.map(|d| d.to_string()), due.map(|d| d.to_string()))?;
        self.touch(id)?;
        self.refresh_notify(id)
    }

    pub fn set_rrule(&mut self, id: i64, rrule: Option<String>) -> Result<()> {
        let t = self.get(id)?;
        let rrule = Self::validate_rule(&rrule, t.due_at)?;
        if rrule == t.rrule {
            return Ok(());
        }
        self.conn.execute("UPDATE tasks SET rrule = ?2 WHERE id = ?1", params![id, rrule])?;
        self.event(id, EventKind::Edited, t.rrule, rrule)?;
        self.touch(id)
    }

    pub fn set_defer_until(&mut self, id: i64, until: Option<Ts>) -> Result<()> {
        self.conn.execute("UPDATE tasks SET defer_until = ?2 WHERE id = ?1", params![id, until])?;
        self.touch(id)?;
        self.refresh_notify(id)
    }

    /// Any status may follow any status. Done/Cancelled set `completed_at`, leaving them clears it.
    /// "Done" on a repeating task closes the current occurrence: the due date moves to the next
    /// occurrence and the status returns to "To do" (no copies are created).
    pub fn set_status(&mut self, id: i64, status: Status) -> Result<()> {
        let t = self.get(id)?;
        let now = self.now();
        if status == Status::Done {
            if let (Some(rule), Some(due)) = (t.rrule.as_deref(), t.due_at) {
                let rule = Rule::parse(rule).map_err(|e| RepoError::BadRule(e.to_string()))?;
                let next = rule.next_after(due, now, &self.tz);
                let pre_spent = pre_reminder_spent(Some(next), now, &self.cfg);
                self.conn.execute(
                    "UPDATE tasks SET due_at = ?2, status = 'todo', notified_cnt = 0, pre_notified = ?3,
                     completed_at = NULL, defer_until = NULL WHERE id = ?1",
                    params![id, next, pre_spent as i64],
                )?;
                self.event(id, EventKind::OccurrenceDone, Some(due.to_string()), Some(next.to_string()))?;
                if t.status != Status::Todo {
                    self.event(id, EventKind::Status, Some(t.status.key().into()), Some("todo".into()))?;
                }
                self.touch(id)?;
                return self.refresh_notify(id);
            }
        }
        if t.status == status {
            return Ok(());
        }
        let completed = if status.is_closed() {
            if t.status.is_closed() {
                t.completed_at
            } else {
                Some(now)
            }
        } else {
            None
        };
        let restart = status.notifies_on_due() && !t.status.notifies_on_due();
        let defer = if status == Status::Postponed { t.defer_until } else { None };
        self.conn.execute(
            "UPDATE tasks SET status = ?2, completed_at = ?3, defer_until = ?4 WHERE id = ?1",
            params![id, status.key(), completed, defer],
        )?;
        if restart {
            let pre_spent = pre_reminder_spent(t.due_at, now, &self.cfg);
            self.conn.execute("UPDATE tasks SET notified_cnt = 0, pre_notified = ?2 WHERE id = ?1", params![id, pre_spent as i64])?;
        }
        self.event(id, EventKind::Status, Some(t.status.key().into()), Some(status.key().into()))?;
        self.touch(id)?;
        self.refresh_notify(id)
    }

    /// Snooze button "+N minutes": the due date becomes now + N (rounded down to the minute).
    pub fn snooze_minutes(&mut self, id: i64, minutes: i64) -> Result<()> {
        let now = self.now();
        self.set_due(id, Some(now - now.rem_euclid(60) + minutes * 60))
    }

    /// Snooze button "Tomorrow": tomorrow (local date) at the task's current time of day.
    pub fn snooze_tomorrow(&mut self, id: i64) -> Result<()> {
        let t = self.get(id)?;
        let now = self.now();
        let time = to_local(t.due_at.unwrap_or(now), &self.tz).time();
        let tomorrow = to_local(now, &self.tz).date_naive() + Duration::days(1);
        let due = from_local(NaiveDateTime::new(tomorrow, time), &self.tz);
        self.set_due(id, Some(due))
    }

    pub fn delete(&mut self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM tasks WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- notifications -----------------------------------------------------------------------

    /// Earliest pending notification time — the scheduler sleeps until then.
    pub fn next_wakeup(&self) -> Result<Option<Ts>> {
        Ok(self.conn.query_row("SELECT MIN(next_notify_at) FROM tasks", [], |r| r.get(0))?)
    }

    /// Tasks whose notification time has come, with the kind of notification.
    pub fn pending_notifications(&self, now: Ts) -> Result<Vec<(Task, NotifyKind, Ts)>> {
        let mut st = self.conn.prepare(&format!(
            "SELECT {COLS} FROM tasks WHERE next_notify_at IS NOT NULL AND next_notify_at <= ?1 ORDER BY next_notify_at"
        ))?;
        let tasks = st.query_map([now], row_task)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(tasks.into_iter().filter_map(|t| next_notify(&t, &self.cfg).map(|(at, k)| (t, k, at))).collect())
    }

    /// Record that a notification was shown. `Return` moves a postponed task back to "To do".
    pub fn mark_notified(&mut self, id: i64, kind: NotifyKind) -> Result<()> {
        match kind {
            NotifyKind::Pre => {
                self.conn.execute("UPDATE tasks SET pre_notified = 1 WHERE id = ?1", [id])?;
            }
            NotifyKind::Due { .. } => {
                self.conn.execute("UPDATE tasks SET notified_cnt = notified_cnt + 1, pre_notified = 1 WHERE id = ?1", [id])?;
            }
            NotifyKind::Return => {
                self.set_status(id, Status::Todo)?;
                self.conn.execute("UPDATE tasks SET defer_until = NULL WHERE id = ?1", [id])?;
            }
        }
        self.refresh_notify(id)
    }

    /// Shown in the single "missed while you were away" summary: no individual repeats follow.
    pub fn mark_summarized(&mut self, id: i64, kind: NotifyKind) -> Result<()> {
        if kind == NotifyKind::Return {
            return self.mark_notified(id, kind);
        }
        self.conn.execute("UPDATE tasks SET pre_notified = 1, notified_cnt = ?2 WHERE id = ?1", params![id, self.cfg.repeat_max + 1])?;
        self.refresh_notify(id)
    }

    // ---- export / import / backup ------------------------------------------------------------

    pub fn export(&self) -> Result<Export> {
        Ok(Export {
            format: "tasker".into(),
            version: SCHEMA_VERSION,
            exported_at: self.now(),
            tasks: self.list()?,
            events: self.all_events()?,
        })
    }

    pub fn export_json(&self) -> Result<String> {
        serde_json::to_string_pretty(&self.export()?).map_err(|e| RepoError::Import(e.to_string()))
    }

    /// Replaces ALL tasks and history with the contents of an export (ids are kept).
    pub fn import_json(&mut self, json: &str) -> Result<usize> {
        let data: Export = serde_json::from_str(json).map_err(|e| RepoError::Import(e.to_string()))?;
        if data.format != "tasker" {
            return Err(RepoError::Import("not a Tasker export".into()));
        }
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM task_events", [])?;
        tx.execute("DELETE FROM tasks", [])?;
        for t in &data.tasks {
            tx.execute(
                &format!("INSERT INTO tasks({COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"),
                params![
                    t.id,
                    t.title,
                    t.description,
                    t.status.key(),
                    t.priority.map(Priority::as_i64),
                    t.due_at,
                    t.defer_until,
                    t.rrule,
                    t.notified_cnt,
                    t.pre_notified as i64,
                    t.next_notify_at,
                    t.created_at,
                    t.updated_at,
                    t.completed_at
                ],
            )?;
        }
        for e in &data.events {
            tx.execute(
                "INSERT INTO task_events(id, task_id, at, kind, old_val, new_val) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![e.id, e.task_id, e.at, e.kind.key(), e.old_val, e.new_val],
            )?;
        }
        tx.commit()?;
        let n = data.tasks.len();
        let cfg = self.cfg;
        self.set_config(cfg)?;
        Ok(n)
    }

    /// Consistent copy of the database (works while the DB is open).
    pub fn backup_to(&self, path: &Path) -> Result<()> {
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        self.conn.execute("VACUUM INTO ?1", [path.to_string_lossy()])?;
        Ok(())
    }

    /// At most one backup per local day in `dir`, keeping the newest `keep` files.
    /// Returns the path of a newly written backup, if any.
    pub fn daily_backup(&self, dir: &Path, keep: usize) -> Result<Option<PathBuf>> {
        std::fs::create_dir_all(dir)?;
        let today = to_local(self.now(), &self.tz).naive_local().format("%Y%m%d").to_string();
        let name = format!("tasker-{today}.db");
        let target = dir.join(&name);
        let mut written = None;
        if !target.exists() {
            self.backup_to(&target)?;
            written = Some(target);
        }
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("tasker-") && n.ends_with(".db")))
            .collect();
        files.sort();
        while files.len() > keep {
            let old = files.remove(0);
            let _ = std::fs::remove_file(old);
        }
        Ok(written)
    }
}

/// Newest backup file in `dir` (by name), for "restore from backup".
pub fn latest_backup(dir: &Path) -> Option<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "db"))
        .collect();
    files.sort();
    files.pop()
}

/// Case-insensitive search in title and description.
pub fn matches(task: &Task, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || task.title.to_lowercase().contains(&q) || task.description.as_deref().is_some_and(|d| d.to_lowercase().contains(&q))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono_tz::Europe::Belgrade;
    use chrono_tz::Tz;
    use std::sync::atomic::{AtomicI64, Ordering};
    use std::sync::Arc;

    fn ts(s: &str) -> Ts {
        from_local(NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap(), &Belgrade)
    }
    fn show(t: Ts) -> String {
        to_local(t, &Belgrade).format("%Y-%m-%d %H:%M").to_string()
    }

    fn repo(now: &str) -> (Repo<Tz>, Arc<AtomicI64>) {
        let mut r = Repo::open_in_memory(Belgrade).unwrap();
        let clock = Arc::new(AtomicI64::new(ts(now)));
        let c = clock.clone();
        r.set_clock(move || c.load(Ordering::SeqCst));
        (r, clock)
    }

    fn new(title: &str, due: Option<Ts>) -> NewTask {
        NewTask { title: title.into(), due_at: due, ..Default::default() }
    }

    #[test]
    fn migration_sets_user_version() {
        let (r, _) = repo("2026-11-27 12:00");
        assert_eq!(r.schema_version().unwrap(), 1);
        assert!(r.integrity_ok());
    }

    #[test]
    fn create_background_and_due_tasks() {
        let (mut r, _) = repo("2026-11-27 12:00");
        let bg = r.create(new("read a book", None)).unwrap();
        assert!(bg.is_background());
        assert_eq!(bg.status, Status::Todo);
        assert_eq!(bg.next_notify_at, None);
        let t = r.create(new("call", Some(ts("2026-11-27 18:00")))).unwrap();
        assert_eq!(t.next_notify_at.map(show).as_deref(), Some("2026-11-27 17:50"));
        assert!(r.create(new("   ", None)).is_err());
        assert_eq!(r.events(t.id).unwrap()[0].kind, EventKind::Created);
    }

    #[test]
    fn pre_reminder_skipped_when_due_is_too_soon() {
        let (mut r, _) = repo("2026-11-27 12:00");
        let t = r.create(new("soon", Some(ts("2026-11-27 12:05")))).unwrap();
        assert!(t.pre_notified);
        assert_eq!(t.next_notify_at.map(show).as_deref(), Some("2026-11-27 12:05"));
    }

    #[test]
    fn status_transitions_and_completed_at() {
        let (mut r, clock) = repo("2026-11-27 12:00");
        let t = r.create(new("x", None)).unwrap();
        r.set_status(t.id, Status::Done).unwrap();
        let done = r.get(t.id).unwrap();
        assert_eq!(done.completed_at, Some(ts("2026-11-27 12:00")));
        clock.store(ts("2026-11-27 13:00"), Ordering::SeqCst);
        r.set_status(t.id, Status::Cancelled).unwrap();
        assert_eq!(r.get(t.id).unwrap().completed_at, Some(ts("2026-11-27 12:00")), "closed -> closed keeps time");
        r.set_status(t.id, Status::InProgress).unwrap();
        assert_eq!(r.get(t.id).unwrap().completed_at, None);
        let kinds: Vec<_> = r.events(t.id).unwrap().iter().map(|e| e.kind).collect();
        assert_eq!(kinds, [EventKind::Created, EventKind::Status, EventKind::Status, EventKind::Status]);
    }

    #[test]
    fn notification_lifecycle_with_repeats() {
        let (mut r, clock) = repo("2026-11-27 12:00");
        let t = r.create(new("x", Some(ts("2026-11-27 13:00")))).unwrap();
        let at = |r: &Repo<Tz>| r.get(t.id).unwrap().next_notify_at.map(show);
        assert_eq!(at(&r).as_deref(), Some("2026-11-27 12:50"));
        clock.store(ts("2026-11-27 12:50"), Ordering::SeqCst);
        let p = r.pending_notifications(r.now()).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].1, NotifyKind::Pre);
        r.mark_notified(t.id, NotifyKind::Pre).unwrap();
        assert_eq!(at(&r).as_deref(), Some("2026-11-27 13:00"));
        for expected in ["2026-11-27 13:30", "2026-11-27 14:00", "2026-11-27 14:30"] {
            r.mark_notified(t.id, NotifyKind::Due { repeat: 0 }).unwrap();
            assert_eq!(at(&r).as_deref(), Some(expected));
        }
        r.mark_notified(t.id, NotifyKind::Due { repeat: 3 }).unwrap();
        assert_eq!(at(&r), None, "1 + 3 repeats, then silence");
        assert!(r.get(t.id).unwrap().is_overdue(ts("2026-11-27 15:00")), "stays overdue in the lists");
    }

    #[test]
    fn snooze_buttons_change_the_due_date_and_restart_notifications() {
        let (mut r, clock) = repo("2026-11-27 13:00");
        let t = r.create(new("x", Some(ts("2026-11-27 13:00")))).unwrap();
        r.mark_notified(t.id, NotifyKind::Due { repeat: 0 }).unwrap();
        clock.store(ts("2026-11-27 13:02"), Ordering::SeqCst);
        r.snooze_minutes(t.id, 15).unwrap();
        let s = r.get(t.id).unwrap();
        assert_eq!(show(s.due_at.unwrap()), "2026-11-27 13:17");
        assert_eq!(s.notified_cnt, 0);
        r.snooze_minutes(t.id, 60).unwrap();
        assert_eq!(show(r.get(t.id).unwrap().due_at.unwrap()), "2026-11-27 14:02");
        r.snooze_tomorrow(t.id).unwrap();
        assert_eq!(show(r.get(t.id).unwrap().due_at.unwrap()), "2026-11-28 14:02");
        assert_eq!(r.events(t.id).unwrap().iter().filter(|e| e.kind == EventKind::Due).count(), 3);
    }

    #[test]
    fn done_on_repeating_task_moves_to_next_occurrence() {
        let (mut r, clock) = repo("2026-11-27 09:30");
        let due = ts("2026-11-27 09:00");
        let rule = crate::rrule::Rule::daily(1, due, &Belgrade).to_string();
        let t = r.create(NewTask { rrule: Some(rule), ..new("pills", Some(due)) }).unwrap();
        r.set_status(t.id, Status::InProgress).unwrap();
        r.set_status(t.id, Status::Done).unwrap();
        let t2 = r.get(t.id).unwrap();
        assert_eq!(t2.status, Status::Todo);
        assert_eq!(show(t2.due_at.unwrap()), "2026-11-28 09:00");
        assert_eq!(t2.completed_at, None);
        assert_eq!(r.list().unwrap().len(), 1, "no copies");
        assert!(r.events(t.id).unwrap().iter().any(|e| e.kind == EventKind::OccurrenceDone));
        // away for 4 days: one overdue occurrence, next one counted from now
        clock.store(ts("2026-12-02 10:00"), Ordering::SeqCst);
        r.set_status(t.id, Status::Done).unwrap();
        assert_eq!(show(r.get(t.id).unwrap().due_at.unwrap()), "2026-12-03 09:00");
    }

    #[test]
    fn repeating_task_requires_due_date() {
        let (mut r, _) = repo("2026-11-27 12:00");
        let bad = r.create(NewTask { rrule: Some("FREQ=DAILY".into()), ..new("x", None) });
        assert!(matches!(bad, Err(RepoError::RecurringNeedsDue)));
        let t = r.create(new("x", Some(ts("2026-11-28 10:00")))).unwrap();
        r.set_rrule(t.id, Some("FREQ=WEEKLY;BYDAY=MO".into())).unwrap();
        r.set_due(t.id, None).unwrap();
        assert_eq!(r.get(t.id).unwrap().rrule, None, "removing the due date removes the rule");
        assert!(matches!(r.set_rrule(t.id, Some("FREQ=SECONDLY".into())), Err(RepoError::BadRule(_))));
    }

    #[test]
    fn postponed_returns_to_todo_on_its_date() {
        let (mut r, clock) = repo("2026-11-27 12:00");
        let t = r.create(new("later", None)).unwrap();
        r.set_status(t.id, Status::Postponed).unwrap();
        r.set_defer_until(t.id, Some(ts("2026-12-01 09:00"))).unwrap();
        assert_eq!(r.next_wakeup().unwrap().map(show).as_deref(), Some("2026-12-01 09:00"));
        clock.store(ts("2026-12-01 09:00"), Ordering::SeqCst);
        let p = r.pending_notifications(r.now()).unwrap();
        assert_eq!(p[0].1, NotifyKind::Return);
        r.mark_notified(t.id, NotifyKind::Return).unwrap();
        let back = r.get(t.id).unwrap();
        assert_eq!((back.status, back.defer_until), (Status::Todo, None));
    }

    #[test]
    fn summary_silences_individual_repeats() {
        let (mut r, clock) = repo("2026-11-27 12:00");
        let a = r.create(new("a", Some(ts("2026-11-27 13:00")))).unwrap();
        let b = r.create(new("b", Some(ts("2026-11-27 14:00")))).unwrap();
        clock.store(ts("2026-11-28 08:00"), Ordering::SeqCst); // PC slept overnight
        let pending = r.pending_notifications(r.now()).unwrap();
        assert_eq!(pending.len(), 2);
        for (t, k, _) in pending {
            r.mark_summarized(t.id, k).unwrap();
        }
        assert_eq!(r.next_wakeup().unwrap(), None);
        assert!(r.get(a.id).unwrap().is_overdue(r.now()) && r.get(b.id).unwrap().is_overdue(r.now()));
    }

    #[test]
    fn settings_change_recomputes_notifications() {
        let (mut r, _) = repo("2026-11-27 12:00");
        let t = r.create(new("x", Some(ts("2026-11-27 18:00")))).unwrap();
        r.set_config(NotifyConfig { pre_remind_min: None, ..Default::default() }).unwrap();
        assert_eq!(r.get(t.id).unwrap().next_notify_at.map(show).as_deref(), Some("2026-11-27 18:00"));
        r.set_setting("lang", "ru").unwrap();
        r.set_setting("lang", "zh-Hans").unwrap();
        assert_eq!(r.setting("lang").unwrap().as_deref(), Some("zh-Hans"));
        assert_eq!(r.setting("missing").unwrap(), None);
    }

    #[test]
    fn export_then_import_into_empty_db_is_identical() {
        let (mut r, _) = repo("2026-11-27 12:00");
        let due = ts("2026-11-28 09:00");
        r.create(NewTask {
            title: "Ђорђе 你好 ✓".into(),
            description: Some("multi\nline".into()),
            priority: Some(Priority::High),
            due_at: Some(due),
            rrule: Some(crate::rrule::Rule::weekdays(due, &Belgrade).to_string()),
            ..Default::default()
        })
        .unwrap();
        let b = r.create(new("bg", None)).unwrap();
        r.set_status(b.id, Status::Waiting).unwrap();
        let json = r.export_json().unwrap();
        let (mut fresh, _) = repo("2026-11-27 12:00");
        assert_eq!(fresh.import_json(&json).unwrap(), 2);
        assert_eq!(fresh.list().unwrap(), r.list().unwrap());
        assert_eq!(fresh.all_events().unwrap(), r.all_events().unwrap());
        assert!(fresh.import_json("{\"nope\":1}").is_err());
    }

    #[test]
    fn delete_cascades_history() {
        let (mut r, _) = repo("2026-11-27 12:00");
        let t = r.create(new("x", None)).unwrap();
        r.delete(t.id).unwrap();
        assert!(matches!(r.get(t.id), Err(RepoError::NotFound(_))));
        assert!(r.events(t.id).unwrap().is_empty());
    }

    #[test]
    fn daily_backup_once_per_day_keeps_seven() {
        let dir = std::env::temp_dir().join(format!("tasker-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (mut r, clock) = repo("2026-11-01 12:00");
        r.create(new("x", None)).unwrap();
        for day in 1..=10 {
            clock.store(ts(&format!("2026-11-{day:02} 12:00")), Ordering::SeqCst);
            assert!(r.daily_backup(&dir, 7).unwrap().is_some());
            assert!(r.daily_backup(&dir, 7).unwrap().is_none(), "second call the same day");
        }
        let n = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(n, 7);
        let latest = latest_backup(&dir).unwrap();
        assert!(latest.to_string_lossy().ends_with("tasker-20261110.db"));
        let restored = Repo::open(&latest, Belgrade).unwrap();
        assert_eq!(restored.list().unwrap().len(), 1);
        drop(restored);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn search_in_title_and_description() {
        let (mut r, _) = repo("2026-11-27 12:00");
        let t = r.create(NewTask { description: Some("Ask about the INVOICE".into()), ..new("Call Marko", None) }).unwrap();
        assert!(matches(&t, "marko") && matches(&t, "invoice") && matches(&t, ""));
        assert!(!matches(&t, "milk"));
    }
}
