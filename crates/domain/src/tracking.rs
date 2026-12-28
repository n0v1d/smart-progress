//! The ways a journey can be measured, and which values each one accepts.

use rust_decimal::Decimal;

use crate::events::Kind;

/// Larger than any real goal, small enough to never overflow a sum.
const LARGEST: u32 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Count,
    Pages,
    /// Measured in whole minutes.
    Time,
    Habit,
    /// A percentage typed in by hand.
    Percentage,
    Custom,
    /// Worked out from ticked tasks.
    Tasks,
    /// Worked out from weighted milestones.
    Milestones,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    NotPositive,
    Negative,
    TooLarge,
    TooPrecise,
    NotWhole,
    OverHundred,
    KindNotAllowed,
}

impl Method {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "count" => Some(Self::Count),
            "pages" => Some(Self::Pages),
            "time" => Some(Self::Time),
            "habit" => Some(Self::Habit),
            "percentage" => Some(Self::Percentage),
            "custom" => Some(Self::Custom),
            "tasks" => Some(Self::Tasks),
            "milestones" => Some(Self::Milestones),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Count => "count",
            Self::Pages => "pages",
            Self::Time => "time",
            Self::Habit => "habit",
            Self::Percentage => "percentage",
            Self::Custom => "custom",
            Self::Tasks => "tasks",
            Self::Milestones => "milestones",
        }
    }

    /// Whether progress is typed in as entries, rather than worked out from
    /// tasks or milestones.
    pub fn takes_entries(self) -> bool {
        !matches!(self, Self::Tasks | Self::Milestones)
    }

    /// Whether this kind of event makes sense for this method.
    pub fn allows(self, kind: Kind) -> bool {
        match self {
            Self::Percentage => kind != Kind::Add,
            Self::Habit => kind != Kind::Set,
            Self::Count | Self::Pages | Self::Time | Self::Custom => true,
            Self::Tasks | Self::Milestones => false,
        }
    }

    fn whole_numbers(self) -> bool {
        !matches!(self, Self::Percentage | Self::Custom)
    }

    /// A stored amount: not negative, not absurd, and no finer than the method allows.
    pub fn check_value(self, value: Decimal) -> Result<(), Invalid> {
        if value < Decimal::ZERO {
            Err(Invalid::Negative)
        } else if value > Decimal::from(LARGEST) {
            Err(Invalid::TooLarge)
        } else if self == Self::Percentage && value > Decimal::ONE_HUNDRED {
            Err(Invalid::OverHundred)
        } else if self.whole_numbers() && !value.fract().is_zero() {
            Err(Invalid::NotWhole)
        } else if value.normalize().scale() > 3 {
            Err(Invalid::TooPrecise)
        } else {
            Ok(())
        }
    }

    pub fn check_event(self, kind: Kind, amount: Decimal) -> Result<(), Invalid> {
        if !self.allows(kind) {
            return Err(Invalid::KindNotAllowed);
        }
        if kind == Kind::Add && amount <= Decimal::ZERO {
            return Err(Invalid::NotPositive);
        }
        self.check_value(amount)
    }

    /// The overall target to store. A percentage is always out of 100, a habit
    /// has none, and the others may be open-ended.
    pub fn target(self, given: Option<Decimal>) -> Result<Option<Decimal>, Invalid> {
        match (self, given) {
            (Self::Percentage | Self::Milestones, _) => Ok(Some(Decimal::ONE_HUNDRED)),
            // The total of a task list is the weight of its tasks.
            (Self::Habit | Self::Tasks, _) | (_, None) => Ok(None),
            (_, Some(target)) if target <= Decimal::ZERO => Err(Invalid::NotPositive),
            (_, Some(target)) => self.check_value(target).map(|()| Some(target)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(value: &str) -> Decimal {
        value.parse().unwrap()
    }

    #[test]
    fn counts_are_whole_and_custom_units_need_not_be() {
        assert_eq!(Method::Count.check_value(d("1.5")), Err(Invalid::NotWhole));
        assert_eq!(Method::Count.check_value(d("26.000")), Ok(()));
        assert_eq!(Method::Custom.check_value(d("2.125")), Ok(()));
        assert_eq!(
            Method::Custom.check_value(d("2.1255")),
            Err(Invalid::TooPrecise)
        );
    }

    #[test]
    fn a_percentage_is_set_never_added() {
        let method = Method::Percentage;
        assert_eq!(
            method.check_event(Kind::Add, d("5")),
            Err(Invalid::KindNotAllowed)
        );
        assert_eq!(method.check_event(Kind::Set, d("40.5")), Ok(()));
        assert_eq!(
            method.check_event(Kind::Set, d("101")),
            Err(Invalid::OverHundred)
        );
    }

    #[test]
    fn adding_nothing_or_less_is_refused() {
        for amount in ["0", "-1"] {
            assert_eq!(
                Method::Count.check_event(Kind::Add, d(amount)),
                Err(Invalid::NotPositive)
            );
        }
        assert_eq!(Method::Count.check_event(Kind::Correct, d("0")), Ok(()));
    }

    #[test]
    fn targets_depend_on_the_method() {
        assert_eq!(Method::Percentage.target(None), Ok(Some(d("100"))));
        assert_eq!(Method::Habit.target(Some(d("5"))), Ok(None));
        assert_eq!(Method::Time.target(None), Ok(None));
        assert_eq!(
            Method::Count.target(Some(d("0"))),
            Err(Invalid::NotPositive)
        );
    }
}
