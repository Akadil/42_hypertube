//! On-disk storage of a torrent's data: files are preallocated inside one
//! directory per torrent, pieces are written at their byte offset, and
//! readers can stream ranges while the download is still running.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::streaming::torrent_file::{TorrentFileEntry, TorrentMeta};

/// One output file with its span inside the torrent's byte space.
#[derive(Debug, Clone)]
pub struct FileSlice {
    pub path: PathBuf,
    pub offset: i64,
    pub length: i64,
}

pub struct TorrentWriter {
    pub dir: PathBuf,
    pub files: Vec<FileSlice>,
    pub total_length: i64,
}

impl TorrentWriter {
    /// Creates the directory layout and preallocates every file.
    pub fn create(dir: &Path, meta: &TorrentMeta) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let mut files = Vec::new();
        for entry in &meta.files {
            let path = dir.join(entry.path.iter().collect::<PathBuf>());
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let file = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&path)?;
            file.set_len(entry.length as u64)?;
            files.push(FileSlice {
                path,
                offset: entry.offset,
                length: entry.length,
            });
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            total_length: meta.total_length,
            files,
        })
    }

    /// Opens an existing layout without truncating, e.g. to resume or to
    /// stream a completed download.
    pub fn open(dir: &Path, meta: &TorrentMeta) -> std::io::Result<Self> {
        let files = meta
            .files
            .iter()
            .map(|entry| FileSlice {
                path: dir.join(entry.path.iter().collect::<PathBuf>()),
                offset: entry.offset,
                length: entry.length,
            })
            .collect();
        Ok(Self {
            dir: dir.to_path_buf(),
            total_length: meta.total_length,
            files,
        })
    }

    /// Writes one full, verified piece at its byte offset, splitting it
    /// across file boundaries when needed.
    pub fn write_piece(
        &self,
        meta: &TorrentMeta,
        index: usize,
        data: &[u8],
    ) -> std::io::Result<()> {
        let piece_offset = index as i64 * meta.piece_length;
        let mut written = 0usize;
        while written < data.len() {
            let torrent_pos = piece_offset + written as i64;
            let slice = self
                .files
                .iter()
                .find(|f| torrent_pos >= f.offset && torrent_pos < f.offset + f.length)
                .ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::InvalidInput, "piece outside files")
                })?;
            let in_file = torrent_pos - slice.offset;
            let take = std::cmp::min(data.len() - written, (slice.length - in_file) as usize);
            let mut file = OpenOptions::new().write(true).open(&slice.path)?;
            file.seek(SeekFrom::Start(in_file as u64))?;
            file.write_all(&data[written..written + take])?;
            written += take;
        }
        Ok(())
    }

    /// Reads up to buf.len() bytes starting at a torrent byte offset.
    pub fn read(&self, offset: i64, buf: &mut [u8]) -> std::io::Result<usize> {
        let mut read = 0usize;
        while read < buf.len() {
            let torrent_pos = offset + read as i64;
            if torrent_pos >= self.total_length {
                break;
            }
            let Some(slice) = self
                .files
                .iter()
                .find(|f| torrent_pos >= f.offset && torrent_pos < f.offset + f.length)
            else {
                break;
            };
            let in_file = torrent_pos - slice.offset;
            let take = std::cmp::min(buf.len() - read, (slice.length - in_file) as usize);
            let mut file = File::open(&slice.path)?;
            file.seek(SeekFrom::Start(in_file as u64))?;
            let n = file.read(&mut buf[read..read + take])?;
            read += n;
            if n == 0 {
                break;
            }
        }
        Ok(read)
    }

    /// Path of the largest media file, for streaming.
    pub fn main_media_file(&self, meta: &TorrentMeta) -> Option<(PathBuf, i64, i64)> {
        const MEDIA_EXTENSIONS: [&str; 8] =
            ["mp4", "webm", "mkv", "avi", "mov", "m4v", "mpg", "ogv"];
        let mut best: Option<&TorrentFileEntry> = None;
        for entry in &meta.files {
            let ext = entry
                .path
                .last()
                .and_then(|name| name.rsplit('.').next())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            if MEDIA_EXTENSIONS.contains(&ext.as_str())
                && best.map(|b| entry.length > b.length).unwrap_or(true)
            {
                best = Some(entry);
            }
        }
        let entry = best.or(meta.files.iter().max_by_key(|f| f.length))?;
        Some((
            self.dir.join(entry.path.iter().collect::<PathBuf>()),
            entry.offset,
            entry.length,
        ))
    }

    /// Marks the download as fully complete.
    pub fn mark_done(&self) -> std::io::Result<()> {
        File::create(self.dir.join(".done"))?;
        Ok(())
    }

    pub fn is_done(&self) -> bool {
        self.dir.join(".done").exists()
    }

    /// Removes the whole download directory.
    pub fn remove(&self) -> std::io::Result<()> {
        std::fs::remove_dir_all(&self.dir)
    }
}
