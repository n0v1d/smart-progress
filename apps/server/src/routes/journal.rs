//! Journal, attachment and timeline endpoints.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::validate;
use crate::{
    AppState,
    error::{ApiError, Problem},
    extract::{Auth, Keyed, Operation},
    services::{
        journal::{self, EntryInput, JournalEntry, JournalList},
        timeline::{self, Filter, Timeline},
        write::Saved,
    },
};

/// The largest attachment. Base64 adds a third, which the route's body limit
/// and the app's response limit must both allow for.
pub const MAX_FILE_BYTES: usize = 5 * 1024 * 1024;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EntryFields {
    pub journey_id: Option<Uuid>,
    #[serde(default)]
    pub completed: String,
    #[serde(default)]
    pub learned: String,
    #[serde(default)]
    pub problems: String,
    #[serde(default)]
    pub solutions: String,
    /// Markdown.
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub next_action: String,
    /// 1 to 5.
    pub confidence: Option<i16>,
    /// Time spent, 1 to 1440.
    pub minutes: Option<i32>,
    /// When it was written, if that was while offline. Ignored on edits.
    pub at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateEntry {
    pub base_revision: i64,
    pub entry: EntryFields,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewAttachment {
    pub name: String,
    /// Base64.
    pub data: String,
}

#[derive(Serialize, ToSchema)]
pub struct AttachmentContent {
    pub name: String,
    pub content_type: String,
    /// Base64.
    pub data: String,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct JournalQuery {
    pub journey_id: Option<Uuid>,
    /// 1 to 500, default 30.
    pub limit: Option<i64>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TimelineQuery {
    /// Words that must all appear.
    pub q: Option<String>,
    pub journey_id: Option<Uuid>,
    /// `journal`, `focus`, `progress`, `task`, `milestone` or `journey`.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    /// 1 to 500, default 50.
    pub limit: Option<i64>,
}

fn entry(input: EntryFields) -> Result<EntryInput, ApiError> {
    let long = "That is too long.";
    let checked = EntryInput {
        journey_id: input.journey_id,
        completed: validate::text("completed", &input.completed, 0, 4000, long)?,
        learned: validate::text("learned", &input.learned, 0, 4000, long)?,
        problems: validate::text("problems", &input.problems, 0, 4000, long)?,
        solutions: validate::text("solutions", &input.solutions, 0, 4000, long)?,
        body: validate::text("body", &input.body, 0, 20_000, long)?,
        next_action: validate::text("next_action", &input.next_action, 0, 200, long)?,
        confidence: input.confidence,
        minutes: input.minutes,
        at: input.at,
    };
    if checked.confidence.is_some_and(|c| !(1..=5).contains(&c)) {
        return Err(ApiError::field("confidence", "Choose 1 to 5."));
    }
    if checked.minutes.is_some_and(|m| !(1..=1440).contains(&m)) {
        return Err(ApiError::field("minutes", "Choose 1 to 1440 minutes."));
    }
    let written = [
        &checked.completed,
        &checked.learned,
        &checked.problems,
        &checked.solutions,
        &checked.body,
        &checked.next_action,
    ];
    if written.iter().all(|text| text.is_empty()) {
        return Err(ApiError::field("completed", "Write something first."));
    }
    Ok(checked)
}

#[utoipa::path(get, operation_id = "list_journal", path = "/api/v1/journal", tag = "journal",
    params(JournalQuery), responses((status = 200, body = JournalList)))]
pub async fn list(
    State(state): State<AppState>,
    auth: Auth,
    Query(query): Query<JournalQuery>,
) -> Result<Json<JournalList>, ApiError> {
    let limit = query.limit.unwrap_or(30).clamp(1, 500);
    Ok(Json(
        journal::list(&state.pool, auth.user_id, query.journey_id, limit).await?,
    ))
}

#[utoipa::path(post, operation_id = "create_entry", path = "/api/v1/journal", tag = "journal",
    request_body = EntryFields, params(("Idempotency-Key" = Uuid, Header)),
    responses((status = 201, body = JournalEntry),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn create(
    State(state): State<AppState>,
    auth: Auth,
    Keyed { op, body }: Keyed<EntryFields>,
) -> Result<Saved, ApiError> {
    journal::create(&state.pool, auth.user_id, &op, entry(body)?).await
}

#[utoipa::path(put, operation_id = "update_entry", path = "/api/v1/journal/{id}", tag = "journal",
    request_body = UpdateEntry, params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = JournalEntry),
              (status = 409, body = Problem, content_type = "application/problem+json")))]
