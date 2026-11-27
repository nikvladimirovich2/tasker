//! All timestamps are stored as unix seconds in UTC; conversions to wall-clock time go through
//! a `TimeZone` so tests can use a fixed zone (DST included) and the app uses `chrono::Local`.

use chrono::{DateTime, LocalResult, NaiveDateTime, TimeZone, Utc};

pub type Ts = i64;

pub fn now() -> Ts {
    Utc::now().timestamp()
}

pub fn to_local<Tz: TimeZone>(ts: Ts, tz: &Tz) -> DateTime<Tz> {
    tz.from_utc_datetime(&DateTime::<Utc>::from_timestamp(ts, 0).unwrap_or_default().naive_utc())
}

/// Wall-clock time in `tz` -> UTC timestamp. Ambiguous times (clocks go back) take the first
/// instant; non-existent times (clocks jump forward) move forward by the gap, so 02:30 on a
/// spring-forward night becomes 03:30.
pub fn from_local<Tz: TimeZone>(naive: NaiveDateTime, tz: &Tz) -> Ts {
    match tz.from_local_datetime(&naive) {
        LocalResult::Single(t) => t.timestamp(),
        LocalResult::Ambiguous(a, _) => a.timestamp(),
        LocalResult::None => {
            for minutes in (15..=180).step_by(15) {
                let shifted = naive + chrono::Duration::minutes(minutes);
                if let Some(t) = tz.from_local_datetime(&shifted).earliest() {
                    return t.timestamp();
                }
            }
            naive.and_utc().timestamp()
        }
    }
}
