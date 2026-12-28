//! Logging progress, undoing it, and reading the log.

use std::collections::HashMap;

use axum::http::StatusCode;
use chrono::{DateTime, Days, NaiveDate, TimeDelta, Utc};
use momentum_domain::{
    events::{self, Kind},
    tracking::Method,
};
use rust_decimal::Decimal;
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::{events as log, events::EventRow, journeys, users},
    error::ApiError,
    extract::Operation,
    services::{
        journeys::{self as journey_rules, Journey, amount},
        write::{Begin, Saved, Write},
    },
};

#[derive(Debug, Serialize, ToSchema)]
pub struct ProgressEntry {
    pub id: Uuid,
    pub metric_id: Uuid,
    /// `add`, `set` or `correct`.
    pub kind: String,
    pub amount: String,
    pub occurred_at: DateTime<Utc>,
    pub local_date: NaiveDate,
    pub note: String,
    /// `undo` or `edit` when the entry no longer counts.
    pub voided: Option<String>,
    /// The total right after this entry. Empty when it no longer counts.
    pub value_after: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Logged {
    pub event: ProgressEntry,
    /// The journey with its numbers worked out again.
    pub journey: Journey,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HistoryPage {
    /// Newest first.
    pub items: Vec<ProgressEntry>,
    pub next_cursor: Option<Uuid>,
}

pub struct Entry {
    pub id: Uuid,
    pub metric_id: Uuid,
    pub kind: Kind,
    pub amount: Decimal,
    pub occurred_at: Option<DateTime<Utc>>,
    /// The day the work was done, when logged late.
    pub on: Option<NaiveDate>,
    pub note: String,
    /// The metric revision the user was looking at. Needed for `set` and `correct`.
    pub base_revision: Option<i64>,
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Add => "add",
        Kind::Set => "set",
        Kind::Correct => "correct",
    }
}

/// Every event of a journey with the total after it, newest first.
async fn replay(
    db: &mut PgConnection,
    user_id: Uuid,
    journey_id: Uuid,
) -> Result<Vec<ProgressEntry>, ApiError> {
    let starts: HashMap<Uuid, Decimal> = journeys::metrics(db, user_id, Some(journey_id))
        .await?
        .into_iter()
        .map(|m| (m.id, m.start_value))
        .collect();
    let mut by_metric: HashMap<Uuid, Vec<EventRow>> = HashMap::new();
    for row in log::list(db, user_id, Some(journey_id)).await? {
        // Entries of a removed measure are not shown.
        if starts.contains_key(&row.metric_id) {
            by_metric.entry(row.metric_id).or_default().push(row);
        }
    }

    let mut all = Vec::new();
    for (metric_id, rows) in by_metric {
        let domain = rows
            .iter()
            .map(journey_rules::domain_event)
            .collect::<Result<Vec<_>, _>>()?;
        let history = events::fold(starts[&metric_id], &domain);
        all.extend(rows.into_iter().zip(history.after));
    }
    all.sort_by_key(|(row, _)| std::cmp::Reverse((row.occurred_at, row.sequence)));

    Ok(all
        .into_iter()
        .map(|(row, after)| ProgressEntry {
            id: row.id,
            metric_id: row.metric_id,
            kind: row.kind,
            amount: amount(row.amount),
            occurred_at: row.occurred_at,
            local_date: row.local_date,
            note: row.note,
            voided: row.void_reason,
            value_after: after.map(amount),
        })
        .collect())
}

pub async fn record(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    entry: Entry,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let metric = journeys::metric(&mut write.tx, user_id, entry.metric_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let method = Method::from_name(&metric.method)
        .ok_or_else(|| ApiError::Unexpected("unknown stored method".into()))?;
    method
        .check_event(entry.kind, entry.amount)
        .map_err(journey_rules::entry_error)?;
    // "I am on page 125" replaces the total, so it must be based on the latest one.
    if entry.kind != Kind::Add && entry.base_revision != Some(metric.revision) {
        return Err(ApiError::StaleRevision);
    }

    let now = Utc::now();
    let user = users::get(&mut *write.tx, user_id).await?;
    let zone = journey_rules::timezone(&user.timezone)?;
    let logged_late = match entry.on {
        Some(day) => late_time(day, entry.kind, now, zone)?,
        None => None,
    };
    // A device that was offline says when the work was done.
    if entry
        .occurred_at
        .is_some_and(|at| at < now - TimeDelta::days(OFFLINE_DAYS))
    {
        return Err(ApiError::field("occurred_at", "That was too long ago."));
    }
    let occurred_at = entry.occurred_at.or(logged_late).unwrap_or(now);
    if events::too_far_ahead(occurred_at, now) {
        return Err(ApiError::field(
            "occurred_at",
            "That time is in the future.",
        ));
    }
    let local_date = occurred_at.with_timezone(&zone).date_naive();

    let inserted = sqlx::query(
        "INSERT INTO progress_events (id, user_id, journey_id, metric_id, kind, amount,
             occurred_at, local_date, timezone, note, change_seq)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(entry.id)
    .bind(user_id)
    .bind(metric.journey_id)
    .bind(metric.id)
    .bind(kind_name(entry.kind))
    .bind(entry.amount)
    .bind(occurred_at)
    .bind(local_date)
    .bind(&user.timezone)
    .bind(&entry.note)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(ApiError::field("id", "That entry already exists."));
    }
    bump(&mut write, metric.id).await?;
    journey_rules::settle_completion(&mut write, metric.journey_id).await?;

    let event = replay(&mut write.tx, user_id, metric.journey_id)
        .await?
        .into_iter()
        .find(|event| event.id == entry.id)
        .ok_or_else(|| ApiError::Unexpected("the new entry is missing".into()))?;
    let journey = journey_rules::one(&mut write.tx, user_id, metric.journey_id).await?;
    write
        .finish(StatusCode::CREATED, &Logged { event, journey })
        .await
}

/// An entry made by the server itself, for work it timed.
pub(crate) async fn add(
    write: &mut Write<'_>,
    journey_id: Uuid,
    metric_id: Uuid,
    amount: Decimal,
    at: DateTime<Utc>,
    note: &str,
    replaces: Option<Uuid>,
) -> Result<Uuid, ApiError> {
    let user = users::get(&mut *write.tx, write.user_id).await?;
    let zone = journey_rules::timezone(&user.timezone)?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO progress_events (id, user_id, journey_id, metric_id, kind, amount,
             occurred_at, local_date, timezone, note, replaces_id, change_seq)
         VALUES ($1, $2, $3, $4, 'add', $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(id)
    .bind(write.user_id)
    .bind(journey_id)
    .bind(metric_id)
    .bind(amount)
    .bind(at)
    .bind(at.with_timezone(&zone).date_naive())
    .bind(&user.timezone)
    .bind(note)
    .bind(replaces)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    bump(write, metric_id).await?;
    Ok(id)
}

/// Undo. The entry stays in the history and stops counting.
pub async fn void(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    event_id: Uuid,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let event = log::get(&mut write.tx, user_id, event_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if event.voided_at.is_none() {
        let today = journey_rules::today(&mut write.tx, user_id).await?;
        check_recent(event.local_date, today)?;
        log::void(&mut write.tx, user_id, event_id, "undo", write.seq).await?;
        bump(&mut write, event.metric_id).await?;
        journey_rules::settle_completion(&mut write, event.journey_id).await?;
    }
    let journey = journey_rules::one(&mut write.tx, user_id, event.journey_id).await?;
    write.finish(StatusCode::OK, &journey).await
}

/// How old a change an offline device may still send.
const OFFLINE_DAYS: i64 = 7;

/// Only today and yesterday can be changed; older days are locked.
pub(crate) fn check_recent(date: NaiveDate, today: NaiveDate) -> Result<(), ApiError> {
    if date < today - Days::new(1) {
        return Err(ApiError::field(
            "date",
            "Only today and yesterday can be changed.",
        ));
    }
    Ok(())
}

/// The moment to file work done on an earlier day under: noon there. `None` for
/// today, which is simply now.
fn late_time(
    day: NaiveDate,
    kind: Kind,
    now: DateTime<Utc>,
    zone: chrono_tz::Tz,
) -> Result<Option<DateTime<Utc>>, ApiError> {
    let today = now.with_timezone(&zone).date_naive();
    if day == today {
        return Ok(None);
    }
    if day > today || check_recent(day, today).is_err() {
        return Err(ApiError::field("on", "Choose today or yesterday."));
    }
    // "Total is now 40" about last week would rewrite everything since.
    if kind != Kind::Add {
        return Err(ApiError::field("on", "Only an amount can be added later."));
    }
    day.and_hms_opt(12, 0, 0)
        .and_then(|noon| noon.and_local_timezone(zone).earliest())
        .map(|noon| Some(noon.with_timezone(&Utc)))
        .ok_or_else(|| ApiError::field("on", "That day does not exist here."))
}

pub(crate) async fn bump(write: &mut Write<'_>, metric_id: Uuid) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE metrics SET revision = revision + 1, change_seq = $3, updated_at = now()
         WHERE user_id = $1 AND id = $2",
    )
    .bind(write.user_id)
    .bind(metric_id)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    Ok(())
}

pub async fn history(
    pool: &PgPool,
    user_id: Uuid,
    journey_id: Uuid,
    cursor: Option<Uuid>,
    limit: usize,
) -> Result<HistoryPage, ApiError> {
    let mut db = pool.acquire().await?;
    // Answers 404 for a journey that is not this user's.
    journey_rules::one(&mut db, user_id, journey_id).await?;
    let mut items = replay(&mut db, user_id, journey_id).await?;
    if let Some(cursor) = cursor {
        let after = items
            .iter()
            .position(|event| event.id == cursor)
            .map_or(items.len(), |index| index + 1);
        items.drain(..after);
    }
    let more = items.len() > limit;
    items.truncate(limit);
    let next_cursor = items.last().filter(|_| more).map(|event| event.id);
    Ok(HistoryPage { items, next_cursor })
}
