//! Journeys: reading them with their numbers worked out, and changing them.
//! The calculations themselves live in `momentum_domain`.

use axum::http::StatusCode;
use chrono::{DateTime, Days, NaiveDate, Utc};
use momentum_domain::{
    days::{self, Day},
    events::{self, Kind},
    progress,
    schedule::{Mode, Plan},
    status::Status,
    streaks::{self, Unit},
    tracking::Method,
};
use rust_decimal::{Decimal, prelude::ToPrimitive};
use serde::Serialize;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::{
        events::EventRow,
        journeys::{self, JourneyRow, MetricRow},
        users,
    },
    error::ApiError,
    extract::Operation,
    services::{
        judge::{Judged, Judgement, judge},
        write::{Begin, Saved, Write},
    },
};

#[derive(Debug, Serialize, ToSchema)]
pub struct Journey {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub motivation: String,
    pub next_action: String,
    pub icon: String,
    pub accent: String,
    /// `low`, `normal` or `high`.
    pub priority: String,
    /// `idea`, `planned`, `active`, `paused`, `completed`, `archived` or `discontinued`.
    pub status: String,
    /// The statuses it can move to from here.
    pub next_statuses: Vec<String>,
    pub category: Option<String>,
    pub cover_file_id: Option<Uuid>,
    pub start_date: NaiveDate,
    pub deadline: Option<NaiveDate>,
    pub completed_at: Option<DateTime<Utc>>,
    pub revision: i64,
    /// The metric that drives percentage and daily targets.
    pub metric: Metric,
    pub other_metrics: Vec<Metric>,
    pub schedule: Option<Schedule>,
    /// Set while `schedule` is a change that has not started yet.
    pub schedule_from: Option<NaiveDate>,
    pub today: Today,
    /// Empty without a daily plan.
    pub streak: Option<Streak>,
    /// This week, for an "N times a week" plan.
    pub week: Option<Week>,
    /// Share of planned days met over the last 30, in percent.
    pub consistency: Option<u32>,
    /// Active, but left alone for a while.
    pub neglected: bool,
    /// Active and at least 80 percent done.
    pub nearly_done: bool,
    /// The first task that is neither done nor waiting for another.
    pub next_task: Option<TaskRef>,
    pub links: Vec<JourneyLink>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TaskRef {
    pub id: Uuid,
    pub title: String,
}

/// Amounts are decimal strings, so nothing is lost to floating point.
#[derive(Debug, Serialize, ToSchema)]
pub struct Metric {
    pub id: Uuid,
    /// `count`, `pages`, `time`, `habit`, `percentage` or `custom`.
    pub method: String,
    /// The kinds of entry this measure accepts: `add`, `set`, `correct`.
    pub kinds: Vec<String>,
    pub unit_label: String,
    pub start_value: String,
    pub target_value: Option<String>,
    pub current: String,
    /// Whole percent, rounded down. Empty without a target.
    pub percent: Option<i32>,
    pub remaining: Option<String>,
    /// Changes with every event. Send it with `set` and `correct`.
    pub revision: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Schedule {
    /// `weekdays` or `times_per_week`.
    pub mode: String,
    /// One bit per day, Monday first.
    pub weekdays: Option<i16>,
    pub times_per_week: Option<i16>,
    pub full_target: String,
    pub min_target: String,
    pub weekly_target: Option<String>,
}

/// How today stands, in the user's timezone.
#[derive(Debug, Serialize, ToSchema)]
pub struct Today {
    pub date: NaiveDate,
    /// Work done today on the primary metric.
    pub credit: String,
    /// False when there is no plan, or today is not one of its days.
    pub scheduled: bool,
    /// `met_full`, `met_min`, `pending`, `not_scheduled`, `rest`, `excused` or `paused`.
    pub status: String,
    /// Still to do today to reach each target.
    pub left_min: Option<String>,
    pub left_full: Option<String>,
    /// Today's targets, smaller on the final stretch.
    pub full_target: Option<String>,
    pub min_target: Option<String>,
    /// Where today's targets sit on the progress track, in percent.
    pub min_mark: Option<f64>,
    pub full_mark: Option<f64>,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub struct Streak {
    pub current: u32,
    pub best: u32,
    /// `days` or `weeks`.
    #[schema(value_type = String)]
    pub unit: &'static str,
    /// Earned streak freezes held, and days in a row towards the next. Always
    /// 0 for a times-per-week plan.
    pub freezes: u32,
    pub toward_freeze: u32,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub struct Week {
    pub done: u32,
    pub needed: u32,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct JourneyLink {
    pub title: String,
    pub url: String,
}

/// What the user typed, already checked for shape. Rules that depend on the
/// tracking method are applied here.
pub struct Details {
    pub name: String,
    pub description: String,
    pub motivation: String,
    pub next_action: String,
    pub icon: String,
    pub accent: String,
    pub priority: String,
    pub category: Option<String>,
    pub cover_file_id: Option<Uuid>,
    pub start_date: Option<NaiveDate>,
    pub deadline: Option<NaiveDate>,
    /// Used when a task journey is created or started.
    pub tasks: Vec<String>,
    pub links: Vec<JourneyLink>,
    pub measure: Measure,
    pub plan: Option<Plan>,
}

/// A metric's unit and amounts.
pub struct Measure {
    pub unit_label: String,
    pub start_value: Decimal,
    pub target_value: Option<Decimal>,
}

pub fn amount(value: Decimal) -> String {
    value.normalize().to_string()
}

fn amount_error(field: &'static str, invalid: momentum_domain::tracking::Invalid) -> ApiError {
    use momentum_domain::tracking::Invalid as I;
    ApiError::field(
        field,
        match invalid {
            I::NotPositive => "Enter a number above zero.",
            I::Negative => "Enter zero or more.",
            I::TooLarge => "That number is too large.",
            I::TooPrecise => "Use at most three decimal places.",
            I::NotWhole => "Enter a whole number.",
            I::OverHundred => "A percentage cannot pass 100.",
            I::KindNotAllowed => "That kind of entry does not fit this journey.",
        },
    )
}

/// The same message, for callers checking a progress entry.
pub fn entry_error(invalid: momentum_domain::tracking::Invalid) -> ApiError {
    amount_error("amount", invalid)
}

pub(crate) fn check_measure(
    method: Method,
    measure: &Measure,
) -> Result<(Decimal, Option<Decimal>), ApiError> {
    method
        .check_value(measure.start_value)
        .map_err(|e| amount_error("start_value", e))?;
    let target = method
        .target(measure.target_value)
        .map_err(|e| amount_error("target_value", e))?;
    let start = if method.takes_entries() {
        measure.start_value
    } else {
        Decimal::ZERO
    };
    Ok((start, target))
}

pub(crate) fn check_plan(method: Method, plan: Option<&Plan>) -> Result<(), ApiError> {
    use momentum_domain::schedule::Invalid as I;
    let Some(plan) = plan else {
        return Ok(());
    };
    if method == Method::Milestones {
        return Err(ApiError::field(
            "schedule.full_target",
            "Milestones have no daily plan.",
        ));
    }
    plan.check(method).map_err(|invalid| match invalid {
        I::NoDays => ApiError::field("schedule.weekdays", "Choose at least one day."),
        I::BadTimesPerWeek => ApiError::field("schedule.times_per_week", "Choose 1 to 7."),
        I::FullTarget(e) => amount_error("schedule.full_target", e),
        I::MinTarget(e) => amount_error("schedule.min_target", e),
        I::MinAboveFull => ApiError::field(
            "schedule.min_target",
            "The minimum cannot be above the full target.",
        ),
        I::WeeklyTarget(e) => amount_error("schedule.weekly_target", e),
    })
}

/// The user's date right now.
pub async fn today(db: &mut PgConnection, user_id: Uuid) -> Result<NaiveDate, ApiError> {
    let user = users::get(db, user_id).await?;
    Ok(Utc::now()
        .with_timezone(&timezone(&user.timezone)?)
        .date_naive())
}

pub fn timezone(name: &str) -> Result<chrono_tz::Tz, ApiError> {
    name.parse()
        .map_err(|_| ApiError::Unexpected(format!("unknown stored timezone {name}")))
}

pub fn domain_event(row: &EventRow) -> Result<events::Event, ApiError> {
    Ok(events::Event {
        kind: Kind::from_name(&row.kind)
            .ok_or_else(|| ApiError::Unexpected(format!("unknown event kind {}", row.kind)))?,
        amount: row.amount,
        occurred_at: row.occurred_at,
        sequence: row.sequence,
        local_date: row.local_date,
        voided: row.voided_at.is_some(),
    })
}

fn schedule_view(plan: &Plan) -> Schedule {
    let (mode, weekdays, times_per_week) = match plan.mode {
        Mode::Weekdays(days) => ("weekdays", Some(i16::from(days)), None),
        Mode::TimesPerWeek(times) => ("times_per_week", None, Some(i16::from(times))),
    };
    Schedule {
        mode: mode.into(),
        weekdays,
        times_per_week,
        full_target: amount(plan.full_target),
        min_target: amount(plan.min_target),
        weekly_target: plan.weekly_target.map(amount),
    }
}

fn metric_view(row: &MetricRow, history: &events::History) -> Metric {
    let target = row.target_value;
    let current = progress::shown(history.current, target);
    Metric {
        id: row.id,
        method: row.method.clone(),
        kinds: Method::from_name(&row.method)
            .map(|method| {
                [
                    ("add", Kind::Add),
                    ("set", Kind::Set),
                    ("correct", Kind::Correct),
                ]
                .into_iter()
                .filter(|(_, kind)| method.allows(*kind))
                .map(|(name, _)| name.to_owned())
                .collect()
            })
            .unwrap_or_default(),
        unit_label: row.unit_label.clone(),
        start_value: amount(row.start_value),
        target_value: target.map(amount),
        current: amount(current),
        percent: target
            .and_then(|target| progress::percent(current, target))
            .and_then(|percent| progress::display_percent(percent).to_i32()),
        remaining: target.map(|target| amount(progress::remaining(current, target))),
        revision: row.revision,
    }
}

fn today_view(judged: &Judged, day: &Day) -> Today {
    let history = &judged.history;
    let target = judged.primary.target_value;
    let start_of_day = history.current - day.credit;
    let scheduled = day.planned();
    let targets = day.targets.filter(|_| scheduled);
    let mark = |extra: Decimal| {
        progress::percent(start_of_day + extra, target?).and_then(|p| p.round_dp(1).to_f64())
    };
    let left = |goal: Decimal| amount((goal - day.credit).max(Decimal::ZERO));
    Today {
        date: day.date,
        credit: amount(day.credit),
        scheduled,
        status: day.status.name().into(),
        left_min: targets.map(|(_, min)| left(min)),
        left_full: targets.map(|(full, _)| left(full)),
        full_target: targets.map(|(full, _)| amount(full)),
        min_target: targets.map(|(_, min)| amount(min)),
        min_mark: targets.and_then(|(_, min)| mark(min)),
        full_mark: targets.and_then(|(full, _)| mark(full)),
    }
}

/// All of a user's journeys, or one, with every number worked out.
pub async fn load(
    db: &mut PgConnection,
    user_id: Uuid,
    only: Option<Uuid>,
) -> Result<Vec<Journey>, ApiError> {
    let judgement = judge(db, user_id, only).await?;
    views(db, user_id, only, &judgement).await
}

/// What the app shows for journeys already judged.
pub async fn views(
    db: &mut PgConnection,
    user_id: Uuid,
    only: Option<Uuid>,
    judgement: &Judgement,
) -> Result<Vec<Journey>, ApiError> {
    let metrics = journeys::metrics(db, user_id, only).await?;
    let links = journeys::links(db, user_id, only).await?;

    judgement
        .journeys
        .iter()
        .map(|judged| {
            let row = &judged.row;
            let day = judged
                .timeline(&judgement.everyone)
                .day(judgement.today, judgement.today);
            let others = metrics
                .iter()
                .filter(|m| m.journey_id == row.id && !m.is_primary)
                .map(|m| {
                    let history = events::fold(
                        m.start_value,
                        judgement.log.get(&m.id).map_or(&[][..], Vec::as_slice),
                    );
                    metric_view(m, &history)
                })
                .collect();
            let mut journey = view(
                row,
                metric_view(&judged.primary, &judged.history),
                others,
                judged
                    .versions
                    .last()
                    .and_then(|v| v.plan.as_ref())
                    .map(schedule_view),
                today_view(judged, &day),
                links
                    .iter()
                    .filter(|l| l.journey_id == row.id)
                    .map(|l| JourneyLink {
                        title: l.title.clone(),
                        url: l.url.clone(),
                    })
                    .collect(),
            );
            journey.schedule_from = judged
                .versions
                .last()
                .map(|v| v.from)
                .filter(|&from| from > judgement.today);
            journey.streak = judged.streak.map(|s| Streak {
                current: s.streak.current,
                best: s.streak.best,
                unit: match s.unit {
                    Unit::Days => "days",
                    Unit::Weeks => "weeks",
                },
                freezes: s.freezes,
                toward_freeze: s.toward_freeze,
            });
            journey.week = judged.streak.and_then(|s| s.week).map(|w| Week {
                done: w.done,
                needed: w.needed,
            });
            journey.consistency = days::consistency(&judged.days);
            journey.neglected = row.status == "active" && days::neglected(&judged.days);
            journey.nearly_done = row.status == "active"
                && judged
                    .primary
                    .target_value
                    .and_then(|target| progress::percent(judged.history.current, target))
                    .is_some_and(progress::nearly_done);
            journey.next_task = judged.next_task.as_ref().map(|(id, title)| TaskRef {
                id: *id,
                title: title.clone(),
            });
            Ok(journey)
        })
        .collect()
}

fn view(
    row: &JourneyRow,
    metric: Metric,
    other_metrics: Vec<Metric>,
    schedule: Option<Schedule>,
    today: Today,
    links: Vec<JourneyLink>,
) -> Journey {
    let row = row.clone();
    Journey {
        id: row.id,
        name: row.name,
        description: row.description,
        motivation: row.motivation,
        next_action: row.next_action,
        icon: row.icon,
        accent: row.accent,
        priority: row.priority,
        next_statuses: Status::from_name(&row.status)
            .map(|from| {
                Status::ALL
                    .into_iter()
                    .filter(|&next| from.can_become(next))
                    .map(|next| status_name(next).to_owned())
                    .collect()
            })
            .unwrap_or_default(),
        status: row.status,
        category: row.category,
        cover_file_id: row.cover_file_id,
        start_date: row.start_date,
        deadline: row.deadline,
        completed_at: row.completed_at,
        revision: row.revision,
        metric,
        other_metrics,
        schedule,
        schedule_from: None,
        today,
        streak: None,
        week: None,
        consistency: None,
        neglected: false,
        nearly_done: false,
        next_task: None,
        links,
    }
}

pub async fn get(pool: &PgPool, user_id: Uuid, id: Uuid) -> Result<Journey, ApiError> {
    let mut db = pool.acquire().await?;
    one(&mut db, user_id, id).await
}

pub async fn one(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<Journey, ApiError> {
    load(db, user_id, Some(id))
        .await?
        .pop()
        .ok_or(ApiError::NotFound)
}

pub async fn create(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    method: Method,
    status: Status,
    details: Details,
) -> Result<Saved, ApiError> {
    if !status.can_start_as() {
        return Err(ApiError::field(
            "status",
            "A new journey is active, planned or an idea.",
        ));
    }
    let (start, target) = check_measure(method, &details.measure)?;
    check_plan(method, details.plan.as_ref())?;

    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    if status == Status::Active {
        check_active_limit(&mut write).await?;
    }
    let date = today(&mut write.tx, user_id).await?;
    let category = category_id(&mut write, details.category.as_deref()).await?;
    check_cover(&mut write, details.cover_file_id).await?;

    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO journeys (user_id, name, description, motivation, next_action, icon, accent,
             priority, status, category_id, cover_file_id, start_date, deadline, change_seq)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
         RETURNING id",
    )
    .bind(user_id)
    .bind(&details.name)
    .bind(&details.description)
    .bind(&details.motivation)
    .bind(&details.next_action)
    .bind(&details.icon)
    .bind(&details.accent)
    .bind(&details.priority)
    .bind(status_name(status))
    .bind(category)
    .bind(details.cover_file_id)
    .bind(details.start_date.unwrap_or(date))
    .bind(details.deadline)
    .bind(write.seq)
    .fetch_one(&mut *write.tx)
    .await?;

    insert_metric(
        &mut write,
        id,
        method,
        &details.measure.unit_label,
        start,
        target,
        true,
    )
    .await?;
    replace_links(&mut write, id, &details.links).await?;
    open_span(&mut write, id, status, date).await?;
    if let Some(plan) = &details.plan {
        save_plan(&mut write, id, Some(plan), date).await?;
    }
    insert_tasks(&mut write, id, method, &details.tasks, date).await?;
    settle_completion(&mut write, id).await?;

    let journey = one(&mut write.tx, user_id, id).await?;
    write.finish(StatusCode::CREATED, &journey).await
}

pub async fn update(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    id: Uuid,
    base_revision: i64,
    details: Details,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let current = one(&mut write.tx, user_id, id).await?;
    if current.revision != base_revision {
        return Err(ApiError::StaleRevision);
    }
    let method = Method::from_name(&current.metric.method)
        .ok_or_else(|| ApiError::Unexpected("unknown stored method".into()))?;
    let (start, target) = check_measure(method, &details.measure)?;
    check_plan(method, details.plan.as_ref())?;
    let date = today(&mut write.tx, user_id).await?;
    let category = category_id(&mut write, details.category.as_deref()).await?;
    check_cover(&mut write, details.cover_file_id).await?;

    sqlx::query(
        "UPDATE journeys SET name = $3, description = $4, motivation = $5, next_action = $6,
             icon = $7, accent = $8, priority = $9, category_id = $10, cover_file_id = $11,
             start_date = COALESCE($12, start_date), deadline = $13,
             revision = revision + 1, change_seq = $14, updated_at = now()
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(id)
    .bind(&details.name)
    .bind(&details.description)
    .bind(&details.motivation)
    .bind(&details.next_action)
    .bind(&details.icon)
    .bind(&details.accent)
    .bind(&details.priority)
    .bind(category)
    .bind(details.cover_file_id)
    .bind(details.start_date)
    .bind(details.deadline)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;

    // Only a real change moves the metric's revision.
    sqlx::query(
        "UPDATE metrics SET unit_label = $3, start_value = $4, target_value = $5,
             revision = revision + 1, change_seq = $6, updated_at = now()
         WHERE user_id = $1 AND id = $2
           AND (unit_label, start_value, target_value) IS DISTINCT FROM ($3, $4::numeric, $5::numeric)",
    )
    .bind(user_id)
    .bind(current.metric.id)
    .bind(&details.measure.unit_label)
    .bind(start)
    .bind(target)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;

    replace_links(&mut write, id, &details.links).await?;
    let wanted = details.plan.as_ref().map(schedule_view);
    if json!(wanted) != json!(current.schedule) {
        let from = plan_starts(&mut write, &current, date).await?;
        save_plan(&mut write, id, details.plan.as_ref(), from).await?;
    }
    settle_completion(&mut write, id).await?;

    let journey = one(&mut write.tx, user_id, id).await?;
    write.finish(StatusCode::OK, &journey).await
}

pub fn status_name(status: Status) -> &'static str {
    match status {
        Status::Idea => "idea",
        Status::Planned => "planned",
        Status::Active => "active",
        Status::Paused => "paused",
        Status::Completed => "completed",
        Status::Archived => "archived",
        Status::Discontinued => "discontinued",
    }
}

pub async fn transition(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    id: Uuid,
    base_revision: i64,
    next: Status,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let current = one(&mut write.tx, user_id, id).await?;
    if current.revision != base_revision {
        return Err(ApiError::StaleRevision);
    }
    let from = Status::from_name(&current.status)
        .ok_or_else(|| ApiError::Unexpected("unknown stored status".into()))?;
    if !from.can_become(next) {
        return Err(ApiError::InvalidTransition);
    }
    if next == Status::Active {
        check_active_limit(&mut write).await?;
    }

    sqlx::query(
        "UPDATE journeys SET status = $3,
             completed_at = CASE $3 WHEN 'completed' THEN now()
                                    WHEN 'archived' THEN completed_at END,
             auto_completed = false, revision = revision + 1, change_seq = $4,
             updated_at = now()
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(id)
    .bind(status_name(next))
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;

    let date = today(&mut write.tx, user_id).await?;
    change_state(&mut write, id, next, date, true).await?;

    let journey = one(&mut write.tx, user_id, id).await?;
    write.finish(StatusCode::OK, &journey).await
}

/// The first tasks of a new task journey.
pub(crate) async fn insert_tasks(
    write: &mut Write<'_>,
    journey_id: Uuid,
    method: Method,
    titles: &[String],
    date: NaiveDate,
) -> Result<(), ApiError> {
    if method != Method::Tasks {
        return Ok(());
    }
    for title in titles {
        sqlx::query(
            "INSERT INTO tasks (user_id, journey_id, title, added_on, change_seq, created_at)
             VALUES ($1, $2, $3, $4, $5, clock_timestamp())",
        )
        .bind(write.user_id)
        .bind(journey_id)
        .bind(title)
        .bind(date)
        .bind(write.seq)
        .execute(&mut *write.tx)
        .await?;
    }
    Ok(())
}

/// Completes a journey that has reached its target, and reopens one completed
/// that way which no longer has. Call after anything that moves progress.
pub async fn settle_completion(write: &mut Write<'_>, id: Uuid) -> Result<(), ApiError> {
    let user_id = write.user_id;
    let judgement = judge(&mut write.tx, user_id, Some(id)).await?;
    let Some(judged) = judgement.journeys.first() else {
        return Ok(());
    };
    let reached = progress::reached(judged.history.current, judged.primary.target_value);
    let ours: bool =
        sqlx::query_scalar("SELECT auto_completed FROM journeys WHERE user_id = $1 AND id = $2")
            .bind(user_id)
            .bind(id)
            .fetch_one(&mut *write.tx)
            .await?;
    let next = match judged.row.status.as_str() {
        "active" | "paused" if reached => Status::Completed,
        "completed" if ours && !reached => Status::Active,
        _ => return Ok(()),
    };
    sqlx::query(
        "UPDATE journeys SET status = $3,
             completed_at = CASE $3 WHEN 'completed' THEN now() END,
             auto_completed = ($3 = 'completed'), revision = revision + 1,
             change_seq = $4, updated_at = now()
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(id)
    .bind(status_name(next))
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    // Undoing a completion at once takes it back as if it had not happened.
    if next == Status::Active {
        sqlx::query(
            "DELETE FROM journey_pauses
             WHERE user_id = $1 AND journey_id = $2 AND to_date IS NULL
               AND reason = 'ended' AND from_date >= $3",
        )
        .bind(user_id)
        .bind(id)
        .bind(judgement.today.pred_opt())
        .execute(&mut *write.tx)
        .await?;
    }
    change_state(write, id, next, judgement.today, false).await
}

/// Completes journeys that reached their target before the server did that
/// itself. Changes nothing when run again.
pub async fn complete_reached(pool: &PgPool) -> Result<(), ApiError> {
    let open: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT user_id, id FROM journeys
         WHERE status IN ('active', 'paused') AND deleted_at IS NULL
         ORDER BY user_id",
    )
    .fetch_all(pool)
    .await?;
    for (user_id, id) in open {
        let mut write = Write::by_server(pool, user_id).await?;
        let before = one(&mut write.tx, user_id, id).await?;
        settle_completion(&mut write, id).await?;
        // Leaving a transaction uncommitted keeps the change counter still.
        if one(&mut write.tx, user_id, id).await?.status != before.status {
            write.commit().await?;
        }
    }
    Ok(())
}

/// Refuses one more active journey than the user allows themselves.
pub async fn check_active_limit(write: &mut Write<'_>) -> Result<(), ApiError> {
    let limit = users::get(&mut *write.tx, write.user_id)
        .await?
        .active_limit;
    let active: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM journeys
         WHERE user_id = $1 AND status = 'active' AND deleted_at IS NULL",
    )
    .bind(write.user_id)
    .fetch_one(&mut *write.tx)
    .await?;
    if active >= i64::from(limit) {
        return Err(ApiError::ActiveLimit);
    }
    Ok(())
}

/// Closes the span of the state being left and opens one for the new state.
/// What the user does by hand takes effect tomorrow, so that it cannot undo
/// today; a journey already off stays off.
pub async fn change_state(
    write: &mut Write<'_>,
    id: Uuid,
    next: Status,
    date: NaiveDate,
    by_hand: bool,
) -> Result<(), ApiError> {
    let user_id = write.user_id;
    let off_since: Option<NaiveDate> = sqlx::query_scalar(
        "SELECT from_date FROM journey_pauses
         WHERE user_id = $1 AND journey_id = $2 AND to_date IS NULL",
    )
    .bind(user_id)
    .bind(id)
    .fetch_optional(&mut *write.tx)
    .await?;
    let from = match off_since {
        Some(started) if started <= date => date,
        _ if by_hand => date.checked_add_days(Days::new(1)).unwrap_or(date),
        _ => date,
    };
    // The day it starts again belongs to the new state.
    let yesterday = date.checked_sub_days(Days::new(1)).unwrap_or(date);
    sqlx::query(
        "UPDATE journey_pauses SET to_date = $3, change_seq = $4
         WHERE user_id = $1 AND journey_id = $2 AND to_date IS NULL",
    )
    .bind(user_id)
    .bind(id)
    .bind(yesterday)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    sqlx::query(
        "DELETE FROM journey_pauses
         WHERE user_id = $1 AND journey_id = $2 AND to_date < from_date",
    )
    .bind(user_id)
    .bind(id)
    .execute(&mut *write.tx)
    .await?;
    open_span(write, id, next, from).await
}

/// Records that the journey's days do not count while in this state.
pub(crate) async fn open_span(
    write: &mut Write<'_>,
    journey_id: Uuid,
    status: Status,
    from: NaiveDate,
) -> Result<(), ApiError> {
    let reason = match status {
        Status::Active => return Ok(()),
        Status::Paused => "paused",
        Status::Completed | Status::Archived | Status::Discontinued => "ended",
        Status::Idea | Status::Planned => "not_started",
    };
    sqlx::query(
        "INSERT INTO journey_pauses
             (user_id, journey_id, from_date, reason, change_seq, restarts)
         VALUES ($1, $2, $3, $4, $5, $4 <> 'not_started')",
    )
    .bind(write.user_id)
    .bind(journey_id)
    .bind(from)
    .bind(reason)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    Ok(())
}

/// Hides the journey. The rows stay, so that other devices can learn it is gone.
pub async fn delete(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    id: Uuid,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let changed = sqlx::query(
        "UPDATE journeys SET deleted_at = now(), revision = revision + 1, change_seq = $3
         WHERE user_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(id)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    write.finish(StatusCode::NO_CONTENT, &json!(null)).await
}

pub async fn add_metric(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    journey_id: Uuid,
    method: Method,
    measure: Measure,
) -> Result<Saved, ApiError> {
    let (start, target) = check_measure(method, &measure)?;
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    if !method.takes_entries() {
        return Err(ApiError::field(
            "method",
            "Tasks and milestones can only be the main measure.",
        ));
    }
    let journey = one(&mut write.tx, user_id, journey_id).await?;
    if journey.other_metrics.len() >= 5 {
        return Err(ApiError::field(
            "unit_label",
            "A journey can track five extra things at most.",
        ));
    }
    insert_metric(
        &mut write,
        journey_id,
        method,
        &measure.unit_label,
        start,
        target,
        false,
    )
    .await?;
    let journey = one(&mut write.tx, user_id, journey_id).await?;
    write.finish(StatusCode::CREATED, &journey).await
}

pub async fn delete_metric(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    metric_id: Uuid,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let metric = journeys::metric(&mut write.tx, user_id, metric_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if metric.is_primary {
        return Err(ApiError::field(
            "id",
            "The main measure of a journey cannot be removed.",
        ));
    }
    sqlx::query(
        "UPDATE metrics SET deleted_at = now(), revision = revision + 1, change_seq = $3
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(metric_id)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    let journey = one(&mut write.tx, user_id, metric.journey_id).await?;
    write.finish(StatusCode::OK, &journey).await
}

pub(crate) async fn category_id(
    write: &mut Write<'_>,
    name: Option<&str>,
) -> Result<Option<Uuid>, ApiError> {
    Ok(match name {
        Some(name) => {
            Some(journeys::category(&mut write.tx, write.user_id, name, write.seq).await?)
        }
        None => None,
    })
}

/// The cover must be a file this user uploaded.
pub(crate) async fn check_cover(write: &mut Write<'_>, file: Option<Uuid>) -> Result<(), ApiError> {
    let Some(file) = file else {
        return Ok(());
    };
    let owned: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM files WHERE user_id = $1 AND id = $2)")
            .bind(write.user_id)
            .bind(file)
            .fetch_one(&mut *write.tx)
            .await?;
    if owned {
        Ok(())
    } else {
        Err(ApiError::field(
            "cover_file_id",
            "That image was not found.",
        ))
    }
}

pub(crate) async fn insert_metric(
    write: &mut Write<'_>,
    journey_id: Uuid,
    method: Method,
    unit_label: &str,
    start: Decimal,
    target: Option<Decimal>,
    primary: bool,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO metrics (user_id, journey_id, method, unit_label, start_value, target_value,
             is_primary, change_seq)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(write.user_id)
    .bind(journey_id)
    .bind(method.name())
    .bind(unit_label)
    .bind(start)
    .bind(target)
    .bind(primary)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    Ok(())
}

pub(crate) async fn replace_links(
    write: &mut Write<'_>,
    journey_id: Uuid,
    links: &[JourneyLink],
) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM journey_links WHERE user_id = $1 AND journey_id = $2")
        .bind(write.user_id)
        .bind(journey_id)
        .execute(&mut *write.tx)
        .await?;
    for (position, link) in (0i16..).zip(links) {
        sqlx::query(
            "INSERT INTO journey_links (journey_id, user_id, position, title, url)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(journey_id)
        .bind(write.user_id)
        .bind(position)
        .bind(&link.title)
        .bind(&link.url)
        .execute(&mut *write.tx)
        .await?;
    }
    Ok(())
}

/// When a change to the plan may count: not while the day, or the week for
/// "N times a week", is still open.
async fn plan_starts(
    write: &mut Write<'_>,
    journey: &Journey,
    today: NaiveDate,
) -> Result<NaiveDate, ApiError> {
    if journey.start_date >= today {
        return Ok(today);
    }
    if let Some(week) = &journey.week {
        if week.done >= week.needed {
            return Ok(today);
        }
        let week_start = users::get(&mut *write.tx, write.user_id).await?.week_start;
        let this_week = streaks::week_of(today, u32::try_from(week_start).unwrap_or(1));
        return Ok(this_week.checked_add_days(Days::new(7)).unwrap_or(today));
    }
    let open = journey.today.status == "pending";
    Ok(today
        .checked_add_days(Days::new(open.into()))
        .unwrap_or(today))
}

/// Applies from the day given. Earlier days keep the plan they had, and a
/// change still waiting for a later day is replaced.
pub(crate) async fn save_plan(
    write: &mut Write<'_>,
    journey_id: Uuid,
    plan: Option<&Plan>,
    today: NaiveDate,
) -> Result<(), ApiError> {
    sqlx::query(
        "DELETE FROM schedule_versions
         WHERE user_id = $1 AND journey_id = $2 AND effective_from > $3",
    )
    .bind(write.user_id)
    .bind(journey_id)
    .bind(today)
    .execute(&mut *write.tx)
    .await?;
    let (mode, weekdays, times) = match plan.map(|p| p.mode) {
        Some(Mode::Weekdays(days)) => ("weekdays", Some(i16::from(days)), None),
        Some(Mode::TimesPerWeek(times)) => ("times_per_week", None, Some(i16::from(times))),
        None => ("none", None, None),
    };
    sqlx::query(
        "INSERT INTO schedule_versions (user_id, journey_id, effective_from, mode, weekdays,
             times_per_week, full_target, min_target, weekly_target, change_seq)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         ON CONFLICT (journey_id, effective_from) DO UPDATE SET
             mode = excluded.mode, weekdays = excluded.weekdays,
             times_per_week = excluded.times_per_week, full_target = excluded.full_target,
             min_target = excluded.min_target, weekly_target = excluded.weekly_target,
             change_seq = excluded.change_seq",
    )
    .bind(write.user_id)
    .bind(journey_id)
    .bind(today)
    .bind(mode)
    .bind(weekdays)
    .bind(times)
    .bind(plan.map(|p| p.full_target))
    .bind(plan.map(|p| p.min_target))
    .bind(plan.and_then(|p| p.weekly_target))
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    Ok(())
}
