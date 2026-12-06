//! Security probes: SQL injection attempts must not break anything,
//! oversized bodies are rejected, and error responses never leak internals.

use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, StatusCode},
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

fn app(pool: PgPool) -> Router {
    build_app(AppState {
        pool,
        config: Arc::new(Config::default()),
        mailer: Arc::new(LogMailer),
        rate_limiter: Arc::new(RateLimiter::new()),
        sources: vec![],
        metadata: None,
        downloads: Arc::new(hypertube::streaming::downloads::Downloads::new()),
    })
}

async fn call(app: &Router, req: Request<Body>) -> Response {
    app.clone().oneshot(req).await.expect("a response")
}

fn json_req(
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: serde_json::Value,
) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    builder.body(Body::from(body.to_string())).unwrap()
}

async fn body_json(res: Response) -> serde_json::Value {
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    serde_json::from_slice(&bytes).expect("json body")
}

async fn register_and_login(app: &Router) -> String {
    let res = call(
        app,
        json_req(
            "POST",
            "/auth/register",
            None,
            serde_json::json!({
                "email": "sec@example.com",
                "username": "secuser",
                "first_name": "Sec",
                "last_name": "U",
                "password": "Str0ngPass"
            }),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::CREATED);
    let res = call(
        app,
        json_req(
            "POST",
            "/auth/login",
            None,
            serde_json::json!({"username": "secuser", "password": "Str0ngPass"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    body_json(res).await["access_token"]
        .as_str()
        .unwrap()
        .to_string()
}

#[sqlx::test(migrations = "./migrations")]
async fn sql_injection_probes_are_safe(pool: PgPool) {
    let app = app(pool);
    let token = register_and_login(&app).await;

    // Injection in the username field is rejected by validation.
    let mut body = serde_json::json!({
        "email": "sqli@example.com",
        "username": "x' OR '1'='1",
        "first_name": "A",
        "last_name": "B",
        "password": "Str0ngPass"
    });
    let res = call(&app, json_req("POST", "/auth/register", None, body.clone())).await;
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Injection in the login username is parameterized: plain 401.
    body["username"] = "' OR '1'='1' --".into();
    let res = call(&app, json_req("POST", "/auth/login", None, body)).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // Injection in the search query is a bound ILIKE parameter: 200, no rows.
    let res = call(
        &app,
        json_req(
            "GET",
            "/movies?query=%27%20OR%20%271%27%3D%271",
            Some(&token),
            serde_json::json!({}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(body_json(res).await["items"].as_array().unwrap().len(), 0);

    // Injection in a path parameter: 404/400, never a 500.
    let res = call(
        &app,
        json_req(
            "GET",
            "/users/1%20OR%201%3D1",
            Some(&token),
            serde_json::json!({}),
        ),
    )
    .await;
    assert!(matches!(
        res.status(),
        StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND
    ));
}

#[sqlx::test(migrations = "./migrations")]
async fn oversized_body_is_rejected(pool: PgPool) {
    let app = app(pool);
    let big = vec![b'x'; 11 * 1024 * 1024];
    let req = Request::builder()
        .method("POST")
        .uri("/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(big))
        .unwrap();
    let res = call(&app, req).await;
    assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(
        res.headers().get("content-type").unwrap(),
        "application/json"
    );
    assert_eq!(body_json(res).await["code"], "payload_too_large");
}

#[sqlx::test(migrations = "./migrations")]
async fn error_responses_do_not_leak_internals(pool: PgPool) {
    let app = app(pool);
    let token = register_and_login(&app).await;

    // Unknown route returns our JSON error shape without internal details.
    let res = call(
        &app,
        json_req("GET", "/definitely/not/here", None, serde_json::json!({})),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    let json = body_json(res).await;
    assert_eq!(json["code"], "not_found");
    let text = json["message"].as_str().unwrap();
    assert!(!text.contains("sqlx") && !text.contains("panicked"));

    // Extractor rejections (malformed JSON, invalid path, invalid query) all return JSON errors.
    let bad_json = Request::builder()
        .method("POST")
        .uri("/auth/login")
        .header("content-type", "application/json")
        .body(Body::from("{not-json"))
        .unwrap();
    let res = call(&app, bad_json).await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        res.headers().get("content-type").unwrap(),
        "application/json"
    );
    assert_eq!(body_json(res).await["code"], "bad_request");

    let res = call(
        &app,
        json_req(
            "GET",
            "/users/not-an-id",
            Some(&token),
            serde_json::json!({}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        res.headers().get("content-type").unwrap(),
        "application/json"
    );
    assert_eq!(body_json(res).await["code"], "bad_request");

    let res = call(
        &app,
        json_req(
            "GET",
            "/movies?page=abc",
            Some(&token),
            serde_json::json!({}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        res.headers().get("content-type").unwrap(),
        "application/json"
    );
    assert_eq!(body_json(res).await["code"], "bad_request");
}

#[sqlx::test(migrations = "./migrations")]
async fn nul_bytes_never_cause_server_errors(pool: PgPool) {
    let app = app(pool);
    let token = register_and_login(&app).await;

    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/login",
            None,
            serde_json::json!({"username": "a\u{0000}b", "password": "x"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    for (uri, expected) in [
        ("/movies?query=abc%00def", StatusCode::BAD_REQUEST),
        ("/movies?genre=act%00ion", StatusCode::BAD_REQUEST),
        ("/movies/abc%00def", StatusCode::NOT_FOUND),
        ("/movies/abc%00def/comments", StatusCode::NOT_FOUND),
    ] {
        let res = call(
            &app,
            json_req("GET", uri, Some(&token), serde_json::json!({})),
        )
        .await;
        assert_eq!(res.status(), expected, "uri: {uri}");
    }

    let res = call(
        &app,
        json_req(
            "POST",
            "/comments",
            Some(&token),
            serde_json::json!({"comment": "hello", "movie_id": "abc\u{0000}def"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
}
