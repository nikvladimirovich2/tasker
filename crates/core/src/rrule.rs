//! A minimal RFC 5545 RRULE subset covering spec 3.7:
//! daily, weekdays, weekly on chosen days, monthly on a day / the last day, yearly, every N.
//!
//! Rules are written with an explicit time of day (`BYHOUR`/`BYMINUTE`) and, for monthly/yearly,
//! an explicit anchor day (`BYMONTHDAY`, `BYMONTH`). Snoozing a single occurrence moves only the
//! task's due date; the next occurrence is still computed from the rule's anchors, so the time of
//! day never drifts.
//!
//! Day-of-month anchors that don't exist in a month (31st, 29 Feb) are clamped to the last day of
//! that month instead of skipping the month (`BYMONTHDAY=-1` means "last day" explicitly).

use std::fmt;

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike, Weekday};

use crate::time::{from_local, to_local, Ts};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub freq: Freq,
    pub interval: u32,
    /// Weekly only; empty = the weekday of the base date.
    pub by_day: Vec<Weekday>,
    /// Monthly/yearly: 1..=31, or -1 = last day of month.
    pub by_month_day: Option<i32>,
    /// Yearly: 1..=12.
    pub by_month: Option<u32>,
    pub hour: u32,
    pub minute: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RuleError {
    #[error("unsupported or malformed RRULE: {0}")]
    Malformed(String),
}

const WD: [(Weekday, &str); 7] = [
    (Weekday::Mon, "MO"),
    (Weekday::Tue, "TU"),
    (Weekday::Wed, "WE"),
    (Weekday::Thu, "TH"),
    (Weekday::Fri, "FR"),
    (Weekday::Sat, "SA"),
    (Weekday::Sun, "SU"),
];

impl Rule {
    fn base<Tz: TimeZone>(freq: Freq, interval: u32, due: Ts, tz: &Tz) -> Rule {
        let l = to_local(due, tz);
        Rule { freq, interval: interval.max(1), by_day: Vec::new(), by_month_day: None, by_month: None, hour: l.hour(), minute: l.minute() }
    }

    pub fn daily<Tz: TimeZone>(interval: u32, due: Ts, tz: &Tz) -> Rule {
        Rule::base(Freq::Daily, interval, due, tz)
    }

    pub fn weekly<Tz: TimeZone>(interval: u32, days: Vec<Weekday>, due: Ts, tz: &Tz) -> Rule {
        let mut r = Rule::base(Freq::Weekly, interval, due, tz);
        let mut days = days;
        if days.is_empty() {
            days.push(to_local(due, tz).weekday());
        }
        days.sort_by_key(|d| d.num_days_from_monday());
        days.dedup();
        r.by_day = days;
        r
    }

    pub fn weekdays<Tz: TimeZone>(due: Ts, tz: &Tz) -> Rule {
        Rule::weekly(1, vec![Weekday::Mon, Weekday::Tue, Weekday::Wed, Weekday::Thu, Weekday::Fri], due, tz)
    }

    /// `day = None` -> the day of the due date; `Some(-1)` -> last day of month.
    pub fn monthly<Tz: TimeZone>(interval: u32, day: Option<i32>, due: Ts, tz: &Tz) -> Rule {
        let mut r = Rule::base(Freq::Monthly, interval, due, tz);
        r.by_month_day = Some(day.unwrap_or(to_local(due, tz).day() as i32));
        r
    }

    pub fn yearly<Tz: TimeZone>(interval: u32, due: Ts, tz: &Tz) -> Rule {
        let mut r = Rule::base(Freq::Yearly, interval, due, tz);
        let l = to_local(due, tz);
        r.by_month = Some(l.month());
        r.by_month_day = Some(l.day() as i32);
        r
    }

