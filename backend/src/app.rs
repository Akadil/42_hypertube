use std::time::Duration;

use axum::{
    extract::DefaultBodyLimit,
    http::{header, Method, StatusCode},
    response::IntoResponse,
    routing::get,
    Router,
};
use tower::ServiceBuilder;
use tower_http::{
    catch_panic::CatchPanicLayer, cors::CorsLayer, services::ServeDir, timeout::TimeoutLayer,
    trace::TraceLayer,
};

use crate::{api, auth, comments, error::ApiError, movies, routes::health, state::AppState, users};

/// Maximum accepted request body across all routes. Profile pictures apply
/// a stricter 2 MB cap inside the upload handler.
const BODY_LIMIT_BYTES: usize = 10 * 1024 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Builds the full router, middleware layers included.
///
/// Split from `main` so integration tests exercise the real stack
/// without binding a port. Layer order: the first layer in the builder
/// is the outermost, so tracing sees every request and the panic guard
/// wraps everything below it.
pub fn build_app(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(state.config.cors_allowed_origin.clone())
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::ACCEPT, header::AUTHORIZATION, header::CONTENT_TYPE])
        .expose_headers([header::LOCATION]);

    let pictures_dir = users::picture::pictures_dir(&state.config);

    Router::new()
        .route("/health", get(health::health))
        .merge(auth::routes())
        .merge(api::routes())
        .merge(users::routes())
        .merge(movies::routes())
        .merge(comments::routes())
        .nest_service("/pictures", ServeDir::new(pictures_dir))
        .fallback(not_found)
        .with_state(state)
        .layer(
            ServiceBuilder::new()
                .layer(TraceLayer::new_for_http())
                .layer(CatchPanicLayer::custom(
                    |payload: Box<dyn std::any::Any + Send + 'static>| {
                        let message = payload
                            .downcast_ref::<String>()
                            .cloned()
                            .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
                            .unwrap_or_else(|| "unknown panic payload".to_string());
                        tracing::error!(panic = %message, "a handler panicked");
                        ApiError::Internal.into_response()
                    },
                ))
                .layer(cors)
                .layer(TimeoutLayer::with_status_code(
                    StatusCode::REQUEST_TIMEOUT,
                    REQUEST_TIMEOUT,
                ))
                .layer(DefaultBodyLimit::max(BODY_LIMIT_BYTES)),
        )
}

/// Any route not registered above ends here with a 404 problem document.
/// Axum answers 405 with an `Allow` header when the path exists but the
/// method does not.
async fn not_found() -> ApiError {
    ApiError::NotFound("this route does not exist".to_string())
}
