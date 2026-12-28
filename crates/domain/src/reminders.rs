//! Which reminders are due right now (CALCULATIONS.md section 7).

use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

/// How long after its time a timed reminder may still be raised.
const LATE_MINUTES: i64 = 180;
const DEADLINE_DAYS: [i64; 4] = [7, 3, 1, 0];

#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub enabled: bool,
    pub morning: Option<NaiveTime>,
    pub evening: Option<NaiveTime>,
    pub streak: Option<NaiveTime>,
    /// Days without work before saying so. 0 is off.
    pub inactivity_days: u32,
    pub deadlines: bool,
    pub encouragement: bool,
    pub weekly_review: bool,
    pub monthly_review: bool,
    pub quiet_from: Option<NaiveTime>,
    pub quiet_to: Option<NaiveTime>,
    pub daily_limit: u32,
}

impl Settings {
    /// Whether a time of day falls in the quiet hours, which may cross midnight.
    pub fn quiet(&self, at: NaiveTime) -> bool {
        match (self.quiet_from, self.quiet_to) {
            (Some(from), Some(to)) if from <= to => from <= at && at < to,
            (Some(from), Some(to)) => at >= from || at < to,
            _ => false,
        }
    }
}

/// One active journey, as far as reminding goes.
#[derive(Debug, Clone)]
pub struct Journey {
    pub id: String,
    pub name: String,
    /// Its own reminder, if it has one for today's weekday.
    pub at: Option<NaiveTime>,
    /// Today asks for work and the minimum is not met yet.
    pub open_today: bool,
    /// Days since it was last worked on. Empty if never.
    pub idle_days: Option<i64>,
    pub next_step: Option<String>,
    pub days_to_deadline: Option<i64>,
    pub percent: Option<i64>,
    /// For example "8 videos", when a count says it best.
    pub left: Option<String>,
}

/// The whole picture at this moment.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub journeys: Vec<Journey>,
    pub planned: u32,
    pub met: u32,
    pub streak: u32,
    /// Something was done today.
    pub worked_today: bool,
    pub day_off: bool,
    pub week_start: u32,
    /// "4 h 10 m, 5 of 6 targets", for the reviews. Empty with nothing to say.
    pub last_week: Option<String>,
    pub last_month: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reminder {
    pub kind: &'static str,
    /// Raised once for each key.
    pub key: String,
    pub title: String,
    pub body: String,
}

fn due(at: Option<NaiveTime>, now: NaiveTime) -> bool {
    at.is_some_and(|at| {
        let late = (now - at).num_minutes();
        (0..LATE_MINUTES).contains(&late)
    })
}

