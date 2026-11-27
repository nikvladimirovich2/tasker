//! All timestamps are stored as unix seconds in UTC; conversions to wall-clock time go through
//! a `TimeZone` so tests can use a fixed zone (DST included) and the app uses `chrono::Local`.

use chrono::{DateTime, LocalResult, NaiveDateTime, Offset, TimeZone, Utc};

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
            // In a spring-forward gap: use the offset that was valid just before the gap, which
            // moves the wall-clock time forward by the gap length (02:30 -> 03:30).
            match tz.from_local_datetime(&(naive - chrono::Duration::hours(3))).earliest() {
                Some(before) => naive.and_utc().timestamp() - before.offset().fix().local_minus_utc() as i64,
                None => naive.and_utc().timestamp(),
            }
        }
    }
}
