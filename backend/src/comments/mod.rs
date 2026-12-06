pub mod dto;
pub mod handlers;
pub mod model;
pub mod repo;

use axum::{routing::get, Router};

use crate::state::AppState;

/// Comment routes from openapi.yaml.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/comments",
            get(handlers::list_comments).post(handlers::create_comment),
        )
        .route(
            "/comments/{id}",
            get(handlers::get_comment)
                .patch(handlers::update_comment)
                .delete(handlers::delete_comment),
        )
        .route(
            "/movies/{movie_id}/comments",
            get(handlers::list_movie_comments).post(handlers::create_movie_comment),
        )
}
