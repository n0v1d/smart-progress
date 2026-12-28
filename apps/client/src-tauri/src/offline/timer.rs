//! A focus session started without a connection. It runs here, and is sent to
//! the server as one finished session.

use chrono::{DateTime, SecondsFormat, Utc};
use momentum_domain::focus::Clock;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalSession {
    pub id: String,
    pub journey_id: Option<String>,
    pub journey_name: Option<String>,
    pub task_id: Option<String>,
    pub mode: String,
    pub planned_minutes: Option<i64>,
    pub started_at: DateTime<Utc>,
    pub paused_at: Option<DateTime<Utc>>,
    pub paused_s: i64,
}

fn stamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

impl LocalSession {
    fn clock(&self) -> Clock {
        Clock {
            started_at: self.started_at,
            paused_s: self.paused_s,
            paused_at: self.paused_at,
            planned_s: self.planned_minutes.map(|m| m * 60),
        }
    }

    pub fn pause(&mut self, now: DateTime<Utc>) {
        self.paused_at.get_or_insert(now);
    }

    pub fn resume(&mut self, now: DateTime<Utc>) {
        self.paused_s = self.clock().paused_until(now);
        self.paused_at = None;
    }

    /// The shape the server gives a session.
    pub fn view(&self, now: DateTime<Utc>, ended: Option<DateTime<Utc>>, note: &str) -> Value {
        let state = match (ended, self.paused_at) {
            (Some(_), _) => "finished",
            (None, Some(_)) => "paused",
            (None, None) => "running",
        };
        json!({
            "id": self.id,
            "journey_id": self.journey_id,
            "journey_name": self.journey_name,
            "task_id": self.task_id,
            "task_title": null,
            "mode": self.mode,
            "planned_s": self.planned_minutes.map(|m| m * 60),
            "state": state,
            "elapsed_s": self.clock().elapsed(ended.unwrap_or(now)),
            "started_at": stamp(self.started_at),
            "ended_at": ended.map(stamp),
            "local_date": ended.map(|at| at.with_timezone(&chrono::Local).date_naive().to_string()),
            "note": note,
            "revision": 0,
        })
    }

    /// Ends it, giving what to show and what to send.
    pub fn finish(mut self, now: DateTime<Utc>, note: &str) -> (Value, Value) {
        let ended = self.clock().ended_at(now);
        // Time after a pause began is not part of the session: it ended then.
        self.paused_at = None;
        let body = json!({
            "id": self.id,
            "journey_id": self.journey_id,
            "task_id": self.task_id,
            "mode": self.mode,
            "planned_minutes": self.planned_minutes,
            "started_at": stamp(self.started_at),
            "ended_at": stamp(ended),
            "paused_seconds": self.paused_s,
            "note": note,
        });
        (self.view(now, Some(ended), note), body)
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;

    use super::*;

    fn at(minute: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000, 0).unwrap_or_default() + TimeDelta::minutes(minute)
    }

    #[test]
    fn pauses_are_left_out_of_what_is_sent() {
        let mut session = LocalSession {
            id: "a".into(),
            journey_id: None,
            journey_name: None,
            task_id: None,
            mode: "stopwatch".into(),
            planned_minutes: None,
            started_at: at(0),
            paused_at: None,
            paused_s: 0,
        };
        session.pause(at(10));
        session.resume(at(15));
        session.pause(at(25));
        let (view, body) = session.finish(at(90), "done");
        assert_eq!(view["elapsed_s"], 20 * 60);
        assert_eq!(body["paused_seconds"], 5 * 60);
        assert_eq!(body["ended_at"], stamp(at(25)));
    }
}
