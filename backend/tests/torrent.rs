//! End to end test of the torrent engine against a loopback fake peer:
//! a tiny torrent is served over the real peer wire protocol, downloaded
//! by the engine, SHA-1 verified and written to disk.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use sha1::{Digest, Sha1};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;

use hypertube::{
    config::Config,
    movies::model::Movie,
    streaming::{
        bencode::{encode, Bencode},
        downloads::Downloads,
        engine::Status,
        wire::{self, Message},
    },
};

const PIECE_LENGTH: i64 = 16 * 1024;

fn build_torrent(data: &[u8]) -> ([u8; 20], String, Vec<u8>) {
    let pieces: Vec<[u8; 20]> = data
        .chunks(PIECE_LENGTH as usize)
        .map(|chunk| Sha1::digest(chunk).into())
        .collect();
    let pieces_bytes: Vec<u8> = pieces.concat();
    let mut info = BTreeMap::new();
    info.insert(b"name".to_vec(), Bencode::Bytes(b"video.mp4".to_vec()));
    info.insert(b"piece length".to_vec(), Bencode::Int(PIECE_LENGTH));
    info.insert(b"pieces".to_vec(), Bencode::Bytes(pieces_bytes));
    info.insert(b"length".to_vec(), Bencode::Int(data.len() as i64));
    let info_value = Bencode::Dict(info.clone());
    let info_hash: [u8; 20] = Sha1::digest(encode(&info_value)).into();
    let id: String = info_hash.iter().map(|b| format!("{b:02x}")).collect();
    let mut root = BTreeMap::new();
    // Port 9 is the discard port: the announce fails fast, the test drives
    // the download through the loopback peer instead.
    root.insert(
        b"announce".to_vec(),
        Bencode::Bytes(b"http://127.0.0.1:9/announce".to_vec()),
    );
    root.insert(b"info".to_vec(), Bencode::Dict(info));
    (info_hash, id, encode(&Bencode::Dict(root)))
}

/// A minimal seeder: answers the handshake, unchokes, and serves every
/// requested block from memory.
async fn fake_peer(
    listener: TcpListener,
    info_hash: [u8; 20],
    data: Arc<Vec<u8>>,
    total_pieces: usize,
) {
    let (stream, _) = listener.accept().await.unwrap();
    let (mut reader, mut writer) = stream.into_split();
    let (_hash, _peer_id) = wire::read_handshake(&mut reader).await.unwrap();
    wire::write_handshake(&mut writer, &info_hash, &[1u8; 20])
        .await
        .unwrap();
    let mut bits = wire::bitfield_new(total_pieces);
    for i in 0..total_pieces {
        wire::bitfield_set(&mut bits, i);
    }
    writer
        .write_all(&Message::Bitfield(bits).encode())
        .await
        .unwrap();
    writer.write_all(&Message::Unchoke.encode()).await.unwrap();
    loop {
        match wire::read_message(&mut reader).await.unwrap() {
            Some(Message::Request {
                index,
                begin,
                length,
            }) => {
                let start = index as usize * PIECE_LENGTH as usize + begin as usize;
                let block = data[start..start + length as usize].to_vec();
                writer
                    .write_all(
                        &Message::Piece {
                            index,
                            begin,
                            block,
                        }
                        .encode(),
                    )
                    .await
                    .unwrap();
            }
            Some(_) => {}
            None => break,
        }
    }
}

