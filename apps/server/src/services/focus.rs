//! The focus timer. The server holds the only copy of a running session, so it
//! survives the app closing, and there can never be two.

use chrono::{DateTime, NaiveDate, Utc};
use momentum_domain::focus::{self, Clock};
use serde::Serialize;
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::{events as log, journeys, projects, users},
    error::ApiError,
    extract::Operation,
    services::{
        journeys as journey_rules, progress,
        write::{Begin, Saved, Write, when},
    },
};

#[derive(Debug, Serialize, ToSchema)]
pub struct FocusSession {
    pub id: Uuid,
    pub journey_id: Option<Uuid>,
    pub journey_name: Option<String>,
    pub task_id: Option<Uuid>,
    pub task_title: Option<String>,
    /// `pomodoro`, `countdown` or `stopwatch`.
    pub mode: String,
    /// Seconds a pomodoro or countdown runs for.
    pub planned_s: Option<i32>,
    /// `running`, `paused` or `finished`.
    pub state: String,
    /// Seconds of focus when this answer was made.
    pub elapsed_s: i64,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub local_date: Option<NaiveDate>,
    pub note: String,
    pub revision: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CurrentFocus {
    pub session: Option<FocusSession>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FocusList {
    /// Finished sessions, newest first, at most 50.
    pub items: Vec<FocusSession>,
    /// All finished sessions, not only those listed.
    pub total_s: i64,
    pub today_s: i64,
    /// Pomodoros run to the end today, for choosing the next break.
    pub pomodoros_today: i64,
}

#[derive(FromRow)]
struct Row {
    id: Uuid,
    journey_id: Option<Uuid>,
    journey_name: Option<String>,
    task_id: Option<Uuid>,
    task_title: Option<String>,
    mode: String,
    planned_s: Option<i32>,
    started_at: DateTime<Utc>,
    paused_at: Option<DateTime<Utc>>,
    paused_s: i32,
    ended_at: Option<DateTime<Utc>>,
    duration_s: Option<i32>,
    local_date: Option<NaiveDate>,
    note: String,
    event_id: Option<Uuid>,
    revision: i64,
}

impl Row {
    fn clock(&self) -> Clock {
        Clock {
            started_at: self.started_at,
            paused_s: self.paused_s.into(),
            paused_at: self.paused_at,
            planned_s: self.planned_s.map(Into::into),
        }
    }

    fn view(self, now: DateTime<Utc>) -> FocusSession {
        let state = match (self.ended_at, self.paused_at) {
            (Some(_), _) => "finished",
            (None, Some(_)) => "paused",
            (None, None) => "running",
        };
        FocusSession {
            elapsed_s: self
                .duration_s
                .map_or_else(|| self.clock().elapsed(now), Into::into),
            id: self.id,
            journey_id: self.journey_id,
            journey_name: self.journey_name,
            task_id: self.task_id,
            task_title: self.task_title,
            mode: self.mode,
            planned_s: self.planned_s,
            state: state.into(),
            started_at: self.started_at,
            ended_at: self.ended_at,
            local_date: self.local_date,
            note: self.note,
            revision: self.revision,
        }
    }
}

const SELECT: &str = "SELECT s.id, s.journey_id, j.name AS journey_name, s.task_id,
        t.title AS task_title, s.mode, s.planned_s, s.started_at, s.paused_at, s.paused_s,
        s.ended_at, s.duration_s, s.local_date, s.note, s.event_id, s.revision
    FROM focus_sessions s
    LEFT JOIN journeys j ON j.user_id = s.user_id AND j.id = s.journey_id
    LEFT JOIN tasks t ON t.user_id = s.user_id AND t.id = s.task_id
    WHERE s.user_id = $1 AND s.deleted_at IS NULL";

async fn find(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<Row, ApiError> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} AND s.id = $2")))
        .bind(user_id)
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or(ApiError::NotFound)
}

pub async fn current(pool: &PgPool, user_id: Uuid) -> Result<CurrentFocus, ApiError> {
    let row: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} AND s.ended_at IS NULL"
    )))
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(CurrentFocus {
        session: row.map(|row| row.view(Utc::now())),
    })
}

