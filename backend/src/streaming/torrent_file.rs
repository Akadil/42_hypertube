//! Parsing of .torrent metainfo files and magnet links into a normalized
//! `TorrentMeta` used by the download engine.

use sha1::{Digest, Sha1};

use crate::streaming::bencode::{decode, encode, Bencode};

/// One file inside a torrent, with its byte offset in the torrent data.
#[derive(Debug, Clone)]
pub struct TorrentFileEntry {
    pub path: Vec<String>,
    pub length: i64,
    pub offset: i64,
}

#[derive(Debug, Clone)]
pub struct TorrentMeta {
    /// SHA-1 of the bencoded info dictionary, hex encoded by callers.
    pub info_hash: [u8; 20],
    pub name: String,
    pub piece_length: i64,
    /// One SHA-1 per piece.
    pub pieces: Vec<[u8; 20]>,
    pub files: Vec<TorrentFileEntry>,
    pub total_length: i64,
    pub trackers: Vec<String>,
}

impl TorrentMeta {
    pub fn info_hash_hex(&self) -> String {
        self.info_hash.iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// Parses a .torrent file.
pub fn parse_torrent(bytes: &[u8]) -> Result<TorrentMeta, String> {
    let root = decode(bytes).map_err(|err| format!("invalid bencode: {err}"))?;
    let info = root
        .get("info")
        .and_then(Bencode::as_dict)
        .ok_or("missing info dictionary")?;
    let info_value = Bencode::Dict(info.clone());
    let info_hash: [u8; 20] = Sha1::digest(encode(&info_value)).into();

    let name = root
        .get("info")
        .and_then(|v| v.get("name"))
        .and_then(Bencode::as_str)
        .ok_or("missing info.name")?
        .to_string();
    let piece_length = root
        .get("info")
        .and_then(|v| v.get("piece length"))
        .and_then(Bencode::as_int)
        .ok_or("missing info.piece length")?;
    let pieces_bytes = root
        .get("info")
        .and_then(|v| v.get("pieces"))
        .and_then(Bencode::as_bytes)
        .ok_or("missing info.pieces")?;
    if pieces_bytes.len() % 20 != 0 {
        return Err("info.pieces is not a multiple of 20 bytes".to_string());
    }
    let pieces = pieces_bytes.as_chunks::<20>().0.to_vec();

    let mut files = Vec::new();
    let mut offset: i64 = 0;
    if let Some(entries) = root
        .get("info")
        .and_then(|v| v.get("files"))
        .and_then(Bencode::as_list)
    {
        for entry in entries {
            let length = entry
                .get("length")
                .and_then(Bencode::as_int)
                .ok_or("file missing length")?;
            let path = entry
                .get("path")
                .and_then(Bencode::as_list)
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|part| part.as_str().map(str::to_string))
                        .collect()
                })
                .ok_or("file missing path")?;
            files.push(TorrentFileEntry {
                path,
                length,
                offset,
            });
            offset += length;
        }
    } else {
        let length = root
            .get("info")
            .and_then(|v| v.get("length"))
            .and_then(Bencode::as_int)
            .ok_or("missing info.length")?;
        files.push(TorrentFileEntry {
            path: vec![name.clone()],
            length,
            offset: 0,
        });
        offset = length;
    }

    let mut trackers = Vec::new();
    if let Some(announce) = root.get("announce").and_then(Bencode::as_str) {
        trackers.push(announce.to_string());
    }
    if let Some(list) = root.get("announce-list").and_then(Bencode::as_list) {
        for tier in list {
            if let Some(urls) = tier.as_list() {
                for url in urls {
                    if let Some(url) = url.as_str() {
                        if !trackers.contains(&url.to_string()) {
                            trackers.push(url.to_string());
                        }
                    }
                }
            }
        }
    }

    Ok(TorrentMeta {
        info_hash,
        name,
        piece_length,
        pieces,
        total_length: offset,
        files,
        trackers,
    })
}

/// Parses a magnet link: returns the infohash and the tracker list.
pub fn parse_magnet(uri: &str) -> Result<([u8; 20], Vec<String>), String> {
    let query = uri.split_once("magnet:?").ok_or("not a magnet link")?.1;
    let mut info_hash: Option<[u8; 20]> = None;
    let mut trackers = Vec::new();
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').ok_or("bad magnet parameter")?;
        match key {
            "xt" => {
                let hash = value
                    .strip_prefix("urn:btih:")
                    .ok_or("unsupported xt urn")?;
                info_hash = Some(parse_btih(hash)?);
            }
            "tr" => trackers.push(url_decode(value)),
            _ => {}
        }
    }
    let info_hash = info_hash.ok_or("magnet link has no btih infohash")?;
    Ok((info_hash, trackers))
}

