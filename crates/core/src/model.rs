use serde::{Deserialize, Serialize};

use crate::time::Ts;

/// Task status. Stored in the DB as a string key, so new statuses can be added without migrations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Todo,
    InProgress,
    Waiting,
    Paused,
    Postponed,
    Done,
    Cancelled,
}

impl Status {
    pub const ALL: [Status; 7] =
        [Status::Todo, Status::InProgress, Status::Waiting, Status::Paused, Status::Postponed, Status::Done, Status::Cancelled];

    pub fn key(self) -> &'static str {
        match self {
            Status::Todo => "todo",
            Status::InProgress => "in_progress",
            Status::Waiting => "waiting",
            Status::Paused => "paused",
            Status::Postponed => "postponed",
            Status::Done => "done",
            Status::Cancelled => "cancelled",
        }
    }

    pub fn from_key(s: &str) -> Option<Status> {
        Status::ALL.into_iter().find(|st| st.key() == s)
    }

    /// Statuses whose due date produces notifications.
    pub fn notifies_on_due(self) -> bool {
        matches!(self, Status::Todo | Status::InProgress | Status::Waiting)
    }

    pub fn is_closed(self) -> bool {
        matches!(self, Status::Done | Status::Cancelled)
    }
}

/// 1 = high, 2 = medium, 3 = low.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Priority {
    High = 1,
    Medium = 2,
    Low = 3,
}

impl Priority {
    pub fn from_i64(v: i64) -> Option<Priority> {
        match v {
            1 => Some(Priority::High),
            2 => Some(Priority::Medium),
            3 => Some(Priority::Low),
            _ => None,
        }
    }
    pub fn as_i64(self) -> i64 {
        self as i64
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub description: Option<String>,
    pub status: Status,
    pub priority: Option<Priority>,
    pub due_at: Option<Ts>,
    /// For `Postponed`: when the task returns to `Todo` (None = no return date).
    pub defer_until: Option<Ts>,
    /// RFC 5545 RRULE (subset, see [`crate::rrule`]); requires `due_at`.
    pub rrule: Option<String>,
    /// How many due/repeat notifications were already shown for the current due date.
    pub notified_cnt: i64,
    /// Whether the early reminder for the current due date was already shown.
    pub pre_notified: bool,
    pub next_notify_at: Option<Ts>,
    pub created_at: Ts,
    pub updated_at: Ts,
    pub completed_at: Option<Ts>,
}

impl Task {
    /// No due date and no priority — a "background" task.
    pub fn is_background(&self) -> bool {
        self.due_at.is_none()
    }

    pub fn is_overdue(&self, now: Ts) -> bool {
        !self.status.is_closed() && self.status != Status::Postponed && self.due_at.is_some_and(|d| d < now)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Created,
    Edited,
    Status,
    Due,
    Priority,
    OccurrenceDone,
}

impl EventKind {
    pub fn key(self) -> &'static str {
        match self {
            EventKind::Created => "created",
            EventKind::Edited => "edited",
            EventKind::Status => "status",
            EventKind::Due => "due",
            EventKind::Priority => "priority",
            EventKind::OccurrenceDone => "occurrence_done",
        }
    }
    pub fn from_key(s: &str) -> Option<EventKind> {
        [EventKind::Created, EventKind::Edited, EventKind::Status, EventKind::Due, EventKind::Priority, EventKind::OccurrenceDone]
            .into_iter()
            .find(|k| k.key() == s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskEvent {
    pub id: i64,
    pub task_id: i64,
    pub at: Ts,
    pub kind: EventKind,
    pub old_val: Option<String>,
    pub new_val: Option<String>,
}
