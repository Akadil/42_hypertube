use axum::{
    extract::{Request, State},
    http::header,
    Json,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    auth::token,
    error::{ApiError, ApiResult},
    state::AppState,
};

/// Maximum size of a token request body.
const TOKEN_BODY_LIMIT: usize = 64 * 1024;

#[derive(Deserialize)]
pub struct TokenRequest {
    pub grant_type: String,
    pub client_id: String,
    pub client_secret: String,
}

#[derive(Debug, Serialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: i64,
}

/// POST /oauth/token: OAuth2 client credentials grant. Accepts the body
/// as JSON or as application/x-www-form-urlencoded, per openapi.yaml.
pub async fn issue(State(state): State<AppState>, req: Request) -> ApiResult<Json<TokenResponse>> {
    let content_type = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = axum::body::to_bytes(req.into_body(), TOKEN_BODY_LIMIT)
        .await
        .map_err(|_| ApiError::BadRequest("could not read request body".to_string()))?;

    let parsed: TokenRequest = if content_type
        .to_ascii_lowercase()
        .contains("application/x-www-form-urlencoded")
    {
        serde_urlencoded::from_bytes(&bytes)
            .map_err(|_| ApiError::BadRequest("malformed form body".to_string()))?
    } else {
        serde_json::from_slice(&bytes)
            .map_err(|_| ApiError::BadRequest("malformed json body".to_string()))?
    };

    if parsed.grant_type != "client_credentials" {
        return Err(ApiError::BadRequest(format!(
            "unsupported grant_type: {}",
            parsed.grant_type
        )));
    }
    let valid = match (
        state.config.oauth_client_id.as_deref(),
        state.config.oauth_client_secret.as_deref(),
    ) {
        (Some(expected_id), Some(expected_secret)) => {
            constant_time_eq(expected_id, &parsed.client_id)
                & constant_time_eq(expected_secret, &parsed.client_secret)
        }
        _ => false,
    };
    if !valid {
        return Err(ApiError::Unauthorized);
    }

    // Client tokens are not tied to a session row: they are bearer tokens
    // for read access to the REST API, validated by signature and expiry.
    let (access_token, expires_in) = token::issue(
        &state.config.session_secret,
        format!("client:{}", parsed.client_id),
        Uuid::new_v4(),
        state.config.session_ttl_secs,
    )?;
    Ok(Json(TokenResponse {
        access_token,
        token_type: "Bearer".to_string(),
        expires_in,
    }))
}

/// Compares two secret strings in constant time by comparing their SHA-256
/// digests, avoiding both byte-by-byte and length timing leaks.
fn constant_time_eq(a: &str, b: &str) -> bool {
    let digest_a = Sha256::digest(a.as_bytes());
    let digest_b = Sha256::digest(b.as_bytes());
    let mut diff = 0u8;
    for (x, y) in digest_a.iter().zip(digest_b.iter()) {
        diff |= x ^ y;
    }
    std::hint::black_box(diff) == 0
}
