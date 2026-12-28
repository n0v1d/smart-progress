//! Loads what the calculations need and runs them. Nothing derived is stored:
//! every answer is worked out from the log, so it can never disagree with it.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{NaiveDate, Utc};
use momentum_domain::{
    days::{Day, Exception, Inactive, Span, Timeline, Version},
    events::{self, Kind},
    schedule::{Mode, Plan},
    streaks::{self, Everything, JourneyStreak, Overall},
    tasks,
    tracking::Method,
};
use rust_decimal::Decimal;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    db::{
        days, events::EventRow, journeys, journeys::JourneyRow, journeys::MetricRow,
        journeys::ScheduleRow, projects as store, projects::TaskRow, users, users::User,
    },
    error::ApiError,
    services::{
        journeys::{domain_event, timezone},
        projects,
    },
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
    /// When each task was added, for a target that grows.
    pub added: Vec<(NaiveDate, Decimal)>,
    /// The task to suggest doing next.
    pub next_task: Option<(Uuid, String)>,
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
            added: &self.added,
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
    /// Every task, for the days they were ticked.
    pub tasks: Vec<TaskRow>,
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

/// A task list's progress, as the rules for entries expect it: the total weight,
/// each tick as work on its day, and what was added when.
fn from_tasks(
    rows: &[&TaskRow],
    tree: &[tasks::Task],
) -> (Decimal, events::History, Vec<(NaiveDate, Decimal)>) {
    let (_, total) = tasks::progress(tree);
    let mut before_tracking = Decimal::ZERO;
    let mut ticks = Vec::new();
    let mut added = Vec::new();
    for (i, (row, sequence)) in rows.iter().zip(1..).enumerate() {
        if !tasks::is_leaf(tree, i) {
            continue;
        }
        let weight = Decimal::from(row.weight);
        match (row.completed_at, row.completed_on) {
            // Part of the total and of the start from the very beginning.
            (Some(_), None) => before_tracking += weight,
            (Some(at), Some(on)) => {
                added.push((row.added_on, weight));
                ticks.push(events::Event {
                    kind: Kind::Add,
                    amount: weight,
                    occurred_at: at,
                    sequence,
                    local_date: on,
                    voided: false,
                });
            }
            (None, _) => added.push((row.added_on, weight)),
        }
    }
    (
        Decimal::from(total),
        events::fold(before_tracking, &ticks),
        added,
    )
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
    let task_rows = store::tasks(db, user_id, only).await?;
    let needs = store::needs(db, user_id, only).await?;
    let milestones = store::milestones(db, user_id, only).await?;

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
        tasks: Vec::new(),
        log: HashMap::new(),
        time_metrics: metrics
            .iter()
            .filter(|m| m.method == "time")
            .map(|m| m.id)
            .collect(),
        user,
    };
    for row in rows {
        let mut primary = metrics
            .iter()
            .find(|m| m.journey_id == row.id && m.is_primary)
            .cloned()
            .ok_or_else(|| ApiError::Unexpected(format!("journey {} has no metric", row.id)))?;
        let own_tasks: Vec<&TaskRow> = task_rows
            .iter()
            .filter(|t| t.journey_id == row.id)
            .collect();
        let tree = projects::tree(&own_tasks, &needs);
        let next_task = tasks::next(&tree).map(|i| (own_tasks[i].id, own_tasks[i].title.clone()));
        let mut added = Vec::new();
        let history = match Method::from_name(&primary.method) {
            Some(Method::Tasks) => {
                let (total, history, grown) = from_tasks(&own_tasks, &tree);
                primary.target_value = Some(total);
                added = grown;
                history
            }
            Some(Method::Milestones) => {
                let own: Vec<_> = milestones
                    .iter()
                    .filter(|m| m.journey_id == row.id)
                    .collect();
                events::fold(projects::overall(&own).unwrap_or_default(), &[])
            }
            _ => events::fold(
                primary.start_value,
                log.get(&primary.id).map_or(&[][..], Vec::as_slice),
            ),
        };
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
            added,
            next_task,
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
    judgement.tasks = task_rows;
    Ok(judgement)
}
