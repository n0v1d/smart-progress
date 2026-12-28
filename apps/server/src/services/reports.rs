//! Reports and predictions, worked out from the same records as everything else.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Datelike, NaiveDate, Timelike, Utc};
use chrono_tz::Tz;
use momentum_domain::{
    Decimal, days, forecast::forecast, progress, reports::Period, tracking::Method,
};
use rust_decimal::prelude::ToPrimitive;
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    error::ApiError,
    services::{
        journeys::{amount, timezone},
        judge::{Judged, Judgement, judge},
    },
};

#[derive(Debug, Default, Serialize, ToSchema)]
pub struct Totals {
    /// Time logged on journeys that measure it, plus other focus time.
    pub minutes: i64,
    pub focus_minutes: i64,
    pub focus_sessions: u32,
    /// Days with any work.
    pub active_days: u32,
    pub planned: u32,
    pub met: u32,
    /// Share of planned journey-days met, in percent.
    pub consistency: Option<u32>,
    pub entries: u32,
    pub tasks_done: u32,
    pub journeys_completed: u32,
    pub xp: i64,
}

/// A day of a week or month, or a month of a year.
#[derive(Debug, Serialize, ToSchema)]
pub struct Bucket {
    pub from: NaiveDate,
    pub minutes: i64,
    pub met: u32,
    pub planned: u32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Share {
    pub journey_id: Option<Uuid>,
    pub name: String,
    pub accent: Option<String>,
    pub minutes: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct JourneyForecast {
    pub journey_id: Uuid,
    pub name: String,
    pub method: String,
    pub unit_label: String,
    pub remaining: String,
    /// Per planned day, or per week when `weekly`.
    pub pace: String,
    pub weekly: bool,
    /// Empty when there is not enough to go on.
    pub predicted: Option<NaiveDate>,
    pub required: Option<String>,
    pub deadline: Option<NaiveDate>,
    pub behind: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Report {
    /// `day`, `week`, `month` or `year`.
    pub period: String,
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub previous_from: NaiveDate,
    pub previous_to: NaiveDate,
    pub totals: Totals,
    pub previous: Totals,
    pub buckets: Vec<Bucket>,
    /// Time by journey, most first.
    pub by_journey: Vec<Share>,
    /// Things recorded on each weekday, Monday first.
    pub weekdays: Vec<u32>,
    /// Things recorded in each hour of the day.
    pub hours: Vec<u32>,
    /// Journeys finished and journeys ever begun.
    pub finished: u32,
    pub begun: u32,
    pub best_streak: u32,
    pub forecasts: Vec<JourneyForecast>,
}

/// Something done at a moment.
struct Act {
    date: NaiveDate,
    at: DateTime<Utc>,
    journey: Option<Uuid>,
    /// Time spent, in minutes.
    minutes: Decimal,
}

struct Records {
    acts: Vec<Act>,
    /// (date, seconds)
    focus: Vec<(NaiveDate, i64)>,
    tasks: Vec<NaiveDate>,
    completed: Vec<NaiveDate>,
    xp: Vec<(NaiveDate, i64)>,
}

/// A finished focus session: date, start, journey, seconds, the entry it made.
type Session = (NaiveDate, DateTime<Utc>, Option<Uuid>, i32, Option<Uuid>);

async fn records(
    db: &mut PgConnection,
    user_id: Uuid,
    judgement: &Judgement,
    zone: Tz,
) -> Result<Records, ApiError> {
    let sessions: Vec<Session> = sqlx::query_as(
        "SELECT local_date, started_at, journey_id, duration_s, event_id
             FROM focus_sessions
             WHERE user_id = $1 AND deleted_at IS NULL AND ended_at IS NOT NULL",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let notes: Vec<(NaiveDate, DateTime<Utc>, Option<Uuid>)> = sqlx::query_as(
        "SELECT local_date, occurred_at, journey_id FROM journal_entries
         WHERE user_id = $1 AND deleted_at IS NULL",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let xp: Vec<(NaiveDate, i64)> = sqlx::query_as(
        "SELECT local_date, SUM(amount)::bigint FROM xp_transactions
         WHERE user_id = $1 GROUP BY local_date",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;

    let live: HashSet<Uuid> = judgement.journeys.iter().map(|j| j.row.id).collect();
    let mut acts = Vec::new();
    for entry in &judgement.entries {
        if entry.voided_at.is_some() || !live.contains(&entry.journey_id) {
            continue;
        }
        let timed = entry.kind == "add" && judgement.time_metrics.contains(&entry.metric_id);
        acts.push(Act {
            date: entry.local_date,
            at: entry.occurred_at,
            journey: Some(entry.journey_id),
            minutes: if timed { entry.amount } else { Decimal::ZERO },
        });
    }
    // A session that made an entry is already counted through it, once.
    for &(date, at, journey, seconds, event) in &sessions {
        if event.is_none() {
            acts.push(Act {
                date,
                at,
                journey: journey.filter(|id| live.contains(id)),
                minutes: Decimal::from(seconds / 60),
            });
        }
    }
    acts.extend(notes.into_iter().map(|(date, at, journey)| Act {
        date,
        at,
        journey,
        minutes: Decimal::ZERO,
    }));
    let mut tasks = Vec::new();
    for task in &judgement.tasks {
        if let (Some(date), Some(at)) = (task.completed_on, task.completed_at) {
            tasks.push(date);
            acts.push(Act {
                date,
                at,
                journey: Some(task.journey_id),
                minutes: Decimal::ZERO,
            });
        }
    }
    Ok(Records {
        acts,
        focus: sessions.iter().map(|s| (s.0, s.3.into())).collect(),
        tasks,
        completed: judgement
            .journeys
            .iter()
            .filter_map(|j| j.row.completed_at)
            .map(|at| at.with_timezone(&zone).date_naive())
            .collect(),
        xp,
    })
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn whole(minutes: Decimal) -> i64 {
    minutes.round().to_i64().unwrap_or(0)
}

/// Planned journey-days on fixed weekdays between two dates, and how many were met.
fn planned_met(judgement: &Judgement, from: NaiveDate, to: NaiveDate) -> (u32, u32) {
    let (planned, met, _) = days::tally(
        judgement
            .journeys
            .iter()
            .flat_map(|j| &j.days)
            // Today is not over, so it cannot count as missed.
            .filter(|d| d.date >= from && d.date <= to && d.fixed())
            .filter(|d| d.status != days::DayStatus::Pending),
    );
    (planned, met)
}

fn totals(judgement: &Judgement, records: &Records, from: NaiveDate, to: NaiveDate) -> Totals {
    let within = |date: &NaiveDate| (from..=to).contains(date);
    let acts: Vec<&Act> = records.acts.iter().filter(|a| within(&a.date)).collect();
    let mut active: Vec<NaiveDate> = acts.iter().map(|a| a.date).collect();
    active.sort_unstable();
    active.dedup();
    let (planned, met) = planned_met(judgement, from, to);
    let focus: Vec<i64> = records
        .focus
        .iter()
        .filter(|(date, _)| within(date))
        .map(|&(_, seconds)| seconds)
        .collect();
    Totals {
        minutes: whole(acts.iter().map(|a| a.minutes).sum()),
        focus_minutes: focus.iter().sum::<i64>() / 60,
        focus_sessions: count(focus.len()),
        active_days: count(active.len()),
        planned,
        met,
        consistency: (met * 100).checked_div(planned),
        entries: count(
            judgement
                .entries
                .iter()
                .filter(|e| e.voided_at.is_none() && within(&e.local_date))
                .count(),
        ),
        tasks_done: count(records.tasks.iter().filter(|d| within(d)).count()),
        journeys_completed: count(records.completed.iter().filter(|d| within(d)).count()),
        xp: records
            .xp
            .iter()
            .filter(|(date, _)| within(date))
            .map(|&(_, sum)| sum)
            .sum(),
    }
}

/// One line about a finished stretch, for its reminder. Empty with nothing to say.
pub async fn summary(
    db: &mut PgConnection,
    user_id: Uuid,
    judgement: &Judgement,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Option<String>, ApiError> {
    let zone = timezone(&judgement.user.timezone)?;
    let records = records(db, user_id, judgement, zone).await?;
    let t = totals(judgement, &records, from, to);
    if t.active_days == 0 {
        return Ok(None);
    }
    let mut parts = vec![format!(
        "{} active {}",
        t.active_days,
        if t.active_days == 1 { "day" } else { "days" }
    )];
    if t.minutes > 0 {
        parts.push(format!("{} h {} m logged", t.minutes / 60, t.minutes % 60));
    }
    if t.planned > 0 {
        parts.push(format!("{} of {} targets met", t.met, t.planned));
    }
    Ok(Some(format!("{}.", parts.join(", "))))
}

/// The forecast of one journey. `None` for one with nothing to predict.
pub fn predict(judged: &Judged, today: NaiveDate) -> Option<JourneyForecast> {
    let method = Method::from_name(&judged.primary.method)?;
    if judged.row.status != "active" || method == Method::Milestones {
        return None;
    }
    let target = judged.primary.target_value?;
    let remaining = progress::remaining(judged.history.current, target);
    if remaining <= Decimal::ZERO {
        return None;
    }
    let plan = judged.versions.last().and_then(|v| v.plan);
    let started: Vec<_> = judged
        .days
        .iter()
        .filter(|d| d.date >= judged.row.start_date || !d.credit.is_zero())
        .copied()
        .collect();
    let f = forecast(&started, plan, remaining, today, judged.row.deadline);
    Some(JourneyForecast {
        journey_id: judged.row.id,
        name: judged.row.name.clone(),
        method: judged.primary.method.clone(),
        unit_label: judged.primary.unit_label.clone(),
        remaining: amount(f.remaining),
        pace: amount(f.pace.round_dp(1)),
        weekly: f.weekly,
        predicted: f.predicted,
        required: f.required.map(|r| amount(r.round_dp(1))),
        deadline: judged.row.deadline,
        behind: f.behind,
    })
}

pub async fn forecast_of(
    pool: &PgPool,
    user_id: Uuid,
    journey_id: Uuid,
) -> Result<Option<JourneyForecast>, ApiError> {
    let mut db = pool.acquire().await?;
    let judgement = judge(&mut db, user_id, Some(journey_id)).await?;
    let judged = judgement.journeys.first().ok_or(ApiError::NotFound)?;
    Ok(predict(judged, judgement.today))
}

pub async fn report(
    pool: &PgPool,
    user_id: Uuid,
    period: Period,
    name: String,
    date: Option<NaiveDate>,
) -> Result<Report, ApiError> {
    let mut db = pool.acquire().await?;
    let judgement = judge(&mut db, user_id, None).await?;
    let zone = timezone(&judgement.user.timezone)?;
    let week_start = u32::try_from(judgement.user.week_start).unwrap_or(1);
    let date = date.unwrap_or(judgement.today);
    if !(1970..=2200).contains(&date.year()) {
        return Err(ApiError::field("date", "Choose a date nearer to now."));
    }
    let (from, to) = period.around(date, week_start);
    let (previous_from, previous_to) = period.before(from, week_start);
    let records = records(&mut db, user_id, &judgement, zone).await?;

    let step = if period == Period::Year {
        Period::Month
    } else {
        Period::Day
    };
    let mut buckets = Vec::new();
    let mut start = from;
    while start <= to {
        let (_, end) = step.around(start, week_start);
        let (planned, met) = planned_met(&judgement, start, end);
        buckets.push(Bucket {
            from: start,
            minutes: whole(
                records
                    .acts
                    .iter()
                    .filter(|a| (start..=end).contains(&a.date))
                    .map(|a| a.minutes)
                    .sum(),
            ),
            met,
            planned,
        });
        let Some(next) = end.succ_opt() else { break };
        start = next;
    }

    let mut time: BTreeMap<Option<Uuid>, Decimal> = BTreeMap::new();
    let mut weekdays = vec![0u32; 7];
    let mut hours = vec![0u32; 24];
    for act in records
        .acts
        .iter()
        .filter(|a| (from..=to).contains(&a.date))
    {
        *time.entry(act.journey).or_default() += act.minutes;
        weekdays[act.date.weekday().num_days_from_monday() as usize] += 1;
        hours[act.at.with_timezone(&zone).hour() as usize] += 1;
    }
    let journeys: HashMap<Uuid, &Judged> =
        judgement.journeys.iter().map(|j| (j.row.id, j)).collect();
    let mut by_journey: Vec<Share> = time
        .into_iter()
        .filter(|(_, minutes)| *minutes > Decimal::ZERO)
        .map(|(id, minutes)| {
            let journey = id.and_then(|id| journeys.get(&id));
            Share {
                journey_id: id,
                name: journey.map_or_else(|| "No journey".into(), |j| j.row.name.clone()),
                accent: journey.map(|j| j.row.accent.clone()),
                minutes: whole(minutes),
            }
        })
        .collect();
    by_journey.sort_by_key(|s| std::cmp::Reverse(s.minutes));

    let overall = judgement.overall.clone();
    let mut forecasts: Vec<_> = judgement
        .journeys
        .iter()
        .filter_map(|j| predict(j, judgement.today))
        .collect();
    forecasts.sort_by_key(|f| (!f.behind, f.predicted.is_none(), f.predicted));

    Ok(Report {
        period: name,
        from,
        to,
        previous_from,
        previous_to,
        totals: totals(&judgement, &records, from, to),
        previous: totals(&judgement, &records, previous_from, previous_to),
        buckets,
        by_journey,
        weekdays,
        hours,
        finished: count(records.completed.len()),
        begun: count(
            judgement
                .journeys
                .iter()
                .filter(|j| !matches!(j.row.status.as_str(), "idea" | "planned"))
                .count(),
        ),
        best_streak: overall.global.best,
        forecasts,
    })
}
