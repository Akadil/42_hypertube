use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};

use crate::{
    auth::extractor::{Auth, AuthUser, MaybeAuth},
    error::{ApiError, ApiResult},
    movies::{
        dto::{
            MovieDetail, MoviePage, MovieQuery, MovieSummary, Order, Sort, MAX_LIMIT, MAX_QUERY_LEN,
        },
        ingest, repo,
    },
    state::AppState,
};

/// How many raw results to ingest per source for one search.
const SEARCH_INGEST_LIMIT: usize = 10;
/// How many popular items to ingest when the library is empty.
const POPULAR_INGEST_LIMIT: usize = 20;

/// GET /movies: front page (popular, public) or search (authenticated).
pub async fn list_movies(
    State(state): State<AppState>,
    auth: MaybeAuth,
    Query(query): Query<MovieQuery>,
) -> ApiResult<Json<MoviePage>> {
    if query.limit == 0 || query.limit > MAX_LIMIT {
        return Err(ApiError::BadRequest(format!(
            "limit must be between 1 and {MAX_LIMIT}"
        )));
    }
    if let Some(text) = &query.query {
        if text.len() > MAX_QUERY_LEN {
            return Err(ApiError::BadRequest(format!(
                "query must be at most {MAX_QUERY_LEN} characters"
            )));
        }
    }
    let sort = match &query.sort {
        Some(value) => Sort::parse(value)
            .ok_or_else(|| ApiError::BadRequest(format!("unknown sort: {value}")))?,
        None => {
            if query.is_search() {
                Sort::Name
            } else {
                Sort::Popularity
            }
        }
    };
    let order = match &query.order {
        Some(value) => Order::parse(value)
            .ok_or_else(|| ApiError::BadRequest(format!("unknown order: {value}")))?,
        // Sensible defaults: popularity and rating read best descending.
        None if matches!(sort, Sort::Popularity | Sort::Rating) => Order::Desc,
        None => Order::Asc,
    };

    let user_id = match &auth.0 {
        Some(Auth {
            subject: crate::auth::extractor::Subject::User(id),
            ..
        }) => Some(*id),
        _ => None,
    };

    // Search parameters require an authenticated user.
    if query.is_search() && auth.0.is_none() {
        return Err(ApiError::Unauthorized);
    }

    if let Some(text) = &query.query {
        if !text.is_empty() {
            for source in &state.sources {
                match source.search(text, SEARCH_INGEST_LIMIT).await {
                    Ok(results) => {
                        for raw in &results {
                            if let Err(err) = ingest::ingest(&state, raw).await {
                                tracing::warn!(error = %err, source = source.name(), "ingest failed");
                            }
                        }
                    }
                    Err(err) => {
                        tracing::warn!(error = %err, source = source.name(), "source search failed")
                    }
                }
            }
        }
    } else if repo::count(&state.pool).await? == 0 {
        // Empty library: fill it with the most popular videos.
        for source in &state.sources {
            match source.popular(POPULAR_INGEST_LIMIT).await {
                Ok(results) => {
                    for raw in &results {
                        if let Err(err) = ingest::ingest(&state, raw).await {
                            tracing::warn!(error = %err, source = source.name(), "ingest failed");
                        }
                    }
                }
                Err(err) => {
                    tracing::warn!(error = %err, source = source.name(), "popular fetch failed")
                }
            }
        }
    }

    let rows = repo::search(&state.pool, &query, sort, order, user_id).await?;
    let has_more = rows.len() > query.limit as usize;
    let items = rows
        .into_iter()
        .take(query.limit as usize)
        .map(|row| MovieSummary::from_row(&row, user_id.is_some()))
        .collect();
    Ok(Json(MoviePage {
        items,
        page: query.page.max(1),
        limit: query.limit,
        has_more,
    }))
}

/// GET /movies/{id}: full details. Public, watched flag when authed.
pub async fn get_movie(
    State(state): State<AppState>,
    auth: MaybeAuth,
    Path(id): Path<String>,
) -> ApiResult<Json<MovieDetail>> {
    let movie = repo::by_id(&state.pool, &id)
        .await?
        .ok_or_else(|| ApiError::NotFound("movie not found".to_string()))?;
    let watched = match &auth.0 {
        Some(Auth {
            subject: crate::auth::extractor::Subject::User(user_id),
            ..
        }) => Some(repo::watched_by(&state.pool, *user_id, &id).await?),
        _ => None,
    };
    let comments_count = repo::comments_count(&state.pool, &id).await?;
    Ok(Json(MovieDetail::from_movie(
        &movie,
        comments_count,
        watched,
    )))
}

/// GET /movies/genres: distinct genres for the filter dropdown.
pub async fn list_genres(
    State(state): State<AppState>,
    _auth: Auth,
) -> ApiResult<Json<Vec<String>>> {
    Ok(Json(repo::genres(&state.pool).await?))
}

/// PUT /movies/{id}/watched: marks the movie watched by the current user.
pub async fn mark_watched(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    if repo::by_id(&state.pool, &id).await?.is_none() {
        return Err(ApiError::NotFound("movie not found".to_string()));
    }
    repo::set_watched(&state.pool, auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /movies/{id}/watched: clears the watched flag.
pub async fn mark_unwatched(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    if repo::by_id(&state.pool, &id).await?.is_none() {
        return Err(ApiError::NotFound("movie not found".to_string()));
    }
    repo::set_unwatched(&state.pool, auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}
