//! Completion percentages (CALCULATIONS.md section 3).

use rust_decimal::Decimal;

/// One part of a weighted journey. `completion` is a percentage from 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weighted {
    pub weight: Decimal,
    pub completion: Decimal,
}

/// Completion of a measured metric, clamped to 0..=100.
///
/// Returns `None` when there is no positive target, for example an open-ended habit.
pub fn percent(current: Decimal, target: Decimal) -> Option<Decimal> {
    if target <= Decimal::ZERO {
        return None;
    }
    let current = current.clamp(Decimal::ZERO, target);
    // Multiply first so that exact ratios such as 26/100 stay exact.
    Some(current.checked_mul(Decimal::ONE_HUNDRED)? / target)
}

/// What to show as done: never past the target.
pub fn shown(current: Decimal, target: Option<Decimal>) -> Decimal {
    match target {
        Some(target) if target > Decimal::ZERO => current.min(target),
        _ => current,
    }
}

/// Everything asked for has been done, so the journey is complete.
pub fn reached(current: Decimal, target: Option<Decimal>) -> bool {
    target.is_some_and(|target| target > Decimal::ZERO && current >= target)
}

/// The whole-number percentage to show. Always rounds down, so 99.9 never reads as 100.
pub fn display_percent(percent: Decimal) -> Decimal {
    percent.floor()
}

/// Close enough to the end to be worth pointing out: 80 to 99 percent.
pub fn nearly_done(percent: Decimal) -> bool {
    percent >= Decimal::from(80) && percent < Decimal::ONE_HUNDRED
}

/// Units still to do. Never negative.
pub fn remaining(current: Decimal, target: Decimal) -> Decimal {
    (target - current).max(Decimal::ZERO)
}

/// Weighted milestone completion: `sum(weight * completion) / sum(weight)`.
///
/// Returns `None` when the weights add up to zero. Negative weights are ignored.
pub fn weighted_percent(parts: &[Weighted]) -> Option<Decimal> {
    let mut total_weight = Decimal::ZERO;
    let mut total = Decimal::ZERO;
    for part in parts.iter().filter(|p| p.weight > Decimal::ZERO) {
        let completion = part.completion.clamp(Decimal::ZERO, Decimal::ONE_HUNDRED);
        total_weight = total_weight.checked_add(part.weight)?;
        total = total.checked_add(part.weight.checked_mul(completion)?)?;
    }
    (total_weight > Decimal::ZERO).then(|| total / total_weight)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(value: &str) -> Decimal {
        value.parse().unwrap()
    }

    fn part(weight: &str, completion: &str) -> Weighted {
        Weighted {
            weight: d(weight),
            completion: d(completion),
        }
    }

    #[test]
    fn course_with_26_of_100_videos() {
        assert_eq!(percent(d("26"), d("100")), Some(d("26")));
        assert_eq!(remaining(d("26"), d("100")), d("74"));
    }

    #[test]
    fn going_over_the_target_is_clamped() {
        assert_eq!(percent(d("120"), d("100")), Some(d("100")));
        assert_eq!(remaining(d("120"), d("100")), Decimal::ZERO);
    }

    #[test]
    fn extra_work_is_not_shown_past_the_target() {
        assert_eq!(shown(d("104"), Some(d("100"))), d("100"));
        assert_eq!(shown(d("99"), Some(d("100"))), d("99"));
        assert_eq!(shown(d("104"), None), d("104"));
        assert!(reached(d("100"), Some(d("100"))));
        assert!(!reached(d("99"), Some(d("100"))));
        // A task list without tasks is not finished.
        assert!(!reached(d("0"), Some(d("0"))));
    }

    #[test]
    fn negative_progress_counts_as_zero() {
        assert_eq!(percent(d("-5"), d("100")), Some(Decimal::ZERO));
    }

    #[test]
    fn no_percentage_without_a_target() {
        assert_eq!(percent(d("5"), Decimal::ZERO), None);
    }

    #[test]
    fn display_never_rounds_up_to_done() {
        let almost = percent(d("999"), d("1000")).unwrap();
        assert_eq!(display_percent(almost), d("99"));
    }

    #[test]
    fn weighted_milestones_match_the_specification() {
        let parts = [
            part("10", "100"),
            part("35", "75"),
            part("40", "50"),
            part("15", "0"),
        ];
        assert_eq!(weighted_percent(&parts), Some(d("56.25")));
    }

    #[test]
    fn nearly_there_starts_at_80_and_ends_when_done() {
        assert!(!nearly_done(d("79.99")));
        assert!(nearly_done(d("80")));
        assert!(nearly_done(d("99.99")));
        assert!(!nearly_done(d("100")));
    }

    #[test]
    fn zero_total_weight_has_no_percentage() {
        assert_eq!(weighted_percent(&[]), None);
        assert_eq!(weighted_percent(&[part("0", "50")]), None);
    }
}
