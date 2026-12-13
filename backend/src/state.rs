use std::sync::Arc;

use sqlx::PgPool;

use crate::{
    auth::{mailer::Mailer, rate_limit::RateLimiter},
    config::Config,
    movies::{metadata::MetadataProvider, sources::TorrentSource},
    streaming::downloads::Downloads,
};

/// Shared state injected into every handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<Config>,
    pub mailer: Arc<dyn Mailer>,
    pub rate_limiter: Arc<RateLimiter>,
    /// External legal torrent sources queried by the library search.
    pub sources: Vec<Arc<dyn TorrentSource>>,
    /// OMDb/TMDb enrichment provider, when an API key is configured.
    pub metadata: Option<Arc<dyn MetadataProvider>>,
    /// Running torrent downloads, keyed by movie id.
    pub downloads: Arc<Downloads>,
}
