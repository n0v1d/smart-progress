//! Streaks, from the outcome of each day or week (CALCULATIONS.md sections 5 and 6).

use chrono::{Datelike, Days, NaiveDate};

use crate::days::{Day, DayStatus, Exception, Met, Timeline};
use crate::schedule::Mode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Adds one.
    Hit,
    /// Ends the run, unless a freeze is used.
    Miss,
    /// Neither adds nor breaks.
    Neutral,
    /// Still open: today, or the current week.
    Pending,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Streak {
    pub current: u32,
    pub best: u32,
}

/// Counts a run. Days must be in order. Returns the streak and the days a
/// freeze saved.
pub fn run(
    days: impl IntoIterator<Item = (NaiveDate, Outcome)>,
    freezes_per_month: u32,
) -> (Streak, Vec<NaiveDate>) {
    let mut streak = Streak::default();
    let mut frozen = Vec::new();
    let mut month = None;
    let mut left = 0;
    for (date, outcome) in days {
        if month != Some((date.year(), date.month())) {
            month = Some((date.year(), date.month()));
            left = freezes_per_month;
        }
        match outcome {
            Outcome::Hit => {
                streak.current += 1;
                streak.best = streak.best.max(streak.current);
            }
            Outcome::Miss if streak.current > 0 && left > 0 => {
                left -= 1;
                frozen.push(date);
            }
            Outcome::Miss => streak.current = 0,
            Outcome::Neutral | Outcome::Pending => {}
        }
    }
    (streak, frozen)
}

/// The first day of the week a date is in. `week_start` is 1 for Monday.
pub fn week_of(date: NaiveDate, week_start: u32) -> NaiveDate {
    let into = (date.weekday().num_days_from_monday() + 8 - week_start.clamp(1, 7)) % 7;
    date - Days::new(into.into())
}

fn outcome(status: DayStatus) -> Outcome {
    match status {
        DayStatus::MetFull | DayStatus::MetMin => Outcome::Hit,
        DayStatus::Missed => Outcome::Miss,
        DayStatus::Pending => Outcome::Pending,
        DayStatus::Paused
        | DayStatus::Rest
        | DayStatus::Excused
        | DayStatus::NotScheduled
        | DayStatus::Frozen => Outcome::Neutral,
    }
}

/// Where this week stands for an "N times a week" journey.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Week {
    pub done: u32,
    pub needed: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Days,
    Weeks,
}

#[derive(Debug, Clone, Copy)]
pub struct JourneyStreak {
    pub streak: Streak,
    pub unit: Unit,
    pub week: Option<Week>,
}

/// One week of an "N times a week" plan. `days` are those of the week so far.
fn week(timeline: &Timeline, start: NaiveDate, days: &[Day], times: u32) -> Week {
    let available = start
        .iter_days()
        .take(7)
        .filter(|&date| {
            let excused = matches!(
                timeline.exception(date),
                Some(Exception::Vacation | Exception::Sick)
            );
            let inactive = timeline
                .spans
                .iter()
                .any(|s| s.from <= date && s.to.is_none_or(|to| date <= to));
            !excused && !inactive && date >= timeline.start_date && timeline.plan(date).is_some()
        })
        .count();
    let done = days
        .iter()
        .filter(|day| day.running && day.met >= Met::Minimum)
        .count();
    Week {
        done: u32::try_from(done).unwrap_or(0),
        needed: times * u32::try_from(available).unwrap_or(0) / 7,
    }
}

/// A journey's streak in the mode it has now, marking the days a freeze saved.
/// `None` when it has no daily plan.
pub fn journey(
    timeline: &Timeline,
    days: &mut [Day],
    week_start: u32,
    freezes_per_month: u32,
) -> Option<JourneyStreak> {
    let mode = timeline.versions.last()?.plan?.mode;
    let weekly = matches!(mode, Mode::TimesPerWeek(_));
    // Count only since it last changed between the two kinds of plan.
    let since = timeline
        .versions
        .iter()
        .rev()
        .take_while(|v| {
            v.plan
                .is_none_or(|p| matches!(p.mode, Mode::TimesPerWeek(_)) == weekly)
        })
        .last()?
        .from;
    let first = days.partition_point(|day| day.date < since);

    let Mode::TimesPerWeek(times) = mode else {
        let (streak, frozen) = run(
            days[first..].iter().map(|d| (d.date, outcome(d.status))),
            freezes_per_month,
        );
        for day in days.iter_mut() {
            if frozen.binary_search(&day.date).is_ok() {
                day.status = DayStatus::Frozen;
            }
        }
        return Some(JourneyStreak {
            streak,
            unit: Unit::Days,
            week: None,
        });
    };

    let today = days.last()?.date;
    let this_week = week_of(today, week_start);
    let weeks: Vec<(NaiveDate, Week)> = days[first..]
        .chunk_by(|a, b| week_of(a.date, week_start) == week_of(b.date, week_start))
        .map(|chunk| {
            let start = week_of(chunk[0].date, week_start);
            (start, week(timeline, start, chunk, times.into()))
        })
        .collect();
    let (streak, _) = run(
        weeks.iter().map(|&(start, w)| {
            let result = if w.needed == 0 {
                Outcome::Neutral
            } else if w.done >= w.needed {
                Outcome::Hit
            } else if start == this_week {
                Outcome::Pending
            } else {
                Outcome::Miss
            };
            (start, result)
        }),
        0,
    );
    Some(JourneyStreak {
        streak,
        unit: Unit::Weeks,
        week: weeks
            .last()
            .filter(|(start, _)| *start == this_week)
            .map(|&(_, w)| w),
    })
}

