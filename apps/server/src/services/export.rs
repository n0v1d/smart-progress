//! Everything a person has stored, as files they can read without Momentum.

use std::{
    io::{Cursor, Write as _},
    path::Path,
};

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::error::ApiError;

/// Every table with a person's rows, and the column that names their journey.
pub const TABLES: [(&str, Option<&str>); 25] = [
    ("devices", None),
    ("categories", None),
    ("journeys", Some("id")),
    ("journey_links", Some("journey_id")),
    ("metrics", Some("journey_id")),
    ("schedule_versions", Some("journey_id")),
    ("journey_pauses", Some("journey_id")),
    ("progress_events", Some("journey_id")),
    ("day_exceptions", Some("journey_id")),
    ("tasks", Some("journey_id")),
    ("task_dependencies", Some("journey_id")),
    ("milestones", Some("journey_id")),
    ("idea_details", Some("journey_id")),
    ("focus_sessions", Some("journey_id")),
    ("journal_entries", Some("journey_id")),
    ("journey_reminders", Some("journey_id")),
    ("attachments", None),
    ("files", None),
    ("breaks", None),
    ("xp_transactions", None),
    ("user_achievements", None),
    ("rewards", None),
    ("purchases", None),
    ("reminder_settings", None),
    ("notifications", None),
];

/// Tables with a `user_id` that are left out on purpose: sign-in secrets, and
/// copies of answers kept so that a repeated write has no second effect.
pub const LEFT_OUT: [&str; 2] = ["sessions", "operations"];

const README: &str = "Your Momentum data.

data.json  every record, one list per table
files/     cover images and attachments, named by the id used in data.json

Passwords and sign-in tokens are not included.
";

fn zip_error(error: impl std::fmt::Display) -> ApiError {
    ApiError::Unexpected(format!("could not build an export: {error}"))
}

/// One table as a JSON array, exactly as the database writes it, so that
/// decimal amounts keep every digit.
async fn rows(
    db: &mut PgConnection,
    table: &str,
    user_id: Uuid,
    journey: Option<(&str, Uuid)>,
) -> Result<String, ApiError> {
    // Only constants from `TABLES` reach the query text.
    let filter = journey.map_or_else(String::new, |(column, _)| format!("AND t.{column} = $2"));
    let sql = format!(
        "SELECT coalesce(jsonb_agg(to_jsonb(t)), '[]')::text FROM {table} t
         WHERE t.user_id = $1 {filter}"
    );
    let mut query = sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).bind(user_id);
    if let Some((_, id)) = journey {
        query = query.bind(id);
    }
    Ok(query.fetch_one(db).await?)
}

fn document(tables: &[(&str, String)]) -> String {
    let body: Vec<String> = tables
        .iter()
        .map(|(name, rows)| format!("\"{name}\": {rows}"))
        .collect();
    format!(
        "{{\n\"format\": 1,\n\"app_version\": \"{}\",\n\"exported_at\": \"{}\",\n{}\n}}\n",
        env!("CARGO_PKG_VERSION"),
        Utc::now().to_rfc3339(),
        body.join(",\n")
    )
}