pub async fn list(
    pool: &PgPool,
    user_id: Uuid,
    journey_id: Option<Uuid>,
) -> Result<FocusList, ApiError> {
    let user = users::get(pool, user_id).await?;
    let zone = journey_rules::timezone(&user.timezone)?;
    let now = Utc::now();
    let today = now.with_timezone(&zone).date_naive();
    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} AND s.ended_at IS NOT NULL AND ($2::uuid IS NULL OR s.journey_id = $2)
         ORDER BY s.ended_at DESC, s.id DESC LIMIT 50"
    )))
    .bind(user_id)
    .bind(journey_id)
    .fetch_all(pool)
    .await?;
    let (total_s, today_s, pomodoros_today): (i64, i64, i64) = sqlx::query_as(
        "SELECT COALESCE(SUM(duration_s), 0)::bigint,
                COALESCE(SUM(duration_s) FILTER (WHERE local_date = $3), 0)::bigint,
                COUNT(*) FILTER (WHERE local_date = $3 AND mode = 'pomodoro'
                                 AND duration_s >= planned_s)
         FROM focus_sessions
         WHERE user_id = $1 AND deleted_at IS NULL AND ended_at IS NOT NULL
           AND ($2::uuid IS NULL OR journey_id = $2)",
    )
    .bind(user_id)
    .bind(journey_id)
    .bind(today)
    .fetch_one(pool)
    .await?;
    Ok(FocusList {
        items: rows.into_iter().map(|row| row.view(now)).collect(),
        total_s,
        today_s,
        pomodoros_today,
    })
}

pub struct Start {
    pub journey_id: Option<Uuid>,
    pub task_id: Option<Uuid>,
    pub mode: String,
    pub planned_s: Option<i32>,
}

/// The journey a new session belongs to, checked to be the user's.
async fn owner(write: &mut Write<'_>, input: &Start) -> Result<Option<Uuid>, ApiError> {
    let user_id = write.user_id;
    let journey_id = match input.task_id {
        // A task says which journey it belongs to.
        Some(task) => {
            let owner = projects::journey_of_task(&mut write.tx, user_id, task)
                .await?
                .ok_or(ApiError::NotFound)?;
            if input.journey_id.is_some_and(|given| given != owner) {
                return Err(ApiError::field(
                    "task_id",
                    "That task is in another journey.",
                ));
            }
            Some(owner)
        }
        None => input.journey_id,
    };
    if let Some(journey) = journey_id
        && journeys::list(&mut write.tx, user_id, Some(journey))
            .await?
            .is_empty()
    {
        return Err(ApiError::NotFound);
    }
    Ok(journey_id)
}

pub async fn start(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    input: Start,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let journey_id = owner(&mut write, &input).await?;
    let running: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM focus_sessions
             WHERE user_id = $1 AND ended_at IS NULL AND deleted_at IS NULL)",
    )
    .bind(user_id)
    .fetch_one(&mut *write.tx)
    .await?;
    if running {
        return Err(ApiError::FocusRunning);
    }
    let id = Uuid::now_v7();
    let now = Utc::now();
    sqlx::query(
        "INSERT INTO focus_sessions (id, user_id, journey_id, task_id, mode, planned_s,
             started_at, change_seq)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(user_id)
    .bind(journey_id)
    .bind(input.task_id)
    .bind(&input.mode)
    .bind(input.planned_s)
    .bind(now)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    let session = find(&mut write.tx, user_id, id).await?.view(now);
    write
        .finish(axum::http::StatusCode::CREATED, &session)
        .await
}

/// Pause, resume or stop. Asking for the state a session is already in changes
/// nothing, so a repeated or late request is harmless.
pub enum Change {
    Pause,
    Resume,
    Stop { note: Option<String> },
}

