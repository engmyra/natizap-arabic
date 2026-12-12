//! How often a scheduled message or a reminder comes round again,
//! and when the next time is: the same wall-clock time, skipping
//! every occurrence already missed while natizap was away.

use chrono::{DateTime, Datelike as _, Duration, Local, NaiveDate, TimeZone as _};

/// A scheduled message or reminder repeating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Repeat {
    Daily,
    Weekly,
    Monthly,
}

impl Repeat {
    /// Every repeat, in the order dialogs offer them.
    pub(crate) const ALL: [Self; 3] = [Self::Daily, Self::Weekly, Self::Monthly];

    /// Its name in English, to translate where drawn.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
            Self::Monthly => "Monthly",
        }
    }

    /// How the store keeps it.
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
        }
    }

    /// The repeat `code` names, when it names one.
    pub(crate) fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|repeat| repeat.code() == code)
    }

    /// The next time after `at` (Unix seconds) that is still ahead of
    /// `now`: the same local time of day, a day, week or month on,
    /// stepping over every occurrence `now` has passed.
    pub(crate) fn next_after(self, at: i64, now: i64) -> i64 {
        let Some(start) = Local.timestamp_opt(at, 0).single() else {
            return at;
        };
        let mut next = self.step(start);
        // A long absence skips many occurrences; step until ahead.
        // The bound only guards a clock set far into the future.
        for _ in 0..100_000 {
            if next.timestamp() > now {
                break;
            }
            next = self.step(next);
        }
        next.timestamp()
    }

    fn step(self, at: DateTime<Local>) -> DateTime<Local> {
        // By the calendar, not by 24 hours: the same time of day
        // across a daylight-saving change.
        let days = |count: i64| {
            Local
                .from_local_datetime(&(at.naive_local() + Duration::days(count)))
                .earliest()
                .unwrap_or(at + Duration::days(count))
        };
        match self {
            Self::Daily => days(1),
            Self::Weekly => days(7),
            Self::Monthly => {
                let (year, month) = if at.month() == 12 {
                    (at.year() + 1, 1)
                } else {
                    (at.year(), at.month() + 1)
                };
                // The 31st lands on the next month's last day.
                let day = at.day().min(last_day(year, month));
                NaiveDate::from_ymd_opt(year, month, day)
                    .and_then(|date| {
                        Local
                            .from_local_datetime(&date.and_time(at.time()))
                            .earliest()
                    })
                    .unwrap_or(at + Duration::days(30))
            }
        }
    }
}

/// The last day of `month` in `year`.
fn last_day(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_year, next_month, 1)
        .and_then(|first| first.pred_opt())
        .map_or(28, |last| last.day())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i32, month: u32, day: u32, hour: u32) -> i64 {
        Local
            .with_ymd_and_hms(year, month, day, hour, 0, 0)
            .single()
            .unwrap_or_else(|| panic!("the test time exists"))
            .timestamp()
    }

    #[test]
    fn daily_and_weekly_keep_the_wall_clock_time() {
        let start = at(2026, 12, 12, 9);
        assert_eq!(Repeat::Daily.next_after(start, start), at(2026, 12, 13, 9));
        assert_eq!(Repeat::Weekly.next_after(start, start), at(2026, 12, 19, 9));
    }

    #[test]
    fn missed_occurrences_are_skipped() {
        let start = at(2026, 12, 1, 9);
        let now = at(2026, 12, 12, 10);
        assert_eq!(Repeat::Daily.next_after(start, now), at(2026, 12, 13, 9));
        assert_eq!(Repeat::Weekly.next_after(start, now), at(2026, 12, 15, 9));
    }

    #[test]
    fn monthly_clamps_to_the_months_last_day() {
        let start = at(2027, 1, 31, 9);
        assert_eq!(Repeat::Monthly.next_after(start, start), at(2027, 2, 28, 9));
        let december = at(2026, 12, 15, 9);
        assert_eq!(
            Repeat::Monthly.next_after(december, december),
            at(2027, 1, 15, 9)
        );
    }
}
