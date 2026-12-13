use std::time::Duration as StdDuration;

use axum::{
    extract::State,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{Duration, Utc};
use serde::Deserialize;
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::{
    auth::{handlers, validate},
    config::Config,
    error::{ApiError, ApiResult},
    extract::{ApiPath, ApiQuery},
    state::AppState,
    users::{
        model::{NewUser, User},
        repo,
    },
};

const OAUTH_HTTP_TIMEOUT: StdDuration = StdDuration::from_secs(15);

/// The providers we support. The subject requires 42 plus one more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    FortyTwo,
    Github,
}

impl Provider {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "42" => Some(Provider::FortyTwo),
            "github" => Some(Provider::Github),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Provider::FortyTwo => "42",
            Provider::Github => "github",
        }
    }
}

/// Provider specific endpoints and credentials.
struct ProviderConfig {
    client_id: String,
    client_secret: String,
    redirect_uri: String,
    authorize_url: &'static str,
    token_url: &'static str,
    scope: &'static str,
}

fn provider_config(config: &Config, provider: Provider) -> Option<ProviderConfig> {
    match provider {
        Provider::FortyTwo => Some(ProviderConfig {
            client_id: config.fortytwo_client_id.clone()?,
            client_secret: config.fortytwo_client_secret.clone()?,
            redirect_uri: config.fortytwo_redirect_uri.clone(),
            authorize_url: "https://api.intra.42.fr/oauth/authorize",
            token_url: "https://api.intra.42.fr/oauth/token",
            scope: "public",
        }),
        Provider::Github => Some(ProviderConfig {
            client_id: config.github_client_id.clone()?,
            client_secret: config.github_client_secret.clone()?,
            redirect_uri: config.github_redirect_uri.clone(),
            authorize_url: "https://github.com/login/oauth/authorize",
            token_url: "https://github.com/login/oauth/access_token",
            scope: "read:user user:email",
        }),
    }
}

#[derive(Debug, Deserialize)]
pub struct CallbackQuery {
    pub code: String,
    pub state: String,
}

/// Normalized profile fetched from the provider after the code exchange.
struct OAuthProfile {
    provider_user_id: String,
    username: String,
    email: String,
    first_name: String,
    last_name: String,
    picture_url: Option<String>,
}

/// A 302 redirect, as openapi.yaml requires for the OAuth routes.
fn redirect_302(location: String) -> Response {
    (StatusCode::FOUND, [(header::LOCATION, location)]).into_response()
}

/// GET /auth/oauth/{provider}: stores a fresh CSRF state and redirects the
/// browser to the provider's authorization page.
pub async fn start(
    ApiPath(name): ApiPath<String>,
    State(state): State<AppState>,
) -> ApiResult<Response> {
    let provider = Provider::parse(&name)
        .ok_or_else(|| ApiError::NotFound(format!("unknown oauth provider: {name}")))?;
    let cfg = provider_config(&state.config, provider)
        .ok_or_else(|| ApiError::NotFound(format!("oauth provider not configured: {name}")))?;

    sqlx::query("DELETE FROM oauth_states WHERE expires_at < now()")
        .execute(&state.pool)
        .await?;
    let state_param = Uuid::new_v4().to_string();
    let expires_at = Utc::now() + Duration::minutes(10);
    sqlx::query("INSERT INTO oauth_states (state, provider, expires_at) VALUES ($1, $2, $3)")
        .bind(&state_param)
        .bind(provider.as_str())
        .bind(expires_at)
        .execute(&state.pool)
        .await?;

    let url = reqwest::Url::parse_with_params(
        cfg.authorize_url,
        &[
            ("client_id", cfg.client_id.as_str()),
            ("redirect_uri", cfg.redirect_uri.as_str()),
            ("response_type", "code"),
            ("scope", cfg.scope),
            ("state", state_param.as_str()),
        ],
    )
    .map_err(|err| {
        tracing::error!(error = %err, "could not build authorize url");
        ApiError::Internal
    })?;
    Ok(redirect_302(url.to_string()))
}

