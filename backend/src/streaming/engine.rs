//! The download engine: announces to trackers, connects to peers, requests
//! pieces sequentially (so streaming can start early), verifies each piece
//! against its SHA-1 and writes it to disk.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::task::Waker;
use std::time::{Duration, Instant};

use sha1::{Digest, Sha1};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::sync::Notify;

use crate::streaming::{
    disk::TorrentWriter,
    torrent_file::TorrentMeta,
    tracker,
    wire::{self, Message},
};

/// How many peers we connect to at most.
pub const MAX_PEERS: usize = 30;
/// Outstanding block requests per peer.
const PIPELINE_DEPTH: usize = 8;
/// Once this many bytes from the start are downloaded, streaming may begin.
pub const BUFFER_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    NotStarted,
    Downloading,
    ReadyToStream,
    Converting,
    Complete,
    Error,
}

impl Status {
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::NotStarted => "not_started",
            Status::Downloading => "downloading",
            Status::ReadyToStream => "ready_to_stream",
            Status::Converting => "converting",
            Status::Complete => "complete",
            Status::Error => "error",
        }
    }
}

/// Mutable state of one download, guarded by a mutex.
pub struct EngineState {
    pub status: Status,
    have: Vec<bool>,
    piece_buffers: HashMap<u32, (Vec<u8>, usize)>,
    in_flight: HashSet<(u32, u32)>,
    pub downloaded_pieces: usize,
    pub total_pieces: usize,
    pub peers: usize,
    pub connected: HashSet<SocketAddr>,
    pub bytes_downloaded: u64,
    pub started_at: Instant,
    pub error: Option<String>,
    ready_announced: bool,
}

/// Handle to one torrent download. Cloned into peer tasks and handlers.
pub struct DownloadHandle {
    pub info_hash: String,
    pub peer_id: [u8; 20],
    pub meta: TorrentMeta,
    pub writer: TorrentWriter,
    state: Mutex<EngineState>,
    notify: Notify,
    waiters: Mutex<Vec<Waker>>,
    /// Extra peers injected manually, used by tests.
    pub extra_peers: Mutex<Vec<SocketAddr>>,
    /// Kicked when an extra peer is added, to trigger an announce round now.
    kick: Notify,
}

impl DownloadHandle {
    pub fn new(info_hash: String, meta: TorrentMeta, writer: TorrentWriter) -> Self {
        let total_pieces = meta.pieces.len();
        let mut peer_id = [0u8; 20];
        peer_id[..8].copy_from_slice(b"-HT0001-");
        for byte in &mut peer_id[8..] {
            *byte = rand_byte();
        }
        Self {
            info_hash,
            peer_id,
            state: Mutex::new(EngineState {
                status: Status::NotStarted,
                have: vec![false; total_pieces],
                piece_buffers: HashMap::new(),
                in_flight: HashSet::new(),
                downloaded_pieces: 0,
                total_pieces,
                peers: 0,
                connected: HashSet::new(),
                bytes_downloaded: 0,
                started_at: Instant::now(),
                error: None,
                ready_announced: false,
            }),
            notify: Notify::new(),
            waiters: Mutex::new(Vec::new()),
            writer,
            meta,
            extra_peers: Mutex::new(Vec::new()),
            kick: Notify::new(),
        }
    }

