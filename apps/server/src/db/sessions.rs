//! Queries on devices, sessions and refresh tokens.

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use crate::extract::Auth;

/// How long an access token works.
pub const ACCESS_SECONDS: u32 = 15 * 60;
/// How long a device stays signed in without being used.
const REFRESH_DAYS: i32 = 60;
/// How long the previous refresh token still works, in case the answer was lost.
const GRACE_SECONDS: i32 = 60;

/// Finds the session for an access token and notes that the device was seen.
pub async fn authenticate(pool: &PgPool, token_hash: &[u8]) -> Result<Option<Auth>, sqlx::Error> {
    let found: Option<(Uuid, Uuid, Uuid)> = sqlx::query_as(
        "SELECT user_id, id, device_id FROM sessions
         WHERE access_token_hash = $1 AND revoked_at IS NULL AND access_expires_at > now()",
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await?;
    let Some((user_id, session_id, device_id)) = found else {
        return Ok(None);
    };
    // Once a minute is precise enough and avoids a write on every request.
    sqlx::query(
        "UPDATE devices SET last_seen_at = now()
         WHERE id = $1 AND last_seen_at < now() - interval '1 minute'",
    )
    .bind(device_id)
    .execute(pool)
    .await?;
    Ok(Some(Auth {
        user_id,
        session_id,
        device_id,
    }))
}

/// What the client says about itself when signing in.
pub struct DeviceDetails<'a> {
    /// The id this server gave the device last time, if it remembers it.
    pub id: Option<Uuid>,
    pub name: &'a str,
    pub platform: &'a str,
    pub app_version: &'a str,
}

/// Reuses the user's device with this id (keeping its name), or creates one.
pub async fn upsert_device(
    db: &mut PgConnection,
    user_id: Uuid,
    device: &DeviceDetails<'_>,
) -> Result<Uuid, sqlx::Error> {
    if let Some(id) = device.id {
        let existing: Option<Uuid> = sqlx::query_scalar(
            "UPDATE devices SET platform = $3, app_version = $4, last_seen_at = now()
             WHERE id = $1 AND user_id = $2
             RETURNING id",
        )
        .bind(id)
        .bind(user_id)
        .bind(device.platform)
        .bind(device.app_version)
        .fetch_optional(&mut *db)
        .await?;
        if let Some(id) = existing {
            return Ok(id);
        }
    }
    sqlx::query_scalar(
        "INSERT INTO devices (user_id, name, platform, app_version)
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(user_id)
    .bind(device.name)
    .bind(device.platform)
    .bind(device.app_version)
    .fetch_one(db)
    .await
}

/// Removes finished sessions and devices that no longer have one, except `keep`.
pub async fn tidy(db: &mut PgConnection, user_id: Uuid, keep: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM sessions
         WHERE user_id = $1 AND (revoked_at IS NOT NULL OR expires_at <= now())",
    )
    .bind(user_id)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "DELETE FROM refresh_tokens r USING sessions s
         WHERE r.session_id = s.id AND s.user_id = $1 AND r.expires_at <= now()",
    )
    .bind(user_id)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "DELETE FROM devices d
         WHERE d.user_id = $1 AND d.id <> $2
           AND NOT EXISTS (SELECT 1 FROM sessions s WHERE s.device_id = d.id)",
    )
    .bind(user_id)
    .bind(keep)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn create(
    db: &mut PgConnection,
    user_id: Uuid,
    device_id: Uuid,
    access_hash: &[u8],
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO sessions (user_id, device_id, access_token_hash, access_expires_at, expires_at)
         VALUES ($1, $2, $3, now() + make_interval(secs => $4), now() + make_interval(days => $5))
         RETURNING id",
    )
    .bind(user_id)
    .bind(device_id)
    .bind(access_hash)
    .bind(f64::from(ACCESS_SECONDS))
    .bind(REFRESH_DAYS)
    .fetch_one(db)
    .await
}

/// Puts a new access token on a session and moves its expiry forward.
pub async fn renew(
    db: &mut PgConnection,
    session_id: Uuid,
    access_hash: &[u8],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE sessions SET access_token_hash = $2,
             access_expires_at = now() + make_interval(secs => $3),
             expires_at = now() + make_interval(days => $4)
         WHERE id = $1",
    )
    .bind(session_id)
    .bind(access_hash)
    .bind(f64::from(ACCESS_SECONDS))
    .bind(REFRESH_DAYS)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn add_refresh_token(
    db: &mut PgConnection,
    session_id: Uuid,
    token_hash: &[u8],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO refresh_tokens (session_id, token_hash, expires_at)
         VALUES ($1, $2, now() + make_interval(days => $3))",
    )
    .bind(session_id)
    .bind(token_hash)
    .bind(REFRESH_DAYS)
    .execute(db)
    .await?;
    Ok(())
}

