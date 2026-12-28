//! Reminders and the inbox. They are raised when someone asks, and each is kept
//! once, so two devices cannot show the same one.

use axum::http::StatusCode;
use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, Utc};
use momentum_domain::{
    days::DayStatus,
    reminders::{self, Facts, Settings},
    reports::Period,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    error::ApiError,
    extract::Operation,
    services::{
        journeys::{self, timezone},
        judge::judge,
        reports,
        write::{Begin, Saved, Write},
    },
};

/// Times are `HH:MM` in the user's timezone. An empty time turns that one off.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ReminderSettings {
    pub enabled: bool,
    pub morning: Option<String>,
    pub evening: Option<String>,
    pub streak: Option<String>,
    /// 0 is off.
    pub inactivity_days: i16,
    pub deadlines: bool,
    pub encouragement: bool,
    pub weekly_review: bool,
    pub monthly_review: bool,
    pub quiet_from: Option<String>,
    pub quiet_to: Option<String>,
    /// The most raised in one day.
    pub daily_limit: i16,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct JourneyReminder {
    pub journey_id: Uuid,
    pub at: String,
    /// One bit per day, Monday first.
    pub weekdays: i16,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Reminders {
    pub settings: ReminderSettings,
    pub journeys: Vec<JourneyReminder>,
}

#[derive(Debug, Serialize, ToSchema, FromRow)]
pub struct Notification {
    pub id: Uuid,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
    pub read_at: Option<DateTime<Utc>>,
    pub snoozed_until: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Inbox {
    /// Newest first, at most 50.
    pub items: Vec<Notification>,
    /// Not read, and not put off until later.
    pub unread: i64,
}

/// What this device should show now.
#[derive(Debug, Serialize, ToSchema)]
pub struct Delivery {
    pub items: Vec<Notification>,
}

#[derive(FromRow)]
struct SettingsRow {
    enabled: bool,
    morning: Option<NaiveTime>,
    evening: Option<NaiveTime>,
    streak: Option<NaiveTime>,
    inactivity_days: i16,
    deadlines: bool,
    encouragement: bool,
    weekly_review: bool,
    monthly_review: bool,
    quiet_from: Option<NaiveTime>,
    quiet_to: Option<NaiveTime>,
    daily_limit: i16,
}

fn time(hour: u32) -> Option<NaiveTime> {
    NaiveTime::from_hms_opt(hour, 0, 0)
}

impl Default for SettingsRow {
    fn default() -> Self {
        Self {
            enabled: true,
            morning: time(8),
            evening: time(21),
            streak: time(20),
            inactivity_days: 5,
            deadlines: true,
            encouragement: true,
            weekly_review: true,
            monthly_review: true,
            quiet_from: time(22),
            quiet_to: time(7),
            daily_limit: 5,
        }
    }
}

impl SettingsRow {
    fn rules(&self) -> Settings {
        Settings {
            enabled: self.enabled,
            morning: self.morning,
            evening: self.evening,
            streak: self.streak,
            inactivity_days: u32::try_from(self.inactivity_days).unwrap_or(0),
            deadlines: self.deadlines,
            encouragement: self.encouragement,
            weekly_review: self.weekly_review,
            monthly_review: self.monthly_review,
            quiet_from: self.quiet_from,
            quiet_to: self.quiet_to,
            daily_limit: u32::try_from(self.daily_limit).unwrap_or(5),
        }
    }

    fn view(self) -> ReminderSettings {
        let text = |t: Option<NaiveTime>| t.map(|t| t.format("%H:%M").to_string());
        ReminderSettings {
            enabled: self.enabled,
            morning: text(self.morning),
            evening: text(self.evening),
            streak: text(self.streak),
            inactivity_days: self.inactivity_days,
            deadlines: self.deadlines,
            encouragement: self.encouragement,
            weekly_review: self.weekly_review,
            monthly_review: self.monthly_review,
            quiet_from: text(self.quiet_from),
            quiet_to: text(self.quiet_to),
            daily_limit: self.daily_limit,
        }
    }
}

pub fn parse_time(field: &'static str, value: &str) -> Result<NaiveTime, ApiError> {
    NaiveTime::parse_from_str(value, "%H:%M")
        .map_err(|_| ApiError::field(field, "Use a time such as 08:30."))
}

async fn settings_row(db: &mut PgConnection, user_id: Uuid) -> Result<SettingsRow, ApiError> {
    Ok(
        sqlx::query_as("SELECT * FROM reminder_settings WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(db)
            .await?
            .unwrap_or_default(),
    )
}

pub async fn show(pool: &PgPool, user_id: Uuid) -> Result<Reminders, ApiError> {
    let mut db = pool.acquire().await?;
    let settings = settings_row(&mut db, user_id).await?.view();
    let rows: Vec<(Uuid, NaiveTime, i16)> = sqlx::query_as(
        "SELECT journey_id, at, weekdays FROM journey_reminders WHERE user_id = $1 ORDER BY at",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    Ok(Reminders {
        settings,
        journeys: rows
            .into_iter()
            .map(|(journey_id, at, weekdays)| JourneyReminder {
                journey_id,
                at: at.format("%H:%M").to_string(),
                weekdays,
            })
            .collect(),
    })
}

/// Replaces the settings. Sending the same ones again changes nothing.
pub async fn save(
    pool: &PgPool,
    user_id: Uuid,
    input: ReminderSettings,
) -> Result<ReminderSettings, ApiError> {
    if !(0..=60).contains(&input.inactivity_days) {
        return Err(ApiError::field("inactivity_days", "Choose 0 to 60 days."));
    }
    if !(1..=20).contains(&input.daily_limit) {
        return Err(ApiError::field("daily_limit", "Choose 1 to 20 a day."));
    }
    let optional = |field, value: &Option<String>| {
        value
            .as_deref()
            .filter(|v| !v.is_empty())
            .map(|v| parse_time(field, v))
            .transpose()
    };
    sqlx::query(
        "INSERT INTO reminder_settings (user_id, enabled, morning, evening, streak,
             inactivity_days, deadlines, encouragement, weekly_review, monthly_review,
             quiet_from, quiet_to, daily_limit)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
         ON CONFLICT (user_id) DO UPDATE SET enabled = $2, morning = $3, evening = $4,
             streak = $5, inactivity_days = $6, deadlines = $7, encouragement = $8,
             weekly_review = $9, monthly_review = $10, quiet_from = $11, quiet_to = $12,
             daily_limit = $13",
    )
    .bind(user_id)
    .bind(input.enabled)
    .bind(optional("morning", &input.morning)?)
    .bind(optional("evening", &input.evening)?)
    .bind(optional("streak", &input.streak)?)
    .bind(input.inactivity_days)
    .bind(input.deadlines)
    .bind(input.encouragement)
    .bind(input.weekly_review)
    .bind(input.monthly_review)
    .bind(optional("quiet_from", &input.quiet_from)?)
    .bind(optional("quiet_to", &input.quiet_to)?)
    .bind(input.daily_limit)
    .execute(pool)
    .await?;
    let mut db = pool.acquire().await?;
    Ok(settings_row(&mut db, user_id).await?.view())
}

pub async fn set_journey(
    pool: &PgPool,
    user_id: Uuid,
    journey_id: Uuid,
    at: NaiveTime,
    weekdays: i16,
) -> Result<JourneyReminder, ApiError> {
    let done = sqlx::query(
        "INSERT INTO journey_reminders (user_id, journey_id, at, weekdays)
         SELECT $1, id, $3, $4 FROM journeys
         WHERE user_id = $1 AND id = $2 AND deleted_at IS NULL
         ON CONFLICT (user_id, journey_id)
             DO UPDATE SET at = $3, weekdays = $4, updated_at = now()",
    )
    .bind(user_id)
    .bind(journey_id)
    .bind(at)
    .bind(weekdays)
    .execute(pool)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(JourneyReminder {
        journey_id,
        at: at.format("%H:%M").to_string(),
        weekdays,
    })
}

pub async fn remove_journey(
    pool: &PgPool,
    user_id: Uuid,
    journey_id: Uuid,
) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM journey_reminders WHERE user_id = $1 AND journey_id = $2")
        .bind(user_id)
        .bind(journey_id)
        .execute(pool)
        .await?;
    Ok(())
}

async fn facts(
    db: &mut PgConnection,
    user_id: Uuid,
) -> Result<(Facts, chrono::NaiveDateTime), ApiError> {
    let judgement = judge(&mut *db, user_id, None).await?;
    let views = journeys::views(&mut *db, user_id, None, &judgement).await?;
    let zone = timezone(&judgement.user.timezone)?;
    let now = Utc::now().with_timezone(&zone).naive_local();
    let today = judgement.today;
    let own: Vec<(Uuid, NaiveTime, i16)> =
        sqlx::query_as("SELECT journey_id, at, weekdays FROM journey_reminders WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&mut *db)
            .await?;
    let weekday = 1i16 << today.weekday().num_days_from_monday();

    let mut facts = Facts {
        streak: judgement.overall.clone().global.current,
        day_off: judgement.everyone.contains_key(&today),
        week_start: u32::try_from(judgement.user.week_start).unwrap_or(1),
        ..Facts::default()
    };
    for (view, judged) in views.iter().zip(&judgement.journeys) {
        let day = judged.timeline(&judgement.everyone).day(today, today);
        facts.worked_today |= !day.credit.is_zero();
        if day.planned() {
            facts.planned += 1;
            facts.met += u32::from(matches!(day.status, DayStatus::MetMin | DayStatus::MetFull));
        }
        if view.status != "active" {
            continue;
        }
        let last = judged.days.iter().rev().find(|d| !d.credit.is_zero());
        let counted = matches!(view.metric.method.as_str(), "count" | "pages" | "custom");
        facts.journeys.push(reminders::Journey {
            id: view.id.to_string(),
            name: view.name.clone(),
            at: own
                .iter()
                .find(|(id, _, days)| *id == view.id && days & weekday != 0)
                .map(|&(_, at, _)| at),
            open_today: day.status == DayStatus::Pending,
            idle_days: last.map(|d| (today - d.date).num_days()),
            next_step: view
                .next_task
                .as_ref()
                .map(|t| t.title.clone())
                .or_else(|| Some(view.next_action.clone()).filter(|a| !a.is_empty())),
            days_to_deadline: view.deadline.map(|d| (d - today).num_days()),
            percent: view.metric.percent.map(i64::from),
            left: view
                .metric
                .remaining
                .as_ref()
                .filter(|_| counted)
                .map(|left| format!("{left} {}", view.metric.unit_label)),
        });
    }

    let week_start = facts.week_start;
    let first_of = |period: Period, date: NaiveDate| period.around(date, week_start).0;
    // The reviews are only worked out on the days they can be raised.
    for (period, slot) in [(Period::Week, 0), (Period::Month, 1)] {
        if first_of(period, today) != today {
            continue;
        }
        let (from, to) = period.before(today, week_start);
        let line = reports::summary(&mut *db, user_id, &judgement, from, to).await?;
        if slot == 0 {
            facts.last_week = line;
        } else {
            facts.last_month = line;
        }
    }
    Ok((facts, now))
}

/// Records whatever has become due. Returns the user's local time and settings.
async fn raise(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<(chrono::NaiveDateTime, Settings), ApiError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let settings = settings_row(&mut tx, user_id).await?.rules();
    let (facts, now) = facts(&mut tx, user_id).await?;
    let mut raised: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE user_id = $1 AND local_date = $2",
    )
    .bind(user_id)
    .bind(now.date())
    .fetch_one(&mut *tx)
    .await?;
    for reminder in reminders::due_now(&settings, &facts, now) {
        if raised >= i64::from(settings.daily_limit) {
            break;
        }
        let done = sqlx::query(
            "INSERT INTO notifications (user_id, kind, title, body, dedupe_key, local_date)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (user_id, dedupe_key) DO NOTHING",
        )
        .bind(user_id)
        .bind(reminder.kind)
        .bind(reminder.title)
        .bind(reminder.body)
        .bind(reminder.key)
        .bind(now.date())
        .execute(&mut *tx)
        .await?;
        raised += i64::from(done.rows_affected() > 0);
    }
    tx.commit().await?;
    Ok((now, settings))
}

const COLUMNS: &str = "id, kind, title, body, created_at, read_at, snoozed_until";

pub async fn inbox(pool: &PgPool, user_id: Uuid) -> Result<Inbox, ApiError> {
    raise(pool, user_id).await?;
    let items = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM notifications WHERE user_id = $1
         ORDER BY created_at DESC, id DESC LIMIT 50"
    )))
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    let unread = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications
         WHERE user_id = $1 AND read_at IS NULL
           AND (snoozed_until IS NULL OR snoozed_until <= now())",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    Ok(Inbox { items, unread })
}