/// A zip of all of one person's data and uploads.
pub async fn everything(pool: &PgPool, uploads: &Path, user_id: Uuid) -> Result<Vec<u8>, ApiError> {
    // One snapshot, so that the tables agree with each other.
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    let account: String = sqlx::query_scalar(
        "SELECT jsonb_build_array(to_jsonb(t) - 'password_hash')::text FROM users t WHERE t.id = $1",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;
    let mut tables = vec![("users", account)];
    for (table, _) in TABLES {
        tables.push((table, rows(&mut tx, table, user_id, None).await?));
    }
    let stored: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM files WHERE user_id = $1
         UNION ALL SELECT id FROM attachments WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in [("README.txt", README), ("data.json", &document(&tables))] {
        zip.start_file(name, options).map_err(zip_error)?;
        zip.write_all(content.as_bytes()).map_err(zip_error)?;
    }
    for id in stored {
        // A file removed since the snapshot is simply not there any more.
        let Ok(bytes) = tokio::fs::read(uploads.join(id.to_string())).await else {
            tracing::warn!(file = %id, "an upload is missing from an export");
            continue;
        };
        zip.start_file(format!("files/{id}"), options)
            .map_err(zip_error)?;
        zip.write_all(&bytes).map_err(zip_error)?;
    }
    Ok(zip.finish().map_err(zip_error)?.into_inner())
}

async fn owns(pool: &PgPool, user_id: Uuid, journey_id: Uuid) -> Result<(), ApiError> {
    sqlx::query_scalar::<_, i32>(
        "SELECT 1 FROM journeys WHERE user_id = $1 AND id = $2 AND deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(journey_id)
    .fetch_optional(pool)
    .await?
    .map(|_| ())
    .ok_or(ApiError::NotFound)
}

/// One journey and what belongs to it.
pub async fn journey_json(
    pool: &PgPool,
    user_id: Uuid,
    journey_id: Uuid,
) -> Result<String, ApiError> {
    owns(pool, user_id, journey_id).await?;
    let mut db = pool.acquire().await?;
    let mut tables = Vec::new();
    for (table, column) in TABLES {
        if let Some(column) = column {
            let found = rows(&mut db, table, user_id, Some((column, journey_id))).await?;
            tables.push((table, found));
        }
    }
    Ok(document(&tables))
}

#[derive(sqlx::FromRow)]
struct Logged {
    local_date: NaiveDate,
    occurred_at: DateTime<Utc>,
    timezone: String,
    unit_label: String,
    kind: String,
    amount: String,
    note: String,
    voided_at: Option<DateTime<Utc>>,
}

/// A spreadsheet runs a cell that starts like a formula, so those are made text.
fn cell(value: &str) -> String {
    let risky =
        value.starts_with(['=', '+', '-', '@', '\t', '\r']) && value.parse::<f64>().is_err();
    let value = if risky {
        format!("'{value}")
    } else {
        value.to_owned()
    };
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value
    }
}

/// The progress history of one journey as CSV.
pub async fn journey_csv(
    pool: &PgPool,
    user_id: Uuid,
    journey_id: Uuid,
) -> Result<String, ApiError> {
    owns(pool, user_id, journey_id).await?;
    let entries: Vec<Logged> = sqlx::query_as(
        "SELECT e.local_date, e.occurred_at, e.timezone, m.unit_label, e.kind,
                e.amount::text AS amount, coalesce(e.note, '') AS note, e.voided_at
         FROM progress_events e JOIN metrics m ON m.id = e.metric_id AND m.user_id = e.user_id
         WHERE e.user_id = $1 AND e.journey_id = $2 ORDER BY e.sequence",
    )
    .bind(user_id)
    .bind(journey_id)
    .fetch_all(pool)
    .await?;
    let mut csv = String::from("date,time_utc,timezone,unit,change,amount,note,undone\r\n");
    for entry in entries {
        let line = [
            entry.local_date.to_string(),
            entry.occurred_at.to_rfc3339(),
            entry.timezone,
            entry.unit_label,
            entry.kind,
            entry.amount,
            entry.note,
            if entry.voided_at.is_some() { "yes" } else { "" }.to_owned(),
        ];
        csv.push_str(&line.map(|value| cell(&value)).join(","));
        csv.push_str("\r\n");
    }
    Ok(csv)
}

#[cfg(test)]
mod tests {
    use super::cell;

    #[test]
    fn cells_are_quoted_and_never_formulas() {
        assert_eq!(cell("plain"), "plain");
        assert_eq!(cell("a, \"b\""), "\"a, \"\"b\"\"\"");
        assert_eq!(cell("=1+1"), "'=1+1");
        assert_eq!(cell("@cmd"), "'@cmd");
        // A negative correction is a number, not a formula.
        assert_eq!(cell("-3"), "-3");
    }
}