/// The streaks across every journey.
#[derive(Debug, Clone, Default)]
pub struct Overall {
    pub global: Streak,
    pub perfect: Streak,
    pub weekly: Streak,
    pub frozen: Vec<NaiveDate>,
}

impl Overall {
    /// What is left of this month's allowance for the global streak.
    pub fn freezes_left(&self, allowance: u32, today: NaiveDate) -> u32 {
        let used = self
            .frozen
            .iter()
            .filter(|d| (d.year(), d.month()) == (today.year(), today.month()))
            .count();
        allowance.saturating_sub(u32::try_from(used).unwrap_or(u32::MAX))
    }
}

pub struct Everything<'a> {
    /// Each journey's days, ending today.
    pub journeys: &'a [(Timeline<'a>, Vec<Day>)],
    pub everyone: &'a std::collections::BTreeMap<NaiveDate, Exception>,
    pub today: NaiveDate,
    pub week_start: u32,
    pub freezes_per_month: u32,
}

impl Everything<'_> {
    fn on(&self, date: NaiveDate) -> impl Iterator<Item = &Day> {
        self.journeys.iter().filter_map(move |(_, days)| {
            days.binary_search_by_key(&date, |d| d.date)
                .ok()
                .map(|i| &days[i])
        })
    }

    fn open(&self, date: NaiveDate) -> Outcome {
        if date < self.today {
            Outcome::Miss
        } else {
            Outcome::Pending
        }
    }

    fn global_day(&self, date: NaiveDate) -> Outcome {
        if self.everyone.contains_key(&date) {
            Outcome::Neutral
        } else if self.on(date).any(|d| d.running && d.met >= Met::Minimum) {
            Outcome::Hit
        } else if self.on(date).any(Day::fixed) {
            self.open(date)
        } else {
            Outcome::Neutral
        }
    }

    fn perfect_day(&self, date: NaiveDate) -> Outcome {
        let mut planned = self.on(date).filter(|d| d.fixed()).peekable();
        if self.everyone.contains_key(&date) || planned.peek().is_none() {
            Outcome::Neutral
        } else if planned.all(|d| d.met == Met::Full) {
            Outcome::Hit
        } else {
            self.open(date)
        }
    }

    /// Planned journey-days of a week, and how many met their minimum. Days
    /// still to come count as planned.
    fn week(&self, start: NaiveDate) -> (u32, u32) {
        let mut planned = 0;
        let mut met = 0;
        for date in start.iter_days().take(7) {
            for (timeline, _) in self.journeys {
                let day = timeline.day(date, self.today);
                if day.fixed() {
                    planned += 1;
                    met += u32::from(date <= self.today && day.met >= Met::Minimum);
                }
            }
        }
        (planned, met)
    }

    pub fn streaks(&self) -> Overall {
        let Some(first) = self
            .journeys
            .iter()
            .filter_map(|(_, days)| days.first())
            .map(|d| d.date)
            .min()
        else {
            return Overall::default();
        };
        let dates: Vec<NaiveDate> = first.iter_days().take_while(|&d| d <= self.today).collect();
        let (global, frozen) = run(
            dates.iter().map(|&d| (d, self.global_day(d))),
            self.freezes_per_month,
        );
        let (perfect, _) = run(dates.iter().map(|&d| (d, self.perfect_day(d))), 0);

        let this_week = week_of(self.today, self.week_start);
        let (weekly, _) = run(
            week_of(first, self.week_start)
                .iter_weeks()
                .take_while(|&start| start <= this_week)
                .map(|start| {
                    let (planned, met) = self.week(start);
                    let result = if planned == 0 {
                        Outcome::Neutral
                    } else if met * 100 >= planned * 80 {
                        Outcome::Hit
                    } else if start == this_week {
                        Outcome::Pending
                    } else {
                        Outcome::Miss
                    };
                    (start, result)
                }),
            0,
        );
        Overall {
            global,
            perfect,
            weekly,
            frozen,
        }
    }
}
