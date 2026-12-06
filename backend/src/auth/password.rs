use std::sync::OnceLock;

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, SaltString},
    Argon2, PasswordHasher, PasswordVerifier,
};

use crate::error::ApiError;

static DUMMY_HASH: OnceLock<String> = OnceLock::new();

/// Hashes a plain text password with Argon2id and a random salt.
/// The result is a PHC string that embeds the salt and parameters.
pub fn hash_password(password: &str) -> Result<String, ApiError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|err| {
            tracing::error!(error = %err, "password hashing failed");
            ApiError::Internal
        })
}

/// Checks a plain text password against a stored PHC hash.
/// Returns false for malformed hashes instead of failing.
pub fn verify_password(hash: &str, password: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

/// Runs `hash_password` on Tokio's blocking pool so Argon2 does not stall
/// async worker threads.
pub async fn hash_password_async(password: String) -> Result<String, ApiError> {
    tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "password hashing task failed");
            ApiError::Internal
        })?
}

/// Runs `verify_password` on Tokio's blocking pool.
pub async fn verify_password_async(hash: String, password: String) -> Result<bool, ApiError> {
    tokio::task::spawn_blocking(move || verify_password(&hash, &password))
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "password verification task failed");
            ApiError::Internal
        })
}

/// Performs a dummy Argon2 verification on unknown or passwordless accounts so
/// failed logins do not leak account existence via response timing.
pub async fn verify_dummy_async(password: String) {
    let _ = tokio::task::spawn_blocking(move || {
        let dummy = DUMMY_HASH
            .get_or_init(|| hash_password("hypertube-dummy-password").unwrap_or_default());
        let _ = verify_password(dummy, &password);
    })
    .await;
}
