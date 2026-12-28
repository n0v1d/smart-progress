//! Queries on the `users` table.

use chrono::{DateTime, Utc};
use sqlx::{PgExecutor, Row, postgres::PgRow};
use uuid::Uuid;

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
    /// `admin` or `member`.
    pub role: String,
    /// An IANA name such as `Asia/Kolkata`.
    pub timezone: String,
    /// 1 is Monday, 7 is Sunday.
    pub week_start: i16,
    /// One bit per day, Monday first.
    pub working_days: i16,
    pub active_limit: i16,
    /// Missed days each streak forgives in a month.
    pub freezes_per_month: i16,
    /// `system`, `light` or `dark`.
    pub theme: String,
    /// Whether points, levels and achievements are shown.
    pub gamification: bool,
    /// Empty until the preferences step of onboarding is finished.
    pub onboarded_at: Option<DateTime<Utc>>,
}

/// The preferences a user may change. `None` leaves a value as it is.
#[derive(Debug, Default)]
pub struct Changes {
    pub display_name: Option<String>,
    pub timezone: Option<String>,
    pub week_start: Option<i16>,
    pub working_days: Option<i16>,
    pub active_limit: Option<i16>,
    pub freezes_per_month: Option<i16>,
    pub theme: Option<String>,
    pub onboarding_complete: bool,
    pub gamification: Option<bool>,
}

fn from_row(row: &PgRow) -> Result<User, sqlx::Error> {
    Ok(User {
        id: row.try_get("id")?,
        email: row.try_get("email")?,
        display_name: row.try_get("display_name")?,
        role: row.try_get("role")?,
        timezone: row.try_get("timezone")?,
        week_start: row.try_get("week_start")?,
        working_days: row.try_get("working_days")?,
        active_limit: row.try_get("active_limit")?,
        freezes_per_month: row.try_get("freezes_per_month")?,
        theme: row.try_get("theme")?,
        gamification: row.try_get("gamification")?,
        onboarded_at: row.try_get("onboarded_at")?,
    })
}

pub async fn any(db: impl PgExecutor<'_>) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users)")
        .fetch_one(db)
        .await
}

pub async fn get(db: impl PgExecutor<'_>, id: Uuid) -> Result<User, sqlx::Error> {
    let row = sqlx::query("SELECT * FROM users WHERE id = $1")
        .bind(id)
        .fetch_one(db)
        .await?;
    from_row(&row)
}

/// The id and password hash for an email, ignoring letter case.
pub async fn credentials(
    db: impl PgExecutor<'_>,
    email: &str,
) -> Result<Option<(Uuid, String)>, sqlx::Error> {
    sqlx::query_as("SELECT id, password_hash FROM users WHERE lower(email) = lower($1)")
        .bind(email)
        .fetch_optional(db)
        .await
}

pub async fn password_hash(db: impl PgExecutor<'_>, id: Uuid) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
        .bind(id)
        .fetch_one(db)
        .await
}

pub async fn set_password_hash(
    db: impl PgExecutor<'_>,
    id: Uuid,
    hash: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE users SET password_hash = $2, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(hash)
        .execute(db)
        .await?;
    Ok(())
}

/// Returns `None` when the email is already used.
pub async fn insert(
    db: impl PgExecutor<'_>,
    email: &str,
    password_hash: &str,
    display_name: &str,
    role: &str,
    timezone: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO users (email, password_hash, display_name, role, timezone)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT ((lower(email))) DO NOTHING
         RETURNING id",
    )
    .bind(email)
    .bind(password_hash)
    .bind(display_name)
    .bind(role)
    .bind(timezone)
    .fetch_optional(db)
    .await
}

pub async fn update(
    db: impl PgExecutor<'_>,
    id: Uuid,
    changes: &Changes,
) -> Result<User, sqlx::Error> {
    let row = sqlx::query(
        "UPDATE users SET
             display_name = COALESCE($2, display_name),
             timezone     = COALESCE($3, timezone),
             week_start   = COALESCE($4, week_start),
             working_days = COALESCE($5, working_days),
             active_limit = COALESCE($6, active_limit),
             theme        = COALESCE($7, theme),
             onboarded_at = CASE WHEN $8 THEN COALESCE(onboarded_at, now()) ELSE onboarded_at END,
             freezes_per_month = COALESCE($9, freezes_per_month),
             gamification = COALESCE($10, gamification),
             updated_at   = now()
         WHERE id = $1
         RETURNING *",
    )
    .bind(id)
    .bind(&changes.display_name)
    .bind(&changes.timezone)
    .bind(changes.week_start)
    .bind(changes.working_days)
    .bind(changes.active_limit)
    .bind(&changes.theme)
    .bind(changes.onboarding_complete)
    .bind(changes.freezes_per_month)
    .bind(changes.gamification)
    .fetch_one(db)
    .await?;
    from_row(&row)
}