pub async fn update(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<UpdateEntry>,
) -> Result<Saved, ApiError> {
    let input = entry(body.entry)?;
    journal::update(
        &state.pool,
        auth.user_id,
        &op,
        id,
        body.base_revision,
        input,
    )
    .await
}

#[utoipa::path(delete, operation_id = "delete_entry", path = "/api/v1/journal/{id}",
    tag = "journal", params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 204),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn delete(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    op: Operation,
) -> Result<Saved, ApiError> {
    journal::delete(&state.pool, auth.user_id, &op, id).await
}

#[utoipa::path(post, operation_id = "add_attachment", path = "/api/v1/journal/{id}/files",
    tag = "journal", request_body = NewAttachment,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 201, body = JournalEntry),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn add_file(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<NewAttachment>,
) -> Result<Saved, ApiError> {
    let name = journal::clean_name(&body.name)
        .ok_or_else(|| ApiError::field("name", "That file has no usable name."))?;
    let bytes = STANDARD
        .decode(&body.data)
        .map_err(|_| ApiError::field("data", "The file could not be read."))?;
    if bytes.is_empty() || bytes.len() > MAX_FILE_BYTES {
        return Err(ApiError::field(
            "data",
            "A file must be between 1 byte and 5 MB.",
        ));
    }
    journal::add_file(
        &state.pool,
        &state.upload_dir,
        auth.user_id,
        &op,
        id,
        name,
        bytes,
    )
    .await
}

#[utoipa::path(delete, operation_id = "remove_attachment",
    path = "/api/v1/journal/{id}/files/{file_id}", tag = "journal",
    params(("id" = Uuid, Path), ("file_id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = JournalEntry),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn remove_file(
    State(state): State<AppState>,
    auth: Auth,
    Path((id, file_id)): Path<(Uuid, Uuid)>,
    op: Operation,
) -> Result<Saved, ApiError> {
    journal::remove_file(
        &state.pool,
        &state.upload_dir,
        auth.user_id,
        &op,
        id,
        file_id,
    )
    .await
}

#[utoipa::path(get, operation_id = "read_attachment", path = "/api/v1/attachments/{id}",
    tag = "journal", params(("id" = Uuid, Path)),
    responses((status = 200, body = AttachmentContent),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn file(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<AttachmentContent>, ApiError> {
    let stored = journal::file(&state.pool, &state.upload_dir, auth.user_id, id).await?;
    Ok(Json(AttachmentContent {
        name: stored.name,
        content_type: stored.mime,
        data: STANDARD.encode(stored.bytes),
    }))
}

#[utoipa::path(get, operation_id = "timeline", path = "/api/v1/timeline", tag = "journal",
    params(TimelineQuery), responses((status = 200, body = Timeline)))]
pub async fn timeline(
    State(state): State<AppState>,
    auth: Auth,
    Query(query): Query<TimelineQuery>,
) -> Result<Json<Timeline>, ApiError> {
    const KINDS: [&str; 6] = [
        "journal",
        "focus",
        "progress",
        "task",
        "milestone",
        "journey",
    ];
    let kind = query
        .kind
        .map(|kind| validate::choice("type", kind, &KINDS))
        .transpose()?;
    let q = query.q.unwrap_or_default();
    if q.chars().count() > 200 {
        return Err(ApiError::field("q", "That search is too long."));
    }
    let filter = Filter {
        words: q
            .split_whitespace()
            .take(8)
            .map(str::to_lowercase)
            .collect(),
        journey_id: query.journey_id,
        kind,
        from: query.from,
        to: query.to,
        limit: query.limit.unwrap_or(50).clamp(1, 500),
    };
    Ok(Json(
        timeline::read(&state.pool, auth.user_id, filter).await?,
    ))
}
