use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::validate;
use crate::{
    AppState,
    db::sessions::{self, DeviceRow},
    error::{ApiError, Problem},
    extract::{Auth, ValidJson},
};

#[derive(Serialize, ToSchema)]
pub struct Device {
    #[serde(flatten)]
    pub device: DeviceRow,
    /// The device making this request.
    pub current: bool,
}

#[derive(Serialize, ToSchema)]
pub struct DeviceList {
    pub items: Vec<Device>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RenameDevice {
    pub name: String,
}

/// Devices that are signed in.
#[utoipa::path(get, path = "/api/v1/devices", tag = "account",
    responses((status = 200, body = DeviceList),
              (status = 401, body = Problem, content_type = "application/problem+json")))]
pub async fn list(State(state): State<AppState>, auth: Auth) -> Result<Json<DeviceList>, ApiError> {
    let items = sessions::signed_in_devices(&state.pool, auth.user_id)
        .await?
        .into_iter()
        .map(|device| Device {
            current: device.id == auth.device_id,
            device,
        })
        .collect();
    Ok(Json(DeviceList { items }))
}

#[utoipa::path(patch, path = "/api/v1/devices/{id}", tag = "account", request_body = RenameDevice,
    params(("id" = Uuid, Path)),
    responses((status = 204),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn rename(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    ValidJson(input): ValidJson<RenameDevice>,
) -> Result<StatusCode, ApiError> {
    let name = validate::name("name", &input.name)?;
    if sessions::rename_device(&state.pool, auth.user_id, id, &name).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}

/// Signs a device out.
#[utoipa::path(delete, path = "/api/v1/devices/{id}", tag = "account",
    params(("id" = Uuid, Path)),
    responses((status = 204),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn revoke(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    if !sessions::device_exists(&state.pool, auth.user_id, id).await? {
        return Err(ApiError::NotFound);
    }
    sessions::revoke_device(&state.pool, auth.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
