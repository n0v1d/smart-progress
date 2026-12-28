//! The offline copy: what was last read, and what is still to be sent. One file
//! for each account on each server. It holds no password or token.

use std::{path::Path, time::Duration};

use chrono::{DateTime, Utc};
use sqlx::{
    Row, SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};

use crate::http::ApiRequest;

/// A change made here that the server has not accepted yet.
#[derive(Debug, Clone)]
pub struct Operation {
    /// The idempotency key, so sending it twice has no further effect.
    pub id: String,
    pub request: ApiRequest,
    /// What it was, in words.
    pub label: String,
    /// `pending`, `conflict` or `failed`.
    pub state: String,
    pub message: Option<String>,
    pub attempts: i64,
}

pub struct Store {
    pool: SqlitePool,
}

fn operation(row: &sqlx::sqlite::SqliteRow) -> Result<Operation, sqlx::Error> {
    let request: String = row.try_get("request")?;
    Ok(Operation {
        id: row.try_get("id")?,
        request: serde_json::from_str(&request).map_err(|e| sqlx::Error::Decode(e.into()))?,
        label: row.try_get("label")?,
        state: row.try_get("state")?,
        message: row.try_get("message")?,
        attempts: row.try_get("attempts")?,
    })
}

impl Store {
    pub async fn open(file: &Path) -> Result<Self, sqlx::Error> {
        if let Some(directory) = file.parent() {
            std::fs::create_dir_all(directory).map_err(sqlx::Error::Io)?;
        }
        let options = SqliteConnectOptions::new()
            .filename(file)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;
        for table in [
            "CREATE TABLE IF NOT EXISTS responses (
                 path TEXT PRIMARY KEY, body TEXT NOT NULL, saved_at TEXT NOT NULL)",
            "CREATE TABLE IF NOT EXISTS outbox (
                 position INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE,
                 request TEXT NOT NULL, label TEXT NOT NULL, state TEXT NOT NULL,
                 message TEXT, attempts INTEGER NOT NULL DEFAULT 0)",
            "CREATE TABLE IF NOT EXISTS notes (name TEXT PRIMARY KEY, value TEXT NOT NULL)",
        ] {
            sqlx::query(table).execute(&pool).await?;
        }
        Ok(Self { pool })
    }

    pub async fn response(
        &self,
        path: &str,
    ) -> Result<Option<(String, DateTime<Utc>)>, sqlx::Error> {
        let row = sqlx::query("SELECT body, saved_at FROM responses WHERE path = $1")
            .bind(path)
            .fetch_optional(&self.pool)
            .await?;
        row.map(|row| {
            let saved: String = row.try_get("saved_at")?;
            let saved = saved.parse().map_err(|_| sqlx::Error::RowNotFound)?;
            Ok((row.try_get("body")?, saved))
        })
        .transpose()
    }

    pub async fn save_response(
        &self,
        path: &str,
        body: &str,
        at: DateTime<Utc>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO responses (path, body, saved_at) VALUES ($1, $2, $3)
             ON CONFLICT (path) DO UPDATE SET body = excluded.body, saved_at = excluded.saved_at",
        )
        .bind(path)
        .bind(body)
        .bind(at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn forget_response(&self, path: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM responses WHERE path = $1")
            .bind(path)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn paths(&self) -> Result<Vec<String>, sqlx::Error> {
        sqlx::query_scalar("SELECT path FROM responses ORDER BY saved_at DESC")
            .fetch_all(&self.pool)
            .await
    }

    /// Removes what was read, keeping what is still to be sent.
    pub async fn forget_responses(&self) -> Result<(), sqlx::Error> {
        for statement in [
            "DELETE FROM responses",
            "DELETE FROM notes WHERE name = 'cursor'",
        ] {
            sqlx::query(statement).execute(&self.pool).await?;
        }
        Ok(())
    }

    /// Adds to the end of the queue. Says no if it is already there.
    pub async fn enqueue(&self, op: &Operation) -> Result<bool, sqlx::Error> {
        let request =
            serde_json::to_string(&op.request).map_err(|e| sqlx::Error::Encode(e.into()))?;
        let added = sqlx::query(
            "INSERT INTO outbox (id, request, label, state) VALUES ($1, $2, $3, 'pending')
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(&op.id)
        .bind(request)
        .bind(&op.label)
        .execute(&self.pool)
        .await?;
        Ok(added.rows_affected() == 1)
    }

    /// Everything not yet accepted, oldest first.
    pub async fn queue(&self) -> Result<Vec<Operation>, sqlx::Error> {
        sqlx::query("SELECT * FROM outbox ORDER BY position")
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(operation)
            .collect()
    }

    pub async fn find(&self, id: &str) -> Result<Option<Operation>, sqlx::Error> {
        sqlx::query("SELECT * FROM outbox WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .as_ref()
            .map(operation)
            .transpose()
    }

    pub async fn update(&self, op: &Operation) -> Result<(), sqlx::Error> {
        let request =
            serde_json::to_string(&op.request).map_err(|e| sqlx::Error::Encode(e.into()))?;
        sqlx::query(
            "UPDATE outbox SET request = $2, state = $3, message = $4, attempts = $5 WHERE id = $1",
        )
        .bind(&op.id)
        .bind(request)
        .bind(&op.state)
        .bind(&op.message)
        .bind(op.attempts)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn remove(&self, id: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM outbox WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn note(&self, name: &str) -> Result<Option<String>, sqlx::Error> {
        sqlx::query_scalar("SELECT value FROM notes WHERE name = $1")
            .bind(name)
            .fetch_optional(&self.pool)
            .await
    }

    pub async fn set_note(&self, name: &str, value: Option<&str>) -> Result<(), sqlx::Error> {
        let query = match value {
            Some(value) => sqlx::query(
                "INSERT INTO notes (name, value) VALUES ($1, $2)
                 ON CONFLICT (name) DO UPDATE SET value = excluded.value",
            )
            .bind(name)
            .bind(value),
            None => sqlx::query("DELETE FROM notes WHERE name = $1").bind(name),
        };
        query.execute(&self.pool).await?;
        Ok(())
    }
}
