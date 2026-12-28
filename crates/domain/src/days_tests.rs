//! The streak rules as examples. March 2026 starts on a Sunday; the 2nd is a Monday.

use super::*;
use crate::{
    events::{self, Event, Kind},
    streaks::{self, Bought, Everything, Streak, Unit, Week},
};

const EVERY_DAY: Mode = Mode::Weekdays(127);
const WEEKDAYS: Mode = Mode::Weekdays(31);

fn d(value: i64) -> Decimal {
    Decimal::from(value)
}

fn march(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 3, day).unwrap()
}

/// One journey planned from 2 March, with `amount` done on each listed day.
struct Journey {
    versions: Vec<Version>,
    spans: Vec<Span>,
    own: BTreeMap<NaiveDate, Exception>,
    history: History,
    target: Option<Decimal>,
    added: Vec<(NaiveDate, Decimal)>,
}

impl Journey {
    fn new(mode: Mode, full: i64, min: i64, done: &[(u32, i64)]) -> Self {
        let log: Vec<Event> = done
            .iter()
            .zip(1..)
            .map(|(&(day, amount), sequence)| Event {
                kind: Kind::Add,
                amount: d(amount),
                occurred_at: march(day).and_hms_opt(12, 0, 0).unwrap().and_utc(),
                sequence,
                local_date: march(day),
                voided: false,
            })
            .collect();
        Self {
            versions: vec![Version {
                from: march(2),
                plan: Some(Plan {
                    mode,
                    full_target: d(full),
                    min_target: d(min),
                    weekly_target: None,
                }),
            }],
            spans: Vec::new(),
            own: BTreeMap::new(),
            history: events::fold(d(0), &log),
            target: None,
            added: Vec::new(),
        }
    }

    fn span(mut self, reason: Inactive, from: u32, to: Option<u32>) -> Self {
        self.spans.push(Span {
            reason,
            from: march(from),
            to: to.map(march),
            restarts: false,
        });
        self
    }

    /// Off in a way that costs the streak.
    fn off(mut self, reason: Inactive, from: u32, to: Option<u32>) -> Self {
        self = self.span(reason, from, to);
        self.spans.last_mut().unwrap().restarts = true;
        self
    }

    fn except(mut self, day: u32, exception: Exception) -> Self {
        self.own.insert(march(day), exception);
        self
    }

    fn timeline<'a>(&'a self, everyone: &'a BTreeMap<NaiveDate, Exception>) -> Timeline<'a> {
        Timeline {
            start_date: march(1),
            versions: &self.versions,
            spans: &self.spans,
            own: &self.own,
            everyone,
            history: &self.history,
            target: self.target,
            added: &self.added,
        }
    }

    /// The streak and each day's status, with `bought` streak freezes.
    fn judged(&self, today: u32, bought: &[u32]) -> (streaks::JourneyStreak, Vec<DayStatus>) {
        let everyone = BTreeMap::new();
        let timeline = self.timeline(&everyone);
        let days = timeline.days(march(today));
        let mut journeys = [(timeline, days)];
        let bought = Bought {
            streak: bought.iter().map(|&day| march(day)).collect(),
            day: Vec::new(),
        };
        let (mut result, _) = Everything {
            journeys: &mut journeys,
            everyone: &everyone,
            today: march(today),
            week_start: 1,
            bought: &bought,
        }
        .settle();
        let statuses = journeys[0].1.iter().map(|d| d.status).collect();
        (result.remove(0).unwrap(), statuses)
    }

    fn streak(&self, today: u32) -> (Streak, Vec<DayStatus>) {
        let (result, statuses) = self.judged(today, &[]);
        (result.streak, statuses)
    }
}

fn streak(current: u32, best: u32) -> Streak {
    Streak { current, best }
}

#[test]
fn the_minimum_keeps_a_streak_and_an_unfinished_today_does_not_break_it() {
    let journey = Journey::new(EVERY_DAY, 3, 1, &[(2, 3), (3, 1)]);
    let (result, statuses) = journey.streak(4);
    assert_eq!(result, streak(2, 2));
    assert_eq!(
        statuses,
        [DayStatus::MetFull, DayStatus::MetMin, DayStatus::Pending]
    );
    // Once that day is over, it is missed.
    let (result, statuses) = journey.streak(5);
    assert_eq!(result, streak(0, 2));
    assert_eq!(statuses[2], DayStatus::Missed);
}

#[test]
fn days_that_are_not_planned_neither_add_nor_break() {
    // Friday, then Monday. The weekend work counts for nothing here.
    let journey = Journey::new(WEEKDAYS, 1, 1, &[(6, 1), (7, 5), (9, 1)]);
    let (result, _) = journey.streak(9);
    assert_eq!(result.current, 2);
}

