//! Experience points and levels (CALCULATIONS.md section 9).
//!
//! These functions say what *should* have been awarded, given everything that
//! happened. The server compares that with its ledger and records the difference,
//! so doing, undoing and redoing something never counts twice.

use std::collections::BTreeMap;

use chrono::NaiveDate;

use crate::{
    days::{Day, DayStatus},
    schedule::Mode,
    streaks,
};

pub const DAILY_MINIMUM: i64 = 10;
/// On top of the minimum, so a full day is worth 25.
pub const DAILY_FULL: i64 = 15;
pub const FOCUS: i64 = 15;
/// The shortest session worth points, in seconds.
pub const FOCUS_SECONDS: i32 = 25 * 60;
pub const FOCUS_PER_DAY: i64 = 4;
pub const JOURNAL: i64 = 10;
/// The shortest entry worth points, in characters.
pub const JOURNAL_CHARACTERS: i32 = 50;
pub const MILESTONE: i64 = 50;
pub const COMPLETION: i64 = 100;
pub const STREAK: i64 = 100;
pub const STREAK_DAYS: u32 = 30;
/// The most one date can earn, from everything together.
pub const DAILY_LIMIT: i64 = 100;

/// One thing worth points. `key` names it, so it can only count once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Award {
    pub key: String,
    pub amount: i64,
    pub date: NaiveDate,
    pub title: String,
}

fn award(key: String, amount: i64, date: NaiveDate, title: String) -> Award {
    Award {
        key,
        amount,
        date,
        title,
    }
}

/// Daily goals and 30-day streaks of one journey. `days` are in order.
pub fn journey(id: &str, name: &str, days: &[Day], week_start: u32) -> Vec<Award> {
    let mut awards = Vec::new();
    let mut weeks: BTreeMap<NaiveDate, u8> = BTreeMap::new();
    // The current run: when it began and how many days it has.
    let (mut began, mut length) = (None, 0u32);
    for day in days {
        let met = matches!(day.status, DayStatus::MetMin | DayStatus::MetFull);
        if day.status == DayStatus::Missed {
            (began, length) = (None, 0);
        }
        if !met {
            continue;
        }
        if let Some(Mode::TimesPerWeek(times)) = day.mode {
            // Only as many days as the plan asks for, each week.
            let count = weeks
                .entry(streaks::week_of(day.date, week_start))
                .or_default();
            if *count >= times {
                continue;
            }
            *count += 1;
        } else {
            let start = *began.get_or_insert(day.date);
            length += 1;
            if length == STREAK_DAYS {
                awards.push(award(
                    format!("streak:{id}:{start}"),
                    STREAK,
                    day.date,
                    format!("{name}: {STREAK_DAYS}-day streak"),
                ));
            }
        }
        awards.push(award(
            format!("daily_min:{id}:{}", day.date),
            DAILY_MINIMUM,
            day.date,
            format!("{name}: daily minimum"),
        ));
        if day.status == DayStatus::MetFull {
            awards.push(award(
                format!("daily_full:{id}:{}", day.date),
                DAILY_FULL,
                day.date,
                format!("{name}: full daily goal"),
            ));
        }
    }
    awards
}

/// Long enough focus sessions, one date per session.
pub fn focus(dates: &[NaiveDate]) -> Vec<Award> {
    let mut per_day: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    for date in dates {
        *per_day.entry(*date).or_default() += 1;
    }
    per_day
        .into_iter()
        .map(|(date, count)| {
            award(
                format!("focus:{date}"),
                FOCUS * count.min(FOCUS_PER_DAY),
                date,
                "Focus sessions".into(),
            )
        })
        .collect()
}

/// Dates with at least one journal entry long enough to count.
pub fn journal(dates: &[NaiveDate]) -> Vec<Award> {
    let mut dates = dates.to_vec();
    dates.sort_unstable();
    dates.dedup();
    dates
        .into_iter()
        .map(|date| {
            award(
                format!("journal:{date}"),
                JOURNAL,
                date,
                "Journal entry".into(),
            )
        })
        .collect()
}

pub fn milestone(id: &str, journey: &str, title: &str, date: NaiveDate) -> Award {
    award(
        format!("milestone:{id}"),
        MILESTONE,
        date,
        format!("{journey}: milestone \u{201c}{title}\u{201d}"),
    )
}

pub fn completion(id: &str, name: &str, date: NaiveDate) -> Award {
    award(
        format!("completed:{id}"),
        COMPLETION,
        date,
        format!("{name}: finished"),
    )
}

