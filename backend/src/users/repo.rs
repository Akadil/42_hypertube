use sqlx::{PgExecutor, PgPool};

use crate::users::model::{NewUser, User};

/// Inserts a user and returns the stored row.
pub async fn create<'e, E>(executor: E, new: &NewUser) -> Result<User, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, User>(
        "INSERT INTO users (email, username, password_hash, first_name, last_name, language)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, email, username, password_hash, first_name, last_name, language,
                   profile_picture_url, created_at, updated_at",
    )
    .bind(&new.email)
    .bind(&new.username)
    .bind(&new.password_hash)
    .bind(&new.first_name)
    .bind(&new.last_name)
    .bind(&new.language)
    .fetch_one(executor)
    .await
}

pub async fn by_id(pool: &PgPool, id: i64) -> Result<Option<User>, sqlx::Error> {
    sqlx::query_as::<_, User>(
        "SELECT id, email, username, password_hash, first_name, last_name, language,
                profile_picture_url, created_at, updated_at
         FROM users WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn by_username(pool: &PgPool, username: &str) -> Result<Option<User>, sqlx::Error> {
    sqlx::query_as::<_, User>(
        "SELECT id, email, username, password_hash, first_name, last_name, language,
                profile_picture_url, created_at, updated_at
         FROM users WHERE username = $1",
    )
    .bind(username)
    .fetch_optional(pool)
    .await
}

pub async fn by_email(pool: &PgPool, email: &str) -> Result<Option<User>, sqlx::Error> {
    sqlx::query_as::<_, User>(
        "SELECT id, email, username, password_hash, first_name, last_name, language,
                profile_picture_url, created_at, updated_at
         FROM users WHERE lower(email) = lower($1)",
    )
    .bind(email)
    .fetch_optional(pool)
    .await
}

/// Lists users oldest first, for GET /users.
pub async fn list(pool: &PgPool, limit: i64, offset: i64) -> Result<Vec<User>, sqlx::Error> {
    sqlx::query_as::<_, User>(
        "SELECT id, email, username, password_hash, first_name, last_name, language,
                profile_picture_url, created_at, updated_at
         FROM users ORDER BY id LIMIT $1 OFFSET $2",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
}

/// Writes back every column of a user row.
pub async fn update<'e, E>(executor: E, user: &User) -> Result<Option<User>, sqlx::Error>
where
    E: PgExecutor<'e>,
{
    sqlx::query_as::<_, User>(
        "UPDATE users SET email = $1, username = $2, password_hash = $3, first_name = $4,
                          last_name = $5, language = $6, profile_picture_url = $7, updated_at = now()
         WHERE id = $8
         RETURNING id, email, username, password_hash, first_name, last_name, language,
                   profile_picture_url, created_at, updated_at",
    )
    .bind(&user.email)
    .bind(&user.username)
    .bind(&user.password_hash)
    .bind(&user.first_name)
    .bind(&user.last_name)
    .bind(&user.language)
    .bind(&user.profile_picture_url)
    .bind(user.id)
    .fetch_optional(executor)
    .await
}

/// True when the error is a Postgres unique violation (SQLSTATE 23505).
pub fn is_unique_violation(err: &sqlx::Error) -> bool {
    matches!(err, sqlx::Error::Database(db) if db.code().as_deref() == Some("23505"))
}