#[test]
fn three_days_in_a_row_earn_a_freeze_that_saves_one() {
    let done = [(2, 1), (3, 1), (4, 1), (6, 1), (8, 1)];
    let journey = Journey::new(EVERY_DAY, 1, 1, &done);
    let (result, statuses) = journey.judged(8, &[]);
    // Day 5 is saved. Day 7 has nothing left, so the run starts again.
    assert_eq!(statuses[3], DayStatus::Frozen);
    assert_eq!(statuses[5], DayStatus::Missed);
    assert_eq!(result.streak, streak(1, 4));
    assert_eq!((result.freezes, result.toward_freeze), (0, 1));
}

#[test]
fn no_more_than_two_earned_freezes_are_held() {
    let done: Vec<_> = (2..=10).map(|day| (day, 1)).collect();
    let journey = Journey::new(EVERY_DAY, 1, 1, &done);
    assert_eq!(journey.judged(10, &[]).0.freezes, 2);
    let (result, statuses) = journey.judged(14, &[]);
    assert_eq!(statuses[9..11], [DayStatus::Frozen; 2]);
    assert_eq!(statuses[11], DayStatus::Missed);
    assert_eq!(result.streak, streak(0, 9));
}

#[test]
fn a_bought_freeze_never_reaches_into_the_past() {
    let journey = Journey::new(EVERY_DAY, 1, 1, &[(2, 1), (4, 1)]);
    // Bought on the day itself, or a day too late.
    assert_eq!(journey.judged(4, &[3]).1[1], DayStatus::Frozen);
    assert_eq!(journey.judged(4, &[4]).1[1], DayStatus::Missed);
}

#[test]
fn a_freeze_is_not_spent_without_a_streak() {
    let journey = Journey::new(EVERY_DAY, 1, 1, &[(5, 1), (7, 1)]);
    let (result, statuses) = journey.judged(7, &[2]);
    assert_eq!(statuses[..3], [DayStatus::Missed; 3]);
    assert_eq!(statuses[4], DayStatus::Frozen);
    assert_eq!(result.streak.current, 2);
}

#[test]
fn ten_days_earn_a_day_freeze_that_covers_every_journey() {
    let done: Vec<_> = (2..=11).map(|day| (day, 1)).collect();
    let journeys = [
        Journey::new(EVERY_DAY, 1, 1, &done),
        Journey::new(EVERY_DAY, 1, 1, &done),
    ];
    let everyone = BTreeMap::new();
    let mut timelines: Vec<_> = journeys
        .iter()
        .map(|j| {
            let timeline = j.timeline(&everyone);
            let days = timeline.days(march(16));
            (timeline, days)
        })
        .collect();
    let (_, overall) = Everything {
        journeys: &mut timelines,
        everyone: &everyone,
        today: march(16),
        week_start: 1,
        bought: &Bought::default(),
    }
    .settle();
    // Days 12 and 13 use each journey's own two, day 14 the day freeze.
    for (_, days) in &timelines {
        let statuses: Vec<_> = days[10..14].iter().map(|d| d.status).collect();
        assert_eq!(
            statuses,
            [
                DayStatus::Frozen,
                DayStatus::Frozen,
                DayStatus::Frozen,
                DayStatus::Missed
            ]
        );
    }
    assert_eq!(overall.frozen, [march(12), march(13), march(14)]);
    assert_eq!(overall.global, streak(0, 10));
    assert_eq!(overall.day_freezes, 0);
}

#[test]
fn pauses_and_rest_days_keep_the_streak() {
    let journey = Journey::new(EVERY_DAY, 1, 1, &[(2, 1), (3, 1), (7, 1)])
        .span(Inactive::Paused, 4, Some(5))
        .except(6, Exception::Rest);
    let (result, statuses) = journey.streak(7);
    assert_eq!(result.current, 3);
    assert_eq!(
        statuses[2..5],
        [DayStatus::Paused, DayStatus::Paused, DayStatus::Rest]
    );
}

#[test]
fn a_moved_session_is_due_on_its_new_day() {
    // Friday moved to Saturday.
    let journey = Journey::new(WEEKDAYS, 1, 1, &[(5, 1), (7, 1)])
        .except(6, Exception::Rest)
        .except(7, Exception::Extra);
    let (result, statuses) = journey.streak(7);
    assert_eq!(statuses[4], DayStatus::Rest);
    assert_eq!(statuses[5], DayStatus::MetFull);
    assert_eq!(result.current, 2);
}

#[test]
fn the_day_a_journey_ends_can_still_be_won_and_later_days_are_ignored() {
    let journey =
        Journey::new(EVERY_DAY, 1, 1, &[(2, 1), (3, 1), (5, 9)]).span(Inactive::Ended, 3, None);
    let (result, statuses) = journey.streak(6);
    assert_eq!(result, streak(2, 2));
    assert_eq!(statuses[2..], [DayStatus::NotScheduled; 3]);

    let abandoned = Journey::new(EVERY_DAY, 1, 1, &[(2, 1)]).span(Inactive::Ended, 3, None);
    assert_eq!(abandoned.streak(6).0.current, 1);
}