/// Accepts a 40 char hex or 32 char base32 infohash.
fn parse_btih(hash: &str) -> Result<[u8; 20], String> {
    match hash.len() {
        40 => {
            let mut out = [0u8; 20];
            for i in 0..20 {
                out[i] = u8::from_str_radix(&hash[i * 2..i * 2 + 2], 16)
                    .map_err(|_| "invalid hex infohash".to_string())?;
            }
            Ok(out)
        }
        32 => decode_base32(hash),
        _ => Err("infohash must be 40 hex or 32 base32 chars".to_string()),
    }
}

fn decode_base32(input: &str) -> Result<[u8; 20], String> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut out = [0u8; 20];
    let mut bits: u32 = 0;
    let mut bit_count = 0;
    let mut byte_index = 0;
    for char in input.bytes() {
        let value = ALPHABET
            .iter()
            .position(|a| *a == char.to_ascii_uppercase())
            .ok_or("invalid base32 character")? as u32;
        bits = (bits << 5) | value;
        bit_count += 5;
        if bit_count >= 8 {
            bit_count -= 8;
            if byte_index >= 20 {
                return Err("base32 infohash too long".to_string());
            }
            out[byte_index] = (bits >> bit_count) as u8;
            byte_index += 1;
        }
    }
    if byte_index != 20 {
        return Err("base32 infohash too short".to_string());
    }
    Ok(out)
}

/// Percent decoding for magnet query parameters.
fn url_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                if let Ok(value) = u8::from_str_radix(
                    std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("zz"),
                    16,
                ) {
                    out.push(value);
                    i += 3;
                    continue;
                }
                out.push(bytes[i]);
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn build_torrent() -> Vec<u8> {
        let mut info = BTreeMap::new();
        info.insert(b"name".to_vec(), Bencode::Bytes(b"test.mkv".to_vec()));
        info.insert(b"piece length".to_vec(), Bencode::Int(16384));
        info.insert(
            b"pieces".to_vec(),
            Bencode::Bytes((0u8..40).collect::<Vec<u8>>()),
        );
        info.insert(b"length".to_vec(), Bencode::Int(1000));
        let mut root = BTreeMap::new();
        root.insert(
            b"announce".to_vec(),
            Bencode::Bytes(b"http://tracker.example/announce".to_vec()),
        );
        root.insert(b"info".to_vec(), Bencode::Dict(info));
        encode(&Bencode::Dict(root))
    }

    #[test]
    fn parses_single_file_torrent() {
        let meta = parse_torrent(&build_torrent()).unwrap();
        assert_eq!(meta.name, "test.mkv");
        assert_eq!(meta.piece_length, 16384);
        assert_eq!(meta.pieces.len(), 2);
        assert_eq!(meta.total_length, 1000);
        assert_eq!(meta.files.len(), 1);
        assert_eq!(meta.files[0].offset, 0);
        assert_eq!(meta.trackers, vec!["http://tracker.example/announce"]);
        assert_eq!(meta.info_hash_hex().len(), 40);
    }

    #[test]
    fn parses_hex_magnet() {
        let (hash, trackers) = parse_magnet(
            "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&tr=http%3A%2F%2Ft%2Fa",
        )
        .unwrap();
        assert_eq!(hash[0], 0x01);
        assert_eq!(hash[19], 0x67);
        assert_eq!(trackers, vec!["http://t/a".to_string()]);
    }

    #[test]
    fn parses_base32_magnet() {
        // base32 of bytes 0..20
        let bytes: [u8; 20] = core::array::from_fn(|i| i as u8);
        let encoded = encode_base32_for_test(&bytes);
        let (hash, _) = parse_magnet(&format!("magnet:?xt=urn:btih:{encoded}")).unwrap();
        assert_eq!(hash, bytes);
    }

    fn encode_base32_for_test(bytes: &[u8; 20]) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
        let mut out = String::new();
        let mut bits: u32 = 0;
        let mut count = 0;
        for byte in bytes {
            bits = (bits << 8) | *byte as u32;
            count += 8;
            while count >= 5 {
                count -= 5;
                out.push(ALPHABET[(bits >> count) as usize & 0x1f] as char);
            }
        }
        if count > 0 {
            out.push(ALPHABET[(bits << (5 - count)) as usize & 0x1f] as char);
        }
        out
    }
}
