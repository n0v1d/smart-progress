//! The Idea Vault. An idea is a journey that has not started (status `idea`)
//! with a few extra notes, so starting one keeps everything written about it.

use axum::http::StatusCode;
use momentum_domain::{status::Status, tracking::Method};
use rust_decimal::Decimal;
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::journeys as store,
    error::ApiError,
    extract::Operation,
    services::{
        journeys::{self, Details, JourneyLink, amount, status_name},
        write::{Begin, Saved, Write},
    },
};

#[derive(Debug, Serialize, ToSchema)]
pub struct Idea {
    /// The journey this is. Deleting that deletes the idea.
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub category: Option<String>,
    pub priority: String,
    pub icon: String,
    pub accent: String,
    pub links: Vec<JourneyLink>,
    /// `easy`, `medium` or `hard`.
    pub difficulty: Option<String>,
    pub estimated_cost: Option<String>,
    /// A three-letter code such as `INR`.
    pub currency: Option<String>,
    pub skills: Vec<String>,
    pub notes: String,
    pub revision: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct IdeaList {
    pub items: Vec<Idea>,
    /// Journeys running now, and how many the user allows.
    pub active: i64,
    pub active_limit: i16,
}

pub struct IdeaInput {
    pub name: String,
    pub description: String,
    pub category: Option<String>,
    pub priority: String,
    pub icon: String,
    pub accent: String,
    pub links: Vec<JourneyLink>,
    pub difficulty: Option<String>,
    pub estimated_cost: Option<Decimal>,
    pub currency: Option<String>,
    pub skills: Vec<String>,
    pub notes: String,
}

#[derive(sqlx::FromRow)]
struct DetailRow {
    journey_id: Uuid,
    difficulty: Option<String>,
    estimated_cost: Option<Decimal>,
    currency: Option<String>,
    skills: Vec<String>,
    notes: String,
}

/// Every idea, or one.
async fn load(
    db: &mut PgConnection,
    user_id: Uuid,
    only: Option<Uuid>,
) -> Result<Vec<Idea>, ApiError> {
    let rows = store::list(db, user_id, only).await?;
    let links = store::links(db, user_id, only).await?;
    let details: Vec<DetailRow> = sqlx::query_as(
        "SELECT journey_id, difficulty, estimated_cost, currency, skills, notes
         FROM idea_details WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter(|row| row.status == "idea")
        .map(|row| {
            let detail = details.iter().find(|d| d.journey_id == row.id);
            Idea {
                links: links
                    .iter()
                    .filter(|l| l.journey_id == row.id)
                    .map(|l| JourneyLink {
                        title: l.title.clone(),
                        url: l.url.clone(),
                    })
                    .collect(),
                difficulty: detail.and_then(|d| d.difficulty.clone()),
                estimated_cost: detail.and_then(|d| d.estimated_cost).map(amount),
                currency: detail.and_then(|d| d.currency.clone()),
                skills: detail.map(|d| d.skills.clone()).unwrap_or_default(),
                notes: detail.map(|d| d.notes.clone()).unwrap_or_default(),
                id: row.id,
                name: row.name,
                description: row.description,
                category: row.category,
                priority: row.priority,
                icon: row.icon,
                accent: row.accent,
                revision: row.revision,
            }
        })
        .collect())
}

async fn one(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<Idea, ApiError> {
    load(db, user_id, Some(id))
        .await?
        .pop()
        .ok_or(ApiError::NotFound)
}

pub async fn list(pool: &PgPool, user_id: Uuid) -> Result<IdeaList, ApiError> {
    let mut db = pool.acquire().await?;
    let items = load(&mut db, user_id, None).await?;
    let active_limit = crate::db::users::get(&mut *db, user_id).await?.active_limit;
    let active = store::list(&mut db, user_id, None)
        .await?
        .iter()
        .filter(|j| j.status == "active")
        .count();
    Ok(IdeaList {
        items,
        active: i64::try_from(active).unwrap_or(i64::MAX),
        active_limit,
    })
}

async fn save_details(write: &mut Write<'_>, id: Uuid, input: &IdeaInput) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO idea_details (journey_id, user_id, difficulty, estimated_cost, currency,
             skills, notes, change_seq)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (journey_id) DO UPDATE SET difficulty = excluded.difficulty,
             estimated_cost = excluded.estimated_cost, currency = excluded.currency,
             skills = excluded.skills, notes = excluded.notes, change_seq = excluded.change_seq",
    )
    .bind(id)
    .bind(write.user_id)
    .bind(&input.difficulty)
    .bind(input.estimated_cost)
    .bind(&input.currency)
    .bind(&input.skills)
    .bind(&input.notes)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    Ok(())
}

