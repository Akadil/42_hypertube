use axum::{extract::State, http::StatusCode, Json};

use crate::{
    auth::{
        extractor::{Auth, AuthUser, MaybeAuth, Subject},
        validate,
    },
    error::{ApiError, ApiResult},
    extract::{ApiPath, ApiQuery},
    movies::{
        dto::{
            MovieDetail, MoviePage, MovieQuery, MovieSummary, Order, Sort, MAX_LIMIT,
            MAX_QUERY_LEN, MIN_YEAR,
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
    ApiQuery(query): ApiQuery<MovieQuery>,
) -> ApiResult<Json<MoviePage>> {
    if query.page == 0 {
        return Err(ApiError::BadRequest("page must be at least 1".to_string()));
    }
    if query.limit == 0 || query.limit > MAX_LIMIT {
        return Err(ApiError::BadRequest(format!(
            "limit must be between 1 and {MAX_LIMIT}"
        )));
    }
    // Search, filter and sort parameters require authentication.
    if query.is_search() && auth.0.is_none() {
        return Err(ApiError::Unauthorized);
    }
    if let Some(text) = &query.query {
        if !validate::no_control_chars(text) {
            return Err(ApiError::BadRequest(
                "query must not contain control characters".to_string(),
            ));
        }
        if text.chars().count() > MAX_QUERY_LEN {
            return Err(ApiError::BadRequest(format!(
                "query must be at most {MAX_QUERY_LEN} characters"
            )));
        }
    }
    if let Some(genre) = &query.genre {
        if !validate::no_control_chars(genre) {
            return Err(ApiError::BadRequest(
                "genre must not contain control characters".to_string(),
            ));
        }
    }
    if let Some(from) = query.year_from {
        if from < MIN_YEAR {
            return Err(ApiError::BadRequest(format!(
                "year_from must be at least {MIN_YEAR}"
            )));
        }
    }
    for (name, value) in [
        ("rating_min", query.rating_min),
        ("rating_max", query.rating_max),
    ] {
        if let Some(rating) = value {
            if !rating.is_finite() || !(0.0..=10.0).contains(&rating) {
                return Err(ApiError::BadRequest(format!(
                    "{name} must be between 0 and 10"
                )));
            }
        }
    }

    let sort = match &query.sort {
        Some(value) => Sort::parse(value)
            .ok_or_else(|| ApiError::BadRequest(format!("unknown sort: {value}")))?,
        None => {
            if query.trimmed_query().is_some() {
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
            subject: Subject::User(id),
            ..
        }) => Some(*id),
        _ => None,
    };

    if let Some(text) = query.trimmed_query() {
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
        page: query.page,
        limit: query.limit,
        has_more,
    }))
}

/// GET /movies/{id}: full details. Requires authentication; includes watched flag for users.
pub async fn get_movie(
    State(state): State<AppState>,
    auth: Auth,
    ApiPath(id): ApiPath<String>,
) -> ApiResult<Json<MovieDetail>> {
    if !validate::no_control_chars(&id) {
        return Err(ApiError::NotFound("movie not found".to_string()));
    }
    let movie = repo::by_id(&state.pool, &id)
        .await?
        .ok_or_else(|| ApiError::NotFound("movie not found".to_string()))?;
    let watched = match auth.subject {
        Subject::User(user_id) => Some(repo::watched_by(&state.pool, user_id, &id).await?),
        Subject::Client(_) => None,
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
    ApiPath(id): ApiPath<String>,
) -> ApiResult<StatusCode> {
    if !validate::no_control_chars(&id) || repo::by_id(&state.pool, &id).await?.is_none() {
        return Err(ApiError::NotFound("movie not found".to_string()));
    }
    repo::set_watched(&state.pool, auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// DELETE /movies/{id}/watched: clears the watched flag.
pub async fn mark_unwatched(
    State(state): State<AppState>,
    auth: AuthUser,
    ApiPath(id): ApiPath<String>,
) -> ApiResult<StatusCode> {
    if !validate::no_control_chars(&id) || repo::by_id(&state.pool, &id).await?.is_none() {
        return Err(ApiError::NotFound("movie not found".to_string()));
    }
    repo::set_unwatched(&state.pool, auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}
