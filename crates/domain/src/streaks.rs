//! Streaks and the freezes that protect them, from the outcome of each day or
//! week (CALCULATIONS.md sections 5 and 6).

use std::collections::BTreeMap;

use chrono::{Datelike, Days, NaiveDate};

use crate::days::{Day, DayStatus, Exception, Met, Timeline};
use crate::schedule::Mode;

/// Days met in a row on one journey that earn it a streak freeze.
pub const STREAK_FREEZE_AFTER: u32 = 3;
/// Days in a row on the global streak that earn a day freeze.
pub const DAY_FREEZE_AFTER: u32 = 10;
/// Earned freezes of one kind held at most.
pub const EARNED_HELD: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Adds one.
    Hit,
    /// Ends the run.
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

impl Streak {
    fn add(&mut self) {
        self.current += 1;
        self.best = self.best.max(self.current);
    }
}

/// Counts a run that nothing protects. Days must be in order.
pub fn run(days: impl IntoIterator<Item = (NaiveDate, Outcome)>) -> Streak {
    let mut streak = Streak::default();
    for (_, outcome) in days {
        match outcome {
            Outcome::Hit => streak.add(),
            Outcome::Miss => streak.current = 0,
            Outcome::Neutral | Outcome::Pending => {}
        }
    }
    streak
}

/// A run that earns a freeze every few days in a row.
#[derive(Debug, Clone, Copy)]
struct Guarded {
    streak: Streak,
    every: u32,
    toward: u32,
    earned: u32,
}

impl Guarded {
    fn new(every: u32) -> Self {
        Self {
            streak: Streak::default(),
            every,
            toward: 0,
            earned: 0,
        }
    }

    fn hit(&mut self) {
        self.streak.add();
        self.toward += 1;
        if self.toward == self.every {
            self.toward = 0;
            self.earned = (self.earned + 1).min(EARNED_HELD);
        }
    }

    fn at_risk(&self) -> bool {
        self.streak.current > 0
    }

    /// A freeze kept the streak, but the days in a row start again.
    fn save(&mut self) {
        self.toward = 0;
    }

    fn lose(&mut self) {
        self.streak.current = 0;
        self.toward = 0;
    }
}

/// Freezes bought, as the day each was bought, oldest first.
#[derive(Debug, Clone, Default)]
pub struct Bought {
    pub streak: Vec<NaiveDate>,
    pub day: Vec<NaiveDate>,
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
    /// Earned streak freezes held, and days in a row towards the next.
    pub freezes: u32,
    pub toward_freeze: u32,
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

/// The mode a journey has now, and the day it last changed between the two
/// kinds of plan. `None` without a daily plan.
fn current_plan(timeline: &Timeline, today: NaiveDate) -> Option<(Mode, NaiveDate)> {
    // A change still to come does not count yet.
    let started = timeline.versions.partition_point(|v| v.from <= today);
    let versions = &timeline.versions[..started];
    let mode = versions.last()?.plan?.mode;
    let weekly = matches!(mode, Mode::TimesPerWeek(_));
    let since = versions
        .iter()
        .rev()
        .take_while(|v| {
            v.plan
                .is_none_or(|p| matches!(p.mode, Mode::TimesPerWeek(_)) == weekly)
        })
        .last()?
        .from;
    Some((mode, since))
}

/// The streak of an "N times a week" journey. `days` end today.
fn weekly(
    timeline: &Timeline,
    days: &[Day],
    since: NaiveDate,
    current: u32,
    week_start: u32,
) -> JourneyStreak {
    let first = days.partition_point(|day| day.date < since);
    let this_week = days.last().map(|day| week_of(day.date, week_start));
    let today = days.last().map(|day| day.date);
    let mut streak = Streak::default();
    let weeks: Vec<(NaiveDate, Week)> = days[first..]
        .chunk_by(|a, b| week_of(a.date, week_start) == week_of(b.date, week_start))
        .map(|chunk| {
            let start = week_of(chunk[0].date, week_start);
            // Each week keeps the number of times it asked for then.
            let times = chunk.iter().rev().find_map(|day| match day.mode {
                Some(Mode::TimesPerWeek(then)) => Some(u32::from(then)),
                _ => None,
            });
            let w = week(timeline, start, chunk, times.unwrap_or(current));
            if let Some(today) = today
                && chunk.iter().any(|day| timeline.restarts(day.date, today))
            {
                streak.current = 0;
            }
            if w.needed > 0 && w.done >= w.needed {
                streak.add();
            } else if w.needed > 0 && Some(start) != this_week {
                streak.current = 0;
            }
            (start, w)
        })
        .collect();
    JourneyStreak {
        streak,
        unit: Unit::Weeks,
        week: weeks
            .last()
            .filter(|(start, _)| Some(*start) == this_week)
            .map(|&(_, w)| w),
        freezes: 0,
        toward_freeze: 0,
    }
}

/// The streaks across every journey.
#[derive(Debug, Clone, Default)]
pub struct Overall {
    pub global: Streak,
    pub perfect: Streak,
    pub weekly: Streak,
    /// Days the global streak was saved.
    pub frozen: Vec<NaiveDate>,
    /// Bought streak freezes still unused.
    pub bought_streak_freezes: u32,
    /// Day freezes held, earned and bought.
    pub day_freezes: u32,
    /// Days in a row towards the next day freeze.
    pub toward_day_freeze: u32,
}

pub struct Everything<'a, 't> {
    /// Each journey's days, ending today.
    pub journeys: &'a mut [(Timeline<'t>, Vec<Day>)],
    pub everyone: &'a BTreeMap<NaiveDate, Exception>,
    pub today: NaiveDate,
    pub week_start: u32,
    pub bought: &'a Bought,
}

