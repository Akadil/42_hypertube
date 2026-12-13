use sqlx::PgPool;

use crate::comments::model::{Comment, CommentWithAuthor};

const SELECT_WITH_AUTHOR: &str = "SELECT c.id, c.movie_id, c.user_id, c.content, c.created_at,
                                         c.updated_at, u.username
                                  FROM comments c JOIN users u ON u.id = c.user_id";

pub async fn list_latest(
    pool: &PgPool,
    limit: i64,
    offset: i64,
) -> Result<Vec<CommentWithAuthor>, sqlx::Error> {
    sqlx::query_as::<_, CommentWithAuthor>(&format!(
        "{SELECT_WITH_AUTHOR} ORDER BY c.created_at DESC, c.id DESC LIMIT $1 OFFSET $2"
    ))
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
}

pub async fn list_for_movie(
    pool: &PgPool,
    movie_id: &str,
    limit: i64,
    offset: i64,
) -> Result<Vec<CommentWithAuthor>, sqlx::Error> {
    sqlx::query_as::<_, CommentWithAuthor>(&format!(
        "{SELECT_WITH_AUTHOR} WHERE c.movie_id = $1 ORDER BY c.created_at ASC, c.id ASC LIMIT $2 OFFSET $3"
    ))
    .bind(movie_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
}

pub async fn by_id(pool: &PgPool, id: i64) -> Result<Option<CommentWithAuthor>, sqlx::Error> {
    sqlx::query_as::<_, CommentWithAuthor>(&format!("{SELECT_WITH_AUTHOR} WHERE c.id = $1"))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn insert(
    pool: &PgPool,
    movie_id: &str,
    user_id: i64,
    content: &str,
) -> Result<Comment, sqlx::Error> {
    sqlx::query_as::<_, Comment>(
        "INSERT INTO comments (movie_id, user_id, content)
         VALUES ($1, $2, $3)
         RETURNING id, movie_id, user_id, content, created_at, updated_at",
    )
    .bind(movie_id)
    .bind(user_id)
    .bind(content)
    .fetch_one(pool)
    .await
}

pub async fn update_content(
    pool: &PgPool,
    id: i64,
    content: &str,
) -> Result<Option<Comment>, sqlx::Error> {
    sqlx::query_as::<_, Comment>(
        "UPDATE comments SET content = $1, updated_at = now() WHERE id = $2
         RETURNING id, movie_id, user_id, content, created_at, updated_at",
    )
    .bind(content)
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn delete(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM comments WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}
