use std::sync::Arc;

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
    auth::{mailer::LogMailer, rate_limit::RateLimiter},
    config::Config,
    movies::{
        dto::CastMember,
        metadata::{MetadataProvider, MovieMetadata},
        sources::{RawMovie, TorrentSource},
    },
    state::AppState,
};

fn magnet(hash: &str, name: &str) -> String {
    format!("magnet:?xt=urn:btih:{hash}&dn={name}")
}

fn raw(hash: &str, name: &str, seeders: i32, source: &'static str) -> RawMovie {
    RawMovie {
        name: name.to_string(),
        torrent_url: magnet(hash, name),
        size_bytes: Some(1000),
        seeders: Some(seeders),
        source,
    }
}

struct MockSource {
    name: &'static str,
    popular: Vec<RawMovie>,
    search: Vec<RawMovie>,
}

#[async_trait]
impl TorrentSource for MockSource {
    fn name(&self) -> &'static str {
        self.name
    }

    async fn search(&self, _query: &str, _limit: usize) -> Result<Vec<RawMovie>, String> {
        Ok(self.search.clone())
    }

    async fn popular(&self, _limit: usize) -> Result<Vec<RawMovie>, String> {
        Ok(self.popular.clone())
    }
}

struct MockMetadata;

#[async_trait]
impl MetadataProvider for MockMetadata {
    fn name(&self) -> &'static str {
        "mock"
    }

    async fn enrich(&self, _name: &str, _year: Option<i32>) -> Option<MovieMetadata> {
        Some(MovieMetadata {
            year: Some(2001),
            rating: Some(8.5),
            cover_url: Some("https://img.example/cover.jpg".to_string()),
            length_min: Some(90),
            summary: Some("A test movie.".to_string()),
            genres: vec!["Animation".to_string()],
            cast: vec![CastMember {
                name: "D. Director".to_string(),
                role: "director".to_string(),
            }],
        })
    }
}

fn app(pool: PgPool) -> Router {
    let source_a = MockSource {
        name: "mock-a",
        popular: vec![raw(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "Alpha",
            5,
            "mock-a",
        )],
        search: vec![raw(
            "cccccccccccccccccccccccccccccccccccccccc",
            "Test One",
            1,
            "mock-a",
        )],
    };
    let source_b = MockSource {
        name: "mock-b",
        popular: vec![raw(
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "Beta",
            50,
            "mock-b",
        )],
        search: vec![raw(
            "dddddddddddddddddddddddddddddddddddddddd",
            "Test Two",
            2,
            "mock-b",
        )],
    };
    build_app(AppState {
        pool,
        config: Arc::new(Config::default()),
        mailer: Arc::new(LogMailer),
        rate_limiter: Arc::new(RateLimiter::new()),
        sources: vec![Arc::new(source_a), Arc::new(source_b)],
        metadata: Some(Arc::new(MockMetadata)),
        downloads: std::sync::Arc::new(hypertube::streaming::downloads::Downloads::new()),
    })
}

async fn call(app: &Router, req: Request<Body>) -> Response {
    app.clone().oneshot(req).await.expect("a response")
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

async fn login(app: &Router) -> String {
    let res = call(
        app,
        Request::builder()
            .method("POST")
            .uri("/auth/register")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({
                    "email": "cine@example.com",
                    "username": "cine",
                    "first_name": "Cine",
                    "last_name": "Phile",
                    "password": "Str0ngPass"
                })
                .to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(res.status(), StatusCode::CREATED);
    let res = call(
        app,
        Request::builder()
            .method("POST")
            .uri("/auth/login")
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"username": "cine", "password": "Str0ngPass"}).to_string(),
            ))
            .unwrap(),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    body_json(res).await["access_token"]
        .as_str()
        .unwrap()
        .to_string()
}

