pub mod dto;
pub mod handlers;
pub mod ingest;
pub mod metadata;
pub mod model;
pub mod repo;
pub mod sources;

use axum::{
    routing::{get, put},
    Router,
};

use crate::state::AppState;

/// Movie library routes. `/movies/genres` is static and wins over
/// `/movies/{id}`. Streaming routes join in the streaming module.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/movies", get(handlers::list_movies))
        .route("/movies/genres", get(handlers::list_genres))
        .route("/movies/{id}", get(handlers::get_movie))
        .route(
            "/movies/{id}/watched",
            put(handlers::mark_watched).delete(handlers::mark_unwatched),
        )
}