impl Everything<'_, '_> {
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
            for (timeline, _) in self.journeys.iter() {
                let day = timeline.day(date, self.today);
                if day.fixed() {
                    planned += 1;
                    met += u32::from(date <= self.today && day.met >= Met::Minimum);
                }
            }
        }
        (planned, met)
    }

    /// Every streak, marking the days a freeze saved. Freezes are shared out in
    /// date order: a journey's own first, then a bought one, then a day freeze.
    /// The journeys' answers are in the order they were given, empty for one
    /// without a daily plan.
    pub fn settle(&mut self) -> (Vec<Option<JourneyStreak>>, Overall) {
        let plans: Vec<_> = self
            .journeys
            .iter()
            .map(|(timeline, _)| current_plan(timeline, self.today))
            .collect();
        let mut runs = vec![Guarded::new(STREAK_FREEZE_AFTER); plans.len()];
        let mut global = Guarded::new(DAY_FREEZE_AFTER);
        let mut frozen = Vec::new();
        let (mut spare_streak, mut spare_day) = (0u32, 0u32);
        let mut bought_streak = self.bought.streak.iter().peekable();
        let mut bought_day = self.bought.day.iter().peekable();

        let first = self
            .journeys
            .iter()
            .filter_map(|(_, days)| days.first())
            .map(|d| d.date)
            .min();
        let dates: Vec<NaiveDate> = first
            .into_iter()
            .flat_map(|first| first.iter_days())
            .take_while(|&d| d <= self.today)
            .collect();
        for &date in &dates {
            while bought_streak.next_if(|&&on| on <= date).is_some() {
                spare_streak += 1;
            }
            while bought_day.next_if(|&&on| on <= date).is_some() {
                spare_day += 1;
            }
            // Missed, with nothing of its own to protect it.
            let mut open = Vec::new();
            let mut saved = false;
            for (i, (timeline, days)) in self.journeys.iter_mut().enumerate() {
                let Some((Mode::Weekdays(_), since)) = plans[i] else {
                    continue;
                };
                let Ok(at) = days.binary_search_by_key(&date, |d| d.date) else {
                    continue;
                };
                if date < since {
                    continue;
                }
                let run = &mut runs[i];
                if timeline.restarts(date, self.today) {
                    run.lose();
                }
                match outcome(days[at].status) {
                    Outcome::Hit => run.hit(),
                    Outcome::Miss if !run.at_risk() => run.lose(),
                    Outcome::Miss if run.earned > 0 || spare_streak > 0 => {
                        if run.earned > 0 {
                            run.earned -= 1;
                        } else {
                            spare_streak -= 1;
                        }
                        run.save();
                        saved = true;
                        days[at].status = DayStatus::Frozen;
                    }
                    Outcome::Miss => open.push((i, at)),
                    Outcome::Neutral | Outcome::Pending => {}
                }
            }

            let day = self.global_day(date);
            let lost = day == Outcome::Miss && global.at_risk();
            // Every journey due was protected, so the day is too.
            let covered = lost && saved && open.is_empty();
            // Otherwise one day freeze covers everything missed that day.
            let shield =
                !covered && (lost || !open.is_empty()) && (global.earned > 0 || spare_day > 0);
            if shield {
                if global.earned > 0 {
                    global.earned -= 1;
                } else {
                    spare_day -= 1;
                }
            }
            for (i, at) in open {
                if shield {
                    runs[i].save();
                    self.journeys[i].1[at].status = DayStatus::Frozen;
                } else {
                    runs[i].lose();
                }
            }
            match day {
                Outcome::Hit => global.hit(),
                Outcome::Miss if lost && (shield || covered) => {
                    global.save();
                    frozen.push(date);
                }
                Outcome::Miss => global.lose(),
                Outcome::Neutral | Outcome::Pending => {}
            }
        }

        spare_streak += u32::try_from(bought_streak.count()).unwrap_or(0);
        spare_day += u32::try_from(bought_day.count()).unwrap_or(0);

        let journeys = self
            .journeys
            .iter()
            .zip(plans)
            .zip(runs)
            .map(|(((timeline, days), plan), run)| {
                Some(match plan? {
                    (Mode::TimesPerWeek(times), since) => {
                        weekly(timeline, days, since, times.into(), self.week_start)
                    }
                    (Mode::Weekdays(_), _) => JourneyStreak {
                        streak: run.streak,
                        unit: Unit::Days,
                        week: None,
                        freezes: run.earned,
                        toward_freeze: run.toward,
                    },
                })
            })
            .collect();

        let perfect = run(dates.iter().map(|&d| (d, self.perfect_day(d))));
        let this_week = week_of(self.today, self.week_start);
        let weeks = first
            .into_iter()
            .flat_map(|first| week_of(first, self.week_start).iter_weeks())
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
            });
        let overall = Overall {
            global: global.streak,
            perfect,
            weekly: run(weeks),
            frozen,
            bought_streak_freezes: spare_streak,
            day_freezes: global.earned + spare_day,
            toward_day_freeze: global.toward,
        };
        (journeys, overall)
    }
}
