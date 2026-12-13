use std::{env, fmt, net::IpAddr, str::FromStr};

use axum::http::HeaderValue;
use thiserror::Error;

/// Runtime configuration loaded from environment variables.
///
/// Real values live in a git-ignored `.env`. See `.env.example` for the
/// full list of keys. `Default` gives sane local values and is used by
/// tests that do not read the environment.
#[derive(Clone)]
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

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &"[redacted]")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("cors_allowed_origin", &self.cors_allowed_origin)
            .field("storage_path", &self.storage_path)
            .field("session_secret", &"[redacted]")
            .field("session_ttl_secs", &self.session_ttl_secs)
            .field("reset_token_ttl_secs", &self.reset_token_ttl_secs)
            .field("app_base_url", &self.app_base_url)
            .field("frontend_url", &self.frontend_url)
            .field("oauth_client_id", &self.oauth_client_id)
            .field(
                "oauth_client_secret",
                &self.oauth_client_secret.as_ref().map(|_| "[redacted]"),
            )
            .field("fortytwo_client_id", &self.fortytwo_client_id)
            .field(
                "fortytwo_client_secret",
                &self.fortytwo_client_secret.as_ref().map(|_| "[redacted]"),
            )
            .field("fortytwo_redirect_uri", &self.fortytwo_redirect_uri)
            .field("github_client_id", &self.github_client_id)
            .field(
                "github_client_secret",
                &self.github_client_secret.as_ref().map(|_| "[redacted]"),
            )
            .field("github_redirect_uri", &self.github_redirect_uri)
            .field(
                "tmdb_api_key",
                &self.tmdb_api_key.as_ref().map(|_| "[redacted]"),
            )
            .field(
                "omdb_api_key",
                &self.omdb_api_key.as_ref().map(|_| "[redacted]"),
            )
            .field("smtp_host", &self.smtp_host)
            .field("smtp_port", &self.smtp_port)
            .field("smtp_user", &self.smtp_user)
            .field(
                "smtp_password",
                &self.smtp_password.as_ref().map(|_| "[redacted]"),
            )
            .field("smtp_from", &self.smtp_from)
            .finish()
    }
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
        Self::from_lookup(|name| env::var(name).ok())
    }

    fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let session_ttl_secs: i64 = parse(&get, "SESSION_TTL_SECS", "604800")?;
        if session_ttl_secs <= 0 {
            return Err(ConfigError::Invalid {
                name: "SESSION_TTL_SECS".to_string(),
                value: session_ttl_secs.to_string(),
                reason: "must be positive".to_string(),
            });
        }
        let reset_token_ttl_secs: i64 = parse(&get, "RESET_TOKEN_TTL_SECS", "3600")?;
        if reset_token_ttl_secs <= 0 {
            return Err(ConfigError::Invalid {
                name: "RESET_TOKEN_TTL_SECS".to_string(),
                value: reset_token_ttl_secs.to_string(),
                reason: "must be positive".to_string(),
            });
        }

        Ok(Self {
            database_url: required(&get, "DATABASE_URL")?,
            host: parse(&get, "HOST", "127.0.0.1")?,
            port: parse(&get, "PORT", "3000")?,
            cors_allowed_origin: parse(&get, "CORS_ALLOWED_ORIGIN", "http://localhost:5173")?,
            storage_path: optional(&get, "STORAGE_PATH")
                .unwrap_or_else(|| "./storage/movies".to_string()),
            session_secret: required(&get, "SESSION_SECRET")?,
            session_ttl_secs,
            reset_token_ttl_secs,
            app_base_url: optional(&get, "APP_BASE_URL")
                .unwrap_or_else(|| "http://localhost:3000".to_string()),
            frontend_url: optional(&get, "FRONTEND_URL")
                .unwrap_or_else(|| "http://localhost:5173".to_string()),
            oauth_client_id: optional(&get, "OAUTH_CLIENT_ID"),
            oauth_client_secret: optional(&get, "OAUTH_CLIENT_SECRET"),
            fortytwo_client_id: optional(&get, "FORTYTWO_CLIENT_ID"),
            fortytwo_client_secret: optional(&get, "FORTYTWO_CLIENT_SECRET"),
            fortytwo_redirect_uri: optional(&get, "FORTYTWO_REDIRECT_URI")
                .unwrap_or_else(|| "http://localhost:3000/auth/oauth/42/callback".to_string()),
            github_client_id: optional(&get, "GITHUB_CLIENT_ID"),
            github_client_secret: optional(&get, "GITHUB_CLIENT_SECRET"),
            github_redirect_uri: optional(&get, "GITHUB_REDIRECT_URI")
                .unwrap_or_else(|| "http://localhost:3000/auth/oauth/github/callback".to_string()),
            tmdb_api_key: optional(&get, "TMDB_API_KEY"),
            omdb_api_key: optional(&get, "OMDB_API_KEY"),
            smtp_host: optional(&get, "SMTP_HOST"),
            smtp_port: parse(&get, "SMTP_PORT", "587")?,
            smtp_user: optional(&get, "SMTP_USER"),
            smtp_password: optional(&get, "SMTP_PASSWORD"),
            smtp_from: optional(&get, "SMTP_FROM")
                .unwrap_or_else(|| "hypertube@example.com".to_string()),
        })
    }
}