pub async fn change(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    id: Uuid,
    change: Change,
    at: Option<DateTime<Utc>>,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let row = find(&mut write.tx, user_id, id).await?;
    let now = when("at", at)?.max(row.started_at);
    let running = row.ended_at.is_none();
    match change {
        Change::Pause if running && row.paused_at.is_none() => {
            sqlx::query(
                "UPDATE focus_sessions SET paused_at = $3, revision = revision + 1,
                     change_seq = $4, updated_at = now()
                 WHERE user_id = $1 AND id = $2",
            )
            .bind(user_id)
            .bind(id)
            .bind(now)
            .bind(write.seq)
            .execute(&mut *write.tx)
            .await?;
        }
        Change::Resume if running && row.paused_at.is_some() => {
            let paused = i32::try_from(row.clock().paused_until(now)).unwrap_or(i32::MAX);
            sqlx::query(
                "UPDATE focus_sessions SET paused_at = NULL, paused_s = $3,
                     revision = revision + 1, change_seq = $4, updated_at = now()
                 WHERE user_id = $1 AND id = $2",
            )
            .bind(user_id)
            .bind(id)
            .bind(paused)
            .bind(write.seq)
            .execute(&mut *write.tx)
            .await?;
        }
        Change::Stop { note } if running => {
            let clock = row.clock();
            let ended_at = clock.ended_at(now);
            let seconds = clock.elapsed(now);
            let user = users::get(&mut *write.tx, user_id).await?;
            let zone = journey_rules::timezone(&user.timezone)?;
            let local_date = ended_at.with_timezone(&zone).date_naive();
            let note = note.unwrap_or_else(|| row.note.clone());
            let event = credit(
                &mut write,
                row.journey_id,
                focus::minutes(seconds),
                ended_at,
                &note,
                None,
            )
            .await?;
            sqlx::query(
                "UPDATE focus_sessions SET ended_at = $3, duration_s = $4, local_date = $5,
                     note = $6, event_id = $7, paused_at = NULL, revision = revision + 1,
                     change_seq = $8, updated_at = now()
                 WHERE user_id = $1 AND id = $2",
            )
            .bind(user_id)
            .bind(id)
            .bind(ended_at)
            .bind(i32::try_from(seconds).unwrap_or(0))
            .bind(local_date)
            .bind(note)
            .bind(event)
            .bind(write.seq)
            .execute(&mut *write.tx)
            .await?;
            settle(&mut write, row.journey_id).await?;
        }
        _ => {}
    }
    let session = find(&mut write.tx, user_id, id).await?.view(now);
    write.finish(axum::http::StatusCode::OK, &session).await
}

/// A session that ran from start to end on a device without a connection.
pub struct Recorded {
    pub id: Uuid,
    pub start: Start,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub paused_s: i32,
    pub note: String,
}

/// Kept even if another timer ran at the same time: both happened as far as
/// their devices know, and the user can correct either.
pub async fn record(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    input: Recorded,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let journey_id = owner(&mut write, &input.start).await?;
    let started_at = when("started_at", Some(input.started_at))?;
    let ended_at = when("ended_at", Some(input.ended_at))?;
    if ended_at < started_at || input.paused_s < 0 {
        return Err(ApiError::field(
            "ended_at",
            "It cannot end before it starts.",
        ));
    }
    let clock = Clock {
        started_at,
        paused_s: input.paused_s.into(),
        paused_at: None,
        planned_s: input.start.planned_s.map(Into::into),
    };
    let seconds = clock.elapsed(ended_at);
    let user = users::get(&mut *write.tx, user_id).await?;
    let zone = journey_rules::timezone(&user.timezone)?;
    let event = credit(
        &mut write,
        journey_id,
        focus::minutes(seconds),
        ended_at,
        &input.note,
        None,
    )
    .await?;
    let inserted = sqlx::query(
        "INSERT INTO focus_sessions (id, user_id, journey_id, task_id, mode, planned_s,
             started_at, paused_s, ended_at, duration_s, local_date, note, event_id, change_seq)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(input.id)
    .bind(user_id)
    .bind(journey_id)
    .bind(input.start.task_id)
    .bind(&input.start.mode)
    .bind(input.start.planned_s)
    .bind(started_at)
    .bind(input.paused_s)
    .bind(ended_at)
    .bind(i32::try_from(seconds).unwrap_or(0))
    .bind(ended_at.with_timezone(&zone).date_naive())
    .bind(&input.note)
    .bind(event)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(ApiError::field("id", "That session already exists."));
    }
    settle(&mut write, journey_id).await?;
    let session = find(&mut write.tx, user_id, input.id)
        .await?
        .view(Utc::now());
    write
        .finish(axum::http::StatusCode::CREATED, &session)
        .await
}

