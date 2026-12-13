use std::{io::Cursor, path::PathBuf};

use image::{ImageFormat, ImageReader, Limits};
use tokio::fs;
use uuid::Uuid;

use crate::{config::Config, error::ApiError};

/// Maximum accepted upload size, per openapi.yaml.
pub const MAX_PICTURE_BYTES: usize = 2 * 1024 * 1024;
/// Images larger than this are rejected before full decode to avoid decompression bombs.
pub const MAX_PICTURE_DIMENSION: u32 = 4096;
/// Upper bound on decoded pixel buffer allocation (64 MiB).
const MAX_DECODE_ALLOC_BYTES: u64 = 64 * 1024 * 1024;

pub fn pictures_dir(config: &Config) -> PathBuf {
    PathBuf::from(&config.storage_path).join("pictures")
}

/// Validates format and dimensions before decoding pixels, then re-encodes as PNG.
fn decode_and_reencode_png(bytes: &[u8]) -> Result<Vec<u8>, ApiError> {
    let mut header_reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ApiError::UnsupportedMediaType)?;
    match header_reader.format() {
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP) => {}
        _ => return Err(ApiError::UnsupportedMediaType),
    }

    // Only reading header metadata here (no pixel buffer is allocated), so
    // disable default decode limits to surface oversized dimensions as 400.
    header_reader.no_limits();
    let (width, height) = header_reader
        .into_dimensions()
        .map_err(|_| ApiError::UnsupportedMediaType)?;
    if width == 0 || height == 0 || width > MAX_PICTURE_DIMENSION || height > MAX_PICTURE_DIMENSION
    {
        return Err(ApiError::BadRequest(format!(
            "image must be at most {MAX_PICTURE_DIMENSION}x{MAX_PICTURE_DIMENSION} pixels"
        )));
    }

    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ApiError::UnsupportedMediaType)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_PICTURE_DIMENSION);
    limits.max_image_height = Some(MAX_PICTURE_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);
    decoder.limits(limits);

    let image = decoder
        .decode()
        .map_err(|_| ApiError::UnsupportedMediaType)?;
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png).map_err(|err| {
        tracing::error!(error = %err, "image re-encode failed");
        ApiError::Internal
    })?;
    Ok(png.into_inner())
}

/// Validates the uploaded bytes as a real image, re-encodes it as PNG and
/// stores it. Returns the public URL path of the stored file.
pub async fn store(config: &Config, user_id: i64, bytes: Vec<u8>) -> Result<String, ApiError> {
    let png = tokio::task::spawn_blocking(move || decode_and_reencode_png(&bytes))
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "image decode task failed");
            ApiError::Internal
        })??;

    let filename = format!("{user_id}-{}.png", Uuid::new_v4().simple());
    let dir = pictures_dir(config);
    fs::create_dir_all(&dir).await.map_err(|err| {
        tracing::error!(error = %err, "could not create pictures dir");
        ApiError::Internal
    })?;
    fs::write(dir.join(&filename), png).await.map_err(|err| {
        tracing::error!(error = %err, "could not write picture");
        ApiError::Internal
    })?;
    Ok(format!("/pictures/{filename}"))
}

/// Removes a previously stored picture file owned by `user_id`. Only local
/// `/pictures/{user_id}-...` files are touched.
pub async fn remove(config: &Config, user_id: i64, url: &str) {
    let Some(filename) = url.strip_prefix("/pictures/") else {
        return;
    };
    let owner_prefix = format!("{user_id}-");
    if !filename.starts_with(&owner_prefix)
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains("..")
    {
        return;
    }
    let path = pictures_dir(config).join(filename);
    if let Err(err) = fs::remove_file(&path).await {
        if err.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!(error = %err, path = ?path, "could not remove old picture");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    #[test]
    fn rejects_oversized_png_header_before_decoding() {
        // Start from a valid 1x1 PNG and patch IHDR dimensions to 50000x50000.
        let img = image::DynamicImage::new_rgb8(1, 1);
        let mut buf = Cursor::new(Vec::new());
        img.write_to(&mut buf, ImageFormat::Png).unwrap();
        let mut bytes = buf.into_inner();
        // PNG layout: 8-byte signature, 4-byte length, 4-byte "IHDR", 4-byte width, 4-byte height.
        bytes[16..20].copy_from_slice(&50_000u32.to_be_bytes());
        bytes[20..24].copy_from_slice(&50_000u32.to_be_bytes());
        let crc = crc32(&bytes[12..29]);
        bytes[29..33].copy_from_slice(&crc.to_be_bytes());

        let err = decode_and_reencode_png(&bytes).unwrap_err();
        assert!(matches!(err, ApiError::BadRequest(_)));
    }
}
