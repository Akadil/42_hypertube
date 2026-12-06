use chrono::{DateTime, Utc};
use sqlx::FromRow;

/// A row of the `comments` table.
#[derive(Debug, Clone, FromRow)]
pub struct Comment {
    pub id: i64,
    pub movie_id: String,
    pub user_id: i64,
    pub content: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A comment joined with its author's username.
#[derive(Debug, FromRow)]
pub struct CommentWithAuthor {
    #[sqlx(flatten)]
    pub comment: Comment,
    pub username: String,
}
