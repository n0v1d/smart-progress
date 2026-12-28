//! Which days a journey is planned for, and how much (CALCULATIONS.md section 4).

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;

use crate::tracking::{self, Method};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Fixed days: one bit per day, Monday first.
    Weekdays(u8),
    /// Any days, this many of them each week.
    TimesPerWeek(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub mode: Mode,
    pub full_target: Decimal,
    pub min_target: Decimal,
    pub weekly_target: Option<Decimal>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    NoDays,
    BadTimesPerWeek,
    FullTarget(tracking::Invalid),
    MinTarget(tracking::Invalid),
    MinAboveFull,
    WeeklyTarget(tracking::Invalid),
}

impl Plan {
    pub fn check(&self, method: Method) -> Result<(), Invalid> {
        match self.mode {
            Mode::Weekdays(days) if !(1..=127).contains(&days) => return Err(Invalid::NoDays),
            Mode::TimesPerWeek(times) if !(1..=7).contains(&times) => {
                return Err(Invalid::BadTimesPerWeek);
            }
            _ => {}
        }
        let positive = |value: Decimal| {
            if value <= Decimal::ZERO {
                Err(tracking::Invalid::NotPositive)
            } else {
                method.check_value(value)
            }
        };
        positive(self.full_target).map_err(Invalid::FullTarget)?;
        positive(self.min_target).map_err(Invalid::MinTarget)?;
        if self.min_target > self.full_target {
            return Err(Invalid::MinAboveFull);
        }
        if let Some(weekly) = self.weekly_target {
            // A week of percentage points can pass 100, so only require it to be positive.
            if weekly <= Decimal::ZERO {
                return Err(Invalid::WeeklyTarget(tracking::Invalid::NotPositive));
            }
        }
        Ok(())
    }

    pub fn is_scheduled(&self, day: NaiveDate) -> bool {
        match self.mode {
            Mode::Weekdays(days) => days & (1 << day.weekday().num_days_from_monday()) != 0,
            Mode::TimesPerWeek(_) => true,
        }
    }

    /// Today's full and minimum targets. On the final stretch they shrink to what
    /// is left, so finishing the last 2 videos of a 3-a-day plan is a full day.
    pub fn day_targets(&self, total: Option<Decimal>, start_of_day: Decimal) -> (Decimal, Decimal) {
        let Some(total) = total else {
            return (self.full_target, self.min_target);
        };
        let left = (total - start_of_day).max(Decimal::ZERO);
        (self.full_target.min(left), self.min_target.min(left))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(value: i64) -> Decimal {
        Decimal::from(value)
    }

    fn plan(mode: Mode, full: i64, min: i64) -> Plan {
        Plan {
            mode,
            full_target: d(full),
            min_target: d(min),
            weekly_target: None,
        }
    }

    #[test]
    fn minimum_must_be_positive_and_not_above_full() {
        let weekdays = Mode::Weekdays(31);
        assert_eq!(plan(weekdays, 3, 1).check(Method::Count), Ok(()));
        assert_eq!(
            plan(weekdays, 3, 4).check(Method::Count),
            Err(Invalid::MinAboveFull)
        );
        assert!(plan(weekdays, 3, 0).check(Method::Count).is_err());
        assert_eq!(
            plan(Mode::Weekdays(0), 3, 1).check(Method::Count),
            Err(Invalid::NoDays)
        );
        assert_eq!(
            plan(Mode::TimesPerWeek(8), 1, 1).check(Method::Habit),
            Err(Invalid::BadTimesPerWeek)
        );
    }

    #[test]
    fn weekday_bits_start_on_monday() {
        // Monday to Friday.
        let plan = plan(Mode::Weekdays(0b001_1111), 3, 1);
        // 2 March 2026 is a Monday.
        let day = |of_month| NaiveDate::from_ymd_opt(2026, 3, of_month).unwrap();
        assert!(plan.is_scheduled(day(2)));
        assert!(plan.is_scheduled(day(6)));
        assert!(!plan.is_scheduled(day(7)));
        assert!(!plan.is_scheduled(day(8)));
    }

    #[test]
    fn targets_shrink_on_the_final_stretch() {
        let plan = plan(Mode::Weekdays(127), 3, 2);
        assert_eq!(plan.day_targets(Some(d(100)), d(10)), (d(3), d(2)));
        assert_eq!(plan.day_targets(Some(d(100)), d(98)), (d(2), d(2)));
        assert_eq!(plan.day_targets(Some(d(100)), d(100)), (d(0), d(0)));
        assert_eq!(plan.day_targets(None, d(500)), (d(3), d(2)));
    }
}
