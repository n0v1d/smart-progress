//! Days off are booked as breaks, and there are only so many (CALCULATIONS.md,
//! "Days off").

/// The free length of a break.
pub const DAYS: u32 = 4;
/// Days a "longer break" adds.
pub const EXTENSION: u32 = 2;
/// Free breaks a month.
pub const A_MONTH: u32 = 1;

/// Bought and not yet used.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    pub longer: u32,
    pub extra: u32,
}

/// What a booking uses up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Uses {
    pub longer: u32,
    pub extra: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// This month's break is taken and there is no extra one.
    NoBreakLeft,
    /// Too long for the "longer break" items held.
    TooLong { most: u32 },
}

/// Whether a break of `days` can be booked in a month that already has
/// `booked` breaks.
pub fn book(days: u32, booked: u32, held: Held) -> Result<Uses, Refused> {
    let extra = booked >= A_MONTH;
    if extra && held.extra == 0 {
        return Err(Refused::NoBreakLeft);
    }
    let longer = days.saturating_sub(DAYS).div_ceil(EXTENSION);
    if longer > held.longer {
        return Err(Refused::TooLong {
            most: DAYS + held.longer * EXTENSION,
        });
    }
    Ok(Uses { longer, extra })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Held = Held {
        longer: 0,
        extra: 0,
    };

    #[test]
    fn one_break_a_month_of_four_days_is_free() {
        assert_eq!(book(4, 0, NONE), Ok(Uses::default()));
        assert_eq!(book(5, 0, NONE), Err(Refused::TooLong { most: 4 }));
        assert_eq!(book(1, 1, NONE), Err(Refused::NoBreakLeft));
    }

    #[test]
    fn bought_items_stretch_a_break_and_add_one() {
        let held = Held {
            longer: 2,
            extra: 1,
        };
        assert_eq!(
            book(5, 0, held),
            Ok(Uses {
                longer: 1,
                extra: false
            })
        );
        assert_eq!(
            book(8, 1, held),
            Ok(Uses {
                longer: 2,
                extra: true
            })
        );
        assert_eq!(book(9, 0, held), Err(Refused::TooLong { most: 8 }));
    }
}
