//! What handlers ask for from a request.

use std::net::{IpAddr, SocketAddr};

use axum::{
    Json,
    body::Bytes,
    extract::{ConnectInfo, FromRequest, FromRequestParts, Request},
    http::{header, request::Parts},
};
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{AppState, db, error::ApiError, security};

/// A JSON body, with failures reported as problem documents.
pub struct ValidJson<T>(pub T);

impl<T: DeserializeOwned> FromRequest<AppState> for ValidJson<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &AppState) -> Result<Self, Self::Rejection> {
        Json::<T>::from_request(request, state)
            .await
            .map(|Json(value)| Self(value))
            .map_err(|_| ApiError::BadRequest)
    }
}

/// Identifies one write, so that repeating it has no further effect.
pub struct Operation {
    pub id: Uuid,
    /// Of the method, address and body: the same key must mean the same request.
    pub hash: Vec<u8>,
}

fn operation(parts: &Parts, body: &[u8]) -> Result<Operation, ApiError> {
    let id = parts
        .headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
        .ok_or(ApiError::MissingKey)?;
    let mut hash = Sha256::new();
    hash.update(parts.method.as_str());
    hash.update(b"\n");
    // With the query: it says which days a removal is about.
    hash.update(
        parts
            .uri
            .path_and_query()
            .map_or(parts.uri.path(), |target| target.as_str()),
    );
    hash.update(b"\n");
    hash.update(body);
    Ok(Operation {
        id,
        hash: hash.finalize().to_vec(),
    })
}

/// For writes without a body.
impl FromRequestParts<AppState> for Operation {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        _state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        operation(parts, &[])
    }
}

/// A JSON body together with its operation key.
pub struct Keyed<T> {
    pub op: Operation,
    pub body: T,
}

impl<T: DeserializeOwned> FromRequest<AppState> for Keyed<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &AppState) -> Result<Self, Self::Rejection> {
        let (parts, body) = request.into_parts();
        let bytes = Bytes::from_request(Request::from_parts(parts.clone(), body), state)
            .await
            .map_err(|_| ApiError::BadRequest)?;
        let op = operation(&parts, &bytes)?;
        let body = serde_json::from_slice(&bytes).map_err(|_| ApiError::BadRequest)?;
        Ok(Self { op, body })
    }
}

/// The signed-in caller. Adding this to a handler makes it require a token.
///
/// The user id always comes from here, never from the request body or path.
#[derive(Debug, Clone, Copy)]
pub struct Auth {
    pub user_id: Uuid,
    pub session_id: Uuid,
    pub device_id: Uuid,
}

impl FromRequestParts<AppState> for Auth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or(ApiError::NotSignedIn)?;
        db::sessions::authenticate(&state.pool, &security::token_hash(token))
            .await?
            .ok_or(ApiError::NotSignedIn)
    }
}

/// Where a request came from, used only for rate limiting.
pub struct ClientIp(pub String);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|info| info.0.ip().to_canonical());
        let header = |name: &str| parts.headers.get(name).and_then(|v| v.to_str().ok());
        let trusted = |ip: IpAddr| {
            state
                .auth
                .config
                .trusted_proxies
                .iter()
                .any(|net| net.contains(&ip))
        };

        let ip = client_ip(
            peer,
            header("cf-connecting-ip"),
            header("x-forwarded-for"),
            trusted,
        );
        Ok(Self(
            ip.map_or_else(|| "unknown".into(), |ip| ip.to_string()),
        ))
    }
}

/// Forwarding headers are believed only when a trusted proxy sent the request,
/// because anyone else can write whatever they like in them.
fn client_ip(
    peer: Option<IpAddr>,
    cloudflare: Option<&str>,
    forwarded_for: Option<&str>,
    trusted: impl Fn(IpAddr) -> bool,
) -> Option<IpAddr> {
    let peer = peer?;
    if !trusted(peer) {
        return Some(peer);
    }
    if let Some(ip) = cloudflare.and_then(|v| v.trim().parse().ok()) {
        return Some(ip);
    }
    // Each proxy appends to the list, so read from the right.
    forwarded_for
        .into_iter()
        .flat_map(|list| list.rsplit(','))
        .filter_map(|entry| entry.trim().parse::<IpAddr>().ok())
        .find(|ip| !trusted(*ip))
        .or(Some(peer))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn headers_from_strangers_are_ignored() {
        let found = client_ip(Some(ip("203.0.113.9")), Some("1.1.1.1"), None, |_| false);
        assert_eq!(found, Some(ip("203.0.113.9")));
    }

    #[test]
    fn a_trusted_proxy_can_name_the_client() {
        let proxy = ip("172.18.0.1");
        let trusted = |candidate: IpAddr| candidate == proxy;
        assert_eq!(
            client_ip(
                Some(proxy),
                None,
                Some("6.6.6.6, 198.51.100.7, 172.18.0.1"),
                trusted
            ),
            Some(ip("198.51.100.7"))
        );
        assert_eq!(
            client_ip(Some(proxy), Some("198.51.100.8"), None, trusted),
            Some(ip("198.51.100.8"))
        );
    }
}
