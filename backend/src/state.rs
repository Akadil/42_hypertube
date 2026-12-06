use std::sync::Arc;

use sqlx::PgPool;

use crate::config::Config;

/// Shared state injected into every handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<Config>,
}
