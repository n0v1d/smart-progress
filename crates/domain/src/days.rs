//! What each day of one journey amounted to (CALCULATIONS.md sections 4, 5 and 8).

use std::collections::BTreeMap;

use chrono::NaiveDate;
use rust_decimal::Decimal;

use crate::{
    events::History,
    schedule::{Mode, Plan},
};

/// A day set apart from the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exception {
    Rest,
    Vacation,
    Sick,
    /// A session moved to this day: it counts as scheduled.
    Extra,
}

impl Exception {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "rest" => Some(Self::Rest),
            "vacation" => Some(Self::Vacation),
            "sick" => Some(Self::Sick),
            "extra" => Some(Self::Extra),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Vacation => "vacation",
            Self::Sick => "sick",
            Self::Extra => "extra",
        }
    }
}

/// Why a journey was not running for a stretch of days.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inactive {
    Paused,
    /// Completed, archived or stopped.
    Ended,
    /// Still an idea or a plan.
    NotStarted,
}

impl Inactive {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "paused" => Some(Self::Paused),
            "ended" => Some(Self::Ended),
            "not_started" => Some(Self::NotStarted),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Span {
    pub reason: Inactive,
    pub from: NaiveDate,
    /// The last day of the span. Empty while it is still running.
    pub to: Option<NaiveDate>,
    /// A whole day in it starts the journey's streak again.
    pub restarts: bool,
}

/// The plan from a day onwards. `None` records that it was removed.
#[derive(Debug, Clone, Copy)]
pub struct Version {
    pub from: NaiveDate,
    pub plan: Option<Plan>,
}

/// Everything needed to judge a journey's days.
#[derive(Debug, Clone, Copy)]
pub struct Timeline<'a> {
    pub start_date: NaiveDate,
    /// Sorted by date.
    pub versions: &'a [Version],
    pub spans: &'a [Span],
    /// Exceptions for this journey only.
    pub own: &'a BTreeMap<NaiveDate, Exception>,
    /// Exceptions for every journey.
    pub everyone: &'a BTreeMap<NaiveDate, Exception>,
    pub history: &'a History,
    pub target: Option<Decimal>,
    /// For a target that has grown, as a task list does: what was added, and
    /// when. Empty otherwise.
    pub added: &'a [(NaiveDate, Decimal)],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Met {
    No,
    Minimum,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayStatus {
    Paused,
    Rest,
    Excused,
    NotScheduled,
    MetFull,
    MetMin,
    Pending,
    Frozen,
    Missed,
}

impl DayStatus {
    pub fn name(self) -> &'static str {
        match self {
            Self::Paused => "paused",
            Self::Rest => "rest",
            Self::Excused => "excused",
            Self::NotScheduled => "not_scheduled",
            Self::MetFull => "met_full",
            Self::MetMin => "met_min",
            Self::Pending => "pending",
            Self::Frozen => "frozen",
            Self::Missed => "missed",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Day {
    pub date: NaiveDate,
    pub status: DayStatus,
    pub credit: Decimal,
    /// The plan in force and what it asked, smaller on the final stretch.
    pub mode: Option<Mode>,
    pub targets: Option<(Decimal, Decimal)>,
    /// How far the work got, whether or not the day was scheduled.
    pub met: Met,
    /// The journey was running, so this day's work counts towards streaks.
    pub running: bool,
}

impl Day {
    /// The plan asked for work on this day.
    pub fn planned(&self) -> bool {
        matches!(
            self.status,
            DayStatus::MetFull
                | DayStatus::MetMin
                | DayStatus::Pending
                | DayStatus::Frozen
                | DayStatus::Missed
        )
    }

    /// Planned on fixed weekdays, the kind of day that can be missed.
    pub fn fixed(&self) -> bool {
        matches!(self.mode, Some(Mode::Weekdays(_))) && self.planned()
    }
}

impl Timeline<'_> {
    pub fn exception(&self, date: NaiveDate) -> Option<Exception> {
        self.own
            .get(&date)
            .or_else(|| self.everyone.get(&date))
            .copied()
    }

    pub fn plan(&self, date: NaiveDate) -> Option<Plan> {
        self.versions
            .iter()
            .rev()
            .find(|version| version.from <= date)
            .and_then(|version| version.plan)
    }

    /// The span a day falls in, and whether it is the span's first day.
    fn span(&self, date: NaiveDate) -> Option<(Inactive, bool)> {
        self.spans
            .iter()
            .find(|span| span.from <= date && span.to.is_none_or(|to| date <= to))
            .map(|span| (span.reason, span.from == date))
    }

    /// Whether the journey's streak starts again at this day: it was off for
    /// the whole of it. A finished journey keeps showing its streak until it
    /// runs again.
    pub fn restarts(&self, date: NaiveDate, today: NaiveDate) -> bool {
        date < today
            && self.spans.iter().any(|s| {
                s.restarts
                    && s.from <= date
                    && s.to.is_none_or(|to| date <= to)
                    && (s.to.is_some() || s.reason == Inactive::Paused)
            })
    }

    /// The overall target as it stood on a day.
    pub fn target_on(&self, date: NaiveDate) -> Option<Decimal> {
        let later: Decimal = self
            .added
            .iter()
            .filter(|(on, _)| *on > date)
            .map(|(_, amount)| *amount)
            .sum();
        self.target.map(|target| target - later)
    }

    pub fn day(&self, date: NaiveDate, today: NaiveDate) -> Day {
        let credit = self.history.credit(date);
        let span = self.span(date);
        let started = date >= self.start_date;
        // The day a journey ends can still be won.
        let ending = span == Some((Inactive::Ended, true));
        let running = started && (span.is_none() || ending);

        let plan = self.plan(date);
        let before = self.history.before(date);
        let target = self.target_on(date);
        let finished = target.is_some_and(|target| before >= target);
        let targets = plan
            .filter(|_| !finished)
            .map(|plan| plan.day_targets(target, before));
        let met = match targets {
            Some((full, _)) if running && credit >= full => Met::Full,
            Some((_, min)) if running && credit >= min => Met::Minimum,
            _ => Met::No,
        };

        let exception = self.exception(date);
        let scheduled = targets.is_some()
            && plan
                .is_some_and(|plan| exception == Some(Exception::Extra) || plan.is_scheduled(date));
        let status = match (span, exception) {
            (Some((Inactive::Paused, _)), _) => DayStatus::Paused,
            _ if !running => DayStatus::NotScheduled,
            (_, Some(Exception::Rest)) => DayStatus::Rest,
            (_, Some(Exception::Vacation | Exception::Sick)) => DayStatus::Excused,
            _ if !scheduled => DayStatus::NotScheduled,
            _ if met == Met::Full => DayStatus::MetFull,
            _ if met == Met::Minimum => DayStatus::MetMin,
            _ if ending => DayStatus::NotScheduled,
            // With "N times a week" no single day can be missed.
            _ if matches!(plan.map(|p| p.mode), Some(Mode::TimesPerWeek(_))) => {
                if date < today {
                    DayStatus::NotScheduled
                } else {
                    DayStatus::Pending
                }
            }
            _ if date >= today => DayStatus::Pending,
            _ => DayStatus::Missed,
        };

        Day {
            date,
            status,
            credit,
            mode: plan.map(|p| p.mode),
            targets,
            met,
            running,
        }
    }

    /// The first day worth looking at: the first plan or the first entry.
    pub fn first_day(&self) -> Option<NaiveDate> {
        let planned = self.versions.first().map(|v| v.from);
        planned.into_iter().chain(self.history.first_day()).min()
    }

    /// Every day from the first worth looking at to today.
    pub fn days(&self, today: NaiveDate) -> Vec<Day> {
        let Some(first) = self.first_day() else {
            return Vec::new();
        };
        // A very old entry must not make this walk centuries.
        let earliest = today - chrono::Days::new(3660);
        first
            .max(earliest)
            .iter_days()
            .take_while(|&date| date <= today)
            .map(|date| self.day(date, today))
            .collect()
    }
}

/// Heatmap level of one journey's day, 0 to 4.
pub fn level(day: &Day) -> u8 {
    if day.credit <= Decimal::ZERO {
        return 0;
    }
    let Some((full, min)) = day.targets else {
        return 2;
    };
    if full > Decimal::ZERO && day.credit >= full * Decimal::new(15, 1) {
        4
    } else if day.credit >= full {
        3
    } else if day.credit >= min {
        2
    } else {
        1
    }
}

/// Heatmap level across journeys: each day's work against its own targets.
pub fn global_level<'a>(days: impl IntoIterator<Item = &'a Day>) -> u8 {
    let cap = Decimal::new(15, 1);
    let mut total = Decimal::ZERO;
    let mut scheduled = 0u32;
    for day in days {
        if day.fixed() {
            scheduled += 1;
        }
        if day.credit <= Decimal::ZERO {
            continue;
        }
        total += match day.targets {
            Some((full, _)) if full > Decimal::ZERO => (day.credit / full).min(cap),
            _ => Decimal::new(5, 1),
        };
    }
    if total <= Decimal::ZERO {
        return 0;
    }
    let ratio = total / Decimal::from(scheduled.max(1));
    if ratio >= Decimal::ONE {
        4
    } else if ratio >= Decimal::new(67, 2) {
        3
    } else if ratio >= Decimal::new(34, 2) {
        2
    } else {
        1
    }
}

/// Active, but no work for at least 5 days that included 2 or more planned ones.
pub fn neglected(days: &[Day]) -> bool {
    // Today is not over, so it cannot count against you.
    let past = days.len().saturating_sub(1);
    let idle = days[..past]
        .iter()
        .rev()
        .take_while(|day| day.credit <= Decimal::ZERO);
    let (mut length, mut planned) = (0, 0);
    for day in idle {
        length += 1;
        planned += u32::from(day.fixed());
    }
    let worked_today = days.last().is_some_and(|d| d.credit > Decimal::ZERO);
    !worked_today && length >= 5 && planned >= 2
}

/// Share of planned days whose minimum was met, over the last 30 days.
pub fn consistency(days: &[Day]) -> Option<u32> {
    let recent = &days[days.len().saturating_sub(30)..];
    let counted: Vec<_> = recent
        .iter()
        .filter(|d| d.fixed() && d.status != DayStatus::Pending)
        .collect();
    let total = u32::try_from(counted.len()).ok()?;
    let met = u32::try_from(
        counted
            .iter()
            .filter(|d| matches!(d.status, DayStatus::MetMin | DayStatus::MetFull))
            .count(),
    )
    .ok()?;
    (met * 100).checked_div(total)
}

/// How much of the planned work is done, 0 to 100, rounded down.
/// Each item is (work done, target).
pub fn completion(items: &[(Decimal, Decimal)]) -> Option<u32> {
    use rust_decimal::prelude::ToPrimitive;
    let shares: Vec<Decimal> = items
        .iter()
        .filter(|(_, target)| *target > Decimal::ZERO)
        .map(|(done, target)| (*done / *target).min(Decimal::ONE))
        .collect();
    let count = u32::try_from(shares.len()).ok().filter(|&n| n > 0)?;
    let sum: Decimal = shares.into_iter().sum();
    (sum * Decimal::ONE_HUNDRED / Decimal::from(count))
        .floor()
        .to_u32()
}

/// Of the planned days given, how many met at least the minimum, and the full target.
pub fn tally<'a>(days: impl IntoIterator<Item = &'a Day>) -> (u32, u32, u32) {
    let (mut planned, mut min, mut full) = (0, 0, 0);
    for day in days {
        planned += 1;
        min += u32::from(matches!(day.status, DayStatus::MetMin | DayStatus::MetFull));
        full += u32::from(day.status == DayStatus::MetFull);
    }
    (planned, min, full)
}

/// Which of today's journeys to begin with, as an index. Each is given as
/// `(status, priority rank with 0 highest, current streak)`; unplanned days
/// never qualify. Minimums come first, because they are what keeps streaks;
/// then higher priority, then the longer streak at risk.
pub fn start_here(today: &[(DayStatus, u8, u32)]) -> Option<usize> {
    let pick = |wanted: DayStatus| {
        today
            .iter()
            .enumerate()
            .filter(|(_, (status, ..))| *status == wanted)
            .min_by_key(|(_, (_, priority, streak))| (*priority, std::cmp::Reverse(*streak)))
            .map(|(index, _)| index)
    };
    pick(DayStatus::Pending).or_else(|| pick(DayStatus::MetMin))
}

#[cfg(test)]
#[path = "days_tests.rs"]
mod tests;
