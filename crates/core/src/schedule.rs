//! When should the next notification for a task fire? Pure functions, no I/O.

use serde::{Deserialize, Serialize};

use crate::model::{Status, Task};
use crate::time::Ts;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotifyConfig {
    /// Early reminder this many minutes before the due time; None = disabled.
    pub pre_remind_min: Option<i64>,
    /// Repeat an ignored notification every N minutes ...
    pub repeat_every_min: i64,
    /// ... at most M times (after the first one).
    pub repeat_max: i64,
}

impl Default for NotifyConfig {
    fn default() -> Self {
        NotifyConfig { pre_remind_min: Some(10), repeat_every_min: 30, repeat_max: 3 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifyKind {
    /// "Due in X minutes".
    Pre,
    /// The due moment itself (`repeat == 0`) or an n-th repeat of an ignored notification.
    Due { repeat: i64 },
    /// A postponed task reached its return date: it goes back to "To do".
    Return,
}

/// Late by more than this when the scheduler wakes (PC asleep / app closed) -> goes into the
/// single summary notification instead of an individual one.
pub const LATE_GRACE_SECS: i64 = 120;

pub fn next_notify(task: &Task, cfg: &NotifyConfig) -> Option<(Ts, NotifyKind)> {
    if task.status == Status::Postponed {
        return task.defer_until.map(|t| (t, NotifyKind::Return));
    }
    if !task.status.notifies_on_due() {
        return None;
    }
    let due = task.due_at?;
    if task.notified_cnt == 0 {
        if let Some(pre) = cfg.pre_remind_min.filter(|p| *p > 0) {
            if !task.pre_notified {
                return Some((due - pre * 60, NotifyKind::Pre));
            }
        }
        return Some((due, NotifyKind::Due { repeat: 0 }));
    }
    if task.notified_cnt <= cfg.repeat_max {
        let every = cfg.repeat_every_min.max(1) * 60;
        return Some((due + task.notified_cnt * every, NotifyKind::Due { repeat: task.notified_cnt }));
    }
    None
}

/// Whether the early reminder should be considered already "used up" for a due date set at `now`
/// (no point warning "in 10 minutes" about something due in 3 minutes).
pub fn pre_reminder_spent(due: Option<Ts>, now: Ts, cfg: &NotifyConfig) -> bool {
    match (due, cfg.pre_remind_min.filter(|p| *p > 0)) {
        (Some(due), Some(pre)) => due - pre * 60 <= now,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(status: Status, due: Option<Ts>) -> Task {
        Task {
            id: 1,
            title: "t".into(),
            description: None,
            status,
            priority: None,
            due_at: due,
            defer_until: None,
            rrule: None,
            notified_cnt: 0,
            pre_notified: false,
            next_notify_at: None,
            created_at: 0,
            updated_at: 0,
            completed_at: None,
        }
    }

    #[test]
    fn pre_then_due_then_repeats_then_stop() {
        let cfg = NotifyConfig::default();
        let mut t = task(Status::Todo, Some(10_000));
        assert_eq!(next_notify(&t, &cfg), Some((10_000 - 600, NotifyKind::Pre)));
        t.pre_notified = true;
        assert_eq!(next_notify(&t, &cfg), Some((10_000, NotifyKind::Due { repeat: 0 })));
        t.notified_cnt = 1;
        assert_eq!(next_notify(&t, &cfg), Some((10_000 + 1800, NotifyKind::Due { repeat: 1 })));
        t.notified_cnt = 3;
        assert_eq!(next_notify(&t, &cfg), Some((10_000 + 5400, NotifyKind::Due { repeat: 3 })));
        t.notified_cnt = 4;
        assert_eq!(next_notify(&t, &cfg), None);
    }

    #[test]
    fn pre_reminder_disabled() {
        let cfg = NotifyConfig { pre_remind_min: None, ..Default::default() };
        let t = task(Status::InProgress, Some(5000));
        assert_eq!(next_notify(&t, &cfg), Some((5000, NotifyKind::Due { repeat: 0 })));
    }

    #[test]
    fn only_todo_in_progress_waiting_notify() {
        let cfg = NotifyConfig::default();
        for s in Status::ALL {
            let mut t = task(s, Some(5000));
            t.pre_notified = true;
            let fires = next_notify(&t, &cfg).is_some();
            assert_eq!(fires, matches!(s, Status::Todo | Status::InProgress | Status::Waiting), "{s:?}");
        }
    }

    #[test]
    fn background_task_never_notifies() {
        assert_eq!(next_notify(&task(Status::Todo, None), &NotifyConfig::default()), None);
    }

    #[test]
    fn postponed_returns_on_defer_date() {
        let mut t = task(Status::Postponed, Some(5000));
        assert_eq!(next_notify(&t, &NotifyConfig::default()), None);
        t.defer_until = Some(9000);
        assert_eq!(next_notify(&t, &NotifyConfig::default()), Some((9000, NotifyKind::Return)));
    }

    #[test]
    fn pre_reminder_spent_when_due_is_too_close() {
        let cfg = NotifyConfig::default();
        assert!(pre_reminder_spent(Some(1000 + 300), 1000, &cfg));
        assert!(!pre_reminder_spent(Some(1000 + 3600), 1000, &cfg));
        assert!(pre_reminder_spent(None, 1000, &cfg));
    }
}
