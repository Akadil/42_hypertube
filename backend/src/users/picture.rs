use std::path::PathBuf;

use tokio::fs;
use uuid::Uuid;

use crate::{config::Config, error::ApiError};

/// Maximum accepted upload size, per openapi.yaml.
pub const MAX_PICTURE_BYTES: usize = 2 * 1024 * 1024;
/// Images larger than this are rejected to avoid decompression bombs.
pub const MAX_PICTURE_DIMENSION: u32 = 4096;

pub fn pictures_dir(config: &Config) -> PathBuf {
    PathBuf::from(&config.storage_path).join("pictures")
}

/// Validates the uploaded bytes as a real image, re-encodes it as PNG and
/// stores it. Returns the public URL path of the stored file.
pub async fn store(config: &Config, user_id: i64, bytes: &[u8]) -> Result<String, ApiError> {
    let image = image::load_from_memory(bytes).map_err(|_| ApiError::UnsupportedMediaType)?;
    if image.width() > MAX_PICTURE_DIMENSION || image.height() > MAX_PICTURE_DIMENSION {
        return Err(ApiError::BadRequest(format!(
            "image must be at most {MAX_PICTURE_DIMENSION}x{MAX_PICTURE_DIMENSION} pixels"
        )));
    }
    // Re-encode server side so the stored file is always a plain PNG,
    // whatever the client sent.
    let mut png = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|err| {
            tracing::error!(error = %err, "image re-encode failed");
            ApiError::Internal
        })?;

    let filename = format!("{user_id}-{}.png", Uuid::new_v4().simple());
    let dir = pictures_dir(config);
    fs::create_dir_all(&dir).await.map_err(|err| {
        tracing::error!(error = %err, "could not create pictures dir");
        ApiError::Internal
    })?;
    fs::write(dir.join(&filename), png.into_inner())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "could not write picture");
            ApiError::Internal
        })?;
    Ok(format!("/pictures/{filename}"))
}

/// Removes a previously stored picture file. Only local /pictures/ URLs
/// are touched.
pub async fn remove(config: &Config, url: &str) {
    if let Some(filename) = url.strip_prefix("/pictures/") {
        if filename.contains('/') || filename.contains("..") {
            return;
        }
        let path = pictures_dir(config).join(filename);
        if let Err(err) = fs::remove_file(&path).await {
            if err.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(error = %err, path = ?path, "could not remove old picture");
            }
        }
    }
}
