//! What XP can buy (CALCULATIONS.md section 9).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    StreakFreeze,
    DayFreeze,
    LongerBreak,
    ExtraBreak,
}

impl Item {
    pub const ALL: [Self; 4] = [
        Self::StreakFreeze,
        Self::DayFreeze,
        Self::LongerBreak,
        Self::ExtraBreak,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::StreakFreeze => "streak_freeze",
            Self::DayFreeze => "day_freeze",
            Self::LongerBreak => "longer_break",
            Self::ExtraBreak => "extra_break",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.code() == code)
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::StreakFreeze => "Streak freeze",
            Self::DayFreeze => "Day freeze",
            Self::LongerBreak => "Longer break",
            Self::ExtraBreak => "Extra break",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::StreakFreeze => "Saves one journey's streak on a missed day.",
            Self::DayFreeze => "Saves every streak for one whole day.",
            Self::LongerBreak => "Two more days on one break.",
            Self::ExtraBreak => "One more break in a month.",
        }
    }

    pub fn price(self) -> i64 {
        match self {
            Self::StreakFreeze => 200,
            Self::DayFreeze => 600,
            Self::LongerBreak => 700,
            Self::ExtraBreak => 2000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xp::DAILY_LIMIT;

    #[test]
    fn nothing_is_cheap_and_the_dearest_takes_weeks() {
        for item in Item::ALL {
            assert!(item.price() >= 2 * DAILY_LIMIT);
            assert_eq!(Item::from_code(item.code()), Some(item));
        }
        assert!(Item::ExtraBreak.price() >= 20 * DAILY_LIMIT);
    }
}
