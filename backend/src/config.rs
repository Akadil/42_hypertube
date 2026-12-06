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
}

impl Default for Config {
    fn default() -> Self {
        Self {
            database_url: "postgres://postgres@127.0.0.1:5432/hypertube".to_string(),
            host: IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
            port: 3000,
            cors_allowed_origin: HeaderValue::from_static("http://localhost:5173"),
            storage_path: "./storage/movies".to_string(),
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
    /// clear message when a value is missing or malformed.
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            database_url: required("DATABASE_URL")?,
            host: parse("HOST", "127.0.0.1")?,
            port: parse("PORT", "3000")?,
            cors_allowed_origin: parse("CORS_ALLOWED_ORIGIN", "http://localhost:5173")?,
            storage_path: env::var("STORAGE_PATH")
                .unwrap_or_else(|_| "./storage/movies".to_string()),
        })
    }
}

fn required(name: &str) -> Result<String, ConfigError> {
    env::var(name).map_err(|_| ConfigError::Missing(name.to_string()))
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