pub async fn create(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    input: IdeaInput,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let date = journeys::today(&mut write.tx, user_id).await?;
    let category = match input.category.as_deref() {
        Some(name) => Some(store::category(&mut write.tx, user_id, name, write.seq).await?),
        None => None,
    };
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO journeys (user_id, name, description, icon, accent, priority, status,
             category_id, start_date, change_seq)
         VALUES ($1, $2, $3, $4, $5, $6, 'idea', $7, $8, $9)
         RETURNING id",
    )
    .bind(user_id)
    .bind(&input.name)
    .bind(&input.description)
    .bind(&input.icon)
    .bind(&input.accent)
    .bind(&input.priority)
    .bind(category)
    .bind(date)
    .bind(write.seq)
    .fetch_one(&mut *write.tx)
    .await?;
    // How it will be measured is chosen when it starts; until then, a percentage.
    journeys::insert_metric(
        &mut write,
        id,
        Method::Percentage,
        "%",
        Decimal::ZERO,
        Some(Decimal::ONE_HUNDRED),
        true,
    )
    .await?;
    journeys::replace_links(&mut write, id, &input.links).await?;
    journeys::open_span(&mut write, id, Status::Idea, date).await?;
    save_details(&mut write, id, &input).await?;

    let idea = one(&mut write.tx, user_id, id).await?;
    write.finish(StatusCode::CREATED, &idea).await
}

pub async fn update(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    id: Uuid,
    base_revision: i64,
    input: IdeaInput,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    if one(&mut write.tx, user_id, id).await?.revision != base_revision {
        return Err(ApiError::StaleRevision);
    }
    let category = match input.category.as_deref() {
        Some(name) => Some(store::category(&mut write.tx, user_id, name, write.seq).await?),
        None => None,
    };
    sqlx::query(
        "UPDATE journeys SET name = $3, description = $4, icon = $5, accent = $6, priority = $7,
             category_id = $8, revision = revision + 1, change_seq = $9, updated_at = now()
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(id)
    .bind(&input.name)
    .bind(&input.description)
    .bind(&input.icon)
    .bind(&input.accent)
    .bind(&input.priority)
    .bind(category)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    journeys::replace_links(&mut write, id, &input.links).await?;
    save_details(&mut write, id, &input).await?;

    let idea = one(&mut write.tx, user_id, id).await?;
    write.finish(StatusCode::OK, &idea).await
}

/// What an idea becomes.
pub struct Start {
    pub method: Method,
    pub status: Status,
    pub details: Details,
}

/// Turns an idea into a journey: now the way it is measured is chosen.
pub async fn start(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    id: Uuid,
    base_revision: i64,
    Start {
        method,
        status,
        details,
    }: Start,
) -> Result<Saved, ApiError> {
    if !matches!(status, Status::Active | Status::Planned) {
        return Err(ApiError::field("status", "Start it now, or plan it."));
    }
    let (start_value, target) = journeys::check_measure(method, &details.measure)?;
    journeys::check_plan(method, details.plan.as_ref())?;

    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    if one(&mut write.tx, user_id, id).await?.revision != base_revision {
        return Err(ApiError::StaleRevision);
    }
    if status == Status::Active {
        journeys::check_active_limit(&mut write).await?;
    }
    let date = journeys::today(&mut write.tx, user_id).await?;
    let category = journeys::category_id(&mut write, details.category.as_deref()).await?;
    journeys::check_cover(&mut write, details.cover_file_id).await?;

    sqlx::query(
        "UPDATE journeys SET name = $3, description = $4, motivation = $5, next_action = $6,
             icon = $7, accent = $8, priority = $9, category_id = $10, cover_file_id = $11,
             start_date = $12, deadline = $13, status = $14,
             revision = revision + 1,
             change_seq = $15, updated_at = now()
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
    .bind(details.start_date.unwrap_or(date))
    .bind(details.deadline)
    .bind(status_name(status))
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    // The old measure is retired, not rewritten, along with anything logged on it.
    sqlx::query(
        "UPDATE metrics SET deleted_at = now(), revision = revision + 1, change_seq = $3
         WHERE user_id = $1 AND journey_id = $2 AND is_primary AND deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(id)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    journeys::insert_metric(
        &mut write,
        id,
        method,
        &details.measure.unit_label,
        start_value,
        target,
        true,
    )
    .await?;
    journeys::replace_links(&mut write, id, &details.links).await?;
    journeys::change_state(&mut write, id, status, date, true).await?;
    if let Some(plan) = &details.plan {
        journeys::save_plan(&mut write, id, Some(plan), date).await?;
    }
    journeys::insert_tasks(&mut write, id, method, &details.tasks, date).await?;
    journeys::settle_completion(&mut write, id).await?;

    let journey = journeys::one(&mut write.tx, user_id, id).await?;
    write.finish(StatusCode::OK, &journey).await
}