#[test]
fn nothing_is_asked_once_the_target_is_reached() {
    let mut journey = Journey::new(EVERY_DAY, 3, 1, &[(2, 3), (3, 2)]);
    journey.target = Some(d(5));
    let (result, statuses) = journey.streak(6);
    // The last 2 of 5 is a full day.
    assert_eq!(statuses[..2], [DayStatus::MetFull; 2]);
    assert_eq!(statuses[2..], [DayStatus::NotScheduled; 3]);
    assert_eq!(result.current, 2);
}

#[test]
fn times_per_week_counts_weeks() {
    // Weeks of 2, 9 and 16 March; three sessions asked.
    let done = [(2, 1), (4, 1), (6, 1), (10, 1), (11, 1), (14, 1), (17, 1)];
    let journey = Journey::new(Mode::TimesPerWeek(3), 1, 1, &done);
    let (result, _) = journey.judged(18, &[]);
    assert_eq!(result.unit, Unit::Weeks);
    // This week is still open.
    assert_eq!(result.streak, streak(2, 2));
    assert_eq!(result.week, Some(Week { done: 1, needed: 3 }));

    // A week later it has been missed.
    assert_eq!(journey.judged(24, &[]).0.streak, streak(0, 2));
}

#[test]
fn a_holiday_lowers_the_weekly_requirement() {
    let mut journey = Journey::new(Mode::TimesPerWeek(3), 1, 1, &[(2, 1)]);
    for day in 4..=8 {
        journey = journey.except(day, Exception::Vacation);
    }
    // 3 × 2 available days ÷ 7, rounded down.
    assert_eq!(
        journey.judged(8, &[]).0.week,
        Some(Week { done: 1, needed: 0 })
    );
}

#[test]
fn weeks_start_where_the_user_says() {
    // Thursday 5 March 2026.
    assert_eq!(streaks::week_of(march(5), 1), march(2));
    assert_eq!(streaks::week_of(march(5), 7), march(1));
    assert_eq!(streaks::week_of(march(8), 7), march(8));
    assert_eq!(streaks::week_of(march(5), 4), march(5));
}

fn overall(journeys: &[Journey], today: u32, rest: &[u32]) -> streaks::Overall {
    let everyone: BTreeMap<_, _> = rest
        .iter()
        .map(|&day| (march(day), Exception::Rest))
        .collect();
    let mut judged: Vec<_> = journeys
        .iter()
        .map(|journey| {
            let timeline = journey.timeline(&everyone);
            let days = timeline.days(march(today));
            (timeline, days)
        })
        .collect();
    Everything {
        journeys: &mut judged,
        everyone: &everyone,
        today: march(today),
        week_start: 1,
        bought: &Bought::default(),
    }
    .settle()
    .1
}

#[test]
fn the_global_streak_needs_one_minimum_and_a_perfect_day_needs_every_full() {
    let one = Journey::new(EVERY_DAY, 3, 1, &[(2, 3), (3, 1), (4, 3)]);
    let two = Journey::new(EVERY_DAY, 2, 1, &[(2, 2), (4, 1)]);
    let result = overall(&[one, two], 4, &[]);
    assert_eq!(result.global, streak(3, 3));
    // Only the 2nd was perfect; today is still open.
    assert_eq!(result.perfect, streak(0, 1));
}

#[test]
fn a_tiny_amount_below_the_minimum_does_not_count() {
    let journey = Journey::new(EVERY_DAY, 5, 2, &[(2, 2), (3, 1)]);
    assert_eq!(overall(&[journey], 4, &[]).global, streak(0, 1));
}

#[test]
fn a_rest_day_for_everything_is_neutral() {
    let journey = Journey::new(EVERY_DAY, 1, 1, &[(2, 1), (4, 1)]);
    assert_eq!(overall(&[journey], 4, &[3]).global, streak(2, 2));
}

#[test]
fn weekly_consistency_needs_four_in_five() {
    // Monday to Friday: 4 of 5, then 3 of 5.
    let done = [(2, 1), (3, 1), (4, 1), (5, 1), (9, 1), (10, 1), (11, 1)];
    let journey = Journey::new(WEEKDAYS, 1, 1, &done);
    assert_eq!(overall(&[journey], 16, &[]).weekly, streak(0, 1));
}