    /// Adds a peer address manually and triggers an announce round.
    pub fn add_peer(&self, addr: SocketAddr) {
        self.extra_peers
            .lock()
            .expect("extra peers mutex")
            .push(addr);
        self.kick.notify_one();
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, EngineState> {
        self.state.lock().expect("engine state mutex")
    }

    /// Snapshot of the public status fields.
    pub fn snapshot(&self) -> (Status, f64, usize, u64) {
        let state = self.lock();
        let elapsed = state.started_at.elapsed().as_secs_f64().max(0.001);
        let speed = (state.bytes_downloaded as f64 / elapsed) as u64;
        (
            state.status,
            state.downloaded_pieces as f64 / state.total_pieces.max(1) as f64,
            state.peers,
            speed,
        )
    }

    pub fn status(&self) -> Status {
        self.lock().status
    }

    pub fn error(&self) -> Option<String> {
        self.lock().error.clone()
    }

    pub fn set_status(&self, status: Status) {
        let mut state = self.lock();
        state.status = status;
        drop(state);
        self.notify.notify_waiters();
        self.wake_all();
    }

    /// True when every piece covering [offset, offset+len) is downloaded.
    pub fn range_available(&self, offset: u64, len: u64) -> bool {
        let state = self.lock();
        range_available_in(&state, self.meta.piece_length as u64, offset, len)
    }

    /// Picks the next block to request from a peer, in sequential piece
    /// order so the start of the file arrives first.
    pub fn next_request(&self, peer_have: &[u8]) -> Option<(u32, u32, u32)> {
        let mut state = self.lock();
        if state.status == Status::Complete || state.status == Status::Error {
            return None;
        }
        let piece_length = self.meta.piece_length;
        for index in 0..state.total_pieces as u32 {
            if state.have[index as usize] {
                continue;
            }
            if !wire::bitfield_get(peer_have, index as usize) {
                continue;
            }
            let piece_size = piece_size(&self.meta, index);
            for (begin, length) in wire::piece_blocks(piece_length, piece_size as i64) {
                if !state.in_flight.contains(&(index, begin)) {
                    state.in_flight.insert((index, begin));
                    return Some((index, begin, length));
                }
            }
        }
        None
    }

    /// Records one received block. When the piece is complete it is
    /// verified against its SHA-1 and written to disk.
    pub fn on_block(&self, index: u32, begin: u32, block: &[u8]) -> Result<(), String> {
        let piece_size = piece_size(&self.meta, index);
        let mut state = self.lock();
        state.in_flight.remove(&(index, begin));
        if state.have[index as usize] {
            return Ok(());
        }
        let entry = state
            .piece_buffers
            .entry(index)
            .or_insert_with(|| (vec![0u8; piece_size], 0));
        let (buffer, received) = entry;
        let begin = begin as usize;
        if begin + block.len() > buffer.len() {
            return Err("block out of piece bounds".to_string());
        }
        buffer[begin..begin + block.len()].copy_from_slice(block);
        *received += block.len();
        if *received < piece_size {
            return Ok(());
        }
        let data = state.piece_buffers.remove(&index).unwrap().0;
        let expected: [u8; 20] = self.meta.pieces[index as usize];
        let actual: [u8; 20] = Sha1::digest(&data).into();
        if actual != expected {
            return Err(format!("piece {index} failed SHA-1 verification"));
        }
        drop(state);
        self.writer
            .write_piece(&self.meta, index as usize, &data)
            .map_err(|err| format!("disk write failed: {err}"))?;
        let mut state = self.lock();
        state.have[index as usize] = true;
        state.downloaded_pieces += 1;
        state.bytes_downloaded += data.len() as u64;
        let all_done = state.downloaded_pieces == state.total_pieces;
        let ready = !state.ready_announced
            && range_available_in(
                &state,
                self.meta.piece_length as u64,
                0,
                BUFFER_BYTES.min(self.writer.total_length as u64),
            );
        if ready {
            state.ready_announced = true;
            if state.status == Status::Downloading {
                state.status = Status::ReadyToStream;
            }
        }
        if all_done {
            state.status = Status::Complete;
        }
        drop(state);
        if all_done {
            if let Err(err) = self.writer.mark_done() {
                tracing::error!(error = %err, "could not write .done marker");
            }
        }
        self.notify.notify_waiters();
        self.wake_all();
        Ok(())
    }

    /// Registers a waker to be woken when new pieces arrive (for AsyncRead).
    pub fn register_waiter(&self, waker: &Waker) {
        let mut waiters = self.waiters.lock().expect("waiters mutex");
        if !waiters.iter().any(|w| w.will_wake(waker)) {
            waiters.push(waker.clone());
        }
    }

    fn wake_all(&self) {
        let mut waiters = self.waiters.lock().expect("waiters mutex");
        for waker in waiters.drain(..) {
            waker.wake();
        }
    }

    /// Reads bytes from the torrent data space, if available.
    pub fn read(&self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        self.writer.read(offset as i64, buf)
    }

    /// Waits until a byte range is downloaded (or the download fails).
    pub async fn wait_available(&self, offset: u64, len: u64) -> Result<(), String> {
        loop {
            if self.range_available(offset, len) {
                return Ok(());
            }
            let status = self.status();
            match status {
                Status::Error => {
                    return Err(self.error().unwrap_or_else(|| "download failed".into()))
                }
                Status::Complete => return Ok(()),
                _ => {}
            }
            let notified = self.notify.notified();
            tokio::pin!(notified);
            if tokio::time::timeout(Duration::from_secs(10), &mut notified)
                .await
                .is_err()
            {
                continue;
            }
        }
    }
}

/// Range check against an already locked state, for use inside on_block.
fn range_available_in(state: &EngineState, piece_length: u64, offset: u64, len: u64) -> bool {
    if len == 0 {
        return true;
    }
    let first = (offset / piece_length) as usize;
    let last = ((offset + len - 1) / piece_length) as usize;
    (first..=last).all(|i| state.have.get(i).copied().unwrap_or(false))
}

fn piece_size(meta: &TorrentMeta, index: u32) -> usize {
    let piece_length = meta.piece_length as usize;
    let last = meta.total_length as usize - index as usize * piece_length;
    std::cmp::min(piece_length, last)
}

fn rand_byte() -> u8 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    (nanos as u8) ^ (std::process::id() as u8)
}

