use std::sync::Arc;

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    response::Response,
    Router,
};
use http_body_util::BodyExt;
use sqlx::PgPool;
use tower::ServiceExt;

use hypertube::{
    app::build_app,
    auth::{mailer::LogMailer, rate_limit::RateLimiter},
    config::Config,
    state::AppState,
};

fn test_config() -> Config {
    Config {
        oauth_client_id: Some("test-client".to_string()),
        oauth_client_secret: Some("test-secret".to_string()),
        fortytwo_client_id: Some("42cid".to_string()),
        fortytwo_client_secret: Some("42secret".to_string()),
        github_client_id: Some("ghcid".to_string()),
        github_client_secret: Some("ghsecret".to_string()),
        ..Config::default()
    }
}

fn app(pool: PgPool) -> Router {
    build_app(AppState {
        pool,
        config: Arc::new(test_config()),
        mailer: Arc::new(LogMailer),
        rate_limiter: Arc::new(RateLimiter::new()),
        sources: vec![],
        metadata: None,
        downloads: std::sync::Arc::new(hypertube::streaming::downloads::Downloads::new()),
    })
}

async fn call(app: &Router, req: Request<Body>) -> Response {
    app.clone().oneshot(req).await.expect("a response")
}

async fn body_json(res: Response) -> serde_json::Value {
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    serde_json::from_slice(&bytes).expect("json body")
}

fn get(uri: &str) -> Request<Body> {
    Request::builder().uri(uri).body(Body::empty()).unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn oauth_start_redirects_to_provider_with_state(pool: PgPool) {
    let app = app(pool.clone());
    let res = call(&app, get("/auth/oauth/42")).await;
    assert_eq!(res.status(), StatusCode::FOUND);
    let location = res
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(location.starts_with("https://api.intra.42.fr/oauth/authorize?"));
    assert!(location.contains("client_id=42cid"));
    assert!(location.contains("response_type=code"));
    assert!(location.contains("state="));

    // The state was stored server side.
    let count: (i64,) = sqlx::query_as("SELECT count(*) FROM oauth_states")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count.0, 1);

    // GitHub uses its own authorize url.
    let res = call(&app, get("/auth/oauth/github")).await;
    assert_eq!(res.status(), StatusCode::FOUND);
    let location = res
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(location.starts_with("https://github.com/login/oauth/authorize?"));

    let count: (i64,) = sqlx::query_as("SELECT count(*) FROM oauth_states")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count.0, 2);
}

#[sqlx::test(migrations = "./migrations")]
async fn oauth_unknown_provider_returns_404(pool: PgPool) {
    let app = app(pool);
    let res = call(&app, get("/auth/oauth/google")).await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "./migrations")]
async fn oauth_callback_rejects_unknown_state(pool: PgPool) {
    let app = app(pool);
    let res = call(&app, get("/auth/oauth/42/callback?code=abc&state=nope")).await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(body_json(res).await["code"], "bad_request");

    // NUL byte in state must return 400 JSON, never a Postgres 500.
    let res = call(&app, get("/auth/oauth/42/callback?code=abc&state=no%00pe")).await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(body_json(res).await["code"], "bad_request");

    // Missing query parameters must return 400 JSON, not plain text.
    let res = call(&app, get("/auth/oauth/42/callback")).await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        res.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(body_json(res).await["code"], "bad_request");
}

#[sqlx::test(migrations = "./migrations")]
async fn oauth_token_client_credentials(pool: PgPool) {
    let app = app(pool);

    let form = Request::builder()
        .method("POST")
        .uri("/oauth/token")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(
            "grant_type=client_credentials&client_id=test-client&client_secret=test-secret",
        ))
        .unwrap();
    let res = call(&app, form).await;
    assert_eq!(res.status(), StatusCode::OK);
    let json = body_json(res).await;
    assert_eq!(json["token_type"], "Bearer");
    assert!(json["expires_in"].as_i64().unwrap() > 0);
    let client_token = json["access_token"].as_str().unwrap().to_string();

    // Case-insensitive form Content-Type works per RFC 9110.
    let form_mixed_case = Request::builder()
        .method("POST")
        .uri("/oauth/token")
        .header(header::CONTENT_TYPE, "Application/X-WWW-Form-URLencoded")
        .body(Body::from(
            "grant_type=client_credentials&client_id=test-client&client_secret=test-secret",
        ))
        .unwrap();
    let res = call(&app, form_mixed_case).await;
    assert_eq!(res.status(), StatusCode::OK);

    // JSON body works too.
    let json_req = Request::builder()
        .method("POST")
        .uri("/oauth/token")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"grant_type":"client_credentials","client_id":"test-client","client_secret":"test-secret"}"#,
        ))
        .unwrap();
    let res = call(&app, json_req).await;
    assert_eq!(res.status(), StatusCode::OK);

    // Wrong secret -> 401.
    let bad = Request::builder()
        .method("POST")
        .uri("/oauth/token")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"grant_type":"client_credentials","client_id":"test-client","client_secret":"wrong"}"#,
        ))
        .unwrap();
    let res = call(&app, bad).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // Wrong grant type -> 400.
    let bad_grant = Request::builder()
        .method("POST")
        .uri("/oauth/token")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"grant_type":"password","client_id":"test-client","client_secret":"test-secret"}"#,
        ))
        .unwrap();
    let res = call(&app, bad_grant).await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // A client token authenticates, but is not a user: logout needs a user.
    let logout = Request::builder()
        .method("POST")
        .uri("/auth/logout")
        .header("authorization", format!("Bearer {client_token}"))
        .body(Body::empty())
        .unwrap();
    let res = call(&app, logout).await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}
