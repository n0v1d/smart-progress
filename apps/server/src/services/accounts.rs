//! Account and session rules. Each function is one transaction.

use sqlx::{PgConnection, PgPool};

use crate::{
    db::{
        sessions::{self, DeviceDetails, TokenState},
        users::{self, User},
    },
    error::ApiError,
    security,
};

/// A new pair of tokens for a device.
pub struct SignedIn {
    pub access_token: String,
    pub refresh_token: String,
    pub device_id: uuid::Uuid,
    pub user: User,
}

pub struct NewAccount<'a> {
    pub email: &'a str,
    pub password_hash: &'a str,
    pub display_name: &'a str,
    pub timezone: &'a str,
}

/// Creates the administrator, but only while there are no accounts at all.
pub async fn create_first(
    pool: &PgPool,
    account: NewAccount<'_>,
    device: DeviceDetails<'_>,
) -> Result<SignedIn, ApiError> {
    let mut tx = pool.begin().await?;
    // Two people racing to claim a new server: the second waits, then sees the first.
    sqlx::query("SELECT 1 FROM instance FOR UPDATE")
        .execute(&mut *tx)
        .await?;
    if users::any(&mut *tx).await? {
        return Err(ApiError::AlreadySetUp);
    }
    let signed_in = insert(&mut tx, account, "admin", device).await?;
    tx.commit().await?;
    Ok(signed_in)
}

pub async fn register(
    pool: &PgPool,
    account: NewAccount<'_>,
    device: DeviceDetails<'_>,
) -> Result<SignedIn, ApiError> {
    let mut tx = pool.begin().await?;
    let signed_in = insert(&mut tx, account, "member", device).await?;
    tx.commit().await?;
    Ok(signed_in)
}

async fn insert(
    db: &mut PgConnection,
    account: NewAccount<'_>,
    role: &str,
    device: DeviceDetails<'_>,
) -> Result<SignedIn, ApiError> {
    let user_id = users::insert(
        &mut *db,
        account.email,
        account.password_hash,
        account.display_name,
        role,
        account.timezone,
    )
    .await?
    .ok_or(ApiError::EmailTaken)?;
    open_session(db, user_id, device).await
}

/// Call only after the password has been checked.
pub async fn sign_in(
    pool: &PgPool,
    user_id: uuid::Uuid,
    device: DeviceDetails<'_>,
) -> Result<SignedIn, ApiError> {
    let mut tx = pool.begin().await?;
    let signed_in = open_session(&mut tx, user_id, device).await?;
    tx.commit().await?;
    Ok(signed_in)
}

async fn open_session(
    db: &mut PgConnection,
    user_id: uuid::Uuid,
    device: DeviceDetails<'_>,
) -> Result<SignedIn, ApiError> {
    let access_token = security::new_token()?;
    let refresh_token = security::new_token()?;

    let device_id = sessions::upsert_device(db, user_id, &device).await?;
    // A device has one session at a time.
    sessions::revoke_device(&mut *db, user_id, device_id).await?;
    sessions::tidy(db, user_id, device_id).await?;
    let session_id =
        sessions::create(db, user_id, device_id, &security::token_hash(&access_token)).await?;
    sessions::add_refresh_token(db, session_id, &security::token_hash(&refresh_token)).await?;

    Ok(SignedIn {
        access_token,
        refresh_token,
        device_id,
        user: users::get(db, user_id).await?,
    })
}

/// Swaps a refresh token for a new pair. Using an old one signs the device out.
pub async fn refresh(pool: &PgPool, presented: &str) -> Result<SignedIn, ApiError> {
    let hash = security::token_hash(presented);
    let mut tx = pool.begin().await?;
    let token = sessions::lock_refresh_token(&mut tx, &hash)
        .await?
        .ok_or(ApiError::NotSignedIn)?;

    match token.state {
        TokenState::Fresh => sessions::mark_used(&mut tx, &hash).await?,
        TokenState::JustReplaced => {
            sessions::drop_unused_tokens(&mut tx, token.session_id).await?;
        }
        TokenState::Reused => {
            sessions::revoke(&mut *tx, token.session_id).await?;
            tx.commit().await?;
            tracing::warn!(session_id = %token.session_id, "refresh token reused; session revoked");
            return Err(ApiError::NotSignedIn);
        }
        TokenState::Dead => return Err(ApiError::NotSignedIn),
    }

    let access_token = security::new_token()?;
    let refresh_token = security::new_token()?;
    sessions::renew(
        &mut tx,
        token.session_id,
        &security::token_hash(&access_token),
    )
    .await?;
    sessions::add_refresh_token(
        &mut tx,
        token.session_id,
        &security::token_hash(&refresh_token),
    )
    .await?;
    let user = users::get(&mut *tx, token.user_id).await?;
    tx.commit().await?;

    Ok(SignedIn {
        access_token,
        refresh_token,
        device_id: token.device_id,
        user,
    })
}

/// Stores a new password and signs out every other device.
pub async fn change_password(
    pool: &PgPool,
    user_id: uuid::Uuid,
    keep_session: Option<uuid::Uuid>,
    new_hash: &str,
) -> Result<(), ApiError> {
    let mut tx = pool.begin().await?;
    users::set_password_hash(&mut *tx, user_id, new_hash).await?;
    sessions::revoke_all(&mut *tx, user_id, keep_session).await?;
    tx.commit().await?;
    Ok(())
}

/// For `momentum-server reset-password`: there is no email, so recovery is done
/// by whoever runs the server. Returns the temporary password.
pub async fn reset_password(pool: &PgPool, email: &str) -> Result<Option<String>, ApiError> {
    let Some((user_id, _)) = users::credentials(pool, email).await? else {
        return Ok(None);
    };
    let temporary: String = security::new_token()?.chars().take(20).collect();
    let hash = security::hash_password(temporary.clone()).await?;
    change_password(pool, user_id, None, &hash).await?;
    Ok(Some(temporary))
}