/// GET /auth/oauth/{provider}/callback: checks the state, exchanges the
/// code for an access token, fetches the profile, finds or creates the
/// local user, then redirects to the frontend with a session token.
pub async fn callback(
    ApiPath(name): ApiPath<String>,
    ApiQuery(query): ApiQuery<CallbackQuery>,
    State(state): State<AppState>,
) -> ApiResult<Response> {
    let provider = Provider::parse(&name)
        .ok_or_else(|| ApiError::NotFound(format!("unknown oauth provider: {name}")))?;
    let cfg = provider_config(&state.config, provider)
        .ok_or_else(|| ApiError::NotFound(format!("oauth provider not configured: {name}")))?;

    if query.code.is_empty()
        || query.state.is_empty()
        || !validate::no_control_chars(&query.state)
        || !validate::no_control_chars(&query.code)
    {
        return Err(ApiError::BadRequest(
            "invalid or expired oauth state".to_string(),
        ));
    }

    // The state is deleted on use, so it cannot be replayed.
    let used: Option<(String,)> = sqlx::query_as(
        "DELETE FROM oauth_states WHERE state = $1 AND provider = $2 AND expires_at > now()
         RETURNING state",
    )
    .bind(&query.state)
    .bind(provider.as_str())
    .fetch_optional(&state.pool)
    .await?;
    if used.is_none() {
        return Err(ApiError::BadRequest(
            "invalid or expired oauth state".to_string(),
        ));
    }

    let profile = exchange_code(&cfg, provider, &query.code).await?;
    let user = find_or_create_user(&state, provider.as_str(), &profile).await?;
    let (token, _) = handlers::issue_user_token(&state, user.id).await?;
    let frontend = state.config.frontend_url.trim_end_matches('/');
    let target = format!("{frontend}/auth/callback?token={token}");
    Ok(redirect_302(target))
}

/// Extracts a non-empty string or integer id from a provider JSON object.
fn json_id(value: &serde_json::Value) -> Option<String> {
    if let Some(n) = value.as_i64() {
        Some(n.to_string())
    } else if let Some(n) = value.as_u64() {
        Some(n.to_string())
    } else {
        value
            .as_str()
            .filter(|s| !s.is_empty() && validate::no_control_chars(s))
            .map(str::to_string)
    }
}

/// Picks a verified email from GitHub's `/user/emails` payload, preferring
/// the primary verified address. Rejects unverified emails so an attacker
/// cannot hijack an existing local account by email matching.
fn pick_verified_github_email(emails: &[serde_json::Value]) -> Option<String> {
    let primary_verified = emails.iter().find(|entry| {
        entry["primary"].as_bool() == Some(true) && entry["verified"].as_bool() == Some(true)
    });
    let any_verified = emails
        .iter()
        .find(|entry| entry["verified"].as_bool() == Some(true));
    primary_verified
        .or(any_verified)
        .and_then(|entry| entry["email"].as_str())
        .filter(|email| !email.is_empty() && validate::no_control_chars(email))
        .map(|email| email.trim().to_ascii_lowercase())
}

