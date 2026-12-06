pub mod dto;
pub mod extractor;
pub mod handlers;
pub mod mailer;
pub mod oauth;
pub mod password;
pub mod rate_limit;
pub mod session;
pub mod token;
pub mod validate;

use axum::{
    Router,
    routing::{get, post},
};

use crate::state::AppState;

/// Authentication routes: local credentials and OAuth (42 + GitHub).
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(handlers::register))
        .route("/auth/login", post(handlers::login))
        .route("/auth/logout", post(handlers::logout))
        .route("/auth/password/forgot", post(handlers::forgot_password))
        .route("/auth/password/reset", post(handlers::reset_password))
        .route("/auth/oauth/{provider}", get(oauth::start))
        .route("/auth/oauth/{provider}/callback", get(oauth::callback))
}