fn count(n: u32, noun: &str) -> String {
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

fn reminder(kind: &'static str, key: String, title: &str, body: String) -> Reminder {
    Reminder {
        kind,
        key,
        title: title.to_owned(),
        body,
    }
}

/// Everything due at `now`, the most specific first. The caller keeps only those
/// whose key it has not seen, up to the daily limit.
pub fn due_now(settings: &Settings, facts: &Facts, now: NaiveDateTime) -> Vec<Reminder> {
    let (date, time): (NaiveDate, NaiveTime) = (now.date(), now.time());
    if !settings.enabled || settings.quiet(time) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let daytime = settings.morning.is_none_or(|morning| time >= morning);

    if !facts.day_off {
        for journey in &facts.journeys {
            if journey.open_today && due(journey.at, time) {
                let body = journey.next_step.as_ref().map_or_else(
                    || "Today's target is still open.".to_owned(),
                    |step| format!("Next: {step}"),
                );
                out.push(reminder(
                    "journey",
                    format!("journey:{}:{date}", journey.id),
                    &journey.name,
                    body,
                ));
            }
        }
        if facts.streak >= 2 && !facts.worked_today && due(settings.streak, time) {
            out.push(reminder(
                "streak",
                format!("streak:{date}"),
                &format!("Your {}-day streak is waiting", facts.streak),
                "Complete one small activity to keep it.".into(),
            ));
        }
    }
    if settings.deadlines && daytime {
        for journey in &facts.journeys {
            let Some(days) = journey
                .days_to_deadline
                .filter(|d| DEADLINE_DAYS.contains(d))
            else {
                continue;
            };
            let when = match days {
                0 => "is due today".to_owned(),
                1 => "is due tomorrow".to_owned(),
                n => format!("is due in {n} days"),
            };
            out.push(reminder(
                "deadline",
                format!("deadline:{}:{days}", journey.id),
                "Deadline coming up",
                format!("{} {when}.", journey.name),
            ));
        }
    }
    if !facts.day_off {
        if facts.planned > 0 && due(settings.morning, time) {
            let first = facts.journeys.iter().find(|j| j.open_today);
            let start = first.map_or_else(String::new, |j| format!(" Start with {}.", j.name));
            out.push(reminder(
                "morning",
                format!("morning:{date}"),
                "Today's plan",
                format!("{} planned today.{start}", count(facts.planned, "journey")),
            ));
        }
        if facts.planned > 0 && due(settings.evening, time) {
            let body = if facts.met >= facts.planned {
                "Everything planned is done. Well done.".to_owned()
            } else {
                format!("{} of {} targets met today.", facts.met, facts.planned)
            };
            out.push(reminder(
                "evening",
                format!("evening:{date}"),
                "Today so far",
                body,
            ));
        }
    }
    if daytime {
        let weekday = date.weekday().number_from_monday();
        if settings.weekly_review
            && weekday == facts.week_start
            && let Some(summary) = &facts.last_week
        {
            out.push(reminder(
                "weekly",
                format!("week:{date}"),
                "Last week",
                summary.clone(),
            ));
        }
        if settings.monthly_review
            && date.day() == 1
            && let Some(summary) = &facts.last_month
        {
            out.push(reminder(
                "monthly",
                format!("month:{date}"),
                "Last month",
                summary.clone(),
            ));
        }
        // Gentle ones wait until the day has begun.
        if !facts.day_off && time.hour() >= 9 {
            let week = date.iso_week();
            for journey in &facts.journeys {
                if settings.inactivity_days > 0
                    && let Some(idle) = journey.idle_days
                    && idle >= i64::from(settings.inactivity_days)
                {
                    let next = journey
                        .next_step
                        .as_ref()
                        .map_or_else(String::new, |step| format!(" Next was: {step}."));
                    out.push(reminder(
                        "inactivity",
                        format!("idle:{}:{}-{}", journey.id, week.year(), week.week()),
                        &journey.name,
                        format!("It has been {idle} days.{next} A few minutes is enough."),
                    ));
                }
                if settings.encouragement && journey.percent.is_some_and(|p| (80..100).contains(&p))
                {
                    let body = journey.left.as_ref().map_or_else(
                        || format!("{} is almost finished.", journey.name),
                        |left| format!("Only {left} to go on {}.", journey.name),
                    );
                    out.push(reminder(
                        "encouragement",
                        format!("near:{}", journey.id),
                        "Nearly there",
                        body,
                    ));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn at(h: u32, m: u32) -> NaiveDateTime {
        // A Wednesday.
        NaiveDate::from_ymd_opt(2026, 3, 18)
            .unwrap()
            .and_time(time(h, m))
    }

    fn settings() -> Settings {
        Settings {
            enabled: true,
            morning: Some(time(8, 0)),
            evening: Some(time(21, 0)),
            streak: Some(time(20, 0)),
            inactivity_days: 5,
            deadlines: true,
            encouragement: true,
            weekly_review: true,
            monthly_review: true,
            quiet_from: Some(time(22, 0)),
            quiet_to: Some(time(7, 0)),
            daily_limit: 5,
        }
    }

    fn facts() -> Facts {
        Facts {
            planned: 2,
            streak: 14,
            week_start: 1,
            journeys: vec![Journey {
                id: "j".into(),
                name: "ESP32".into(),
                at: Some(time(18, 0)),
                open_today: true,
                idle_days: Some(6),
                next_step: Some("Configure MQTT".into()),
                days_to_deadline: None,
                percent: Some(85),
                left: Some("8 videos".into()),
            }],
            ..Facts::default()
        }
    }

    fn kinds(now: NaiveDateTime) -> Vec<&'static str> {
        due_now(&settings(), &facts(), now)
            .iter()
            .map(|r| r.kind)
            .collect()
    }

    #[test]
    fn timed_reminders_appear_at_their_time_and_not_hours_later() {
        assert_eq!(kinds(at(8, 0)), ["morning"]);
        assert!(!kinds(at(12, 0)).contains(&"morning"));
        assert!(kinds(at(18, 30)).contains(&"journey"));
        assert!(kinds(at(20, 0)).contains(&"streak"));
        assert!(kinds(at(21, 0)).contains(&"evening"));
    }

    #[test]
    fn quiet_hours_cross_midnight() {
        assert!(kinds(at(22, 0)).is_empty());
        assert!(kinds(at(3, 0)).is_empty());
        assert!(!settings().quiet(time(7, 0)));
    }

    #[test]
    fn a_day_off_asks_for_nothing() {
        let mut off = facts();
        off.day_off = true;
        assert!(due_now(&settings(), &off, at(18, 30)).is_empty());
    }

    #[test]
    fn says_what_is_next_without_blame() {
        let all = due_now(&settings(), &facts(), at(10, 0));
        let body = |kind| &all.iter().find(|r| r.kind == kind).unwrap().body;
        assert_eq!(
            body("inactivity"),
            "It has been 6 days. Next was: Configure MQTT. A few minutes is enough."
        );
        assert_eq!(body("encouragement"), "Only 8 videos to go on ESP32.");
    }
}