pub struct RefreshToken {
    pub session_id: Uuid,
    pub user_id: Uuid,
    pub device_id: Uuid,
    pub state: TokenState,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TokenState {
    /// Never used.
    Fresh,
    /// The one just replaced, shortly ago: the client may not have got the answer.
    JustReplaced,
    /// Used before and not excusable, so it may have been copied.
    Reused,
    /// Too old, or the session was revoked.
    Dead,
}

/// Looks a refresh token up and locks its session until the transaction ends, so
/// two refreshes of one session cannot run at the same time.
pub async fn lock_refresh_token(
    db: &mut PgConnection,
    token_hash: &[u8],
) -> Result<Option<RefreshToken>, sqlx::Error> {
    let session_id: Option<Uuid> =
        sqlx::query_scalar("SELECT session_id FROM refresh_tokens WHERE token_hash = $1")
            .bind(token_hash)
            .fetch_optional(&mut *db)
            .await?;
    let Some(session_id) = session_id else {
        return Ok(None);
    };
    let session: Option<(Uuid, Uuid, bool)> = sqlx::query_as(
        "SELECT user_id, device_id, revoked_at IS NOT NULL FROM sessions
         WHERE id = $1 FOR UPDATE",
    )
    .bind(session_id)
    .fetch_optional(&mut *db)
    .await?;
    // Read the token only now: another refresh may have just changed it.
    let token: Option<(bool, bool, bool)> = sqlx::query_as(
        "SELECT expires_at <= now(),
                used_at IS NOT NULL,
                COALESCE(used_at > now() - make_interval(secs => $2), false)
                  AND NOT EXISTS (SELECT 1 FROM refresh_tokens newer
                                  WHERE newer.session_id = t.session_id
                                    AND newer.used_at > t.used_at)
         FROM refresh_tokens t WHERE token_hash = $1",
    )
    .bind(token_hash)
    .bind(f64::from(GRACE_SECONDS))
    .fetch_optional(db)
    .await?;
    let (Some((user_id, device_id, revoked)), Some((expired, used, excusable))) = (session, token)
    else {
        return Ok(None);
    };

    let state = match (revoked || expired, used, excusable) {
        (true, ..) => TokenState::Dead,
        (false, false, _) => TokenState::Fresh,
        (false, true, true) => TokenState::JustReplaced,
        (false, true, false) => TokenState::Reused,
    };
    Ok(Some(RefreshToken {
        session_id,
        user_id,
        device_id,
        state,
    }))
}

pub async fn mark_used(db: &mut PgConnection, token_hash: &[u8]) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE refresh_tokens SET used_at = now() WHERE token_hash = $1")
        .bind(token_hash)
        .execute(db)
        .await?;
    Ok(())
}

/// Throws away the token whose answer never arrived.
pub async fn drop_unused_tokens(
    db: &mut PgConnection,
    session_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM refresh_tokens WHERE session_id = $1 AND used_at IS NULL")
        .bind(session_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn revoke(db: impl PgExecutor<'_>, session_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE sessions SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL")
        .bind(session_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Signs a user out everywhere, optionally keeping one session.
pub async fn revoke_all(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    except: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE sessions SET revoked_at = now()
         WHERE user_id = $1 AND revoked_at IS NULL AND id IS DISTINCT FROM $2",
    )
    .bind(user_id)
    .bind(except)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn revoke_device(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    device_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE sessions SET revoked_at = now()
         WHERE user_id = $1 AND device_id = $2 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .bind(device_id)
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema, sqlx::FromRow)]
pub struct DeviceRow {
    pub id: Uuid,
    pub name: String,
    pub platform: String,
    pub app_version: String,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
}

/// Devices that are signed in right now, most recently used first.
pub async fn signed_in_devices(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
) -> Result<Vec<DeviceRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, name, platform, app_version, created_at, last_seen_at FROM devices d
         WHERE d.user_id = $1
           AND EXISTS (SELECT 1 FROM sessions s
                       WHERE s.device_id = d.id AND s.revoked_at IS NULL AND s.expires_at > now())
         ORDER BY last_seen_at DESC, id",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

pub async fn device_exists(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    device_id: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM devices WHERE user_id = $1 AND id = $2)")
        .bind(user_id)
        .bind(device_id)
        .fetch_one(db)
        .await
}

/// False when the user has no such device.
pub async fn rename_device(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    device_id: Uuid,
    name: &str,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("UPDATE devices SET name = $3 WHERE user_id = $1 AND id = $2")
        .bind(user_id)
        .bind(device_id)
        .bind(name)
        .execute(db)
        .await?;
    Ok(result.rows_affected() > 0)
}
