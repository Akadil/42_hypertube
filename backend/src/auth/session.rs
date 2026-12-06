use chrono::{DateTime, Duration, Utc};
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

/// Creates a session row for a user and returns its id and expiry.
pub async fn create(
    pool: &PgPool,
    user_id: i64,
    ttl_secs: i64,
) -> Result<(Uuid, DateTime<Utc>), sqlx::Error> {
    let id = Uuid::new_v4();
    let expires_at = Utc::now() + Duration::seconds(ttl_secs);
    sqlx::query("INSERT INTO sessions (id, user_id, expires_at) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(user_id)
        .bind(expires_at)
        .execute(pool)
        .await?;
    Ok((id, expires_at))
}

/// Revokes one session (logout).
pub async fn revoke(pool: &PgPool, session_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE sessions SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL")
        .bind(session_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Revokes every session of a user, e.g. after a password reset.
pub async fn revoke_all_for_user<'e, E>(executor: E, user_id: i64) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query("UPDATE sessions SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL")
        .bind(user_id)
        .execute(executor)
        .await?;
    Ok(())
}

/// Same as above, but keeps one session alive, e.g. the one used to change
/// the password.
pub async fn revoke_all_for_user_except<'e, E>(
    executor: E,
    user_id: i64,
    keep: Uuid,
) -> Result<(), sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query(
        "UPDATE sessions SET revoked_at = now()
         WHERE user_id = $1 AND revoked_at IS NULL AND id <> $2",
    )
    .bind(user_id)
    .bind(keep)
    .execute(executor)
    .await?;
    Ok(())
}

/// A session is usable while it exists for that user, is not revoked and not expired.
pub async fn is_active(pool: &PgPool, session_id: Uuid, user_id: i64) -> Result<bool, sqlx::Error> {
    let row: Option<(bool,)> = sqlx::query_as(
        "SELECT revoked_at IS NULL AND expires_at > now()
         FROM sessions WHERE id = $1 AND user_id = $2",
    )
    .bind(session_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(active,)| active).unwrap_or(false))
}
