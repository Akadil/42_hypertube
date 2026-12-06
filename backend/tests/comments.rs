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

const MOVIE_ID: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn app(pool: PgPool) -> Router {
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

async fn seed_movie(pool: &PgPool) {
    sqlx::query(
        "INSERT INTO movies (id, name, torrent_url, source) VALUES ($1, 'Test Movie', 'magnet:?xt=urn:btih:x', 'test')",
    )
    .bind(MOVIE_ID)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn comment_crud_and_ownership(pool: PgPool) {
    seed_movie(&pool).await;
    let app = app(pool);
    let token_a = register_and_login(&app, "author").await;
    let token_b = register_and_login(&app, "reader").await;

    // Unauthenticated -> 401.
    let res = call(
        &app,
        json_req("GET", "/comments", None, serde_json::json!({})),
    )
    .await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // Post on the movie.
    let res = call(
        &app,
        json_req(
            "POST",
            &format!("/movies/{MOVIE_ID}/comments"),
            Some(&token_a),
            serde_json::json!({"comment": "Great movie!"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::CREATED);
    assert!(res.headers().get(header::LOCATION).is_some());
    let created = body_json(res).await;
    let comment_id = created["id"].as_i64().unwrap();
    assert_eq!(created["comment"], "Great movie!");
    assert_eq!(created["username"], "author");
    assert_eq!(created["movie_id"], MOVIE_ID);
    assert!(created["date"].is_string());

    // XSS and HTML tag injection are stripped on output.
    let res = call(
        &app,
        json_req(
            "POST",
            "/comments",
            Some(&token_a),
            serde_json::json!({"comment": "<script>alert(1)</script><img src=x onerror=alert(1)><b>hi</b>", "movie_id": MOVIE_ID}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::CREATED);
    let xss = body_json(res).await;
    assert_eq!(xss["comment"], "hi");

    // Whitespace-only or pure-script comments are rejected with 422.
    for empty_like in ["   ", "<script>alert(1)</script>"] {
        let res = call(
            &app,
            json_req(
                "POST",
                &format!("/movies/{MOVIE_ID}/comments"),
                Some(&token_a),
                serde_json::json!({"comment": empty_like}),
            ),
        )
        .await;
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    // page=0 -> 400 JSON.
    let res = call(
        &app,
        json_req(
            "GET",
            "/comments?page=0",
            Some(&token_b),
            serde_json::json!({}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(body_json(res).await["code"], "bad_request");

    // List latest.
    let res = call(
        &app,
        json_req("GET", "/comments", Some(&token_b), serde_json::json!({})),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let list = body_json(res).await;
    assert_eq!(list.as_array().unwrap().len(), 2);

    // List per movie.
    let res = call(
        &app,
        json_req(
            "GET",
            &format!("/movies/{MOVIE_ID}/comments"),
            Some(&token_b),
            serde_json::json!({}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(body_json(res).await.as_array().unwrap().len(), 2);

    // Get one.
    let res = call(
        &app,
        json_req(
            "GET",
            &format!("/comments/{comment_id}"),
            Some(&token_b),
            serde_json::json!({}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);

    // Unknown comment / movie -> 404.
    let res = call(
        &app,
        json_req(
            "GET",
            "/comments/9999",
            Some(&token_b),
            serde_json::json!({}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    let res = call(
        &app,
        json_req(
            "GET",
            "/movies/bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb/comments",
            Some(&token_b),
            serde_json::json!({}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    let res = call(
        &app,
        json_req(
            "POST",
            "/comments",
            Some(&token_a),
            serde_json::json!({"comment": "x", "movie_id": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    // Too long -> 422.
    let res = call(
        &app,
        json_req(
            "POST",
            &format!("/movies/{MOVIE_ID}/comments"),
            Some(&token_a),
            serde_json::json!({"comment": "x".repeat(2001)}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Edit by non author -> 403.
    let res = call(
        &app,
        json_req(
            "PATCH",
            &format!("/comments/{comment_id}"),
            Some(&token_b),
            serde_json::json!({"comment": "hijacked"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // Edit by author -> 200.
    let res = call(
        &app,
        json_req(
            "PATCH",
            &format!("/comments/{comment_id}"),
            Some(&token_a),
            serde_json::json!({"comment": "edited", "username": "author"}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(body_json(res).await["comment"], "edited");

    // Delete by non author -> 403, by author -> 204.
    let res = call(
        &app,
        json_req(
            "DELETE",
            &format!("/comments/{comment_id}"),
            Some(&token_b),
            serde_json::json!({}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    let res = call(
        &app,
        json_req(
            "DELETE",
            &format!("/comments/{comment_id}"),
            Some(&token_a),
            serde_json::json!({}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    let res = call(
        &app,
        json_req(
            "GET",
            &format!("/comments/{comment_id}"),
            Some(&token_a),
            serde_json::json!({}),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}
