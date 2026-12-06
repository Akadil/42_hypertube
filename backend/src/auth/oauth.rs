use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{Duration, Utc};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    auth::handlers,
    config::Config,
    error::{ApiError, ApiResult},
    state::AppState,
    users::{model::NewUser, model::User, repo},
};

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
pub async fn start(Path(name): Path<String>, State(state): State<AppState>) -> ApiResult<Response> {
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
    Path(name): Path<String>,
    Query(query): Query<CallbackQuery>,
    State(state): State<AppState>,
) -> ApiResult<Response> {
    let provider = Provider::parse(&name)
        .ok_or_else(|| ApiError::NotFound(format!("unknown oauth provider: {name}")))?;
    let cfg = provider_config(&state.config, provider)
        .ok_or_else(|| ApiError::NotFound(format!("oauth provider not configured: {name}")))?;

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
    let target = format!("{}/auth/callback?token={token}", state.config.frontend_url);
    Ok(redirect_302(target))
}

/// Exchanges the authorization code and fetches the normalized profile.
async fn exchange_code(
    cfg: &ProviderConfig,
    provider: Provider,
    code: &str,
) -> Result<OAuthProfile, ApiError> {
    let client = reqwest::Client::new();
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
            let first_name = me["first_name"].as_str().unwrap_or("").to_string();
            let last_name = me["last_name"].as_str().unwrap_or("").to_string();
            Ok(OAuthProfile {
                provider_user_id: me["id"].to_string(),
                username: me["login"].as_str().unwrap_or("user").to_string(),
                email: me["email"]
                    .as_str()
                    .ok_or(ApiError::Unauthorized)?
                    .to_string(),
                first_name,
                last_name,
                picture_url: me["image"]["link"].as_str().map(str::to_string),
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
            // GitHub emails can be private, so fetch the primary address.
            let email = match user["email"].as_str() {
                Some(email) if !email.is_empty() => email.to_string(),
                _ => {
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
                    emails
                        .iter()
                        .find(|entry| entry["primary"].as_bool() == Some(true))
                        .and_then(|entry| entry["email"].as_str())
                        .ok_or(ApiError::Unauthorized)?
                        .to_string()
                }
            };
            let name = user["name"].as_str().unwrap_or("");
            let (first_name, last_name) = match name.split_once(' ') {
                Some((first, last)) => (first.to_string(), last.to_string()),
                None => (name.to_string(), String::new()),
            };
            Ok(OAuthProfile {
                provider_user_id: user["id"].to_string(),
                username: user["login"].as_str().unwrap_or("user").to_string(),
                email,
                first_name,
                last_name,
                picture_url: user["avatar_url"].as_str().map(str::to_string),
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
    let user = repo::create(&state.pool, &new_user).await.map_err(|err| {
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
            .execute(&state.pool)
            .await?;
    }
    link_identity(&state.pool, user.id, provider, &profile.provider_user_id).await?;
    Ok(user)
}

async fn link_identity(
    pool: &sqlx::PgPool,
    user_id: i64,
    provider: &str,
    provider_user_id: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO oauth_identities (user_id, provider, provider_user_id) VALUES ($1, $2, $3)",
    )
    .bind(user_id)
    .bind(provider)
    .bind(provider_user_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Appends the provider user id when the preferred username is taken.
async fn unique_username(pool: &sqlx::PgPool, preferred: &str) -> Result<String, ApiError> {
    if repo::by_username(pool, preferred).await?.is_none() {
        return Ok(preferred.to_string());
    }
    let mut candidate = format!("{preferred}-{}", Uuid::new_v4().simple());
    while repo::by_username(pool, &candidate).await?.is_some() {
        candidate = format!("{preferred}-{}", Uuid::new_v4().simple());
    }
    Ok(candidate)
}