#[test]
fn heatmap_levels() {
    let journey = Journey::new(EVERY_DAY, 4, 2, &[(3, 1), (4, 2), (5, 4), (6, 6)]);
    let everyone = BTreeMap::new();
    let days = journey.timeline(&everyone).days(march(6));
    let levels: Vec<u8> = days.iter().map(level).collect();
    assert_eq!(levels, [0, 1, 2, 3, 4]);
    assert_eq!(global_level(&days[3..4]), 4);
    assert_eq!(global_level(&days[2..3]), 2);
}

#[test]
fn neglected_and_consistency() {
    let journey = Journey::new(EVERY_DAY, 1, 1, &[(2, 1), (3, 1)]);
    let everyone = BTreeMap::new();
    let timeline = journey.timeline(&everyone);
    assert!(!neglected(&timeline.days(march(8))));
    assert!(neglected(&timeline.days(march(9))));
    // 2 of 4 finished days; today is not counted.
    assert_eq!(consistency(&timeline.days(march(6))), Some(50));
}

#[test]
fn completion_is_an_average_capped_at_each_target() {
    assert_eq!(completion(&[(d(6), d(3)), (d(0), d(2))]), Some(50));
    assert_eq!(completion(&[(d(2), d(3))]), Some(66));
    assert_eq!(completion(&[]), None);
}

#[test]
fn start_with_an_unmet_minimum_then_priority_then_streak() {
    use DayStatus::{MetFull, MetMin, Pending, Rest};
    let today = [
        (MetMin, 0, 9),
        (Pending, 1, 2),
        (Pending, 1, 5),
        (Rest, 0, 40),
    ];
    assert_eq!(start_here(&today), Some(2));
    assert_eq!(start_here(&[(MetFull, 0, 1), (MetMin, 1, 1)]), Some(1));
    assert_eq!(start_here(&[(MetFull, 0, 1), (Rest, 0, 1)]), None);
}

#[test]
fn adding_work_later_never_creates_missed_days() {
    // Both tasks done on the 2nd; two more added on the 6th.
    let mut journey = Journey::new(EVERY_DAY, 1, 1, &[(2, 2)]);
    journey.target = Some(d(4));
    journey.added = vec![(march(2), d(2)), (march(6), d(2))];
    let everyone = BTreeMap::new();
    let days = journey.timeline(&everyone).days(march(7));
    let statuses: Vec<_> = days.iter().map(|day| day.status).collect();
    use DayStatus::{MetFull, Missed, NotScheduled, Pending};
    assert_eq!(
        statuses,
        [
            MetFull,
            NotScheduled,
            NotScheduled,
            NotScheduled,
            Missed,
            Pending
        ]
    );
}

#[test]
fn a_whole_day_away_starts_the_streak_again_and_keeps_the_freeze() {
    let done = [(2, 1), (3, 1), (4, 1), (5, 1)];
    let journey = || Journey::new(EVERY_DAY, 1, 1, &done);

    // Paused from the 6th and back on the 7th.
    let (result, _) = journey().off(Inactive::Paused, 6, Some(6)).judged(7, &[]);
    assert_eq!(result.streak, streak(0, 4));
    assert_eq!((result.freezes, result.toward_freeze), (1, 0));

    // A pause made before the rule costs nothing.
    let (result, _) = journey().span(Inactive::Paused, 6, Some(6)).judged(7, &[]);
    assert_eq!(result.streak.current, 4);
}

#[test]
fn the_first_day_away_can_still_be_taken_back() {
    let done = [(2, 1), (3, 1)];
    let paused = Journey::new(EVERY_DAY, 1, 1, &done).off(Inactive::Paused, 4, None);
    assert_eq!(paused.judged(4, &[]).0.streak.current, 2);
    assert_eq!(paused.judged(5, &[]).0.streak.current, 0);

    // A finished journey shows its streak until it runs again.
    let ended = Journey::new(EVERY_DAY, 1, 1, &done).off(Inactive::Ended, 4, None);
    assert_eq!(ended.judged(9, &[]).0.streak.current, 2);
}

#[test]
fn a_day_away_starts_the_weeks_again() {
    let done = [(2, 1), (4, 1), (6, 1), (9, 1), (11, 1), (13, 1)];
    let journey =
        Journey::new(Mode::TimesPerWeek(3), 1, 1, &done).off(Inactive::Paused, 17, Some(17));
    assert_eq!(journey.judged(18, &[]).0.streak, streak(0, 2));
}

#[test]
fn a_change_of_plan_still_to_come_does_not_count_yet() {
    let mut journey = Journey::new(EVERY_DAY, 1, 1, &[(2, 1), (3, 1)]);
    journey.versions.push(Version {
        from: march(5),
        plan: Some(Plan {
            mode: Mode::TimesPerWeek(1),
            full_target: d(1),
            min_target: d(1),
            weekly_target: None,
        }),
    });
    let (result, _) = journey.judged(4, &[]);
    assert_eq!(result.unit, Unit::Days);
    assert_eq!(result.streak.current, 2);
}
