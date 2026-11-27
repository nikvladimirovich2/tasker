//! Background thread: sleeps until the earliest `next_notify_at` (one indexed MIN query), wakes
//! early when the UI changes data (`Thread::unpark`), and at least once a minute so that a
//! system-time change, timezone change or sleep/resume is noticed quickly without busy polling.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::Thread;
use std::time::Duration;

use chrono::Local;
use tasker_core::schedule::{NotifyConfig, LATE_GRACE_SECS};
use tasker_core::Repo;

use crate::hub::{Hub, Msg, Notice};

pub const MAX_SLEEP_SECS: i64 = 60;

pub fn spawn(db: PathBuf, cfg: Arc<Mutex<NotifyConfig>>, hub: Hub) -> std::io::Result<Thread> {
    let handle = std::thread::Builder::new().name("scheduler".into()).spawn(move || {
        let mut repo = loop {
            match Repo::open(&db, Local) {
                Ok(r) => break r,
                Err(e) => {
                    tracing::error!("scheduler: cannot open db: {e}");
                    std::thread::park_timeout(Duration::from_secs(30));
                }
            }
        };
        loop {
            repo.use_config(*cfg.lock().unwrap());
            match tick(&mut repo) {
                Ok(notices) if !notices.is_empty() => {
                    hub.send(Msg::Notices(notices));
                    hub.send(Msg::DataChanged);
                }
                Ok(_) => {}
                Err(e) => tracing::error!("scheduler: {e}"),
            }
            let now = repo.now();
            let sleep = match repo.next_wakeup() {
                Ok(Some(t)) => (t - now).clamp(1, MAX_SLEEP_SECS),
                _ => MAX_SLEEP_SECS,
            };
            std::thread::park_timeout(Duration::from_secs(sleep as u64));
        }
    })?;
    Ok(handle.thread().clone())
}

/// One pass: everything due now becomes a notice; things that are late by more than the grace
/// period (app closed, PC asleep) are folded into a single summary.
pub fn tick(repo: &mut Repo<Local>) -> tasker_core::repo::Result<Vec<Notice>> {
    let now = repo.now();
    let mut notices = Vec::new();
    let mut late = Vec::new();
    for (task, kind, at) in repo.pending_notifications(now)? {
        if now - at > LATE_GRACE_SECS {
            repo.mark_summarized(task.id, kind)?;
            late.push(task.title);
        } else {
            repo.mark_notified(task.id, kind)?;
            notices.push(Notice::Task { id: task.id, title: task.title, kind, due_at: task.due_at });
        }
    }
    if !late.is_empty() {
        notices.push(Notice::Summary { titles: late });
    }
    Ok(notices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tasker_core::repo::NewTask;
    use tasker_core::schedule::NotifyKind;

    #[test]
    fn due_now_is_individual_missed_is_one_summary() {
        let mut repo = Repo::open_in_memory(Local).unwrap();
        let base = 1_800_000_000;
        repo.set_clock(move || base);
        let fresh = repo.create(NewTask { title: "now".into(), due_at: Some(base + 30), ..Default::default() }).unwrap();
        for i in 0..3 {
            repo.create(NewTask { title: format!("old {i}"), due_at: Some(base - 7200 - i), ..Default::default() }).unwrap();
        }
        repo.set_clock(move || base + 30);
        let n = tick(&mut repo).unwrap();
        assert_eq!(n.len(), 2);
        assert!(matches!(&n[0], Notice::Task { id, kind: NotifyKind::Due { repeat: 0 }, .. } if *id == fresh.id));
        assert!(matches!(&n[1], Notice::Summary { titles } if titles.len() == 3));
        assert!(tick(&mut repo).unwrap().is_empty(), "nothing fires twice");
    }
}