#[sqlx::test(migrations = "./migrations")]
async fn front_page_is_public_and_popular_first(pool: PgPool) {
    let app = app(pool);
    let res = call(&app, get("/movies", None)).await;
    assert_eq!(res.status(), StatusCode::OK);
    let page = body_json(res).await;
    let items = page["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    // Popularity sort: Beta (50 seeders) before Alpha (5).
    assert_eq!(items[0]["name"], "Beta");
    assert_eq!(items[1]["name"], "Alpha");
    // Anonymous callers get no watched flag.
    assert!(items[0].get("watched").is_none());
    // Enrichment from the mock metadata provider.
    assert_eq!(items[0]["rating"], 8.5);
    assert_eq!(items[0]["year"], 2001);
    assert_eq!(page["has_more"], false);
}

#[sqlx::test(migrations = "./migrations")]
async fn search_requires_auth_and_sorts_by_name(pool: PgPool) {
    let app = app(pool);

    let res = call(&app, get("/movies?query=test", None)).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    let token = login(&app).await;
    let res = call(&app, get("/movies?query=test", Some(&token))).await;
    assert_eq!(res.status(), StatusCode::OK);
    let page = body_json(res).await;
    let items = page["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["name"], "Test One");
    assert_eq!(items[1]["name"], "Test Two");
    // Authenticated callers get the watched flag.
    assert_eq!(items[0]["watched"], false);

    // Bad sort value -> 400.
    let res = call(&app, get("/movies?sort=bogus", Some(&token))).await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // order without auth -> 401.
    let res = call(&app, get("/movies?order=asc", None)).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // SQL LIKE wildcard `%` in query must not match unrelated titles.
    let res = call(&app, get("/movies?query=%25", Some(&token))).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(body_json(res).await["items"].as_array().unwrap().len(), 0);

    // Out-of-range filters and page=0 -> 400 JSON.
    for uri in [
        "/movies?page=0",
        "/movies?year_from=1800",
        "/movies?rating_min=NaN",
        "/movies?rating_max=11",
    ] {
        let res = call(&app, get(uri, Some(&token))).await;
        assert_eq!(res.status(), StatusCode::BAD_REQUEST, "uri: {uri}");
        assert_eq!(body_json(res).await["code"], "bad_request");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn pagination_and_filters(pool: PgPool) {
    let app = app(pool);
    let token = login(&app).await;
    call(&app, get("/movies?query=test", Some(&token))).await;

    let res = call(&app, get("/movies?query=test&limit=1&page=1", Some(&token))).await;
    let page = body_json(res).await;
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    assert_eq!(page["has_more"], true);

    let res = call(&app, get("/movies?query=test&limit=1&page=2", Some(&token))).await;
    let page = body_json(res).await;
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    assert_eq!(page["has_more"], false);

    // Genre filter from enrichment (case-insensitive).
    let res = call(
        &app,
        get("/movies?query=test&genre=Animation", Some(&token)),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(body_json(res).await["items"].as_array().unwrap().len(), 2);
    let res = call(
        &app,
        get("/movies?query=test&genre=animation", Some(&token)),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(body_json(res).await["items"].as_array().unwrap().len(), 2);
    let res = call(&app, get("/movies?query=test&genre=Horror", Some(&token))).await;
    assert_eq!(body_json(res).await["items"].as_array().unwrap().len(), 0);

    // Rating filter.
    let res = call(&app, get("/movies?query=test&rating_min=9", Some(&token))).await;
    assert_eq!(body_json(res).await["items"].as_array().unwrap().len(), 0);

    // Genres endpoint.
    let res = call(&app, get("/movies/genres", Some(&token))).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(body_json(res).await, serde_json::json!(["Animation"]));
}

#[sqlx::test(migrations = "./migrations")]
async fn movie_detail_and_watched_state(pool: PgPool) {
    let app = app(pool);
    let token = login(&app).await;
    call(&app, get("/movies", Some(&token))).await;

    let id = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    // Movie details require authentication per openapi.yaml and the subject.
    let res = call(&app, get(&format!("/movies/{id}"), None)).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    let res = call(&app, get(&format!("/movies/{id}"), Some(&token))).await;
    assert_eq!(res.status(), StatusCode::OK);
    let movie = body_json(res).await;
    assert_eq!(movie["name"], "Beta");
    assert_eq!(movie["comments_count"], 0);
    assert_eq!(movie["watched"], false);
    assert_eq!(movie["cast"][0]["name"], "D. Director");

    // Unknown movie -> 404.
    let res = call(
        &app,
        get(
            "/movies/eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
            Some(&token),
        ),
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    // Mark watched.
    let req = Request::builder()
        .method("PUT")
        .uri(format!("/movies/{id}/watched"))
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let res = call(&app, req).await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    let res = call(&app, get(&format!("/movies/{id}"), Some(&token))).await;
    assert_eq!(body_json(res).await["watched"], true);

    // Unmark.
    let req = Request::builder()
        .method("DELETE")
        .uri(format!("/movies/{id}/watched"))
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let res = call(&app, req).await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    let res = call(&app, get(&format!("/movies/{id}"), Some(&token))).await;
    assert_eq!(body_json(res).await["watched"], false);

    // Watched endpoint needs auth and an existing movie.
    let req = Request::builder()
        .method("PUT")
        .uri(format!("/movies/{id}/watched"))
        .body(Body::empty())
        .unwrap();
    let res = call(&app, req).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    let req = Request::builder()
        .method("PUT")
        .uri("/movies/eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee/watched")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let res = call(&app, req).await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}
