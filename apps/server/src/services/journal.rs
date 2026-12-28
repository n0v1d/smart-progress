//! The learning log: entries, the files attached to them, and the next action
//! they leave behind.

use std::{collections::HashMap, path::Path};

use axum::http::StatusCode;
use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::{journeys, users},
    error::ApiError,
    extract::Operation,
    services::{
        journeys as journey_rules,
        write::{Begin, Saved, Write, when},
    },
};

const MAX_FILES: i64 = 10;

#[derive(Debug, Serialize, ToSchema, FromRow)]
pub struct Attachment {
    pub id: Uuid,
    #[serde(skip)]
    pub entry_id: Uuid,
    pub name: String,
    /// What the bytes are, as far as the server can tell.
    pub mime: String,
    pub size: i64,
}

#[derive(Debug, Serialize, ToSchema, FromRow)]
pub struct JournalEntry {
    pub id: Uuid,
    pub journey_id: Option<Uuid>,
    pub journey_name: Option<String>,
    pub completed: String,
    pub learned: String,
    pub problems: String,
    pub solutions: String,
    /// Markdown.
    pub body: String,
    pub next_action: String,
    /// 1 (lost) to 5 (confident).
    pub confidence: Option<i16>,
    pub minutes: Option<i32>,
    pub occurred_at: DateTime<Utc>,
    pub local_date: NaiveDate,
    pub revision: i64,
    #[sqlx(skip)]
    pub files: Vec<Attachment>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct JournalList {
    /// Newest first.
    pub items: Vec<JournalEntry>,
    pub more: bool,
}

pub struct EntryInput {
    pub journey_id: Option<Uuid>,
    pub completed: String,
    pub learned: String,
    pub problems: String,
    pub solutions: String,
    pub body: String,
    pub next_action: String,
    pub confidence: Option<i16>,
    pub minutes: Option<i32>,
    /// Only read when the entry is created.
    pub at: Option<DateTime<Utc>>,
}

const SELECT: &str = "SELECT e.id, e.journey_id, j.name AS journey_name, e.completed, e.learned,
        e.problems, e.solutions, e.body, e.next_action, e.confidence, e.minutes, e.occurred_at,
        e.local_date, e.revision
    FROM journal_entries e
    LEFT JOIN journeys j ON j.user_id = e.user_id AND j.id = e.journey_id
    WHERE e.user_id = $1 AND e.deleted_at IS NULL AND j.deleted_at IS NULL";

async fn attach(
    db: &mut PgConnection,
    user_id: Uuid,
    entries: &mut [JournalEntry],
) -> Result<(), ApiError> {
    let ids: Vec<Uuid> = entries.iter().map(|e| e.id).collect();
    let files: Vec<Attachment> = sqlx::query_as(
        "SELECT id, entry_id, name, mime, size FROM attachments
         WHERE user_id = $1 AND entry_id = ANY($2) ORDER BY created_at, id",
    )
    .bind(user_id)
    .bind(ids)
    .fetch_all(db)
    .await?;
    let mut by_entry: HashMap<Uuid, Vec<Attachment>> = HashMap::new();
    for file in files {
        by_entry.entry(file.entry_id).or_default().push(file);
    }
    for entry in entries {
        entry.files = by_entry.remove(&entry.id).unwrap_or_default();
    }
    Ok(())
}

async fn one(db: &mut PgConnection, user_id: Uuid, id: Uuid) -> Result<JournalEntry, ApiError> {
    let entry: JournalEntry =
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} AND e.id = $2")))
            .bind(user_id)
            .bind(id)
            .fetch_optional(&mut *db)
            .await?
            .ok_or(ApiError::NotFound)?;
    let mut entries = [entry];
    attach(db, user_id, &mut entries).await?;
    let [entry] = entries;
    Ok(entry)
}