/// Adds the minutes to the journey's time measure, if it has one.
/// Time added or taken back may complete a journey, or reopen it.
async fn settle(write: &mut Write<'_>, journey_id: Option<Uuid>) -> Result<(), ApiError> {
    match journey_id {
        Some(id) => journey_rules::settle_completion(write, id).await,
        None => Ok(()),
    }
}

/// A session of an older day is locked, like any entry.
async fn check_unlocked(write: &mut Write<'_>, ended_at: DateTime<Utc>) -> Result<(), ApiError> {
    let user = users::get(&mut *write.tx, write.user_id).await?;
    let zone = journey_rules::timezone(&user.timezone)?;
    let today = journey_rules::today(&mut write.tx, write.user_id).await?;
    progress::check_recent(ended_at.with_timezone(&zone).date_naive(), today)
}

async fn credit(
    write: &mut Write<'_>,
    journey_id: Option<Uuid>,
    minutes: i64,
    at: DateTime<Utc>,
    note: &str,
    replaces: Option<Uuid>,
) -> Result<Option<Uuid>, ApiError> {
    let Some(journey_id) = journey_id.filter(|_| minutes > 0) else {
        return Ok(None);
    };
    let metrics = journeys::metrics(&mut write.tx, write.user_id, Some(journey_id)).await?;
    let timed = metrics
        .iter()
        .filter(|m| m.method == "time")
        .max_by_key(|m| m.is_primary);
    let Some(metric) = timed else {
        return Ok(None);
    };
    let note: String = if note.trim().is_empty() {
        "Focus session".into()
    } else {
        note.chars().take(500).collect()
    };
    progress::add(
        write,
        journey_id,
        metric.id,
        minutes.into(),
        at,
        &note,
        replaces,
    )
    .await
    .map(Some)
}

/// Takes back the entry a session added, unless the user already changed it.
/// Says whether there was one to take back.
async fn uncredit(write: &mut Write<'_>, event_id: Uuid) -> Result<bool, ApiError> {
    let Some(event) = log::get(&mut write.tx, write.user_id, event_id).await? else {
        return Ok(false);
    };
    if event.voided_at.is_some() {
        return Ok(false);
    }
    log::void(&mut write.tx, write.user_id, event_id, "edit", write.seq).await?;
    progress::bump(write, event.metric_id).await?;
    Ok(true)
}

/// Manual correction of a finished session.
pub async fn correct(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    id: Uuid,
    base_revision: i64,
    minutes: i64,
    note: String,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let row = find(&mut write.tx, user_id, id).await?;
    let ended_at = row
        .ended_at
        .ok_or_else(|| ApiError::field("minutes", "Stop the timer first."))?;
    check_unlocked(&mut write, ended_at).await?;
    if row.revision != base_revision {
        return Err(ApiError::StaleRevision);
    }
    let seconds = minutes * 60;
    // A session that added nothing can still gain an entry; one whose entry the
    // user removed by hand stays removed.
    let replace = match row.event_id {
        Some(old) => uncredit(&mut write, old).await?.then_some(old),
        None => None,
    };
    let event = if row.event_id.is_none() || replace.is_some() {
        credit(
            &mut write,
            row.journey_id,
            minutes,
            ended_at,
            &note,
            replace,
        )
        .await?
    } else {
        row.event_id
    };
    sqlx::query(
        "UPDATE focus_sessions SET duration_s = $3, note = $4, event_id = $5,
             revision = revision + 1, change_seq = $6, updated_at = now()
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(id)
    .bind(i32::try_from(seconds).unwrap_or(0))
    .bind(note)
    .bind(event)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    settle(&mut write, row.journey_id).await?;
    let session = find(&mut write.tx, user_id, id).await?.view(Utc::now());
    write.finish(axum::http::StatusCode::OK, &session).await
}

/// Deletes a session, running or finished, and what it added.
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
    let row = find(&mut write.tx, user_id, id).await?;
    if let Some(ended_at) = row.ended_at {
        check_unlocked(&mut write, ended_at).await?;
    }
    if let Some(event) = row.event_id {
        uncredit(&mut write, event).await?;
    }
    sqlx::query(
        "UPDATE focus_sessions SET deleted_at = now(), change_seq = $3
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(id)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    settle(&mut write, row.journey_id).await?;
    write.finish(axum::http::StatusCode::NO_CONTENT, &()).await
}