/// Takes off what a date earned over the limit, as one row of its own.
pub fn limited(mut awards: Vec<Award>) -> Vec<Award> {
    let mut per_day: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    for a in &awards {
        *per_day.entry(a.date).or_default() += a.amount;
    }
    awards.extend(
        per_day
            .into_iter()
            .filter(|&(_, total)| total > DAILY_LIMIT)
            .map(|(date, total)| {
                award(
                    format!("limit:{date}"),
                    DAILY_LIMIT - total,
                    date,
                    format!("Daily limit of {DAILY_LIMIT} XP"),
                )
            }),
    );
    awards
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    pub level: u32,
    /// Points earned within this level, and how many the level spans.
    pub into: i64,
    pub span: i64,
}

/// Points needed in all to reach a level: `50 × L × (L − 1)`.
pub fn threshold(level: u32) -> i64 {
    let level = i64::from(level);
    50 * level * (level - 1)
}

pub fn level(total: i64) -> Level {
    let total = total.max(0);
    let mut level = 1;
    while threshold(level + 1) <= total {
        level += 1;
    }
    Level {
        level,
        into: total - threshold(level),
        span: threshold(level + 1) - threshold(level),
    }
}

#[cfg(test)]
mod tests {
    use chrono::Days;

    use super::*;
    use crate::days::Met;

    fn date(day: u64) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 3, 2).unwrap() + Days::new(day)
    }

    fn day(offset: u64, status: DayStatus, mode: Mode) -> Day {
        Day {
            date: date(offset),
            status,
            credit: 1.into(),
            mode: Some(mode),
            targets: None,
            met: Met::Minimum,
            running: true,
        }
    }

    fn total(awards: &[Award]) -> i64 {
        awards.iter().map(|a| a.amount).sum()
    }

    #[test]
    fn levels_follow_the_table() {
        assert_eq!(level(0).level, 1);
        assert_eq!(level(99).level, 1);
        assert_eq!(level(100).level, 2);
        assert_eq!(level(300).level, 3);
        assert_eq!(level(600).level, 4);
        assert_eq!(level(4500).level, 10);
        assert_eq!(
            level(350),
            Level {
                level: 3,
                into: 50,
                span: 300
            }
        );
        assert_eq!(level(-20).level, 1);
    }

    #[test]
    fn a_full_day_is_worth_twenty_five_and_a_rest_day_nothing() {
        let daily = Mode::Weekdays(127);
        let days = [
            day(0, DayStatus::MetMin, daily),
            day(1, DayStatus::MetFull, daily),
            day(2, DayStatus::Rest, daily),
            day(3, DayStatus::NotScheduled, daily),
        ];
        assert_eq!(total(&journey("j", "Rust", &days, 1)), 10 + 25);
    }

    #[test]
    fn a_week_counts_no_more_days_than_it_asks_for() {
        let twice = Mode::TimesPerWeek(2);
        // Five days in the first week, one in the next.
        let days: Vec<_> = [0, 1, 2, 3, 4, 7]
            .map(|offset| day(offset, DayStatus::MetMin, twice))
            .into();
        assert_eq!(total(&journey("j", "Run", &days, 1)), 30);
    }

    #[test]
    fn each_streak_of_thirty_days_counts_once() {
        let daily = Mode::Weekdays(127);
        let mut days: Vec<_> = (0..45).map(|d| day(d, DayStatus::MetMin, daily)).collect();
        let streaks = |days: &[Day]| {
            journey("j", "Rust", days, 1)
                .into_iter()
                .filter(|a| a.key.starts_with("streak:"))
                .collect::<Vec<_>>()
        };
        assert_eq!(streaks(&days).len(), 1);
        assert_eq!(streaks(&days)[0].date, date(29));
        // Breaking the run early leaves neither part long enough.
        days[20].status = DayStatus::Missed;
        assert!(streaks(&days).is_empty());
    }

    #[test]
    fn focus_and_journal_have_daily_limits() {
        let sessions = [date(0); 6];
        assert_eq!(total(&focus(&sessions)), 60);
        assert_eq!(total(&journal(&sessions)), 10);
    }

    #[test]
    fn a_date_earns_no_more_than_the_limit() {
        // Three finished journeys and a journal entry on one date, little on the next.
        let mut awards: Vec<_> = ["a", "b", "c"]
            .map(|id| completion(id, "Book", date(0)))
            .into();
        awards.extend(journal(&[date(0), date(1)]));
        let awards = limited(awards);
        let on = |day| {
            total(
                &awards
                    .iter()
                    .filter(|a| a.date == day)
                    .cloned()
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(on(date(0)), DAILY_LIMIT);
        assert_eq!(on(date(1)), JOURNAL);
    }
}