pub async fn list(
    pool: &PgPool,
    user_id: Uuid,
    journey_id: Option<Uuid>,
    limit: i64,
) -> Result<JournalList, ApiError> {
    let mut db = pool.acquire().await?;
    let mut items: Vec<JournalEntry> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} AND ($2::uuid IS NULL OR e.journey_id = $2)
         ORDER BY e.occurred_at DESC, e.id DESC LIMIT $3"
    )))
    .bind(user_id)
    .bind(journey_id)
    .bind(limit + 1)
    .fetch_all(&mut *db)
    .await?;
    let more = items.len() > usize::try_from(limit).unwrap_or(usize::MAX);
    if more {
        items.pop();
    }
    attach(&mut db, user_id, &mut items).await?;
    Ok(JournalList { items, more })
}

async fn check_journey(write: &mut Write<'_>, journey_id: Option<Uuid>) -> Result<(), ApiError> {
    if let Some(journey) = journey_id
        && journeys::list(&mut write.tx, write.user_id, Some(journey))
            .await?
            .is_empty()
    {
        return Err(ApiError::NotFound);
    }
    Ok(())
}

/// What an entry says to do next becomes the journey's next action, but only
/// when it is the newest entry: editing an old one must not bring back an old
/// plan.
async fn carry_next_action(write: &mut Write<'_>, id: Uuid) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE journeys j SET next_action = e.next_action, revision = j.revision + 1,
             change_seq = $3, updated_at = now()
         FROM journal_entries e
         WHERE e.user_id = $1 AND e.id = $2 AND j.user_id = e.user_id AND j.id = e.journey_id
           AND e.next_action <> '' AND j.next_action IS DISTINCT FROM e.next_action
           AND NOT EXISTS (SELECT 1 FROM journal_entries n
               WHERE n.user_id = e.user_id AND n.journey_id = e.journey_id
                 AND n.deleted_at IS NULL AND (n.occurred_at, n.id) > (e.occurred_at, e.id))",
    )
    .bind(write.user_id)
    .bind(id)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    Ok(())
}

pub async fn create(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    input: EntryInput,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    check_journey(&mut write, input.journey_id).await?;
    let user = users::get(&mut *write.tx, user_id).await?;
    let zone = journey_rules::timezone(&user.timezone)?;
    let now = when("at", input.at)?;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO journal_entries (id, user_id, journey_id, completed, learned, problems,
             solutions, body, next_action, confidence, minutes, occurred_at, local_date,
             change_seq)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
    )
    .bind(id)
    .bind(user_id)
    .bind(input.journey_id)
    .bind(input.completed)
    .bind(input.learned)
    .bind(input.problems)
    .bind(input.solutions)
    .bind(input.body)
    .bind(input.next_action)
    .bind(input.confidence)
    .bind(input.minutes)
    .bind(now)
    .bind(now.with_timezone(&zone).date_naive())
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    carry_next_action(&mut write, id).await?;
    let entry = one(&mut write.tx, user_id, id).await?;
    write.finish(StatusCode::CREATED, &entry).await
}

pub async fn update(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    id: Uuid,
    base_revision: i64,
    input: EntryInput,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let old = one(&mut write.tx, user_id, id).await?;
    if old.revision != base_revision {
        return Err(ApiError::StaleRevision);
    }
    check_journey(&mut write, input.journey_id).await?;
    let new_step = input.next_action != old.next_action;
    sqlx::query(
        "UPDATE journal_entries SET journey_id = $3, completed = $4, learned = $5,
             problems = $6, solutions = $7, body = $8, next_action = $9, confidence = $10,
             minutes = $11, revision = revision + 1, change_seq = $12, updated_at = now()
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(id)
    .bind(input.journey_id)
    .bind(input.completed)
    .bind(input.learned)
    .bind(input.problems)
    .bind(input.solutions)
    .bind(input.body)
    .bind(input.next_action)
    .bind(input.confidence)
    .bind(input.minutes)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    if new_step {
        carry_next_action(&mut write, id).await?;
    }
    let entry = one(&mut write.tx, user_id, id).await?;
    write.finish(StatusCode::OK, &entry).await
}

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
    let deleted = sqlx::query(
        "UPDATE journal_entries SET deleted_at = now(), change_seq = $3
         WHERE user_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(id)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    if deleted.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    write.finish(StatusCode::NO_CONTENT, &()).await
}

/// A file name that is only a name: no folders, nothing hidden or unprintable.
pub fn clean_name(name: &str) -> Option<String> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let cleaned: String = last
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, ':' | '"' | '<' | '>' | '|' | '*' | '?'))
        .collect();
    let cleaned: String = cleaned
        .trim_start_matches(['.', ' '])
        .trim_end()
        .chars()
        .take(120)
        .collect();
    (!cleaned.is_empty()).then_some(cleaned)
}