fn required(get: &impl Fn(&str) -> Option<String>, name: &str) -> Result<String, ConfigError> {
    match get(name) {
        Some(value) if !value.trim().is_empty() => Ok(value),
        _ => Err(ConfigError::Missing(name.to_string())),
    }
}

fn optional(get: &impl Fn(&str) -> Option<String>, name: &str) -> Option<String> {
    get(name).filter(|value| !value.is_empty())
}

fn parse<T>(
    get: &impl Fn(&str) -> Option<String>,
    name: &str,
    default: &str,
) -> Result<T, ConfigError>
where
    T: FromStr,
    T::Err: std::fmt::Display,
{
    let raw = optional(get, name).unwrap_or_else(|| default.to_string());
    raw.parse::<T>().map_err(|err| ConfigError::Invalid {
        name: name.to_string(),
        value: raw.clone(),
        reason: err.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn debug_redacts_secrets() {
        let cfg = Config {
            database_url: "postgres://user:dbpass@localhost/db".to_string(),
            session_secret: "super-secret-signing-key".to_string(),
            oauth_client_secret: Some("oauth-secret-val".to_string()),
            smtp_password: Some("smtp-secret-val".to_string()),
            tmdb_api_key: Some("tmdb-key-val".to_string()),
            ..Config::default()
        };
        let rendered = format!("{cfg:?}");
        assert!(!rendered.contains("dbpass"));
        assert!(!rendered.contains("super-secret-signing-key"));
        assert!(!rendered.contains("oauth-secret-val"));
        assert!(!rendered.contains("smtp-secret-val"));
        assert!(!rendered.contains("tmdb-key-val"));
    }

    #[test]
    fn rejects_empty_required_and_non_positive_ttls() {
        let env: HashMap<&str, &str> = [
            ("DATABASE_URL", "postgres://postgres@localhost/hypertube"),
            ("SESSION_SECRET", "   "),
        ]
        .into_iter()
        .collect();
        assert!(matches!(
            Config::from_lookup(|k| env.get(k).map(|v| (*v).to_string())),
            Err(ConfigError::Missing(ref name)) if name == "SESSION_SECRET"
        ));

        let env: HashMap<&str, &str> = [
            ("DATABASE_URL", "postgres://postgres@localhost/hypertube"),
            ("SESSION_SECRET", "secret"),
            ("SESSION_TTL_SECS", "0"),
        ]
        .into_iter()
        .collect();
        assert!(matches!(
            Config::from_lookup(|k| env.get(k).map(|v| (*v).to_string())),
            Err(ConfigError::Invalid { ref name, .. }) if name == "SESSION_TTL_SECS"
        ));

        let env: HashMap<&str, &str> = [
            ("DATABASE_URL", "postgres://postgres@localhost/hypertube"),
            ("SESSION_SECRET", "secret"),
            ("PORT", ""),
        ]
        .into_iter()
        .collect();
        let cfg = Config::from_lookup(|k| env.get(k).map(|v| (*v).to_string())).unwrap();
        assert_eq!(cfg.port, 3000);
    }
}
