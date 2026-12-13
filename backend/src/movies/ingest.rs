//! Turns a raw source result into a stored movie row: resolves the
//! torrent identity (infohash), downloads and caches the .torrent file
//! when the source gave a URL, and enriches via the metadata provider.

use std::{path::PathBuf, time::Duration};

use crate::{
    error::ApiError,
    movies::{model::Movie, repo, sources::RawMovie},
    state::AppState,
    streaming::torrent_file::{parse_magnet, parse_torrent},
};

/// Maximum size of a downloaded .torrent file.
const MAX_TORRENT_FILE_BYTES: usize = 5 * 1024 * 1024;
const TORRENT_HTTP_TIMEOUT: Duration = Duration::from_secs(15);

/// Ingests one raw result. Returns the movie id, or None when the torrent
/// could not be resolved. Already known movies are returned without
/// re-enriching.
pub async fn ingest(state: &AppState, raw: &RawMovie) -> Result<Option<String>, ApiError> {
    let info_hash_hex = match resolve_identity(state, raw).await? {
        Some(hex) => hex,
        None => return Ok(None),
    };

    if repo::by_id(&state.pool, &info_hash_hex).await?.is_some() {
        return Ok(Some(info_hash_hex));
    }

    let metadata = match &state.metadata {
        Some(provider) => provider.enrich(&raw.name, None).await,
        None => None,
    };

    let movie = Movie {
        id: info_hash_hex.clone(),
        name: raw.name.clone(),
        year: metadata.as_ref().and_then(|m| m.year),
        rating: metadata.as_ref().and_then(|m| m.rating),
        cover_url: metadata.as_ref().and_then(|m| m.cover_url.clone()),
        length_min: metadata.as_ref().and_then(|m| m.length_min),
        summary: metadata.as_ref().and_then(|m| m.summary.clone()),
        genres: metadata
            .as_ref()
            .map(|m| m.genres.clone())
            .unwrap_or_default(),
        cast: metadata
            .as_ref()
            .and_then(|m| serde_json::to_value(&m.cast).ok())
            .unwrap_or_else(|| serde_json::json!([])),
        torrent_url: raw.torrent_url.clone(),
        source: raw.source.to_string(),
        size_bytes: raw.size_bytes,
        seeders: raw.seeders,
        popularity: raw.seeders.unwrap_or(0),
        subtitle_langs: Vec::new(),
    };
    repo::upsert(&state.pool, &movie).await?;
    Ok(Some(info_hash_hex))
}

/// Resolves the infohash of a raw result. For magnet links it is parsed
/// directly; for .torrent URLs the file is downloaded, cached on disk and
/// parsed.
async fn resolve_identity(state: &AppState, raw: &RawMovie) -> Result<Option<String>, ApiError> {
    if raw.torrent_url.starts_with("magnet:") {
        let (hash, _trackers) = parse_magnet(&raw.torrent_url).map_err(|err| {
            tracing::warn!(error = %err, "bad magnet link");
            ApiError::BadRequest("bad magnet link".to_string())
        })?;
        return Ok(Some(hash.iter().map(|b| format!("{b:02x}")).collect()));
    }

    let bytes = download_torrent_file(&raw.torrent_url).await?;
    let meta = parse_torrent(&bytes).map_err(|err| {
        tracing::warn!(error = %err, "bad torrent file");
        ApiError::BadRequest("bad torrent file".to_string())
    })?;
    let hex = meta.info_hash_hex();
    // Cache the metainfo file for the download engine.
    let dir = PathBuf::from(&state.config.storage_path).join("torrents");
    tokio::fs::create_dir_all(&dir).await.map_err(|err| {
        tracing::error!(error = %err, "could not create torrents dir");
        ApiError::Internal
    })?;
    tokio::fs::write(dir.join(format!("{hex}.torrent")), &bytes)
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "could not cache torrent file");
            ApiError::Internal
        })?;
    Ok(Some(hex))
}

async fn download_torrent_file(url: &str) -> Result<Vec<u8>, ApiError> {
    let client = reqwest::Client::builder()
        .timeout(TORRENT_HTTP_TIMEOUT)
        .build()
        .map_err(|err| {
            tracing::error!(error = %err, "could not build torrent http client");
            ApiError::Internal
        })?;
    let resp = client.get(url).send().await.map_err(|err| {
        tracing::warn!(error = %err, url, "torrent download failed");
        ApiError::BadRequest("could not download torrent file".to_string())
    })?;
    let mut resp = resp.error_for_status().map_err(|err| {
        tracing::warn!(error = %err, url, "torrent download failed");
        ApiError::BadRequest("could not download torrent file".to_string())
    })?;
    if resp
        .content_length()
        .is_some_and(|len| len > MAX_TORRENT_FILE_BYTES as u64)
    {
        return Err(ApiError::PayloadTooLarge);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|err| {
        tracing::warn!(error = %err, url, "torrent read failed");
        ApiError::BadRequest("could not read torrent file".to_string())
    })? {
        if bytes.len() + chunk.len() > MAX_TORRENT_FILE_BYTES {
            return Err(ApiError::PayloadTooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
