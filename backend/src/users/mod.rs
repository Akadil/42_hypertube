pub mod dto;
pub mod handlers;
pub mod model;
pub mod picture;
pub mod repo;

use axum::{
    routing::{get, put},
    Router,
};

use crate::state::AppState;

/// User routes from openapi.yaml. `/users/me` is static and wins over
/// `/users/{id}` in axum's router.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/users", get(handlers::list_users))
        .route("/users/me", get(handlers::get_me))
        .route(
            "/users/{id}",
            get(handlers::get_user).patch(handlers::update_user),
        )
        .route(
            "/users/{id}/picture",
            put(handlers::upload_picture).delete(handlers::delete_picture),
        )
}