    pub fn parse(s: &str) -> Result<Rule, RuleError> {
        let bad = || RuleError::Malformed(s.to_string());
        let s = s.trim().trim_start_matches("RRULE:");
        let mut freq = None;
        let mut r = Rule { freq: Freq::Daily, interval: 1, by_day: Vec::new(), by_month_day: None, by_month: None, hour: 9, minute: 0 };
        for part in s.split(';').filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=').ok_or_else(bad)?;
            match k.to_ascii_uppercase().as_str() {
                "FREQ" => {
                    freq = Some(match v.to_ascii_uppercase().as_str() {
                        "DAILY" => Freq::Daily,
                        "WEEKLY" => Freq::Weekly,
                        "MONTHLY" => Freq::Monthly,
                        "YEARLY" => Freq::Yearly,
                        _ => return Err(bad()),
                    })
                }
                "INTERVAL" => r.interval = v.parse::<u32>().ok().filter(|n| *n >= 1).ok_or_else(bad)?,
                "BYDAY" => {
                    for d in v.split(',') {
                        let d = d.to_ascii_uppercase();
                        let wd = WD.iter().find(|(_, k)| *k == d).map(|(w, _)| *w).ok_or_else(bad)?;
                        r.by_day.push(wd);
                    }
                }
                "BYMONTHDAY" => {
                    let d: i32 = v.parse().map_err(|_| bad())?;
                    if !(d == -1 || (1..=31).contains(&d)) {
                        return Err(bad());
                    }
                    r.by_month_day = Some(d);
                }
                "BYMONTH" => r.by_month = Some(v.parse::<u32>().ok().filter(|m| (1..=12).contains(m)).ok_or_else(bad)?),
                "BYHOUR" => r.hour = v.parse::<u32>().ok().filter(|h| *h < 24).ok_or_else(bad)?,
                "BYMINUTE" => r.minute = v.parse::<u32>().ok().filter(|m| *m < 60).ok_or_else(bad)?,
                _ => return Err(bad()),
            }
        }
        r.freq = freq.ok_or_else(bad)?;
        Ok(r)
    }

    /// Next occurrence strictly after both `base` (the current due date) and `now`.
    /// Missed occurrences never pile up: if several were skipped, only the first one after `now`
    /// is returned.
    pub fn next_after<Tz: TimeZone>(&self, base: Ts, now: Ts, tz: &Tz) -> Ts {
        let after = base.max(now);
        let base_date = to_local(base, tz).date_naive();
        let after_date = to_local(after, tz).date_naive();
        let n = self.interval.max(1) as i64;
        let time = NaiveTime::from_hms_opt(self.hour, self.minute, 0).unwrap_or_default();
        let at = |d: NaiveDate| from_local(NaiveDateTime::new(d, time), tz);
        match self.freq {
            Freq::Daily => {
                let span = (after_date - base_date).num_days().max(0);
                let mut k = (span / n - 1).max(0);
                loop {
                    let t = at(base_date + Duration::days(k * n));
                    if t > after {
                        return t;
                    }
                    k += 1;
                }
            }
            Freq::Weekly => {
                let days: Vec<Weekday> = if self.by_day.is_empty() { vec![base_date.weekday()] } else { self.by_day.clone() };
                let week0 = monday(base_date);
                let mut d = (after_date - Duration::days(1)).max(base_date);
                loop {
                    let weeks = (monday(d) - week0).num_days() / 7;
                    if weeks % n == 0 && days.contains(&d.weekday()) {
                        let t = at(d);
                        if t > after {
                            return t;
                        }
                    }
                    d += Duration::days(1);
                }
            }
            Freq::Monthly => {
                let anchor = self.by_month_day.unwrap_or(base_date.day() as i32);
                let base_m = base_date.year() as i64 * 12 + base_date.month0() as i64;
                let after_m = after_date.year() as i64 * 12 + after_date.month0() as i64;
                let mut k = ((after_m - base_m) / n - 1).max(0);
                loop {
                    let m = base_m + k * n;
                    let (y, mo) = ((m.div_euclid(12)) as i32, (m.rem_euclid(12) + 1) as u32);
                    let t = at(month_day(y, mo, anchor));
                    if t > after {
                        return t;
                    }
                    k += 1;
                }
            }
            Freq::Yearly => {
                let month = self.by_month.unwrap_or(base_date.month());
                let anchor = self.by_month_day.unwrap_or(base_date.day() as i32);
                let mut k = (((after_date.year() - base_date.year()) as i64) / n - 1).max(0);
                loop {
                    let y = base_date.year() + (k * n) as i32;
                    let t = at(month_day(y, month, anchor));
                    if t > after {
                        return t;
                    }
                    k += 1;
                }
            }
        }
    }
}

