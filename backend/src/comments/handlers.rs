use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::IntoResponse,
    Json,
};

use crate::{
    auth::{
        extractor::{Auth, AuthUser},
        validate,
    },
    comments::{dto::*, repo},
    error::{ApiError, ApiResult},
    movies,
    state::AppState,
    users::dto::{PageQuery, MAX_PAGE_LIMIT},
};

/// Comment text must not contain control characters.
fn validate_comment_text(comment: &str) -> Result<(), ApiError> {
    if !validate::no_control_chars(comment) {
        return Err(ApiError::validation(vec![crate::error::FieldError {
            field: "comment".to_string(),
            message: "must not contain control characters".to_string(),
        }]));
    }
    Ok(())
}

fn check_page(query: &PageQuery) -> Result<(), ApiError> {
    if query.limit == 0 || query.limit > MAX_PAGE_LIMIT {
        return Err(ApiError::BadRequest(format!(
            "limit must be between 1 and {MAX_PAGE_LIMIT}"
        )));
    }
    Ok(())
}

/// GET /comments: latest comments across all movies.
pub async fn list_comments(
    State(state): State<AppState>,
    _auth: Auth,
    Query(query): Query<PageQuery>,
) -> ApiResult<Json<Vec<CommentResponse>>> {
    check_page(&query)?;
    let rows = repo::list_latest(&state.pool, query.limit as i64, query.offset()).await?;
    Ok(Json(rows.into_iter().map(CommentResponse::from).collect()))
}

/// GET /movies/{movie_id}/comments: comments of one movie.
pub async fn list_movie_comments(
    State(state): State<AppState>,
    _auth: Auth,
    Path(movie_id): Path<String>,
    Query(query): Query<PageQuery>,
) -> ApiResult<Json<Vec<CommentResponse>>> {
    check_page(&query)?;
    if movies::repo::by_id(&state.pool, &movie_id).await?.is_none() {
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
    Path(id): Path<i64>,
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
    Json(body): Json<CommentCreateWithMovie>,
) -> ApiResult<impl IntoResponse> {
    validate::field_errors(&body).map_err(ApiError::validation)?;
    validate_comment_text(&body.comment)?;
    if movies::repo::by_id(&state.pool, &body.movie_id)
        .await?
        .is_none()
    {
        return Err(ApiError::NotFound("movie not found".to_string()));
    }
    let comment = repo::insert(&state.pool, &body.movie_id, auth.id, &body.comment).await?;
    let row = repo::by_id(&state.pool, comment.id)
        .await?
        .ok_or(ApiError::Internal)?;
    created_response(row)
}

/// POST /movies/{movie_id}/comments with {comment} in the body.
pub async fn create_movie_comment(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(movie_id): Path<String>,
    Json(body): Json<CommentCreate>,
) -> ApiResult<impl IntoResponse> {
    validate::field_errors(&body).map_err(ApiError::validation)?;
    validate_comment_text(&body.comment)?;
    if movies::repo::by_id(&state.pool, &movie_id).await?.is_none() {
        return Err(ApiError::NotFound("movie not found".to_string()));
    }
    let comment = repo::insert(&state.pool, &movie_id, auth.id, &body.comment).await?;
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
fn created_response(row: crate::comments::model::CommentWithAuthor) -> ApiResult<CreatedResponse> {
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
    Path(id): Path<i64>,
    Json(body): Json<CommentUpdate>,
) -> ApiResult<Json<CommentResponse>> {
    validate::field_errors(&body).map_err(ApiError::validation)?;
    validate_comment_text(&body.comment)?;
    let row = repo::by_id(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("comment not found".to_string()))?;
    if row.comment.user_id != auth.id {
        return Err(ApiError::Forbidden);
    }
    repo::update_content(&state.pool, id, &body.comment).await?;
    let row = repo::by_id(&state.pool, id)
        .await?
        .ok_or(ApiError::Internal)?;
    Ok(Json(row.into()))
}

/// DELETE /comments/{id}: only the author may delete.
pub async fn delete_comment(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<i64>,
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
