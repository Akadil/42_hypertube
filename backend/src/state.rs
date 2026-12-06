use std::sync::Arc;

use sqlx::PgPool;

use crate::{
    auth::{mailer::Mailer, rate_limit::RateLimiter},
    config::Config,
};

/// Shared state injected into every handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<Config>,
    pub mailer: Arc<dyn Mailer>,
    pub rate_limiter: Arc<RateLimiter>,
}
