use axum::Json;
use serde::Serialize;

#[derive(Serialize)]
pub struct Health {
    pub status: &'static str,
}

/// Liveness probe. Deliberately independent of the database so it stays
/// cheap and answers even when Postgres is down.
pub async fn health() -> Json<Health> {
    Json(Health { status: "ok" })
}
