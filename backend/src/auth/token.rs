use chrono::{Duration, Utc};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode as decode_jwt, encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::ApiError;

/// JWT claims. `sub` is `user:<id>` for login sessions and
/// `client:<client_id>` for tokens issued by POST /oauth/token.
/// `jti` identifies the session row so logout can revoke the token.
#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub jti: String,
    pub iat: i64,
    pub exp: i64,
}

/// Signs a new token. Returns the token and its lifetime in seconds.
pub fn issue(
    secret: &str,
    subject: String,
    jti: Uuid,
    ttl_secs: i64,
) -> Result<(String, i64), ApiError> {
    let now = Utc::now();
    let claims = Claims {
        sub: subject,
        jti: jti.to_string(),
        iat: now.timestamp(),
        exp: (now + Duration::seconds(ttl_secs)).timestamp(),
    };
    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|err| {
        tracing::error!(error = %err, "token signing failed");
        ApiError::Internal
    })?;
    Ok((token, ttl_secs))
}

/// Verifies a token's signature and expiry. Any failure maps to 401.
pub fn decode(secret: &str, token: &str) -> Result<Claims, ApiError> {
    decode_jwt::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(|_| ApiError::Unauthorized)
}
