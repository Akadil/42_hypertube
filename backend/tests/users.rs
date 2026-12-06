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
    let dir = std::env::temp_dir().join(format!("hypertube-test-{}", uuid::Uuid::new_v4()));
    Config {
        storage_path: dir.to_string_lossy().to_string(),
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

fn get(uri: &str, token: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder().uri(uri);
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    builder.body(Body::empty()).unwrap()
}

async fn body_json(res: Response) -> serde_json::Value {
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    serde_json::from_slice(&bytes).expect("json body")
}

async fn register_and_login(app: &Router, username: &str) -> String {
    let res = call(
        app,
        json_req(
            "POST",
            "/auth/register",
            None,
            serde_json::json!({
                "email": format!("{username}@example.com"),
                "username": username,
                "first_name": "First",
                "last_name": "Last",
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
            serde_json::json!({"username": username, "password": "Str0ngPass"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    body_json(res).await["access_token"]
        .as_str()
        .unwrap()
        .to_string()
}

fn multipart_body(data: &[u8], content_type: &str) -> (String, Vec<u8>) {
    let boundary = "----hypertubetest";
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\ncontent-disposition: form-data; name=\"file\"; filename=\"pic\"\r\ncontent-type: {content_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(data);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

fn png_bytes() -> Vec<u8> {
    let img = image::DynamicImage::new_rgb8(8, 8);
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
    buf.into_inner()
}

#[sqlx::test(migrations = "./migrations")]
async fn users_endpoints(pool: PgPool) {
    let app = app(pool);
    let token_a = register_and_login(&app, "alice").await;
    let token_b = register_and_login(&app, "bob").await;

    // Unauthenticated list is rejected.
    let res = call(&app, get("/users", None)).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // List works with a token.
    let res = call(&app, get("/users", Some(&token_a))).await;
    assert_eq!(res.status(), StatusCode::OK);
    let list = body_json(res).await;
    assert_eq!(list.as_array().unwrap().len(), 2);
    assert!(list[0].get("email").is_none());

    // /users/me has private fields.
    let res = call(&app, get("/users/me", Some(&token_a))).await;
    assert_eq!(res.status(), StatusCode::OK);
    let me = body_json(res).await;
    assert_eq!(me["email"], "alice@example.com");
    assert_eq!(me["language"], "en");
    let alice_id = me["id"].as_i64().unwrap();

    // Someone else's profile hides the email.
    let res = call(&app, get("/users/2", Some(&token_a))).await;
    assert_eq!(res.status(), StatusCode::OK);
    let other = body_json(res).await;
    assert_eq!(other["username"], "bob");
    assert!(other.get("email").is_none());

    // Own profile shows the email.
    let res = call(&app, get(&format!("/users/{alice_id}"), Some(&token_a))).await;
    let own = body_json(res).await;
    assert_eq!(own["email"], "alice@example.com");

    // Unknown user -> 404.
    let res = call(&app, get("/users/99999", Some(&token_a))).await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    // PATCH someone else's profile -> 403.
    let res = call(
        &app,
        json_req(
            "PATCH",
            "/users/2",
            Some(&token_a),
            serde_json::json!({"first_name": "X"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // PATCH own profile -> 200.
    let res = call(
        &app,
        json_req(
            "PATCH",
            &format!("/users/{alice_id}"),
            Some(&token_a),
            serde_json::json!({"first_name": "Alicia", "language": "fr"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let updated = body_json(res).await;
    assert_eq!(updated["first_name"], "Alicia");
    assert_eq!(updated["language"], "fr");

    // Invalid username -> 422.
    let res = call(
        &app,
        json_req(
            "PATCH",
            &format!("/users/{alice_id}"),
            Some(&token_a),
            serde_json::json!({"username": "!!"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Taken username -> 409.
    let res = call(
        &app,
        json_req(
            "PATCH",
            &format!("/users/{alice_id}"),
            Some(&token_a),
            serde_json::json!({"username": "bob"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::CONFLICT);

    // Empty patch -> 400.
    let res = call(
        &app,
        json_req(
            "PATCH",
            &format!("/users/{alice_id}"),
            Some(&token_a),
            serde_json::json!({}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Client token can read but not modify.
    let res = call(
        &app,
        json_req(
            "PATCH",
            &format!("/users/{alice_id}"),
            Some(&token_b),
            serde_json::json!({"first_name": "X"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = "./migrations")]
async fn picture_upload_validation_and_serving(pool: PgPool) {
    let app = app(pool);
    let token = register_and_login(&app, "carol").await;
    let me = body_json(call(&app, get("/users/me", Some(&token))).await).await;
    let id = me["id"].as_i64().unwrap();

    // A real PNG is accepted and re-encoded.
    let (content_type, body) = multipart_body(&png_bytes(), "image/png");
    let req = Request::builder()
        .method("PUT")
        .uri(format!("/users/{id}/picture"))
        .header("authorization", format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, content_type)
        .body(Body::from(body))
        .unwrap();
    let res = call(&app, req).await;
    assert_eq!(res.status(), StatusCode::OK);
    let json = body_json(res).await;
    let url = json["picture_url"].as_str().unwrap().to_string();
    assert!(url.starts_with("/pictures/"));
    assert!(url.ends_with(".png"));

    // The stored file is served back.
    let res = call(&app, get(&url, None)).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        res.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/png"
    );

    // Not an image -> 415.
    let (content_type, body) = multipart_body(b"hello world, not an image", "text/plain");
    let req = Request::builder()
        .method("PUT")
        .uri(format!("/users/{id}/picture"))
        .header("authorization", format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, content_type)
        .body(Body::from(body))
        .unwrap();
    let res = call(&app, req).await;
    assert_eq!(res.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // Over 2 MB -> 413.
    let big = vec![0u8; 3 * 1024 * 1024];
    let (content_type, body) = multipart_body(&big, "image/png");
    let req = Request::builder()
        .method("PUT")
        .uri(format!("/users/{id}/picture"))
        .header("authorization", format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, content_type)
        .body(Body::from(body))
        .unwrap();
    let res = call(&app, req).await;
    assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // Someone else's picture -> 403.
    let (content_type, body) = multipart_body(&png_bytes(), "image/png");
    let req = Request::builder()
        .method("PUT")
        .uri("/users/99999/picture")
        .header("authorization", format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, content_type)
        .body(Body::from(body))
        .unwrap();
    let res = call(&app, req).await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // DELETE removes it.
    let req = Request::builder()
        .method("DELETE")
        .uri(format!("/users/{id}/picture"))
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let res = call(&app, req).await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    let me = body_json(call(&app, get("/users/me", Some(&token))).await).await;
    assert!(me["picture_url"].is_null());
}
