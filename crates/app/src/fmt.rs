//! Date/time formatting following the system locale (numeric formats only: no month names).

use chrono::{Duration, Local, Weekday};
use tasker_core::time::{now, to_local, Ts};

use crate::i18n::I18n;

#[derive(Debug, Clone)]
pub struct Fmt {
    pub date: &'static str,
    pub time: &'static str,
}

impl Fmt {
    pub fn system() -> Fmt {
        Fmt::for_locale(&sys_locale::get_locale().unwrap_or_else(|| "en".into()))
    }

    pub fn for_locale(loc: &str) -> Fmt {
        let l = loc.to_lowercase().replace('_', "-");
        let date = if l.starts_with("en-us") {
            "%m/%d/%Y"
        } else if l.starts_with("zh") || l.starts_with("ja") || l.starts_with("ko") || l.starts_with("sv") || l.starts_with("lt") {
            "%Y-%m-%d"
        } else if l.starts_with("en") || l.starts_with("fr") || l.starts_with("es") || l.starts_with("it") || l.starts_with("pt") {
            "%d/%m/%Y"
        } else {
            "%d.%m.%Y"
        };
        let time = if l.starts_with("en-us") { "%I:%M %p" } else { "%H:%M" };
        Fmt { date, time }
    }

    pub fn time(&self, ts: Ts) -> String {
        to_local(ts, &Local).format(self.time).to_string()
    }

    pub fn date_time(&self, ts: Ts) -> String {
        to_local(ts, &Local).format(&format!("{} {}", self.date, self.time)).to_string()
    }

    /// Editable form understood by the quick-add date parser (always day.month.year 24h).
    pub fn editable(ts: Ts) -> String {
        to_local(ts, &Local).format("%d.%m.%Y %H:%M").to_string()
    }

    /// "Today 18:30", "Tomorrow 09:00" or the full date.
    pub fn due_label(&self, i18n: &I18n, ts: Ts) -> String {
        let today = to_local(now(), &Local).date_naive();
        let d = to_local(ts, &Local).date_naive();
        let time = self.time(ts);
        if d == today {
            i18n.ta("due-today", &[("time", time.into())])
        } else if d == today + Duration::days(1) {
            i18n.ta("due-tomorrow", &[("time", time.into())])
        } else {
            self.date_time(ts)
        }
    }
}

/// Monday-first or Sunday-first ordering of the week.
pub fn week(first_sunday: bool) -> [Weekday; 7] {
    use Weekday::*;
    if first_sunday {
        [Sun, Mon, Tue, Wed, Thu, Fri, Sat]
    } else {
        [Mon, Tue, Wed, Thu, Fri, Sat, Sun]
    }
}

pub fn weekday_key(d: Weekday) -> &'static str {
    match d.num_days_from_monday() {
        0 => "wd-mo",
        1 => "wd-tu",
        2 => "wd-we",
        3 => "wd-th",
        4 => "wd-fr",
        5 => "wd-sa",
        _ => "wd-su",
    }
}

/// End of the local day containing `ts` (exclusive), as a timestamp.
pub fn end_of_day(ts: Ts) -> Ts {
    let d = to_local(ts, &Local).date_naive() + Duration::days(1);
    tasker_core::time::from_local(d.and_hms_opt(0, 0, 0).unwrap(), &Local)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_patterns() {
        assert_eq!(Fmt::for_locale("en-US").date, "%m/%d/%Y");
        assert_eq!(Fmt::for_locale("ru-RU").date, "%d.%m.%Y");
        assert_eq!(Fmt::for_locale("sr-Latn-RS").date, "%d.%m.%Y");
        assert_eq!(Fmt::for_locale("zh-CN").date, "%Y-%m-%d");
        assert_eq!(Fmt::for_locale("en_GB").date, "%d/%m/%Y");
        assert_eq!(week(true)[0], Weekday::Sun);
        assert_eq!(week(false)[0], Weekday::Mon);
    }
}
