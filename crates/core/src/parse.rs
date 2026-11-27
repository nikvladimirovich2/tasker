//! Quick-add syntax: `Buy milk !1 @tomorrow 18:30`.
//!
//! * `!1` / `!2` / `!3` anywhere — priority high / medium / low.
//! * `@...` up to the end (or to a `!N` token) — due date:
//!   - a keyword for today / tomorrow, optionally followed by a time (`18:30`, `18`);
//!   - "in N units" (`in 2h`, `через 30 мин`, `za 3 dana`, `2小时后`);
//!   - `DD.MM[.YYYY]` or `YYYY-MM-DD` with an optional time;
//!   - a bare time (`@18:30`) — today, or tomorrow if that time has passed.
//!
//! Keywords come from the UI language resources (plus English), numeric formats work everywhere.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};

use crate::model::Priority;
use crate::time::{from_local, to_local, Ts};

#[derive(Debug, Clone, Default)]
pub struct Keywords {
    pub today: Vec<String>,
    pub tomorrow: Vec<String>,
    /// "in" / "через" / "za"; optional.
    pub in_words: Vec<String>,
    /// Suffixes like Chinese "后" ("after"); optional.
    pub after_words: Vec<String>,
    pub minutes: Vec<String>,
    pub hours: Vec<String>,
    pub days: Vec<String>,
}

impl Keywords {
    pub fn english() -> Keywords {
        let v = |s: &str| s.split(',').map(|x| x.trim().to_string()).collect::<Vec<_>>();
        Keywords {
            today: v("today"),
            tomorrow: v("tomorrow,tmr"),
            in_words: v("in"),
            after_words: v(""),
            minutes: v("m,min,mins,minute,minutes"),
            hours: v("h,hr,hrs,hour,hours"),
            days: v("d,day,days"),
        }
    }

    /// Merge another keyword set (e.g. English as a fallback for every language).
    pub fn merged(mut self, other: &Keywords) -> Keywords {
        for (a, b) in [
            (&mut self.today, &other.today),
            (&mut self.tomorrow, &other.tomorrow),
            (&mut self.in_words, &other.in_words),
            (&mut self.after_words, &other.after_words),
            (&mut self.minutes, &other.minutes),
            (&mut self.hours, &other.hours),
            (&mut self.days, &other.days),
        ] {
            a.extend(b.iter().cloned());
        }
        for list in [
            &mut self.today,
            &mut self.tomorrow,
            &mut self.in_words,
            &mut self.after_words,
            &mut self.minutes,
            &mut self.hours,
            &mut self.days,
        ] {
            for s in list.iter_mut() {
                *s = s.trim().to_lowercase();
            }
            list.retain(|s| !s.is_empty());
            // longest first so "minutes" wins over "m"
            list.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
            list.dedup();
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub title: String,
    pub priority: Option<Priority>,
    pub due_at: Option<Ts>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("empty title")]
    EmptyTitle,
    #[error("could not understand the date: {0}")]
    BadDate(String),
}

pub const DEFAULT_HOUR: u32 = 9;

pub fn parse<Tz: TimeZone>(input: &str, kw: &Keywords, now: Ts, tz: &Tz) -> Result<Parsed, ParseError> {
    let mut priority = None;
    let mut title_words = Vec::new();
    let mut date_words = Vec::new();
    let mut in_date = false;
    for word in input.split_whitespace() {
        if let Some(p) = word.strip_prefix('!').and_then(|d| d.parse::<i64>().ok()).and_then(Priority::from_i64) {
            if word.len() == 2 {
                priority = Some(p);
                in_date = false;
                continue;
            }
        }
        if let Some(rest) = word.strip_prefix('@') {
            in_date = true;
            if !rest.is_empty() {
                date_words.push(rest.to_string());
            }
            continue;
        }
        if in_date {
            date_words.push(word.to_string());
        } else {
            title_words.push(word);
        }
    }
    let title = title_words.join(" ");
    if title.is_empty() {
        return Err(ParseError::EmptyTitle);
    }
    let due_at = if in_date {
        let expr = date_words.join(" ");
        Some(parse_date(&expr, kw, now, tz).ok_or(ParseError::BadDate(expr))?)
    } else {
        None
    };
    Ok(Parsed { title: title.chars().take(200).collect(), priority, due_at })
}

fn parse_time(s: &str) -> Option<NaiveTime> {
    let (h, m) = match s.split_once(':') {
        Some((h, m)) => (h.parse().ok()?, m.parse().ok()?),
        None => (s.parse().ok()?, 0),
    };
    NaiveTime::from_hms_opt(h, m, 0)
}

fn parse_numeric_date(s: &str, today: NaiveDate) -> Option<NaiveDate> {
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return Some(d);
    }
    let parts: Vec<&str> = s.trim_end_matches('.').split(['.', '/']).collect();
    match parts.as_slice() {
        [d, m] => {
            let (d, m): (u32, u32) = (d.parse().ok()?, m.parse().ok()?);
            let this_year = NaiveDate::from_ymd_opt(today.year(), m, d)?;
            if this_year < today {
                NaiveDate::from_ymd_opt(today.year() + 1, m, d)
            } else {
                Some(this_year)
            }
        }
        [d, m, y] => {
            let (d, m, mut y): (u32, u32, i32) = (d.parse().ok()?, m.parse().ok()?, y.parse().ok()?);
            if y < 100 {
                y += 2000;
            }
            NaiveDate::from_ymd_opt(y, m, d)
        }
        _ => None,
    }
}

