use axum::{
    extract::State,
    http::{header, HeaderValue, StatusCode},
    response::IntoResponse,
    Json,
};

use crate::{
    auth::{
        extractor::{Auth, AuthUser},
        validate,
    },
    comments::{dto::*, model::CommentWithAuthor, repo},
    error::{ApiError, ApiResult, FieldError},
    extract::{ApiJson, ApiPath, ApiQuery},
    movies,
    state::AppState,
    users::dto::PageQuery,
};

/// Comment text must not contain control characters and must leave visible
/// text after HTML sanitization.
fn validate_comment_text(comment: &str) -> Result<(), ApiError> {
    if !validate::no_control_chars(comment) {
        return Err(ApiError::validation(vec![FieldError {
            field: "comment".to_string(),
            message: "must not contain control characters".to_string(),
        }]));
    }
    if comment.trim().is_empty() || validate::sanitize_plain_text(comment).trim().is_empty() {
        return Err(ApiError::validation(vec![FieldError {
            field: "comment".to_string(),
            message: "comment must not be empty".to_string(),
        }]));
    }
    Ok(())
}

/// GET /comments: latest comments across all movies.
pub async fn list_comments(
    State(state): State<AppState>,
    _auth: Auth,
    ApiQuery(query): ApiQuery<PageQuery>,
) -> ApiResult<Json<Vec<CommentResponse>>> {
    query.validate()?;
    let rows = repo::list_latest(&state.pool, query.limit as i64, query.offset()).await?;
    Ok(Json(rows.into_iter().map(CommentResponse::from).collect()))
}

/// GET /movies/{movie_id}/comments: comments of one movie.
pub async fn list_movie_comments(
    State(state): State<AppState>,
    _auth: Auth,
    ApiPath(movie_id): ApiPath<String>,
    ApiQuery(query): ApiQuery<PageQuery>,
) -> ApiResult<Json<Vec<CommentResponse>>> {
    query.validate()?;
    if !validate::no_control_chars(&movie_id)
        || movies::repo::by_id(&state.pool, &movie_id).await?.is_none()
    {
        return Err(ApiError::NotFound("movie not found".to_string()));
    }
    let rows =
        repo::list_for_movie(&state.pool, &movie_id, query.limit as i64, query.offset()).await?;
    Ok(Json(rows.into_iter().map(CommentResponse::from).collect()))
}

/// GET /comments/{id}.
pub async fn get_comment(
    State(state): State<AppState>,
    _auth: Auth,
    ApiPath(id): ApiPath<i64>,
) -> ApiResult<Json<CommentResponse>> {
    let row = repo::by_id(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("comment not found".to_string()))?;
    Ok(Json(row.into()))
}

/// POST /comments with {comment, movie_id} in the body.
pub async fn create_comment(
    State(state): State<AppState>,
    auth: AuthUser,
    ApiJson(body): ApiJson<CommentCreateWithMovie>,
) -> ApiResult<impl IntoResponse> {
    validate::field_errors(&body).map_err(ApiError::validation)?;
    validate_comment_text(&body.comment)?;
    if !validate::no_control_chars(&body.movie_id) {
        return Err(ApiError::validation(vec![FieldError {
            field: "movie_id".to_string(),
            message: "must not contain control characters".to_string(),
        }]));
    }
    insert_movie_comment(&state, auth.id, &body.movie_id, &body.comment).await
}

/// POST /movies/{movie_id}/comments with {comment} in the body.
pub async fn create_movie_comment(
    State(state): State<AppState>,
    auth: AuthUser,
    ApiPath(movie_id): ApiPath<String>,
    ApiJson(body): ApiJson<CommentCreate>,
) -> ApiResult<impl IntoResponse> {
    validate::field_errors(&body).map_err(ApiError::validation)?;
    validate_comment_text(&body.comment)?;
    if !validate::no_control_chars(&movie_id) {
        return Err(ApiError::NotFound("movie not found".to_string()));
    }
    insert_movie_comment(&state, auth.id, &movie_id, &body.comment).await
}

async fn insert_movie_comment(
    state: &AppState,
    user_id: i64,
    movie_id: &str,
    content: &str,
) -> ApiResult<CreatedResponse> {
    if movies::repo::by_id(&state.pool, movie_id).await?.is_none() {
        return Err(ApiError::NotFound("movie not found".to_string()));
    }
    let comment = repo::insert(&state.pool, movie_id, user_id, content).await?;
    let row = repo::by_id(&state.pool, comment.id)
        .await?
        .ok_or(ApiError::Internal)?;
    created_response(row)
}

/// 201 response with a Location header pointing at the new comment.
type CreatedResponse = (
    StatusCode,
    [(header::HeaderName, HeaderValue); 1],
    Json<CommentResponse>,
);

/// Builds the 201 response with a Location header pointing at the comment.
fn created_response(row: CommentWithAuthor) -> ApiResult<CreatedResponse> {
    let location = HeaderValue::from_str(&format!("/comments/{}", row.comment.id))
        .map_err(|_| ApiError::Internal)?;
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(CommentResponse::from(row)),
    ))
}

/// PATCH /comments/{id}: only the author may edit.
pub async fn update_comment(
    State(state): State<AppState>,
    auth: AuthUser,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<CommentUpdate>,
) -> ApiResult<Json<CommentResponse>> {
    validate::field_errors(&body).map_err(ApiError::validation)?;
    validate_comment_text(&body.comment)?;
    let row = repo::by_id(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("comment not found".to_string()))?;
    if row.comment.user_id != auth.id {
        return Err(ApiError::Forbidden);
    }
    if repo::update_content(&state.pool, id, &body.comment)
        .await?
        .is_none()
    {
        return Err(ApiError::NotFound("comment not found".to_string()));
    }
    let row = repo::by_id(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("comment not found".to_string()))?;
    Ok(Json(row.into()))
}

/// DELETE /comments/{id}: only the author may delete.
pub async fn delete_comment(
    State(state): State<AppState>,
    auth: AuthUser,
    ApiPath(id): ApiPath<i64>,
) -> ApiResult<StatusCode> {
    let row = repo::by_id(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("comment not found".to_string()))?;
    if row.comment.user_id != auth.id {
        return Err(ApiError::Forbidden);
    }
    repo::delete(&state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