fn sanitize_profile_name(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>'))
        .take(validate::NAME_MAX)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Normalizes a provider login into the allowed username character set and
/// length bounds (3..=32).
fn sanitize_username_base(raw: &str) -> String {
    let mut cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        .take(validate::USERNAME_MAX)
        .collect();
    if cleaned.len() < validate::USERNAME_MIN {
        cleaned = format!("user_{cleaned}");
        if cleaned.len() < validate::USERNAME_MIN {
            cleaned = "user".to_string();
        }
    }
    cleaned
}

fn safe_picture_url(raw: Option<&str>) -> Option<String> {
    let url = raw?.trim();
    if url.is_empty() || url.len() > validate::MAX_URL_LEN || !validate::no_control_chars(url) {
        return None;
    }
    let parsed = reqwest::Url::parse(url).ok()?;
    matches!(parsed.scheme(), "http" | "https").then(|| url.to_string())
}

/// Exchanges the authorization code and fetches the normalized profile.
async fn exchange_code(
    cfg: &ProviderConfig,
    provider: Provider,
    code: &str,
) -> Result<OAuthProfile, ApiError> {
    let client = reqwest::Client::builder()
        .timeout(OAUTH_HTTP_TIMEOUT)
        .build()
        .map_err(|err| {
            tracing::error!(error = %err, "could not build oauth http client");
            ApiError::Internal
        })?;
    let token_resp = client
        .post(cfg.token_url)
        .header("accept", "application/json")
        .json(&serde_json::json!({
            "grant_type": "authorization_code",
            "client_id": cfg.client_id,
            "client_secret": cfg.client_secret,
            "code": code,
            "redirect_uri": cfg.redirect_uri,
        }))
        .send()
        .await
        .and_then(|resp| resp.error_for_status())
        .map_err(|err| {
            tracing::error!(error = %err, "oauth token exchange failed");
            ApiError::Unauthorized
        })?;
    let token_body: serde_json::Value = token_resp.json().await.map_err(|err| {
        tracing::error!(error = %err, "oauth token response was not json");
        ApiError::Unauthorized
    })?;
    let access_token = token_body["access_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(ApiError::Unauthorized)?
        .to_string();

    match provider {
        Provider::FortyTwo => {
            let me: serde_json::Value = client
                .get("https://api.intra.42.fr/v2/me")
                .bearer_auth(&access_token)
                .send()
                .await
                .and_then(|resp| resp.error_for_status())
                .map_err(|_| ApiError::Unauthorized)?
                .json()
                .await
                .map_err(|_| ApiError::Unauthorized)?;
            let provider_user_id = json_id(&me["id"]).ok_or(ApiError::Unauthorized)?;
            let email = me["email"]
                .as_str()
                .filter(|email| !email.is_empty() && validate::no_control_chars(email))
                .ok_or(ApiError::Unauthorized)?
                .trim()
                .to_ascii_lowercase();
            let first_name = sanitize_profile_name(me["first_name"].as_str().unwrap_or(""));
            let last_name = sanitize_profile_name(me["last_name"].as_str().unwrap_or(""));
            Ok(OAuthProfile {
                provider_user_id,
                username: me["login"].as_str().unwrap_or("user").to_string(),
                email,
                first_name,
                last_name,
                picture_url: safe_picture_url(me["image"]["link"].as_str()),
            })
        }
        Provider::Github => {
            let user: serde_json::Value = client
                .get("https://api.github.com/user")
                .header("accept", "application/vnd.github+json")
                .header("user-agent", "hypertube")
                .bearer_auth(&access_token)
                .send()
                .await
                .and_then(|resp| resp.error_for_status())
                .map_err(|_| ApiError::Unauthorized)?
                .json()
                .await
                .map_err(|_| ApiError::Unauthorized)?;
            let provider_user_id = json_id(&user["id"]).ok_or(ApiError::Unauthorized)?;
            // Always fetch /user/emails so we only trust a verified address.
            let emails: Vec<serde_json::Value> = client
                .get("https://api.github.com/user/emails")
                .header("accept", "application/vnd.github+json")
                .header("user-agent", "hypertube")
                .bearer_auth(&access_token)
                .send()
                .await
                .and_then(|resp| resp.error_for_status())
                .map_err(|_| ApiError::Unauthorized)?
                .json()
                .await
                .map_err(|_| ApiError::Unauthorized)?;
            let email = pick_verified_github_email(&emails).ok_or(ApiError::Unauthorized)?;
            let name = sanitize_profile_name(user["name"].as_str().unwrap_or(""));
            let (first_name, last_name) = match name.split_once(' ') {
                Some((first, last)) => (first.to_string(), last.trim().to_string()),
                None => (name, String::new()),
            };
            Ok(OAuthProfile {
                provider_user_id,
                username: user["login"].as_str().unwrap_or("user").to_string(),
                email,
                first_name,
                last_name,
                picture_url: safe_picture_url(user["avatar_url"].as_str()),
            })
        }
    }
}

/// Finds the user linked to this OAuth identity, links the identity to an
/// existing account with the same email, or creates a new account.
async fn find_or_create_user(
    state: &AppState,
    provider: &str,
    profile: &OAuthProfile,
) -> Result<User, ApiError> {
    let identity: Option<(i64,)> = sqlx::query_as(
        "SELECT user_id FROM oauth_identities WHERE provider = $1 AND provider_user_id = $2",
    )
    .bind(provider)
    .bind(&profile.provider_user_id)
    .fetch_optional(&state.pool)
    .await?;
    if let Some((user_id,)) = identity {
        return repo::by_id(&state.pool, user_id)
            .await?
            .ok_or_else(|| ApiError::NotFound("user no longer exists".to_string()));
    }

    if let Some(user) = repo::by_email(&state.pool, &profile.email).await? {
        link_identity(&state.pool, user.id, provider, &profile.provider_user_id).await?;
        return Ok(user);
    }

    let username = unique_username(&state.pool, &profile.username).await?;
    let new_user = NewUser {
        email: profile.email.clone(),
        username,
        password_hash: None,
        first_name: profile.first_name.clone(),
        last_name: profile.last_name.clone(),
        language: "en".to_string(),
    };

    let mut tx = state.pool.begin().await?;
    let mut user = repo::create(&mut *tx, &new_user).await.map_err(|err| {
        if repo::is_unique_violation(&err) {
            ApiError::Conflict("email or username already taken".to_string())
        } else {
            ApiError::from(err)
        }
    })?;
    if let Some(url) = &profile.picture_url {
        sqlx::query("UPDATE users SET profile_picture_url = $1 WHERE id = $2")
            .bind(url)
            .bind(user.id)
            .execute(&mut *tx)
            .await?;
        user.profile_picture_url = Some(url.clone());
    }
    link_identity(&mut *tx, user.id, provider, &profile.provider_user_id).await?;
    tx.commit().await?;
    Ok(user)
}

async fn link_identity<'e, E>(
    executor: E,
    user_id: i64,
    provider: &str,
    provider_user_id: &str,
) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query(
        "INSERT INTO oauth_identities (user_id, provider, provider_user_id) VALUES ($1, $2, $3)",
    )
    .bind(user_id)
    .bind(provider)
    .bind(provider_user_id)
    .execute(executor)
    .await?;
    Ok(())
}