#[tokio::test]
async fn downloads_and_verifies_file_from_loopback_peer() {
    let data: Vec<u8> = (0..40_000u32).map(|i| (i % 251) as u8).collect();
    let total_pieces = data.len().div_ceil(PIECE_LENGTH as usize);
    let (info_hash, id, torrent_bytes) = build_torrent(&data);

    let dir = std::env::temp_dir().join(format!("hypertube-torrent-{}", uuid::Uuid::new_v4()));
    let config = Config {
        storage_path: dir.to_string_lossy().to_string(),
        ..Config::default()
    };
    tokio::fs::create_dir_all(dir.join("torrents"))
        .await
        .unwrap();
    tokio::fs::write(
        dir.join("torrents").join(format!("{id}.torrent")),
        &torrent_bytes,
    )
    .await
    .unwrap();

    let movie = Movie {
        id: id.clone(),
        name: "Loopback movie".to_string(),
        year: None,
        rating: None,
        cover_url: None,
        length_min: None,
        summary: None,
        genres: vec![],
        cast: serde_json::json!([]),
        torrent_url: format!("magnet:?xt=urn:btih:{id}"),
        source: "test".to_string(),
        size_bytes: Some(data.len() as i64),
        seeders: None,
        popularity: 0,
        subtitle_langs: vec![],
    };

    let downloads = Downloads::new();
    let handle = downloads.get_or_start(&config, &movie).await.unwrap();
    assert!(matches!(
        handle.status(),
        Status::NotStarted | Status::Downloading | Status::ReadyToStream
    ));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    handle.add_peer(addr);
    let data_clone = Arc::new(data.clone());
    tokio::spawn(fake_peer(listener, info_hash, data_clone, total_pieces));

    for _ in 0..150 {
        if handle.status() == Status::Complete {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(
        handle.status(),
        Status::Complete,
        "download did not complete"
    );
    let (_status, progress, _peers, _speed) = handle.snapshot();
    assert!((progress - 1.0).abs() < f64::EPSILON);

    // The file on disk is byte identical to what the peer served.
    let on_disk = tokio::fs::read(dir.join("movies").join(&id).join("video.mp4"))
        .await
        .unwrap();
    assert_eq!(on_disk, data);

    // Ranges are available and read back correctly.
    assert!(handle.range_available(0, data.len() as u64));
    assert!(handle.range_available(data.len() as u64 - 1, 1));
    let mut buf = vec![0u8; 100];
    let n = handle.read(1000, &mut buf).unwrap();
    assert_eq!(n, 100);
    assert_eq!(&buf[..], &data[1000..1100]);

    // A second call returns the same handle without restarting.
    let again = downloads.get_or_start(&config, &movie).await.unwrap();
    assert!(Arc::ptr_eq(&handle, &again));
    assert_eq!(again.status(), Status::Complete);
}

#[tokio::test]
async fn rejects_corrupted_piece() {
    let data: Vec<u8> = (0..20_000u32).map(|i| (i % 13) as u8).collect();
    let total_pieces = data.len().div_ceil(PIECE_LENGTH as usize);
    let (info_hash, id, torrent_bytes) = build_torrent(&data);

    let dir = std::env::temp_dir().join(format!("hypertube-torrent-bad-{}", uuid::Uuid::new_v4()));
    let config = Config {
        storage_path: dir.to_string_lossy().to_string(),
        ..Config::default()
    };
    tokio::fs::create_dir_all(dir.join("torrents"))
        .await
        .unwrap();
    tokio::fs::write(
        dir.join("torrents").join(format!("{id}.torrent")),
        &torrent_bytes,
    )
    .await
    .unwrap();
    let movie = Movie {
        id: id.clone(),
        name: "Corrupt movie".to_string(),
        torrent_url: format!("magnet:?xt=urn:btih:{id}"),
        source: "test".to_string(),
        cast: serde_json::json!([]),
        genres: vec![],
        ..empty_movie(&id)
    };
    let downloads = Downloads::new();
    let handle = downloads.get_or_start(&config, &movie).await.unwrap();

    // A peer that serves garbage for every block.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    handle.add_peer(listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let (mut reader, mut writer) = stream.into_split();
        let _ = wire::read_handshake(&mut reader).await.unwrap();
        wire::write_handshake(&mut writer, &info_hash, &[2u8; 20])
            .await
            .unwrap();
        let mut bits = wire::bitfield_new(total_pieces);
        for i in 0..total_pieces {
            wire::bitfield_set(&mut bits, i);
        }
        writer
            .write_all(&Message::Bitfield(bits).encode())
            .await
            .unwrap();
        writer.write_all(&Message::Unchoke.encode()).await.unwrap();
        while let Ok(Some(Message::Request {
            index,
            begin,
            length,
        })) = wire::read_message(&mut reader).await
        {
            // Serve garbage: the SHA-1 check must reject it.
            let block = vec![0xABu8; length as usize];
            let _ = writer
                .write_all(
                    &Message::Piece {
                        index,
                        begin,
                        block,
                    }
                    .encode(),
                )
                .await;
        }
    });

    // The download must never complete with corrupted data.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_ne!(handle.status(), Status::Complete);
    assert!(!handle.range_available(0, data.len() as u64));
}

fn empty_movie(id: &str) -> Movie {
    Movie {
        id: id.to_string(),
        name: String::new(),
        year: None,
        rating: None,
        cover_url: None,
        length_min: None,
        summary: None,
        genres: vec![],
        cast: serde_json::json!([]),
        torrent_url: String::new(),
        source: String::new(),
        size_bytes: None,
        seeders: None,
        popularity: 0,
        subtitle_langs: vec![],
    }
}
