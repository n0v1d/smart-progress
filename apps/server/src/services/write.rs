//! Every write that adds or changes data goes through here, so that a request
//! repeated after a lost answer is not applied twice.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::{DateTime, TimeDelta, Utc};
use serde::Serialize;
use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::{error::ApiError, extract::Operation};

/// The answer to a write, either just made or remembered from the first time.
pub struct Saved {
    status: StatusCode,
    body: Value,
}

impl IntoResponse for Saved {
    fn into_response(self) -> Response {
        if self.status == StatusCode::NO_CONTENT {
            self.status.into_response()
        } else {
            (self.status, Json(self.body)).into_response()
        }
    }
}

/// When something happened, as told by a device that may have been offline.
/// Trusted within limits: not ahead of the clock, and not from long ago.
pub fn when(field: &'static str, at: Option<DateTime<Utc>>) -> Result<DateTime<Utc>, ApiError> {
    let now = Utc::now();
    let Some(at) = at else { return Ok(now) };
    if momentum_domain::events::too_far_ahead(at, now) {
        return Err(ApiError::field(field, "That time is in the future."));
    }
    if at < now - TimeDelta::days(365) {
        return Err(ApiError::field(field, "That was more than a year ago."));
    }
    Ok(at)
}

pub enum Begin<'a> {
    New(Write<'a>),
    Repeat(Saved),
}

pub struct Write<'a> {
    pub tx: Transaction<'static, Postgres>,
    pub user_id: Uuid,
    /// This change's number for the user. Stamp it on every row written.
    pub seq: i64,
    op: &'a Operation,
}

/// Stands for the server itself, which repeats nothing.
static SERVER: Operation = Operation {
    id: Uuid::nil(),
    hash: Vec::new(),
};

impl<'a> Write<'a> {
    /// A change the server makes on its own. End it with [`Write::commit`].
    pub async fn by_server(pool: &PgPool, user_id: Uuid) -> Result<Write<'static>, ApiError> {
        let mut tx = pool.begin().await?;
        let seq: i64 = sqlx::query_scalar(
            "UPDATE users SET change_counter = change_counter + 1 WHERE id = $1
             RETURNING change_counter",
        )
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
        Ok(Write {
            tx,
            user_id,
            seq,
            op: &SERVER,
        })
    }

    pub async fn commit(self) -> Result<(), ApiError> {
        self.tx.commit().await?;
        Ok(())
    }

    pub async fn begin(
        pool: &PgPool,
        user_id: Uuid,
        op: &'a Operation,
    ) -> Result<Begin<'a>, ApiError> {
        let mut tx = pool.begin().await?;
        // This also locks the user's row: one write at a time per person, so two
        // copies of a request cannot both find that it is new.
        let seq: i64 = sqlx::query_scalar(
            "UPDATE users SET change_counter = change_counter + 1 WHERE id = $1
             RETURNING change_counter",
        )
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;

        let earlier: Option<(Vec<u8>, i16, Value)> = sqlx::query_as(
            "SELECT request_hash, status, response FROM operations
             WHERE user_id = $1 AND op_id = $2",
        )
        .bind(user_id)
        .bind(op.id)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((hash, status, body)) = earlier {
            if hash != op.hash {
                return Err(ApiError::KeyReused);
            }
            let status = u16::try_from(status)
                .ok()
                .and_then(|code| StatusCode::from_u16(code).ok())
                .unwrap_or(StatusCode::OK);
            // Dropping the transaction undoes the counter.
            return Ok(Begin::Repeat(Saved { status, body }));
        }
        Ok(Begin::New(Write {
            tx,
            user_id,
            seq,
            op,
        }))
    }

    /// Remembers the answer and commits everything together.
    pub async fn finish<T: Serialize>(
        mut self,
        status: StatusCode,
        body: &T,
    ) -> Result<Saved, ApiError> {
        let body = serde_json::to_value(body).map_err(|e| ApiError::Unexpected(e.to_string()))?;
        sqlx::query(
            "INSERT INTO operations (user_id, op_id, request_hash, status, response)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(self.user_id)
        .bind(self.op.id)
        .bind(&self.op.hash)
        .bind(i16::try_from(status.as_u16()).unwrap_or(200))
        .bind(&body)
        .execute(&mut *self.tx)
        .await?;
        self.tx.commit().await?;
        Ok(Saved { status, body })
    }
}
