//! Idea Vault endpoints.

use axum::{
    Json,
    extract::{Path, State},
};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{journeys, validate};
use crate::{
    AppState,
    error::{ApiError, Problem},
    extract::{Auth, Keyed},
    services::{
        ideas::{self, Idea, IdeaInput, IdeaList, Start},
        journeys::{Journey, JourneyLink},
        write::Saved,
    },
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct IdeaFields {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub category: Option<String>,
    pub priority: String,
    pub icon: String,
    pub accent: String,
    #[serde(default)]
    pub links: Vec<JourneyLink>,
    /// `easy`, `medium` or `hard`.
    pub difficulty: Option<String>,
    pub estimated_cost: Option<String>,
    /// A three-letter code. Needed with a cost.
    pub currency: Option<String>,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateIdea {
    pub base_revision: i64,
    pub idea: IdeaFields,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StartIdea {
    pub base_revision: i64,
    /// How the journey will be measured.
    pub method: String,
    /// `active` or `planned`.
    pub status: String,
    pub details: journeys::JourneyInput,
}

fn idea(input: IdeaFields) -> Result<IdeaInput, ApiError> {
    let long = "That is too long.";
    if input.links.len() > 20 {
        return Err(ApiError::field("links", "Keep it to 20 links."));
    }
    if input.skills.len() > 20 {
        return Err(ApiError::field("skills", "Keep it to 20 skills."));
    }
    let estimated_cost = input
        .estimated_cost
        .as_deref()
        .map(str::trim)
        .filter(|cost| !cost.is_empty())
        .map(|cost| validate::decimal("estimated_cost", cost))
        .transpose()?;
    if estimated_cost.is_some_and(|cost| {
        cost.is_sign_negative() || cost.normalize().scale() > 2 || cost >= 1_000_000_000u32.into()
    }) {
        return Err(ApiError::field(
            "estimated_cost",
            "Enter an amount of money.",
        ));
    }
    let currency = input
        .currency
        .map(|code| code.trim().to_ascii_uppercase())
        .filter(|code| !code.is_empty());
    if currency
        .as_ref()
        .is_some_and(|c| c.len() != 3 || !c.bytes().all(|b| b.is_ascii_uppercase()))
    {
        return Err(ApiError::field("currency", "Use a code such as INR."));
    }
    let mut skills = Vec::new();
    for skill in &input.skills {
        let skill = validate::text("skills", skill, 0, 60, long)?;
        if !skill.is_empty() {
            skills.push(skill);
        }
    }
    Ok(IdeaInput {
        name: validate::text("name", &input.name, 1, 120, "Name your idea.")?,
        description: validate::text("description", &input.description, 0, 2000, long)?,
        category: input
            .category
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(|name| validate::text("category", name, 1, 40, long))
            .transpose()?,
        priority: validate::choice("priority", input.priority, &["low", "normal", "high"])?,
        icon: validate::choice("icon", input.icon, &validate::ICONS)?,
        accent: validate::choice("accent", input.accent, &validate::ACCENTS)?,
        links: input
            .links
            .iter()
            .map(|link| validate::link(&link.title, &link.url))
            .collect::<Result<_, _>>()?,
        difficulty: input
            .difficulty
            .filter(|d| !d.is_empty())
            .map(|d| validate::choice("difficulty", d, &["easy", "medium", "hard"]))
            .transpose()?,
        estimated_cost,
        currency,
        skills,
        notes: validate::text("notes", &input.notes, 0, 4000, long)?,
    })
}

#[utoipa::path(get, operation_id = "list_ideas", path = "/api/v1/ideas", tag = "ideas",
    responses((status = 200, body = IdeaList),
              (status = 401, body = Problem, content_type = "application/problem+json")))]
pub async fn list(State(state): State<AppState>, auth: Auth) -> Result<Json<IdeaList>, ApiError> {
    Ok(Json(ideas::list(&state.pool, auth.user_id).await?))
}

#[utoipa::path(post, operation_id = "add_idea", path = "/api/v1/ideas", tag = "ideas",
    request_body = IdeaFields,
    params(("Idempotency-Key" = Uuid, Header)),
    responses((status = 201, body = Idea),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn create(
    State(state): State<AppState>,
    auth: Auth,
    Keyed { op, body }: Keyed<IdeaFields>,
) -> Result<Saved, ApiError> {
    ideas::create(&state.pool, auth.user_id, &op, idea(body)?).await
}

#[utoipa::path(put, operation_id = "update_idea", path = "/api/v1/ideas/{id}", tag = "ideas",
    request_body = UpdateIdea,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = Idea),
              (status = 404, body = Problem, content_type = "application/problem+json"),
              (status = 409, body = Problem, content_type = "application/problem+json")))]
pub async fn update(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<UpdateIdea>,
) -> Result<Saved, ApiError> {
    ideas::update(
        &state.pool,
        auth.user_id,
        &op,
        id,
        body.base_revision,
        idea(body.idea)?,
    )
    .await
}

#[utoipa::path(post, operation_id = "start_idea", path = "/api/v1/ideas/{id}/start", tag = "ideas",
    request_body = StartIdea,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = Journey),
              (status = 409, body = Problem, content_type = "application/problem+json"),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn start(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<StartIdea>,
) -> Result<Saved, ApiError> {
    let method = journeys::method(&body.method)?;
    let status = journeys::status("status", &body.status)?;
    ideas::start(
        &state.pool,
        auth.user_id,
        &op,
        id,
        body.base_revision,
        Start {
            method,
            status,
            details: journeys::details(body.details)?,
        },
    )
    .await
}
