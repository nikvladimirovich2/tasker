//! Turns scheduler notices into texts for OS notifications and the reminder window.

use tasker_core::schedule::NotifyKind;

use crate::fmt::Fmt;
use crate::hub::Notice;
use crate::i18n::I18n;
use crate::platform::OsNote;

pub fn kind_text(i18n: &I18n, kind: NotifyKind, pre_min: i64) -> String {
    match kind {
        NotifyKind::Pre => i18n.ta("notify-pre", &[("min", pre_min.into())]),
        NotifyKind::Due { repeat: 0 } => i18n.t("notify-due"),
        NotifyKind::Due { repeat } => i18n.tn("notify-repeat", repeat),
        NotifyKind::Return => i18n.t("notify-returned"),
    }
}

pub fn os_note(i18n: &I18n, fmt: &Fmt, n: &Notice, pre_min: i64) -> OsNote {
    match n {
        Notice::Task { id, title, kind, due_at } => {
            let mut body = kind_text(i18n, *kind, pre_min);
            if let Some(d) = due_at {
                body = format!("{body} · {}", fmt.due_label(i18n, *d));
            }
            OsNote { title: title.clone(), body, task: Some(*id) }
        }
        Notice::Summary { titles } => {
            let mut body: Vec<String> = titles.iter().take(5).map(|t| format!("• {t}")).collect();
            if titles.len() > 5 {
                body.push(format!("… +{}", titles.len() - 5));
            }
            OsNote { title: i18n.tn("notify-summary-title", titles.len() as i64), body: body.join("\n"), task: None }
        }
    }
}
