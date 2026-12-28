//! Turning a log of progress events into numbers (CALCULATIONS.md section 2).

use std::collections::BTreeMap;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use rust_decimal::Decimal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// "+1 video". Changes the total and the day's credit.
    Add,
    /// "I am on page 125". The difference counts as work done.
    Set,
    /// "My count was wrong". Changes the total, but is not work.
    Correct,
}

impl Kind {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "add" => Some(Self::Add),
            "set" => Some(Self::Set),
            "correct" => Some(Self::Correct),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Event {
    pub kind: Kind,
    pub amount: Decimal,
    pub occurred_at: DateTime<Utc>,
    /// The order the server received events in; breaks ties.
    pub sequence: i64,
    /// The calendar day in the user's timezone when the work happened.
    pub local_date: NaiveDate,
    /// Undone or replaced. Kept in history, ignored in every calculation.
    pub voided: bool,
}

/// The result of replaying a metric's events.
#[derive(Debug, Clone)]
pub struct History {
    pub current: Decimal,
    /// The value right after each event, in the order the events were given.
    /// `None` for voided events.
    pub after: Vec<Option<Decimal>>,
    changes: BTreeMap<NaiveDate, Decimal>,
    start: Decimal,
    /// The total at the end of each day that had an entry.
    ends: BTreeMap<NaiveDate, Decimal>,
}

impl History {
    /// How much work counts for a day. Never negative.
    pub fn credit(&self, day: NaiveDate) -> Decimal {
        self.changes
            .get(&day)
            .copied()
            .unwrap_or_default()
            .max(Decimal::ZERO)
    }

    /// The total as it stood when a day began.
    pub fn before(&self, day: NaiveDate) -> Decimal {
        self.ends
            .range(..day)
            .next_back()
            .map_or(self.start, |(_, &value)| value)
    }

    /// The first day with an entry.
    pub fn first_day(&self) -> Option<NaiveDate> {
        self.ends.keys().next().copied()
    }
}

/// Starting progress is a property of the metric, not an event, so it never
/// shows up as work on any day.
pub fn fold(start: Decimal, events: &[Event]) -> History {
    let mut order: Vec<usize> = (0..events.len()).filter(|&i| !events[i].voided).collect();
    order.sort_by_key(|&i| (events[i].occurred_at, events[i].sequence));

    let mut current = start;
    let mut after = vec![None; events.len()];
    let mut changes = BTreeMap::new();
    let mut ends = BTreeMap::new();
    for index in order {
        let event = &events[index];
        let previous = current;
        current = match event.kind {
            Kind::Add => previous.saturating_add(event.amount),
            Kind::Set | Kind::Correct => event.amount,
        };
        if event.kind != Kind::Correct {
            let day: &mut Decimal = changes.entry(event.local_date).or_default();
            *day = day.saturating_add(current - previous);
        }
        after[index] = Some(current);
        ends.insert(event.local_date, current);
    }
    History {
        current,
        after,
        changes,
        start,
        ends,
    }
}

/// Progress may not be logged more than five minutes ahead of the server.
pub fn too_far_ahead(occurred_at: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    occurred_at > now + Duration::minutes(5)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(value: i64) -> Decimal {
        Decimal::from(value)
    }

    fn day(of_month: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 3, of_month).unwrap()
    }

    fn event(kind: Kind, amount: i64, of_month: u32, sequence: i64) -> Event {
        Event {
            kind,
            amount: d(amount),
            occurred_at: day(of_month).and_hms_opt(12, 0, 0).unwrap().and_utc(),
            sequence,
            local_date: day(of_month),
            voided: false,
        }
    }

    #[test]
    fn starting_progress_is_not_activity() {
        let history = fold(d(26), &[]);
        assert_eq!(history.current, d(26));
        assert_eq!(history.credit(day(1)), d(0));
    }

    #[test]
    fn add_set_and_correct_follow_the_table() {
        let events = [
            event(Kind::Add, 1, 1, 1),
            event(Kind::Set, 30, 2, 2),
            event(Kind::Correct, 24, 2, 3),
        ];
        let history = fold(d(26), &events);
        assert_eq!(history.current, d(24));
        assert_eq!(history.after, [Some(d(27)), Some(d(30)), Some(d(24))]);
        assert_eq!(history.credit(day(1)), d(1));
        assert_eq!(history.credit(day(2)), d(3));
    }

    #[test]
    fn voided_events_are_ignored() {
        let mut undone = event(Kind::Add, 5, 1, 1);
        undone.voided = true;
        let history = fold(d(10), &[undone, event(Kind::Add, 1, 1, 2)]);
        assert_eq!(history.current, d(11));
        assert_eq!(history.after, [None, Some(d(11))]);
        assert_eq!(history.credit(day(1)), d(1));
    }

    #[test]
    fn events_apply_in_time_order_not_arrival_order() {
        // Logged later, but about an earlier day.
        let events = [event(Kind::Set, 50, 3, 1), event(Kind::Add, 5, 2, 2)];
        let history = fold(d(0), &events);
        assert_eq!(history.current, d(50));
        assert_eq!(history.credit(day(2)), d(5));
        assert_eq!(history.credit(day(3)), d(45));
    }

    #[test]
    fn day_credit_never_goes_below_zero() {
        let history = fold(d(100), &[event(Kind::Set, 80, 1, 1)]);
        assert_eq!(history.current, d(80));
        assert_eq!(history.credit(day(1)), d(0));
    }

    #[test]
    fn the_future_is_rejected_with_five_minutes_of_grace() {
        let now = day(1).and_hms_opt(12, 0, 0).unwrap().and_utc();
        assert!(!too_far_ahead(now + Duration::minutes(5), now));
        assert!(too_far_ahead(now + Duration::minutes(6), now));
    }
}
