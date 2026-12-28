//! Cover images. The app shrinks a picture before sending it, so they stay small
//! and travel as base64 inside ordinary JSON.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    AppState,
    error::{ApiError, Problem},
    extract::{Auth, Keyed},
    services::write::{Begin, Saved, Write},
};

/// After decoding. Base64 adds a third, which must still fit the request limit.
const MAX_BYTES: usize = 700 * 1024;

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FileContent {
    /// `image/jpeg`, `image/png` or `image/webp`.
    pub content_type: String,
    /// Base64.
    pub data: String,
}

#[derive(Serialize, ToSchema)]
pub struct StoredFile {
    pub id: Uuid,
}

/// What the bytes really are, whatever the sender claims.
pub(crate) fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

#[utoipa::path(post, path = "/api/v1/files", tag = "files", request_body = FileContent,
    params(("Idempotency-Key" = Uuid, Header)),
    responses((status = 201, body = StoredFile),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn upload(
    State(state): State<AppState>,
    auth: Auth,
    Keyed { op, body }: Keyed<FileContent>,
) -> Result<Saved, ApiError> {
    let bytes = STANDARD
        .decode(&body.data)
        .map_err(|_| ApiError::field("data", "The image could not be read."))?;
    if bytes.len() > MAX_BYTES {
        return Err(ApiError::field("data", "That image is too large."));
    }
    let mime = sniff(&bytes)
        .filter(|mime| *mime == body.content_type)
        .ok_or_else(|| ApiError::field("data", "Use a JPEG, PNG or WebP image."))?;

    let mut write = match Write::begin(&state.pool, auth.user_id, &op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO files (id, user_id, mime, size, sha256) VALUES ($1, $2, $3, $4, $5)")
        .bind(id)
        .bind(auth.user_id)
        .bind(mime)
        .bind(i64::try_from(bytes.len()).unwrap_or(i64::MAX))
        .bind(Sha256::digest(&bytes).to_vec())
        .execute(&mut *write.tx)
        .await?;
    // Written before the commit, so a stored row always has its bytes.
    tokio::fs::create_dir_all(&*state.upload_dir)
        .await
        .and(tokio::fs::write(state.upload_dir.join(id.to_string()), &bytes).await)
        .map_err(|e| ApiError::Unexpected(format!("could not store an upload: {e}")))?;
    write.finish(StatusCode::CREATED, &StoredFile { id }).await
}

#[utoipa::path(get, path = "/api/v1/files/{id}", tag = "files",
    params(("id" = Uuid, Path)),
    responses((status = 200, body = FileContent),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn download(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<FileContent>, ApiError> {
    let mime: String = sqlx::query_scalar("SELECT mime FROM files WHERE user_id = $1 AND id = $2")
        .bind(auth.user_id)
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or(ApiError::NotFound)?;
    // The name on disk is the id from the database, never anything a user typed.
    let bytes = tokio::fs::read(state.upload_dir.join(id.to_string()))
        .await
        .map_err(|e| ApiError::Unexpected(format!("could not read an upload: {e}")))?;
    Ok(Json(FileContent {
        content_type: mime,
        data: STANDARD.encode(bytes),
    }))
}