fn monday(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    (NaiveDate::from_ymd_opt(ny, nm, 1).unwrap() - Duration::days(1)).day()
}

fn month_day(y: i32, m: u32, anchor: i32) -> NaiveDate {
    let last = days_in_month(y, m);
    let d = if anchor < 1 { last } else { (anchor as u32).min(last) };
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let freq = match self.freq {
            Freq::Daily => "DAILY",
            Freq::Weekly => "WEEKLY",
            Freq::Monthly => "MONTHLY",
            Freq::Yearly => "YEARLY",
        };
        write!(f, "FREQ={freq}")?;
        if self.interval > 1 {
            write!(f, ";INTERVAL={}", self.interval)?;
        }
        if !self.by_day.is_empty() {
            let days: Vec<&str> = self.by_day.iter().map(|d| WD.iter().find(|(w, _)| w == d).map(|(_, k)| *k).unwrap()).collect();
            write!(f, ";BYDAY={}", days.join(","))?;
        }
        if let Some(m) = self.by_month {
            write!(f, ";BYMONTH={m}")?;
        }
        if let Some(d) = self.by_month_day {
            write!(f, ";BYMONTHDAY={d}")?;
        }
        write!(f, ";BYHOUR={};BYMINUTE={}", self.hour, self.minute)
    }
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

    #[test]
    fn roundtrip_string() {
        let r = Rule::weekly(2, vec![Weekday::Wed, Weekday::Mon], ts("2026-11-30 18:30"), &Belgrade);
        let s = r.to_string();
        assert_eq!(s, "FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;BYHOUR=18;BYMINUTE=30");
        assert_eq!(Rule::parse(&s).unwrap(), r);
        assert!(Rule::parse("FREQ=HOURLY").is_err());
        assert!(Rule::parse("INTERVAL=2").is_err());
        assert!(Rule::parse("FREQ=MONTHLY;BYMONTHDAY=32").is_err());
    }

    #[test]
    fn daily_and_every_n_days() {
        let due = ts("2026-11-27 09:00");
        let r = Rule::daily(1, due, &Belgrade);
        assert_eq!(show(r.next_after(due, due - 3600, &Belgrade)), "2026-11-28 09:00");
        let r3 = Rule::daily(3, due, &Belgrade);
        assert_eq!(show(r3.next_after(due, due, &Belgrade)), "2026-11-30 09:00");
    }

    #[test]
    fn missed_occurrences_do_not_pile_up() {
        let due = ts("2026-11-20 09:00");
        let r = Rule::daily(1, due, &Belgrade);
        // PC was off for a week; "Done" at 10:00 on the 27th -> next is the 28th, not the 21st.
        assert_eq!(show(r.next_after(due, ts("2026-11-27 10:00"), &Belgrade)), "2026-11-28 09:00");
        // completed before 09:00 -> today's occurrence
        assert_eq!(show(r.next_after(due, ts("2026-11-27 08:00"), &Belgrade)), "2026-11-27 09:00");
    }

    #[test]
    fn weekdays_skip_weekend() {
        let fri = ts("2026-11-27 08:00");
        let r = Rule::weekdays(fri, &Belgrade);
        assert_eq!(show(r.next_after(fri, fri, &Belgrade)), "2026-11-30 08:00");
    }

    #[test]
    fn weekly_every_two_weeks_on_mon_wed() {
        let mon = ts("2026-11-30 18:00");
        let r = Rule::weekly(2, vec![Weekday::Mon, Weekday::Wed], mon, &Belgrade);
        let wed = r.next_after(mon, mon, &Belgrade);
        assert_eq!(show(wed), "2026-12-02 18:00");
        assert_eq!(show(r.next_after(wed, wed, &Belgrade)), "2026-12-14 18:00");
    }

    #[test]
    fn monthly_31st_is_clamped_and_comes_back() {
        let jan31 = ts("2027-01-31 10:00");
        let r = Rule::monthly(1, None, jan31, &Belgrade);
        let feb = r.next_after(jan31, jan31, &Belgrade);
        assert_eq!(show(feb), "2027-02-28 10:00");
        let mar = r.next_after(feb, feb, &Belgrade);
        assert_eq!(show(mar), "2027-03-31 10:00");
        assert_eq!(show(r.next_after(mar, mar, &Belgrade)), "2027-04-30 10:00");
    }

    #[test]
    fn monthly_last_day_and_leap_february() {
        let due = ts("2028-01-31 12:00");
        let r = Rule::monthly(1, Some(-1), due, &Belgrade);
        assert_eq!(r.to_string(), "FREQ=MONTHLY;BYMONTHDAY=-1;BYHOUR=12;BYMINUTE=0");
        let feb = r.next_after(due, due, &Belgrade);
        assert_eq!(show(feb), "2028-02-29 12:00");
        assert_eq!(show(r.next_after(feb, feb, &Belgrade)), "2028-03-31 12:00");
    }

    #[test]
    fn every_three_months() {
        let due = ts("2026-11-15 09:00");
        let r = Rule::monthly(3, None, due, &Belgrade);
        assert_eq!(show(r.next_after(due, due, &Belgrade)), "2027-02-15 09:00");
    }

    #[test]
    fn yearly_29_february() {
        let leap = ts("2028-02-29 09:00");
        let r = Rule::yearly(1, leap, &Belgrade);
        let y1 = r.next_after(leap, leap, &Belgrade);
        assert_eq!(show(y1), "2029-02-28 09:00");
        let mut t = y1;
        for _ in 0..3 {
            t = r.next_after(t, t, &Belgrade);
        }
        assert_eq!(show(t), "2032-02-29 09:00");
    }

    #[test]
    fn daily_keeps_wall_clock_time_across_dst() {
        // Europe/Belgrade: summer time starts 2026-03-29 02:00 -> 03:00
        let due = ts("2026-03-28 09:00");
        let r = Rule::daily(1, due, &Belgrade);
        let next = r.next_after(due, due, &Belgrade);
        assert_eq!(show(next), "2026-03-29 09:00");
        assert_eq!(next - due, 23 * 3600);
        // and back in autumn (2026-10-25 03:00 -> 02:00)
        let due = ts("2026-10-24 09:00");
        let next = Rule::daily(1, due, &Belgrade).next_after(due, due, &Belgrade);
        assert_eq!(next - due, 25 * 3600);
    }

    #[test]
    fn nonexistent_local_time_moves_forward() {
        let t = from_local(NaiveDateTime::parse_from_str("2026-03-29 02:30", "%Y-%m-%d %H:%M").unwrap(), &Belgrade);
        assert_eq!(show(t), "2026-03-29 03:30");
    }

    #[test]
    fn snoozed_occurrence_does_not_shift_the_rule_time() {
        let due = ts("2026-11-27 18:00");
        let r = Rule::daily(1, due, &Belgrade);
        let snoozed = due + 15 * 60;
        assert_eq!(show(r.next_after(snoozed, snoozed, &Belgrade)), "2026-11-28 18:00");
    }

    #[test]
    fn midnight() {
        let due = ts("2026-12-31 00:00");
        let r = Rule::daily(1, due, &Belgrade);
        assert_eq!(show(r.next_after(due, due, &Belgrade)), "2027-01-01 00:00");
    }
}
