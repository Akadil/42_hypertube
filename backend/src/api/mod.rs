pub mod token;

use axum::{Router, routing::post};

use crate::state::AppState;

/// REST API routes from part 1 of openapi.yaml (OAuth2 token endpoint).
pub fn routes() -> Router<AppState> {
    Router::new().route("/oauth/token", post(token::issue))
}
