//! Loads what the calculations need and runs them. Nothing derived is stored:
//! every answer is worked out from the log, so it can never disagree with it.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{NaiveDate, Utc};
use momentum_domain::{
    days::{Day, Exception, Inactive, Span, Timeline, Version},
    events,
    schedule::{Mode, Plan},
    streaks::{self, Everything, JourneyStreak, Overall},
};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    db::{
        days, events::EventRow, journeys, journeys::JourneyRow, journeys::MetricRow,
        journeys::ScheduleRow, users, users::User,
    },
    error::ApiError,
    services::journeys::{domain_event, timezone},
};

/// One journey with its days worked out.
pub struct Judged {
    pub row: JourneyRow,
    pub primary: MetricRow,
    pub versions: Vec<Version>,
    pub spans: Vec<Span>,
    pub own: BTreeMap<NaiveDate, Exception>,
    /// The primary metric replayed.
    pub history: events::History,
    /// From the first plan or entry to today.
    pub days: Vec<Day>,
    pub streak: Option<JourneyStreak>,
}

impl Judged {
    pub fn timeline<'a>(&'a self, everyone: &'a BTreeMap<NaiveDate, Exception>) -> Timeline<'a> {
        Timeline {
            start_date: self.row.start_date,
            versions: &self.versions,
            spans: &self.spans,
            own: &self.own,
            everyone,
            history: &self.history,
            target: self.primary.target_value,
        }
    }

    pub fn day(&self, date: NaiveDate) -> Option<&Day> {
        self.days
            .binary_search_by_key(&date, |d| d.date)
            .ok()
            .map(|i| &self.days[i])
    }
}

pub struct Judgement {
    pub user: User,
    /// The user's date right now.
    pub today: NaiveDate,
    pub journeys: Vec<Judged>,
    /// Days off for every journey.
    pub everyone: BTreeMap<NaiveDate, Exception>,
    /// Every entry, by metric.
    pub log: HashMap<Uuid, Vec<events::Event>>,
    pub entries: Vec<EventRow>,
    /// Measures whose amounts are minutes.
    pub time_metrics: HashSet<Uuid>,
}

impl Judgement {
    fn week_start(&self) -> u32 {
        u32::try_from(self.user.week_start).unwrap_or(1)
    }

    fn freezes(&self) -> u32 {
        u32::try_from(self.user.freezes_per_month).unwrap_or(0)
    }

    /// The streaks across every journey judged.
    pub fn overall(&self) -> Overall {
        let journeys: Vec<_> = self
            .journeys
            .iter()
            .map(|j| (j.timeline(&self.everyone), j.days.clone()))
            .collect();
        Everything {
            journeys: &journeys,
            everyone: &self.everyone,
            today: self.today,
            week_start: self.week_start(),
            freezes_per_month: self.freezes(),
        }
        .streaks()
    }
}

fn plan_from(row: &ScheduleRow) -> Option<Plan> {
    let mode = match row.mode.as_str() {
        "weekdays" => Mode::Weekdays(u8::try_from(row.weekdays?).ok()?),
        "times_per_week" => Mode::TimesPerWeek(u8::try_from(row.times_per_week?).ok()?),
        _ => return None,
    };
    Some(Plan {
        mode,
        full_target: row.full_target?,
        min_target: row.min_target?,
        weekly_target: row.weekly_target,
    })
}

pub async fn judge(
    db: &mut PgConnection,
    user_id: Uuid,
    only: Option<Uuid>,
) -> Result<Judgement, ApiError> {
    let user = users::get(&mut *db, user_id).await?;
    let today = Utc::now()
        .with_timezone(&timezone(&user.timezone)?)
        .date_naive();

    let rows = journeys::list(db, user_id, only).await?;
    let metrics = journeys::metrics(db, user_id, only).await?;
    let schedules = journeys::schedules(db, user_id, only).await?;
    let spans = journeys::spans(db, user_id, only).await?;
    let exceptions = days::exceptions(db, user_id).await?;
    let entries = crate::db::events::list(db, user_id, only).await?;

    let mut log: HashMap<Uuid, Vec<events::Event>> = HashMap::new();
    for row in &entries {
        log.entry(row.metric_id)
            .or_default()
            .push(domain_event(row)?);
    }
    let exceptions_for = |journey: Option<Uuid>| {
        exceptions
            .iter()
            .filter(|e| e.journey_id == journey)
            .filter_map(|e| Some((e.local_date, Exception::from_name(&e.kind)?)))
            .collect::<BTreeMap<_, _>>()
    };

    let mut judgement = Judgement {
        everyone: exceptions_for(None),
        journeys: Vec::with_capacity(rows.len()),
        today,
        entries: Vec::new(),
        log: HashMap::new(),
        time_metrics: metrics
            .iter()
            .filter(|m| m.method == "time")
            .map(|m| m.id)
            .collect(),
        user,
    };
    for row in rows {
        let primary = metrics
            .iter()
            .find(|m| m.journey_id == row.id && m.is_primary)
            .cloned()
            .ok_or_else(|| ApiError::Unexpected(format!("journey {} has no metric", row.id)))?;
        let history = events::fold(
            primary.start_value,
            log.get(&primary.id).map_or(&[][..], Vec::as_slice),
        );
        let mut judged = Judged {
            versions: schedules
                .iter()
                .filter(|s| s.journey_id == row.id)
                .map(|s| Version {
                    from: s.effective_from,
                    plan: plan_from(s),
                })
                .collect(),
            spans: spans
                .iter()
                .filter(|s| s.journey_id == row.id)
                .filter_map(|s| {
                    Some(Span {
                        reason: Inactive::from_name(&s.reason)?,
                        from: s.from_date,
                        to: s.to_date,
                    })
                })
                .collect(),
            own: exceptions_for(Some(row.id)),
            primary,
            history,
            days: Vec::new(),
            streak: None,
            row,
        };
        let timeline = judged.timeline(&judgement.everyone);
        let mut days = timeline.days(today);
        let streak = streaks::journey(
            &timeline,
            &mut days,
            judgement.week_start(),
            judgement.freezes(),
        );
        judged.days = days;
        judged.streak = streak;
        judgement.journeys.push(judged);
    }
    judgement.log = log;
    judgement.entries = entries;
    Ok(judgement)
}
