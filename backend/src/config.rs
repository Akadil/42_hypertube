use std::{env, net::IpAddr, str::FromStr};

use axum::http::HeaderValue;
use thiserror::Error;

/// Runtime configuration loaded from environment variables.
///
/// Real values live in a git-ignored `.env`. See `.env.example` for the
/// full list of keys. `Default` gives sane local values and is used by
/// tests that do not read the environment.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub host: IpAddr,
    pub port: u16,
    pub cors_allowed_origin: HeaderValue,
    pub storage_path: String,
    /// Secret used to sign bearer tokens (HMAC).
    pub session_secret: String,
    /// Lifetime of a login session token, in seconds.
    pub session_ttl_secs: i64,
    /// Lifetime of a password reset token, in seconds.
    pub reset_token_ttl_secs: i64,
    /// Public base URL of this server, used in emailed links.
    pub app_base_url: String,
    /// Frontend URL the OAuth callbacks redirect to.
    pub frontend_url: String,
    /// Client credentials accepted by POST /oauth/token.
    pub oauth_client_id: Option<String>,
    pub oauth_client_secret: Option<String>,
    /// 42 intra OAuth app.
    pub fortytwo_client_id: Option<String>,
    pub fortytwo_client_secret: Option<String>,
    pub fortytwo_redirect_uri: String,
    /// GitHub OAuth app (second provider).
    pub github_client_id: Option<String>,
    pub github_client_secret: Option<String>,
    pub github_redirect_uri: String,
    /// Movie metadata enrichment keys.
    pub tmdb_api_key: Option<String>,
    pub omdb_api_key: Option<String>,
    /// SMTP settings. When `smtp_host` is empty, emails are logged instead
    /// of sent, which is the local development default.
    pub smtp_host: Option<String>,
    pub smtp_port: u16,
    pub smtp_user: Option<String>,
    pub smtp_password: Option<String>,
    pub smtp_from: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            database_url: "postgres://postgres@127.0.0.1:5432/hypertube".to_string(),
            host: IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
            port: 3000,
            cors_allowed_origin: HeaderValue::from_static("http://localhost:5173"),
            storage_path: "./storage/movies".to_string(),
            session_secret: "dev-only-secret".to_string(),
            session_ttl_secs: 7 * 24 * 3600,
            reset_token_ttl_secs: 3600,
            app_base_url: "http://localhost:3000".to_string(),
            frontend_url: "http://localhost:5173".to_string(),
            oauth_client_id: None,
            oauth_client_secret: None,
            fortytwo_client_id: None,
            fortytwo_client_secret: None,
            fortytwo_redirect_uri: "http://localhost:3000/auth/oauth/42/callback".to_string(),
            github_client_id: None,
            github_client_secret: None,
            github_redirect_uri: "http://localhost:3000/auth/oauth/github/callback".to_string(),
            tmdb_api_key: None,
            omdb_api_key: None,
            smtp_host: None,
            smtp_port: 587,
            smtp_user: None,
            smtp_password: None,
            smtp_from: "hypertube@example.com".to_string(),
        }
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing required environment variable {0}")]
    Missing(String),
    #[error("invalid value for {name}: \"{value}\" ({reason})")]
    Invalid {
        name: String,
        value: String,
        reason: String,
    },
}

impl Config {
    /// Reads every setting from the environment, failing fast with a
    /// clear message when a required value is missing or malformed.
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            database_url: required("DATABASE_URL")?,
            host: parse("HOST", "127.0.0.1")?,
            port: parse("PORT", "3000")?,
            cors_allowed_origin: parse("CORS_ALLOWED_ORIGIN", "http://localhost:5173")?,
            storage_path: env::var("STORAGE_PATH")
                .unwrap_or_else(|_| "./storage/movies".to_string()),
            session_secret: required("SESSION_SECRET")?,
            session_ttl_secs: parse("SESSION_TTL_SECS", "604800")?,
            reset_token_ttl_secs: parse("RESET_TOKEN_TTL_SECS", "3600")?,
            app_base_url: env::var("APP_BASE_URL")
                .unwrap_or_else(|_| "http://localhost:3000".to_string()),
            frontend_url: env::var("FRONTEND_URL")
                .unwrap_or_else(|_| "http://localhost:5173".to_string()),
            oauth_client_id: optional("OAUTH_CLIENT_ID"),
            oauth_client_secret: optional("OAUTH_CLIENT_SECRET"),
            fortytwo_client_id: optional("FORTYTWO_CLIENT_ID"),
            fortytwo_client_secret: optional("FORTYTWO_CLIENT_SECRET"),
            fortytwo_redirect_uri: env::var("FORTYTWO_REDIRECT_URI")
                .unwrap_or_else(|_| "http://localhost:3000/auth/oauth/42/callback".to_string()),
            github_client_id: optional("GITHUB_CLIENT_ID"),
            github_client_secret: optional("GITHUB_CLIENT_SECRET"),
            github_redirect_uri: env::var("GITHUB_REDIRECT_URI")
                .unwrap_or_else(|_| "http://localhost:3000/auth/oauth/github/callback".to_string()),
            tmdb_api_key: optional("TMDB_API_KEY"),
            omdb_api_key: optional("OMDB_API_KEY"),
            smtp_host: optional("SMTP_HOST"),
            smtp_port: parse("SMTP_PORT", "587")?,
            smtp_user: optional("SMTP_USER"),
            smtp_password: optional("SMTP_PASSWORD"),
            smtp_from: env::var("SMTP_FROM")
                .unwrap_or_else(|_| "hypertube@example.com".to_string()),
        })
    }
}

fn required(name: &str) -> Result<String, ConfigError> {
    env::var(name).map_err(|_| ConfigError::Missing(name.to_string()))
}

fn optional(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

fn parse<T>(name: &str, default: &str) -> Result<T, ConfigError>
where
    T: FromStr,
    T::Err: std::fmt::Display,
{
    let raw = env::var(name).unwrap_or_else(|_| default.to_string());
    raw.parse::<T>().map_err(|err| ConfigError::Invalid {
        name: name.to_string(),
        value: raw.clone(),
        reason: err.to_string(),
    })
}
