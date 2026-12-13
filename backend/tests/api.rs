use std::sync::Arc;

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    response::Response,
    Router,
};
use http_body_util::BodyExt;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

use hypertube::{
    app::build_app,
    auth::{mailer::LogMailer, rate_limit::RateLimiter},
    config::Config,
    state::AppState,
};

/// Builds the real router with a lazy pool, so route tests exercise the
/// middleware stack without needing a running database.
fn test_app() -> Router {
    test_app_with_pool(
        PgPoolOptions::new()
            .connect_lazy("postgres://postgres@127.0.0.1:5432/hypertube")
            .expect("lazy pool"),
    )
}

pub fn test_app_with_pool(pool: sqlx::PgPool) -> Router {
    build_app(AppState {
        pool,
        config: Arc::new(Config::default()),
        mailer: Arc::new(LogMailer),
        rate_limiter: Arc::new(RateLimiter::new()),
        sources: vec![],
        metadata: None,
        downloads: std::sync::Arc::new(hypertube::streaming::downloads::Downloads::new()),
    })
}

async fn send(app: Router, req: Request<Body>) -> Response {
    app.oneshot(req).await.expect("a response")
}

async fn json_body(res: Response) -> serde_json::Value {
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    serde_json::from_slice(&bytes).expect("json body")
}

#[tokio::test]
async fn health_returns_ok() {
    let req = Request::builder()
        .uri("/health")
        .body(Body::empty())
        .unwrap();
    let res = send(test_app(), req).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(json_body(res).await["status"], "ok");
}

#[tokio::test]
async fn unknown_route_returns_404_error_json() {
    let req = Request::builder()
        .uri("/no-such-route")
        .body(Body::empty())
        .unwrap();
    let res = send(test_app(), req).await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        res.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    let json = json_body(res).await;
    assert_eq!(json["code"], "not_found");
    assert!(json["message"].is_string());
}

#[tokio::test]
async fn known_route_with_wrong_method_returns_405() {
    let req = Request::builder()
        .method("POST")
        .uri("/health")
        .body(Body::empty())
        .unwrap();
    let res = send(test_app(), req).await;
    assert_eq!(res.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert!(res.headers().get(header::ALLOW).is_some());
}
