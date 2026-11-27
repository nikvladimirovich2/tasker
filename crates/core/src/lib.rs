//! Tasker core: no GUI and no OS APIs, fully unit-tested.
//!
//! * [`model`] — tasks, statuses, priorities, history events.
//! * [`rrule`] — minimal RFC 5545 RRULE subset (daily … yearly, every N) and next-occurrence math.
//! * [`schedule`] — when the next notification for a task is due (`next_notify_at`).
//! * [`parse`] — quick-add syntax (`!1`, `@tomorrow 18:30`, `@in 2h`).
//! * [`repo`] — SQLite storage with migrations, history, settings, JSON export/import, backups.

pub mod model;
pub mod parse;
pub mod repo;
pub mod rrule;
pub mod schedule;
pub mod time;

pub use model::{EventKind, Priority, Status, Task, TaskEvent};
pub use repo::{Repo, RepoError};
pub use schedule::NotifyConfig;