/// Claims what this device should show. Another device asking gets none of
/// these. Asking again before saying they were shown returns them again.
pub async fn deliver(pool: &PgPool, user_id: Uuid, device_id: Uuid) -> Result<Delivery, ApiError> {
    let (now, settings) = raise(pool, user_id).await?;
    if !settings.enabled || settings.quiet(now.time()) {
        return Ok(Delivery { items: Vec::new() });
    }
    let items = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE notifications SET delivered_device_id = $2, claimed_at = now()
         WHERE user_id = $1 AND shown_at IS NULL AND read_at IS NULL
           AND (local_date = $3 OR snoozed_until IS NOT NULL)
           AND (snoozed_until IS NULL OR snoozed_until <= now())
           AND (delivered_device_id IS NULL OR delivered_device_id = $2
                OR claimed_at < now() - interval '10 minutes')
         RETURNING {COLUMNS}"
    )))
    .bind(user_id)
    .bind(device_id)
    .bind(now.date())
    .fetch_all(pool)
    .await?;
    Ok(Delivery { items })
}

pub async fn shown(
    pool: &PgPool,
    user_id: Uuid,
    device_id: Uuid,
    ids: &[Uuid],
) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE notifications SET shown_at = COALESCE(shown_at, now())
         WHERE user_id = $1 AND delivered_device_id = $2 AND id = ANY($3)",
    )
    .bind(user_id)
    .bind(device_id)
    .bind(ids)
    .execute(pool)
    .await?;
    Ok(())
}

/// Marks one, or with `None` all, as read.
pub async fn read(pool: &PgPool, user_id: Uuid, id: Option<Uuid>) -> Result<(), ApiError> {
    let done = sqlx::query(
        "UPDATE notifications SET read_at = COALESCE(read_at, now())
         WHERE user_id = $1 AND ($2::uuid IS NULL OR id = $2)",
    )
    .bind(user_id)
    .bind(id)
    .execute(pool)
    .await?;
    if id.is_some() && done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(())
}

/// Puts one off. It is shown again when the time comes.
pub async fn snooze(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    id: Uuid,
    minutes: i32,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let done = sqlx::query(
        "UPDATE notifications SET snoozed_until = now() + make_interval(mins => $3),
             read_at = NULL, shown_at = NULL, delivered_device_id = NULL, claimed_at = NULL
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(id)
    .bind(minutes)
    .execute(&mut *write.tx)
    .await?;
    if done.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    write.finish(StatusCode::NO_CONTENT, &json!(null)).await
}
