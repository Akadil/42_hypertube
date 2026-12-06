//! HTTP tracker announce (BEP 3 / BEP 23 compact peer lists).

use std::net::SocketAddr;
use std::time::Duration;

use crate::streaming::bencode::{decode, Bencode};
use crate::streaming::torrent_file::TorrentMeta;

/// Announces to one HTTP tracker and returns the peer list.
pub async fn announce(
    tracker_url: &str,
    meta: &TorrentMeta,
    peer_id: &[u8; 20],
    port: u16,
    left: i64,
    event: &str,
) -> Result<Vec<SocketAddr>, String> {
    let mut url = format!(
        "{}?info_hash={}&peer_id={}&port={port}&uploaded=0&downloaded=0&left={left}&compact=1&event={event}",
        tracker_url,
        percent_encode(info_hash_bytes(meta)),
        percent_encode(peer_id.as_slice()),
    );
    if tracker_url.contains("{{key}}") {
        url = url.replace("{{key}}", "");
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|err| err.to_string())?;
    let body = client
        .get(&url)
        .send()
        .await
        .map_err(|err| format!("tracker request failed: {err}"))?
        .error_for_status()
        .map_err(|err| format!("tracker http error: {err}"))?
        .bytes()
        .await
        .map_err(|err| err.to_string())?;
    parse_announce(&body)
}

fn info_hash_bytes(meta: &TorrentMeta) -> &[u8] {
    &meta.info_hash
}

/// Parses the tracker's bencoded response.
pub fn parse_announce(body: &[u8]) -> Result<Vec<SocketAddr>, String> {
    let response = decode(body).map_err(|err| format!("bad tracker response: {err}"))?;
    if let Some(reason) = response.get("failure reason").and_then(Bencode::as_str) {
        return Err(format!("tracker failure: {reason}"));
    }
    let peers = response
        .get("peers")
        .ok_or("tracker response has no peers")?;
    match peers {
        // Compact form: 6 bytes per peer, ip + port.
        Bencode::Bytes(bytes) => {
            if bytes.len() % 6 != 0 {
                return Err("compact peer list has bad length".to_string());
            }
            Ok(bytes
                .as_chunks::<6>()
                .0
                .iter()
                .map(|chunk| {
                    let ip = std::net::IpAddr::from(*chunk[..4].first_chunk::<4>().unwrap());
                    let port = u16::from_be_bytes(*chunk[4..].first_chunk::<2>().unwrap());
                    SocketAddr::new(ip, port)
                })
                .collect())
        }
        // Dictionary form: list of {peer id, ip, port}.
        Bencode::List(entries) => {
            let mut out = Vec::new();
            for entry in entries {
                let ip = entry
                    .get("ip")
                    .and_then(Bencode::as_str)
                    .ok_or("peer without ip")?;
                let port = entry
                    .get("port")
                    .and_then(Bencode::as_int)
                    .ok_or("peer without port")?;
                let addr: SocketAddr = format!("{ip}:{port}")
                    .parse()
                    .map_err(|_| "bad peer addr")?;
                out.push(addr);
            }
            Ok(out)
        }
        _ => Err("peers field has unexpected type".to_string()),
    }
}

fn percent_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3);
    for byte in bytes {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(*byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn parses_compact_peers() {
        let mut root = BTreeMap::new();
        root.insert(
            b"peers".to_vec(),
            Bencode::Bytes(vec![127, 0, 0, 1, 0x1A, 0xE1, 10, 0, 0, 2, 0x1A, 0xE2]),
        );
        let body = crate::streaming::bencode::encode(&Bencode::Dict(root));
        let peers = parse_announce(&body).unwrap();
        assert_eq!(
            peers,
            vec![
                "127.0.0.1:6881".parse().unwrap(),
                "10.0.0.2:6882".parse().unwrap()
            ]
        );
    }

    #[test]
    fn parses_failure_reason() {
        let mut root = BTreeMap::new();
        root.insert(b"failure reason".to_vec(), Bencode::Bytes(b"nope".to_vec()));
        let body = crate::streaming::bencode::encode(&Bencode::Dict(root));
        assert!(parse_announce(&body).unwrap_err().contains("nope"));
    }
}