fn starts_with_any<'a>(s: &'a str, words: &[String]) -> Option<&'a str> {
    words.iter().find_map(|w| s.strip_prefix(w.as_str()))
}

/// Parses only a due-date expression (the part after `@`), e.g. for the edit panel.
pub fn parse_date<Tz: TimeZone>(expr: &str, kw: &Keywords, now: Ts, tz: &Tz) -> Option<Ts> {
    let expr = expr.trim().to_lowercase();
    let local_now = to_local(now, tz).naive_local();
    let today = local_now.date();
    let at = |d: NaiveDate, t: NaiveTime| from_local(NaiveDateTime::new(d, t), tz);
    let default_time = NaiveTime::from_hms_opt(DEFAULT_HOUR, 0, 0).unwrap();

    // today / tomorrow [time]
    for (words, offset) in [(&kw.tomorrow, 1), (&kw.today, 0)] {
        if let Some(rest) = starts_with_any(&expr, words) {
            let rest = rest.trim();
            let day = today + Duration::days(offset);
            if rest.is_empty() {
                let t = at(day, default_time);
                // "today" with no time after 09:00 -> in one hour
                return Some(if t <= now { now - now % 60 + 3600 } else { t });
            }
            return parse_time(rest).map(|t| at(day, t));
        }
    }

    // relative: [in] N unit [after]
    let mut rel = expr.clone();
    if let Some(rest) = starts_with_any(&rel, &kw.in_words) {
        if rest.starts_with(|c: char| c.is_whitespace() || c.is_ascii_digit()) {
            rel = rest.trim().to_string();
        }
    }
    let digits: String = rel.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() {
        let mut unit = rel[digits.len()..].trim().to_string();
        for a in &kw.after_words {
            if let Some(u) = unit.strip_suffix(a.as_str()) {
                unit = u.trim().to_string();
            }
        }
        let n: i64 = digits.parse().ok()?;
        let secs = if kw.minutes.contains(&unit) {
            Some(60)
        } else if kw.hours.contains(&unit) {
            Some(3600)
        } else if kw.days.contains(&unit) {
            Some(86_400)
        } else {
            None
        };
        if let Some(secs) = secs {
            return Some(now - now % 60 + n * secs);
        }
    }

    // absolute date [time] or bare time
    let mut words = expr.split_whitespace();
    let first = words.next()?;
    let second = words.next();
    if words.next().is_some() {
        return None;
    }
    if let Some(d) = parse_numeric_date(first, today) {
        let t = match second {
            Some(s) => parse_time(s)?,
            None => default_time,
        };
        return Some(at(d, t));
    }
    if second.is_none() && first.contains(':') {
        let t = parse_time(first)?;
        let today_t = at(today, t);
        return Some(if today_t <= now { at(today + Duration::days(1), t) } else { today_t });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono_tz::Europe::Belgrade;

    fn ts(s: &str) -> Ts {
        from_local(NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap(), &Belgrade)
    }
    fn show(t: Ts) -> String {
        to_local(t, &Belgrade).format("%Y-%m-%d %H:%M").to_string()
    }
    fn ru() -> Keywords {
        let v = |s: &str| s.split(',').map(String::from).collect();
        Keywords {
            today: v("сегодня"),
            tomorrow: v("завтра"),
            in_words: v("через"),
            after_words: vec![],
            minutes: v("м,мин,минут,минуты,минуту"),
            hours: v("ч,час,часа,часов"),
            days: v("д,день,дня,дней"),
        }
        .merged(&Keywords::english())
    }
    fn zh() -> Keywords {
        let v = |s: &str| s.split(',').map(String::from).collect();
        Keywords {
            today: v("今天"),
            tomorrow: v("明天"),
            in_words: vec![],
            after_words: v("后,以后"),
            minutes: v("分钟,分"),
            hours: v("小时,个小时"),
            days: v("天"),
        }
        .merged(&Keywords::english())
    }
    const NOW: &str = "2026-11-27 12:00";

    fn p(s: &str, kw: &Keywords) -> Parsed {
        parse(s, kw, ts(NOW), &Belgrade).unwrap()
    }

    #[test]
    fn title_priority_and_tomorrow() {
        let r = p("Купить молоко !1 @завтра 18:30", &ru());
        assert_eq!(r.title, "Купить молоко");
        assert_eq!(r.priority, Some(Priority::High));
        assert_eq!(show(r.due_at.unwrap()), "2026-11-28 18:30");
    }

    #[test]
    fn relative_forms() {
        assert_eq!(show(p("x @через 2ч", &ru()).due_at.unwrap()), "2026-11-27 14:00");
        assert_eq!(show(p("x @через 30 мин", &ru()).due_at.unwrap()), "2026-11-27 12:30");
        assert_eq!(show(p("x @in 3 days", &ru()).due_at.unwrap()), "2026-11-30 12:00");
        assert_eq!(show(p("x @2小时后", &zh()).due_at.unwrap()), "2026-11-27 14:00");
        assert_eq!(show(p("x @明天 9:15", &zh()).due_at.unwrap()), "2026-11-28 09:15");
    }

    #[test]
    fn numeric_dates() {
        assert_eq!(show(p("x @27.11 10:00", &ru()).due_at.unwrap()), "2026-11-27 10:00"); // today, already overdue
        assert_eq!(show(p("x @26.11", &ru()).due_at.unwrap()), "2027-11-26 09:00"); // past day -> next year
        assert_eq!(show(p("x @28.11", &ru()).due_at.unwrap()), "2026-11-28 09:00");
        assert_eq!(show(p("x @2027-01-05 08:00", &ru()).due_at.unwrap()), "2027-01-05 08:00");
        assert_eq!(show(p("x @1.2.2027", &ru()).due_at.unwrap()), "2027-02-01 09:00");
    }

    #[test]
    fn bare_time_rolls_to_tomorrow() {
        assert_eq!(show(p("x @18:30", &ru()).due_at.unwrap()), "2026-11-27 18:30");
        assert_eq!(show(p("x @08:00", &ru()).due_at.unwrap()), "2026-11-28 08:00");
    }

    #[test]
    fn today_without_time_after_nine_is_in_an_hour() {
        assert_eq!(show(p("x @сегодня", &ru()).due_at.unwrap()), "2026-11-27 13:00");
    }

    #[test]
    fn no_date_is_background() {
        let r = p("Прочитать книгу !3", &ru());
        assert_eq!((r.title.as_str(), r.priority, r.due_at), ("Прочитать книгу", Some(Priority::Low), None));
    }

    #[test]
    fn errors() {
        assert_eq!(parse("!1 @завтра", &ru(), ts(NOW), &Belgrade), Err(ParseError::EmptyTitle));
        assert!(matches!(parse("x @когда-нибудь", &ru(), ts(NOW), &Belgrade), Err(ParseError::BadDate(_))));
        assert!(matches!(parse("x @31.02", &ru(), ts(NOW), &Belgrade), Err(ParseError::BadDate(_))));
    }

    #[test]
    fn email_like_text_is_not_a_priority() {
        assert_eq!(p("Hello!! world !12", &ru()).priority, None);
    }
}