/// Only pictures are recognised, so that the app can show them. Everything else
/// is just bytes, whatever its name says.
fn mime_of(bytes: &[u8]) -> &'static str {
    crate::routes::files::sniff(bytes).unwrap_or("application/octet-stream")
}

pub async fn add_file(
    pool: &PgPool,
    uploads: &Path,
    user_id: Uuid,
    op: &Operation,
    entry_id: Uuid,
    name: String,
    bytes: Vec<u8>,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let entry = one(&mut write.tx, user_id, entry_id).await?;
    if i64::try_from(entry.files.len()).unwrap_or(MAX_FILES) >= MAX_FILES {
        return Err(ApiError::field("data", "An entry can hold 10 files."));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO attachments (id, user_id, entry_id, name, mime, size)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(user_id)
    .bind(entry_id)
    .bind(name)
    .bind(mime_of(&bytes))
    .bind(i64::try_from(bytes.len()).unwrap_or(i64::MAX))
    .execute(&mut *write.tx)
    .await?;
    tracing::debug!(size = bytes.len(), hash = %hex(&Sha256::digest(&bytes)), "attachment stored");
    // Written before the commit, so a stored row always has its bytes.
    tokio::fs::create_dir_all(uploads)
        .await
        .and(tokio::fs::write(uploads.join(id.to_string()), &bytes).await)
        .map_err(|e| ApiError::Unexpected(format!("could not store an upload: {e}")))?;
    let entry = one(&mut write.tx, user_id, entry_id).await?;
    write.finish(StatusCode::CREATED, &entry).await
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub async fn remove_file(
    pool: &PgPool,
    uploads: &Path,
    user_id: Uuid,
    op: &Operation,
    entry_id: Uuid,
    file_id: Uuid,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let removed =
        sqlx::query("DELETE FROM attachments WHERE user_id = $1 AND entry_id = $2 AND id = $3")
            .bind(user_id)
            .bind(entry_id)
            .bind(file_id)
            .execute(&mut *write.tx)
            .await?;
    let entry = one(&mut write.tx, user_id, entry_id).await?;
    let saved = write.finish(StatusCode::OK, &entry).await?;
    if removed.rows_affected() > 0 {
        // A file left behind wastes space and nothing worse.
        let _ = tokio::fs::remove_file(uploads.join(file_id.to_string())).await;
    }
    Ok(saved)
}

pub struct StoredAttachment {
    pub name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

pub async fn file(
    pool: &PgPool,
    uploads: &Path,
    user_id: Uuid,
    id: Uuid,
) -> Result<StoredAttachment, ApiError> {
    let (name, mime): (String, String) = sqlx::query_as(
        "SELECT a.name, a.mime FROM attachments a
         JOIN journal_entries e ON e.user_id = a.user_id AND e.id = a.entry_id
         WHERE a.user_id = $1 AND a.id = $2 AND e.deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    let bytes = tokio::fs::read(uploads.join(id.to_string()))
        .await
        .map_err(|e| ApiError::Unexpected(format!("could not read an upload: {e}")))?;
    Ok(StoredAttachment { name, mime, bytes })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_cannot_name_a_folder_or_hide() {
        assert_eq!(
            clean_name("../../.ssh/authorized_keys").unwrap(),
            "authorized_keys"
        );
        assert_eq!(clean_name("C:\\temp\\notes.txt").unwrap(), "notes.txt");
        assert_eq!(clean_name(".env").unwrap(), "env");
        assert_eq!(clean_name("a\u{0}b?.png").unwrap(), "ab.png");
        assert_eq!(clean_name(".. "), None);
    }
}
