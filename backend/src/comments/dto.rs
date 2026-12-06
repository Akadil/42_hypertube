use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::{auth::validate, comments::model::CommentWithAuthor};

/// Comment as returned by the API, matching the `Comment` schema.
/// All HTML tags are stripped on the way out (XSS protection).
#[derive(Debug, Serialize)]
pub struct CommentResponse {
    pub id: i64,
    pub comment: String,
    pub username: String,
    pub movie_id: String,
    pub date: DateTime<Utc>,
}

impl From<CommentWithAuthor> for CommentResponse {
    fn from(row: CommentWithAuthor) -> Self {
        Self {
            id: row.comment.id,
            comment: validate::sanitize_plain_text(&row.comment.content),
            username: row.username,
            movie_id: row.comment.movie_id,
            date: row.comment.created_at,
        }
    }
}

#[derive(Debug, Deserialize, Validate)]
pub struct CommentCreate {
    #[validate(length(min = 1, max = 2000))]
    pub comment: String,
}

#[derive(Debug, Deserialize, Validate)]
pub struct CommentCreateWithMovie {
    #[validate(length(min = 1, max = 2000))]
    pub comment: String,
    #[validate(length(min = 1))]
    pub movie_id: String,
}

#[derive(Debug, Deserialize, Validate)]
pub struct CommentUpdate {
    #[validate(length(min = 1, max = 2000))]
    pub comment: String,
    /// Accepted for compatibility with the subject's API; not applied.
    pub username: Option<String>,
}
