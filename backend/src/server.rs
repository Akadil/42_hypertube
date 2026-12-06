use std::{net::SocketAddr, sync::Arc};

use sqlx::postgres::PgPoolOptions;
use thiserror::Error;
use tokio::net::TcpListener;

use crate::{
    app::build_app,
    auth::{mailer::mailer_from_config, rate_limit::RateLimiter},
    config::{Config, ConfigError},
    movies::{
        metadata::provider_from_config,
        sources::{ArchiveOrg, LegitTorrents},
    },
    state::AppState,
    streaming::downloads::Downloads,
};

#[derive(Debug, Error)]
pub enum StartupError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// Boots the server: load config, connect and migrate the database, then
/// serve the router until Ctrl+C.
pub async fn run() -> Result<(), StartupError> {
    dotenvy::dotenv().ok();
    init_tracing();

    let config = Config::from_env()?;
    tracing::info!(host = %config.host, port = config.port, "starting hypertube");

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    tracing::info!("database migrations applied");

    let state = AppState {
        pool,
        mailer: Arc::from(mailer_from_config(&config)),
        rate_limiter: Arc::new(RateLimiter::new()),
        sources: vec![
            Arc::new(ArchiveOrg::new()),
            Arc::new(LegitTorrents::new()),
        ],
        metadata: provider_from_config(&config).map(Arc::from),
        downloads: Arc::new(Downloads::new()),
        config: Arc::new(config.clone()),
    };
    // Storage layout: <storage_path>/{movies,torrents,pictures}.
    tokio::fs::create_dir_all(format!("{}/movies", config.storage_path)).await?;
    tokio::fs::create_dir_all(format!("{}/torrents", config.storage_path)).await?;
    tokio::fs::create_dir_all(format!("{}/pictures", config.storage_path)).await?;
    let app = build_app(state);

    let addr = SocketAddr::new(config.host, config.port);
    let listener = TcpListener::bind(addr).await?;
    tracing::info!(%addr, "listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    Ok(())
}

fn init_tracing() {
    use tracing_subscriber::EnvFilter;
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,hypertube=debug")),
        )
        .init();
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}
