//! Registry of running downloads, keyed by movie id (infohash). Starting a
//! download twice returns the same handle, and a finished download on
//! disk is served without touching the network.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::{
    config::Config,
    error::ApiError,
    movies::model::Movie,
    streaming::{
        disk::TorrentWriter,
        engine::{spawn_run, DownloadHandle, Status},
        torrent_file::parse_torrent,
    },
};

pub struct Downloads {
    map: Mutex<HashMap<String, Arc<DownloadHandle>>>,
}

impl Downloads {
    pub fn new() -> Self {
        Self {
            map: Mutex::new(HashMap::new()),
        }
    }

    pub fn get(&self, id: &str) -> Option<Arc<DownloadHandle>> {
        self.map.lock().expect("downloads mutex").get(id).cloned()
    }

    /// Returns the handle for a movie, starting the download if needed.
    pub async fn get_or_start(
        &self,
        config: &Config,
        movie: &Movie,
    ) -> Result<Arc<DownloadHandle>, ApiError> {
        if let Some(handle) = self.get(&movie.id) {
            return Ok(handle);
        }

        let meta = load_meta(config, movie).await?;
        let dir = PathBuf::from(&config.storage_path)
            .join("movies")
            .join(&movie.id);
        let writer = if dir.join(".done").exists() {
            TorrentWriter::open(&dir, &meta).map_err(|err| {
                tracing::error!(error = %err, "could not open finished download");
                ApiError::Internal
            })?
        } else {
            TorrentWriter::create(&dir, &meta).map_err(|err| {
                tracing::error!(error = %err, "could not create download dir");
                ApiError::Internal
            })?
        };

        let handle = Arc::new(DownloadHandle::new(movie.id.clone(), meta, writer));
        if handle.writer.is_done() {
            handle.set_status(Status::Complete);
        } else {
            let trackers = handle.meta.trackers.clone();
            spawn_run(handle.clone(), trackers, config.port);
        }
        self.map
            .lock()
            .expect("downloads mutex")
            .insert(movie.id.clone(), handle.clone());
        Ok(handle)
    }

    /// Drops a handle from the registry, e.g. after the cleanup job
    /// deleted its files.
    pub fn remove(&self, id: &str) {
        self.map.lock().expect("downloads mutex").remove(id);
    }
}

impl Default for Downloads {
    fn default() -> Self {
        Self::new()
    }
}

/// Loads the torrent metainfo: from the local cache when present, otherwise
/// by downloading the .torrent file. Magnet links without a cached file
/// cannot be resolved without peer metadata exchange, which we do not
/// implement, so they fail with a clear error.
async fn load_meta(
    config: &Config,
    movie: &Movie,
) -> Result<crate::streaming::torrent_file::TorrentMeta, ApiError> {
    let cache = PathBuf::from(&config.storage_path)
        .join("torrents")
        .join(format!("{}.torrent", movie.id));
    if let Ok(bytes) = tokio::fs::read(&cache).await {
        return parse_torrent(&bytes).map_err(|err| {
            tracing::error!(error = %err, "cached torrent file is invalid");
            ApiError::Internal
        });
    }
    if movie.torrent_url.starts_with("http") {
        let bytes = reqwest::get(&movie.torrent_url)
            .await
            .map_err(|err| ApiError::BadRequest(format!("could not fetch torrent: {err}")))?
            .error_for_status()
            .map_err(|err| ApiError::BadRequest(format!("could not fetch torrent: {err}")))?
            .bytes()
            .await
            .map_err(|err| ApiError::BadRequest(format!("could not read torrent: {err}")))?;
        if let Some(parent) = cache.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|_| ApiError::Internal)?;
        }
        tokio::fs::write(&cache, &bytes)
            .await
            .map_err(|_| ApiError::Internal)?;
        return parse_torrent(&bytes).map_err(ApiError::BadRequest);
    }
    Err(ApiError::BadRequest(
        "magnet metadata not cached yet; the torrent file is needed to start the download"
            .to_string(),
    ))
}
