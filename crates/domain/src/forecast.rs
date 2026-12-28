//! When a journey will be finished at the present pace (CALCULATIONS.md section 7).

use chrono::{Days, NaiveDate};
use rust_decimal::{Decimal, prelude::ToPrimitive};

use crate::{
    days::{Day, DayStatus},
    schedule::{Mode, Plan},
};

/// The stretch the pace is measured over.
const WINDOW: usize = 28;
const ACTIVE_DAYS_NEEDED: usize = 3;
/// Further ahead than this is not worth naming.
const HORIZON: u32 = 3650;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forecast {
    /// Work per scheduled day, or per week for "N times a week".
    pub pace: Decimal,
    pub weekly: bool,
    pub remaining: Decimal,
    /// Empty when there is not enough to go on.
    pub predicted: Option<NaiveDate>,
    /// What is needed per scheduled day (or week) to meet the deadline.
    pub required: Option<Decimal>,
    /// Predicted after the deadline, or the deadline has passed.
    pub behind: bool,
}

/// Whether a date to come is one the plan asks for work on.
fn scheduled(plan: Option<Plan>, date: NaiveDate) -> bool {
    match plan.map(|p| p.mode) {
        Some(Mode::Weekdays(_)) => plan.is_some_and(|p| p.is_scheduled(date)),
        _ => true,
    }
}

/// `days` run to today. `remaining` is what is left of the target.
pub fn forecast(
    days: &[Day],
    plan: Option<Plan>,
    remaining: Decimal,
    today: NaiveDate,
    deadline: Option<NaiveDate>,
) -> Forecast {
    let weekly = matches!(plan.map(|p| p.mode), Some(Mode::TimesPerWeek(_)));
    let window = &days[days.len().saturating_sub(WINDOW)..];
    let counted: Vec<&Day> = window
        .iter()
        .filter(|d| {
            !matches!(
                d.status,
                DayStatus::Paused | DayStatus::Rest | DayStatus::Excused
            ) && (weekly || scheduled(plan, d.date) || !d.credit.is_zero())
        })
        .collect();
    let credit: Decimal = counted.iter().map(|d| d.credit).sum();
    let active = counted.iter().filter(|d| !d.credit.is_zero()).count();
    let units = if weekly {
        Decimal::from(counted.len()) / Decimal::from(7)
    } else {
        Decimal::from(counted.len())
    };
    let pace = if units.is_zero() {
        Decimal::ZERO
    } else {
        (credit / units).round_dp(3)
    };

    let predicted = if remaining <= Decimal::ZERO || active < ACTIVE_DAYS_NEEDED || pace.is_zero() {
        None
    } else {
        let needed = (remaining / pace).ceil().to_u32().unwrap_or(u32::MAX);
        if weekly {
            needed
                .checked_mul(7)
                .filter(|&days| days <= HORIZON)
                .and_then(|days| today.checked_add_days(Days::new(days.into())))
        } else {
            let mut left = needed;
            today
                .iter_days()
                .skip(1)
                .take(HORIZON as usize)
                .find(|&date| {
                    if scheduled(plan, date) {
                        left -= 1;
                    }
                    left == 0
                })
        }
    };

    let required = deadline
        .filter(|&d| d > today && remaining > Decimal::ZERO)
        .and_then(|deadline| {
            let dates = today
                .iter_days()
                .skip(1)
                .take_while(|&d| d <= deadline)
                .take(HORIZON as usize);
            let units = if weekly {
                Decimal::from(dates.count()) / Decimal::from(7)
            } else {
                Decimal::from(dates.filter(|&d| scheduled(plan, d)).count())
            };
            // Less than a week left still has to be done in that week.
            let units = if weekly {
                units.max(Decimal::ONE)
            } else {
                units
            };
            (!units.is_zero()).then(|| (remaining / units).round_dp(2))
        });

    let behind = remaining > Decimal::ZERO
        && deadline.is_some_and(|d| d < today || predicted.is_some_and(|p| p > d));

    Forecast {
        pace,
        weekly,
        remaining,
        predicted,
        required,
        behind,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::days::Met;

    fn date(month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, month, day).unwrap()
    }

    /// Daily work ending on 31 March.
    fn worked(amounts: &[i64]) -> Vec<Day> {
        let first = date(3, 31) - Days::new(amounts.len() as u64 - 1);
        first
            .iter_days()
            .zip(amounts)
            .map(|(date, &amount)| Day {
                date,
                status: DayStatus::NotScheduled,
                credit: amount.into(),
                mode: None,
                targets: None,
                met: Met::No,
                running: true,
            })
            .collect()
    }

    #[test]
    fn walks_forward_at_the_recent_pace() {
        let days = worked(&[2; 28]);
        let f = forecast(&days, None, 20.into(), date(3, 31), Some(date(4, 5)));
        assert_eq!(f.pace, Decimal::from(2));
        assert_eq!(f.predicted, Some(date(4, 10)));
        assert_eq!(f.required, Some(Decimal::from(4)));
        assert!(f.behind);
    }

    #[test]
    fn says_nothing_without_enough_to_go_on() {
        let days = worked(&[0, 0, 5, 5]);
        let f = forecast(&days, None, 20.into(), date(3, 31), None);
        assert_eq!(f.predicted, None);
        assert!(!f.behind);
        let done = forecast(&worked(&[2; 28]), None, 0.into(), date(3, 31), None);
        assert_eq!(done.predicted, None);
        assert_eq!(done.required, None);
    }
}