/// Appends a short random hex suffix when the sanitized preferred username is
/// already taken, keeping the result within USERNAME_MAX (32 characters).
async fn unique_username(pool: &sqlx::PgPool, preferred: &str) -> Result<String, ApiError> {
    let base = sanitize_username_base(preferred);
    if repo::by_username(pool, &base).await?.is_none() {
        return Ok(base);
    }
    let prefix = &base[..base.len().min(validate::USERNAME_MAX - 9)];
    loop {
        let suffix = &Uuid::new_v4().simple().to_string()[..8];
        let candidate = format!("{prefix}-{suffix}");
        if repo::by_username(pool, &candidate).await?.is_none() {
            return Ok(candidate);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_id_rejects_null_and_empty() {
        assert_eq!(json_id(&serde_json::json!(42)), Some("42".to_string()));
        assert_eq!(json_id(&serde_json::json!("abc")), Some("abc".to_string()));
        assert_eq!(json_id(&serde_json::Value::Null), None);
        assert_eq!(json_id(&serde_json::json!("")), None);
        assert_eq!(json_id(&serde_json::json!(true)), None);
    }

    #[test]
    fn github_email_requires_verified() {
        let unverified = vec![serde_json::json!({
            "email": "victim@example.com",
            "primary": true,
            "verified": false
        })];
        assert_eq!(pick_verified_github_email(&unverified), None);

        let mixed = vec![
            serde_json::json!({
                "email": "unverified@example.com",
                "primary": true,
                "verified": false
            }),
            serde_json::json!({
                "email": "Real@Example.com",
                "primary": false,
                "verified": true
            }),
        ];
        assert_eq!(
            pick_verified_github_email(&mixed),
            Some("real@example.com".to_string())
        );
    }

    #[test]
    fn username_sanitization_stays_valid() {
        assert!(validate::valid_username(&sanitize_username_base("ab")));
        assert!(validate::valid_username(&sanitize_username_base(
            "very_long_github_username_that_exceeds_thirty_two_chars"
        )));
        assert!(validate::valid_username(&sanitize_username_base(
            "bad name!@#"
        )));
    }
}
