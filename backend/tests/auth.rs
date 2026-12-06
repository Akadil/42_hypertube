use std::sync::{Arc, Mutex};

use async_trait::async_trait;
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
    auth::{mailer::Mailer, rate_limit::RateLimiter},
    config::Config,
    error::ApiError,
    state::AppState,
};

/// Test mailer that records reset links instead of sending them.
#[derive(Default)]
struct CaptureMailer {
    sent: Mutex<Vec<(String, String)>>,
}

#[async_trait]
impl Mailer for CaptureMailer {
    async fn send_password_reset(&self, to: &str, link: &str) -> Result<(), ApiError> {
        self.sent
            .lock()
            .unwrap()
            .push((to.to_string(), link.to_string()));
        Ok(())
    }
}

fn app(pool: PgPool, mailer: Arc<CaptureMailer>) -> Router {
    build_app(AppState {
        pool,
        config: Arc::new(Config::default()),
        mailer,
        rate_limiter: Arc::new(RateLimiter::new()),
        sources: vec![],
        metadata: None,
        downloads: std::sync::Arc::new(hypertube::streaming::downloads::Downloads::new()),
    })
}

async fn call(app: &Router, req: Request<Body>) -> Response {
    app.clone().oneshot(req).await.expect("a response")
}

fn json_req(method: &str, uri: &str, body: serde_json::Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn authed_req(method: &str, uri: &str, token: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap()
}

async fn body_json(res: Response) -> serde_json::Value {
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    serde_json::from_slice(&bytes).expect("json body")
}

fn register_body() -> serde_json::Value {
    serde_json::json!({
        "email": "ada@example.com",
        "username": "ada",
        "first_name": "Ada",
        "last_name": "Lovelace",
        "password": "Str0ngPass"
    })
}

#[sqlx::test(migrations = "./migrations")]
async fn register_login_logout_flow(pool: PgPool) {
    let mailer = Arc::new(CaptureMailer::default());
    let app = app(pool, mailer);

    let res = call(&app, json_req("POST", "/auth/register", register_body())).await;
    assert_eq!(res.status(), StatusCode::CREATED);
    let user = body_json(res).await;
    assert_eq!(user["username"], "ada");
    assert_eq!(user["email"], "ada@example.com");

    let res = call(&app, json_req("POST", "/auth/register", register_body())).await;
    assert_eq!(res.status(), StatusCode::CONFLICT);

    let mut weak = register_body();
    weak["username"] = "bob".into();
    weak["email"] = "bob@example.com".into();
    weak["password"] = "weak".into();
    let res = call(&app, json_req("POST", "/auth/register", weak)).await;
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let json = body_json(res).await;
    assert_eq!(json["code"], "validation_error");
    assert!(json["errors"].is_array());

    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/login",
            serde_json::json!({"username": "ada", "password": "Wr0ngPass"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/login",
            serde_json::json!({"username": "ada", "password": "Str0ngPass"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let auth = body_json(res).await;
    let token = auth["access_token"].as_str().unwrap().to_string();
    assert_eq!(auth["token_type"], "Bearer");
    assert_eq!(auth["user"]["username"], "ada");

    let res = call(
        &app,
        json_req("POST", "/auth/logout", serde_json::json!({})),
    )
    .await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    let res = call(&app, authed_req("POST", "/auth/logout", &token)).await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    // The token was revoked server side, so it no longer works.
    let res = call(&app, authed_req("POST", "/auth/logout", &token)).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn password_reset_flow(pool: PgPool) {
    let mailer = Arc::new(CaptureMailer::default());
    let app = app(pool, mailer.clone());

    let res = call(&app, json_req("POST", "/auth/register", register_body())).await;
    assert_eq!(res.status(), StatusCode::CREATED);

    // Unknown email still gets 202, and no email is sent.
    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/password/forgot",
            serde_json::json!({"email": "nobody@example.com"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::ACCEPTED);
    assert!(mailer.sent.lock().unwrap().is_empty());

    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/password/forgot",
            serde_json::json!({"email": "ada@example.com"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::ACCEPTED);
    let link = mailer.sent.lock().unwrap()[0].1.clone();
    let token = link.split("token=").nth(1).unwrap().to_string();

    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/password/reset",
            serde_json::json!({"token": "nope", "password": "N3wPassw0rd"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/password/reset",
            serde_json::json!({"token": token, "password": "N3wPassw0rd"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    // The token is single use.
    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/password/reset",
            serde_json::json!({"token": token, "password": "An0therPass"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/login",
            serde_json::json!({"username": "ada", "password": "Str0ngPass"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/login",
            serde_json::json!({"username": "ada", "password": "N3wPassw0rd"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
}

#[sqlx::test(migrations = "./migrations")]
async fn password_reset_revokes_sessions_and_normalizes_email(pool: PgPool) {
    let mailer = Arc::new(CaptureMailer::default());
    let app = app(pool, mailer.clone());

    let mut upper = register_body();
    upper["email"] = "Ada@Example.COM".into();
    let res = call(&app, json_req("POST", "/auth/register", upper)).await;
    assert_eq!(res.status(), StatusCode::CREATED);
    let created = body_json(res).await;
    assert_eq!(created["email"], "ada@example.com");

    // Duplicate email differing only by case -> 409.
    let mut dup = register_body();
    dup["username"] = "ada2".into();
    dup["email"] = "ADA@example.com".into();
    let res = call(&app, json_req("POST", "/auth/register", dup)).await;
    assert_eq!(res.status(), StatusCode::CONFLICT);

    // Log in to create an active session.
    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/login",
            serde_json::json!({"username": "ada", "password": "Str0ngPass"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let session_token = body_json(res).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();

    // Forgot password matches case-insensitively.
    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/password/forgot",
            serde_json::json!({"email": "ADA@EXAMPLE.COM"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::ACCEPTED);
    let link = mailer.sent.lock().unwrap()[0].1.clone();
    let reset_token = link.split("token=").nth(1).unwrap().to_string();

    // Control characters in reset password are rejected with 422.
    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/password/reset",
            serde_json::json!({"token": reset_token, "password": "N3w\x00Passw0rd"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Valid reset succeeds and revokes the existing session.
    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/password/reset",
            serde_json::json!({"token": reset_token, "password": "N3wPassw0rd"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    let res = call(&app, authed_req("POST", "/auth/logout", &session_token)).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrations = "./migrations")]
async fn rate_limiting_is_scoped_per_action_and_returns_json(pool: PgPool) {
    let mailer = Arc::new(CaptureMailer::default());
    let app = app(pool, mailer);

    for _ in 0..5 {
        let res = call(
            &app,
            json_req(
                "POST",
                "/auth/login",
                serde_json::json!({"username": "ada@example.com", "password": "Wr0ngPass"}),
            ),
        )
        .await;
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }
    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/login",
            serde_json::json!({"username": "ada@example.com", "password": "Wr0ngPass"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body_json(res).await["code"], "too_many_requests");

    // Hitting the login limit does not block forgot_password for the same identifier.
    let res = call(
        &app,
        json_req(
            "POST",
            "/auth/password/forgot",
            serde_json::json!({"email": "ada@example.com"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::ACCEPTED);
}