/// Spawns the background task that announces, connects peers and drives
/// the download to completion.
pub fn spawn_run(handle: Arc<DownloadHandle>, trackers: Vec<String>, listen_port: u16) {
    tokio::spawn(async move {
        handle.set_status(Status::Downloading);
        let mut reannounce = tokio::time::interval(Duration::from_secs(30));
        reannounce.tick().await; // consume the immediate first tick
        loop {
            let (status, _, peers, _) = handle.snapshot();
            if status == Status::Complete || status == Status::Error {
                break;
            }
            let mut candidates: Vec<SocketAddr> = Vec::new();
            {
                let extra = handle
                    .extra_peers
                    .lock()
                    .expect("extra peers mutex")
                    .clone();
                candidates.extend(extra);
            }
            let left = handle.writer.total_length - handle.lock().bytes_downloaded as i64;
            for tracker_url in &trackers {
                match tracker::announce(
                    tracker_url,
                    &handle.meta,
                    &handle.peer_id,
                    listen_port,
                    left.max(0),
                    "started",
                )
                .await
                {
                    Ok(list) => candidates.extend(list),
                    Err(err) => {
                        tracing::warn!(error = %err, tracker = tracker_url, "announce failed")
                    }
                }
            }
            candidates.sort();
            candidates.dedup();
            let wanted = MAX_PEERS.saturating_sub(peers);
            for addr in candidates.into_iter().take(wanted) {
                let spawned = {
                    let mut state = handle.lock();
                    if state.connected.contains(&addr) {
                        false
                    } else {
                        state.connected.insert(addr);
                        true
                    }
                };
                if spawned {
                    let handle = handle.clone();
                    tokio::spawn(async move {
                        run_peer(handle.clone(), addr).await;
                        let mut state = handle.lock();
                        state.connected.remove(&addr);
                        state.peers = state.peers.saturating_sub(1);
                    });
                }
            }
            tokio::select! {
                _ = reannounce.tick() => {}
                _ = handle.kick.notified() => {}
            }
        }
    });
}

async fn run_peer(handle: Arc<DownloadHandle>, addr: SocketAddr) {
    {
        let mut state = handle.lock();
        state.peers += 1;
    }
    if let Err(err) = peer_session(&handle, addr).await {
        tracing::debug!(error = %err, %addr, "peer session ended");
    }
}

async fn peer_session(handle: &Arc<DownloadHandle>, addr: SocketAddr) -> std::io::Result<()> {
    let stream = tokio::time::timeout(Duration::from_secs(10), TcpStream::connect(addr))
        .await
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::TimedOut, "connect timeout"))??;
    stream.set_nodelay(true)?;
    let (mut reader, mut writer) = stream.into_split();
    wire::write_handshake(&mut writer, &handle.meta.info_hash, &handle.peer_id).await?;
    let (their_hash, _their_peer_id) = wire::read_handshake(&mut reader).await?;
    if their_hash != handle.meta.info_hash {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "infohash mismatch",
        ));
    }
    writer.write_all(&Message::Interested.encode()).await?;

    let mut peer_have: Vec<u8> = Vec::new();
    let mut choked = true;
    let mut outstanding: HashSet<(u32, u32)> = HashSet::new();

    loop {
        if !choked {
            while outstanding.len() < PIPELINE_DEPTH {
                let Some((index, begin, length)) = handle.next_request(&peer_have) else {
                    break;
                };
                writer
                    .write_all(
                        &Message::Request {
                            index,
                            begin,
                            length,
                        }
                        .encode(),
                    )
                    .await?;
                outstanding.insert((index, begin));
            }
        }
        let message =
            tokio::time::timeout(Duration::from_secs(60), wire::read_message(&mut reader))
                .await
                .map_err(|_| {
                    std::io::Error::new(std::io::ErrorKind::TimedOut, "peer read timeout")
                })??;
        let Some(message) = message else {
            return Ok(()); // peer closed the connection
        };
        match message {
            Message::Bitfield(bits) => peer_have = bits,
            Message::Have(index) => {
                let byte = index as usize / 8;
                if peer_have.len() <= byte {
                    peer_have.resize(byte + 1, 0);
                }
                wire::bitfield_set(&mut peer_have, index as usize);
            }
            Message::Unchoke => choked = false,
            Message::Choke => choked = true,
            Message::Piece {
                index,
                begin,
                block,
            } => {
                outstanding.remove(&(index, begin));
                if let Err(err) = handle.on_block(index, begin, &block) {
                    tracing::debug!(error = %err, "dropping invalid piece");
                    return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, err));
                }
            }
            Message::Interested
            | Message::NotInterested
            | Message::Request { .. }
            | Message::Cancel { .. } => {}
        }
    }
}
