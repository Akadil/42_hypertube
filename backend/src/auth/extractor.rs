use std::{convert::Infallible, net::IpAddr};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{header, request::Parts},
};
use uuid::Uuid;

use crate::{
    auth::{session, token},
    error::ApiError,
    state::AppState,
};

/// Who is calling: a logged-in user or an API client that used
/// POST /oauth/token with client credentials.
#[derive(Debug, Clone)]
pub enum Subject {
    User(i64),
    Client(String),
}

/// Authenticated caller. Read-only endpoints accept both subjects.
#[derive(Debug, Clone)]
pub struct Auth {
    pub subject: Subject,
    pub jti: Uuid,
}

/// Authenticated user. Endpoints that act on a user's behalf require this.
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: i64,
    pub jti: Uuid,
}

/// Optional authentication for public routes like the front page. No header
/// means anonymous; a present but invalid header is rejected with 401.
#[derive(Debug, Clone)]
pub struct MaybeAuth(pub Option<Auth>);

impl FromRequestParts<AppState> for MaybeAuth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if parts.headers.get(header::AUTHORIZATION).is_none() {
            return Ok(MaybeAuth(None));
        }
        Auth::from_request_parts(parts, state)
            .await
            .map(|auth| MaybeAuth(Some(auth)))
    }
}

/// Client IP when the server runs with connect info, for rate limiting.
/// Never fails: tests run without connect info.
#[derive(Debug, Clone, Copy)]
pub struct PeerIp(pub Option<IpAddr>);

impl FromRequestParts<AppState> for PeerIp {
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        _state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let ip = parts
            .extensions
            .get::<ConnectInfo<std::net::SocketAddr>>()
            .map(|connect_info| connect_info.0.ip());
        Ok(PeerIp(ip))
    }
}

fn bearer_token(parts: &Parts) -> Result<String, ApiError> {
    let header = parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .ok_or(ApiError::Unauthorized)?;
    let (scheme, token) = header.split_once(' ').ok_or(ApiError::Unauthorized)?;
    if !scheme.eq_ignore_ascii_case("bearer") || token.is_empty() {
        return Err(ApiError::Unauthorized);
    }
    Ok(token.to_string())
}

impl FromRequestParts<AppState> for Auth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token(parts)?;
        let claims = token::decode(&state.config.session_secret, &token)?;
        let jti = Uuid::parse_str(&claims.jti).map_err(|_| ApiError::Unauthorized)?;

        let subject = if let Some(id) = claims.sub.strip_prefix("user:") {
            let id: i64 = id.parse().map_err(|_| ApiError::Unauthorized)?;
            // User sessions must still exist and be active server side,
            // so logout actually invalidates the token.
            if !session::is_active(&state.pool, jti, id).await? {
                return Err(ApiError::Unauthorized);
            }
            Subject::User(id)
        } else if let Some(client) = claims.sub.strip_prefix("client:") {
            Subject::Client(client.to_string())
        } else {
            return Err(ApiError::Unauthorized);
        };

        Ok(Auth { subject, jti })
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth = Auth::from_request_parts(parts, state).await?;
        match auth.subject {
            Subject::User(id) => Ok(AuthUser { id, jti: auth.jti }),
            // A client-credentials token is not a user and owns nothing.
            Subject::Client(_) => Err(ApiError::Forbidden),
        }
    }
}
