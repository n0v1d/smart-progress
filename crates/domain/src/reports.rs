//! The stretches of time a report covers (CALCULATIONS.md section 7).

use chrono::{Datelike, Days, Months, NaiveDate};

use crate::streaks::week_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Day,
    Week,
    Month,
    Year,
}

impl Period {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "day" => Some(Self::Day),
            "week" => Some(Self::Week),
            "month" => Some(Self::Month),
            "year" => Some(Self::Year),
            _ => None,
        }
    }

    /// The first and last day of the period a date falls in.
    pub fn around(self, date: NaiveDate, week_start: u32) -> (NaiveDate, NaiveDate) {
        match self {
            Self::Day => (date, date),
            Self::Week => {
                let first = week_of(date, week_start);
                (first, first + Days::new(6))
            }
            Self::Month => {
                let first = date.with_day(1).unwrap_or(date);
                (first, first + Months::new(1) - Days::new(1))
            }
            Self::Year => {
                let first = NaiveDate::from_ymd_opt(date.year(), 1, 1).unwrap_or(date);
                (first, first + Months::new(12) - Days::new(1))
            }
        }
    }

    /// The same kind of period just before the one starting on `first`.
    pub fn before(self, first: NaiveDate, week_start: u32) -> (NaiveDate, NaiveDate) {
        self.around(first - Days::new(1), week_start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn periods_have_the_right_ends() {
        // 18 March 2026 is a Wednesday.
        let day = date(2026, 3, 18);
        assert_eq!(
            Period::Week.around(day, 1),
            (date(2026, 3, 16), date(2026, 3, 22))
        );
        assert_eq!(
            Period::Month.around(day, 1),
            (date(2026, 3, 1), date(2026, 3, 31))
        );
        assert_eq!(
            Period::Month.before(date(2026, 3, 1), 1),
            (date(2026, 2, 1), date(2026, 2, 28))
        );
        assert_eq!(
            Period::Year.around(day, 1),
            (date(2026, 1, 1), date(2026, 12, 31))
        );
    }
}
