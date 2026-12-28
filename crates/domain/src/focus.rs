//! Focus sessions: how long one has run, and how much of that counts.

use chrono::{DateTime, TimeDelta, Utc};

/// A stopwatch left running overnight must not become a day of work.
pub const LONGEST_S: i64 = 12 * 60 * 60;

/// Everything needed to time a session. Nothing ticks in the database: elapsed
/// time is worked out from these, so it survives any restart.
#[derive(Debug, Clone, Copy)]
pub struct Clock {
    pub started_at: DateTime<Utc>,
    /// Time spent in pauses that have ended.
    pub paused_s: i64,
    /// Set while paused.
    pub paused_at: Option<DateTime<Utc>>,
    /// How long a pomodoro or countdown runs. `None` for a stopwatch.
    pub planned_s: Option<i64>,
}

impl Clock {
    fn limit(&self) -> i64 {
        self.planned_s.unwrap_or(LONGEST_S).clamp(0, LONGEST_S)
    }

    /// Seconds of focus so far. Never more than was planned.
    pub fn elapsed(&self, now: DateTime<Utc>) -> i64 {
        let until = self.paused_at.unwrap_or(now);
        ((until - self.started_at).num_seconds() - self.paused_s).clamp(0, self.limit())
    }

    /// When a session stopped `now` really ended: when it was paused, or when its
    /// time ran out, not whenever somebody got round to stopping it.
    pub fn ended_at(&self, now: DateTime<Utc>) -> DateTime<Utc> {
        let ran_out = self.started_at + TimeDelta::seconds(self.paused_s + self.limit());
        self.paused_at.unwrap_or(now).min(ran_out)
    }

    /// The total paused time once a pause ends `now`.
    pub fn paused_until(&self, now: DateTime<Utc>) -> i64 {
        let pause = self
            .paused_at
            .map_or(0, |since| (now - since).num_seconds().max(0));
        self.paused_s + pause
    }
}

/// Whole minutes: the unit time journeys are measured in.
pub fn minutes(seconds: i64) -> i64 {
    seconds.max(0) / 60
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minute: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000, 0).unwrap() + TimeDelta::minutes(minute)
    }

    fn clock(planned_minutes: Option<i64>) -> Clock {
        Clock {
            started_at: at(0),
            paused_s: 0,
            paused_at: None,
            planned_s: planned_minutes.map(|m| m * 60),
        }
    }

    #[test]
    fn pauses_do_not_count() {
        let mut running = clock(None);
        running.paused_at = Some(at(10));
        assert_eq!(running.elapsed(at(30)), 600, "frozen while paused");
        running.paused_s = running.paused_until(at(30));
        running.paused_at = None;
        assert_eq!(running.elapsed(at(35)), 900);
        assert_eq!(running.ended_at(at(35)), at(35));
    }

    #[test]
    fn a_countdown_stops_counting_when_its_time_is_up() {
        let session = clock(Some(25));
        assert_eq!(session.elapsed(at(600)), 25 * 60);
        assert_eq!(session.ended_at(at(600)), at(25));
    }

    #[test]
    fn a_forgotten_stopwatch_is_capped() {
        assert_eq!(clock(None).elapsed(at(3000)), LONGEST_S);
    }

    #[test]
    fn a_session_stopped_while_paused_ended_at_the_pause() {
        let mut session = clock(None);
        session.paused_at = Some(at(5));
        assert_eq!(session.ended_at(at(90)), at(5));
        assert_eq!(minutes(session.elapsed(at(90))), 5);
    }

    #[test]
    fn a_clock_from_the_future_is_not_negative() {
        assert_eq!(clock(None).elapsed(at(-5)), 0);
    }
}
