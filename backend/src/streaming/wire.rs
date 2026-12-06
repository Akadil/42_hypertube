//! BitTorrent peer wire protocol (BEP 3): handshake and length prefixed
//! messages over a TCP connection.

use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub const PROTOCOL: &[u8] = b"BitTorrent protocol";
pub const BLOCK_SIZE: u32 = 16 * 1024;

pub mod id {
    pub const CHOKE: u8 = 0;
    pub const UNCHOKE: u8 = 1;
    pub const INTERESTED: u8 = 2;
    pub const NOT_INTERESTED: u8 = 3;
    pub const HAVE: u8 = 4;
    pub const BITFIELD: u8 = 5;
    pub const REQUEST: u8 = 6;
    pub const PIECE: u8 = 7;
    pub const CANCEL: u8 = 8;
}

/// One peer wire message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Choke,
    Unchoke,
    Interested,
    NotInterested,
    Have(u32),
    Bitfield(Vec<u8>),
    Request {
        index: u32,
        begin: u32,
        length: u32,
    },
    Piece {
        index: u32,
        begin: u32,
        block: Vec<u8>,
    },
    Cancel {
        index: u32,
        begin: u32,
        length: u32,
    },
}

impl Message {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Message::Choke => out.extend_from_slice(&[0, 0, 0, 1, id::CHOKE]),
            Message::Unchoke => out.extend_from_slice(&[0, 0, 0, 1, id::UNCHOKE]),
            Message::Interested => out.extend_from_slice(&[0, 0, 0, 1, id::INTERESTED]),
            Message::NotInterested => out.extend_from_slice(&[0, 0, 0, 1, id::NOT_INTERESTED]),
            Message::Have(index) => {
                out.extend_from_slice(&[0, 0, 0, 5, id::HAVE]);
                out.extend_from_slice(&index.to_be_bytes());
            }
            Message::Bitfield(bits) => {
                out.extend_from_slice(&(1 + bits.len() as u32).to_be_bytes());
                out.push(id::BITFIELD);
                out.extend_from_slice(bits);
            }
            Message::Request {
                index,
                begin,
                length,
            } => {
                out.extend_from_slice(&[0, 0, 0, 13, id::REQUEST]);
                out.extend_from_slice(&index.to_be_bytes());
                out.extend_from_slice(&begin.to_be_bytes());
                out.extend_from_slice(&length.to_be_bytes());
            }
            Message::Piece {
                index,
                begin,
                block,
            } => {
                out.extend_from_slice(&(9 + block.len() as u32).to_be_bytes());
                out.push(id::PIECE);
                out.extend_from_slice(&index.to_be_bytes());
                out.extend_from_slice(&begin.to_be_bytes());
                out.extend_from_slice(block);
            }
            Message::Cancel {
                index,
                begin,
                length,
            } => {
                out.extend_from_slice(&[0, 0, 0, 13, id::CANCEL]);
                out.extend_from_slice(&index.to_be_bytes());
                out.extend_from_slice(&begin.to_be_bytes());
                out.extend_from_slice(&length.to_be_bytes());
            }
        }
        out
    }
}

/// Sends the handshake and returns after writing it.
pub async fn write_handshake(
    writer: &mut (impl AsyncWriteExt + Unpin),
    info_hash: &[u8; 20],
    peer_id: &[u8; 20],
) -> std::io::Result<()> {
    let mut buf = Vec::with_capacity(68);
    buf.push(PROTOCOL.len() as u8);
    buf.extend_from_slice(PROTOCOL);
    buf.extend_from_slice(&[0u8; 8]);
    buf.extend_from_slice(info_hash);
    buf.extend_from_slice(peer_id);
    writer.write_all(&buf).await
}

/// Reads and validates a handshake. Returns (info_hash, peer_id).
pub async fn read_handshake(
    reader: &mut (impl AsyncReadExt + Unpin),
) -> std::io::Result<([u8; 20], [u8; 20])> {
    let mut len_buf = [0u8; 1];
    reader.read_exact(&mut len_buf).await.map_err(eof_as_none)?;
    let pstrlen = len_buf[0] as usize;
    if pstrlen == 0 || pstrlen > 64 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "bad protocol length",
        ));
    }
    let mut rest = vec![0u8; pstrlen + 48];
    reader.read_exact(&mut rest).await.map_err(eof_as_none)?;
    if &rest[..pstrlen] != PROTOCOL {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "not the bittorrent protocol",
        ));
    }
    let mut info_hash = [0u8; 20];
    let mut peer_id = [0u8; 20];
    info_hash.copy_from_slice(&rest[pstrlen + 8..pstrlen + 28]);
    peer_id.copy_from_slice(&rest[pstrlen + 28..pstrlen + 48]);
    Ok((info_hash, peer_id))
}

/// Reads one message, skipping keep-alives (length 0). Returns Ok(None)
/// on clean end of stream.
pub async fn read_message(
    reader: &mut (impl AsyncReadExt + Unpin),
) -> std::io::Result<Option<Message>> {
    loop {
        let mut len_buf = [0u8; 4];
        match reader.read_exact(&mut len_buf).await {
            Ok(_) => {}
            Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(err) => return Err(err),
        }
        let len = u32::from_be_bytes(len_buf) as usize;
        if len == 0 {
            continue; // keep-alive
        }
        return read_message_body(reader, len).await.map(Some);
    }
}

async fn read_message_body(
    reader: &mut (impl AsyncReadExt + Unpin),
    len: usize,
) -> std::io::Result<Message> {
    if len > 4 * 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "message too large",
        ));
    }
    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload).await.map_err(eof_as_none)?;
    let msg_id = payload[0];
    let body = &payload[1..];
    Ok(match msg_id {
        id::CHOKE => Message::Choke,
        id::UNCHOKE => Message::Unchoke,
        id::INTERESTED => Message::Interested,
        id::NOT_INTERESTED => Message::NotInterested,
        id::HAVE => {
            if body.len() != 4 {
                return Err(bad_payload());
            }
            Message::Have(u32::from_be_bytes(body.try_into().unwrap()))
        }
        id::BITFIELD => Message::Bitfield(body.to_vec()),
        id::REQUEST => {
            if body.len() != 12 {
                return Err(bad_payload());
            }
            Message::Request {
                index: u32::from_be_bytes(body[0..4].try_into().unwrap()),
                begin: u32::from_be_bytes(body[4..8].try_into().unwrap()),
                length: u32::from_be_bytes(body[8..12].try_into().unwrap()),
            }
        }
        id::PIECE => {
            if body.len() < 8 {
                return Err(bad_payload());
            }
            Message::Piece {
                index: u32::from_be_bytes(body[0..4].try_into().unwrap()),
                begin: u32::from_be_bytes(body[4..8].try_into().unwrap()),
                block: body[8..].to_vec(),
            }
        }
        id::CANCEL => {
            if body.len() != 12 {
                return Err(bad_payload());
            }
            Message::Cancel {
                index: u32::from_be_bytes(body[0..4].try_into().unwrap()),
                begin: u32::from_be_bytes(body[4..8].try_into().unwrap()),
                length: u32::from_be_bytes(body[8..12].try_into().unwrap()),
            }
        }
        other => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("unknown message id {other}"),
            ))
        }
    })
}

fn bad_payload() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, "bad payload length")
}

fn eof_as_none(err: std::io::Error) -> std::io::Error {
    err
}

/// Splits a piece into BLOCK_SIZE request blocks.
pub fn piece_blocks(piece_length: i64, piece_size: i64) -> Vec<(u32, u32)> {
    let mut blocks = Vec::new();
    let mut begin = 0i64;
    while begin < piece_size {
        let length = std::cmp::min(BLOCK_SIZE as i64, piece_size - begin) as u32;
        blocks.push((begin as u32, length));
        begin += length as i64;
    }
    let _ = piece_length;
    blocks
}

/// Bitfield helpers: bit i of byte i/8 (MSB first, per BEP 3).
pub fn bitfield_get(bits: &[u8], index: usize) -> bool {
    let byte = index / 8;
    if byte >= bits.len() {
        return false;
    }
    bits[byte] & (0x80 >> (index % 8)) != 0
}

pub fn bitfield_set(bits: &mut [u8], index: usize) {
    let byte = index / 8;
    if byte < bits.len() {
        bits[byte] |= 0x80 >> (index % 8);
    }
}

pub fn bitfield_new(len: usize) -> Vec<u8> {
    vec![0u8; len.div_ceil(8)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn message_roundtrip() {
        let messages = vec![
            Message::Choke,
            Message::Unchoke,
            Message::Interested,
            Message::Have(7),
            Message::Bitfield(vec![0b1010_0000]),
            Message::Request {
                index: 1,
                begin: 0,
                length: 16384,
            },
            Message::Piece {
                index: 1,
                begin: 0,
                block: vec![1, 2, 3],
            },
        ];
        for message in messages {
            let mut encoded = message.encode();
            // A keep-alive (4 zero bytes) in front must be skipped.
            let mut with_keepalive = vec![0, 0, 0, 0];
            with_keepalive.append(&mut encoded);
            let mut slice: &[u8] = &with_keepalive;
            let decoded = read_message(&mut slice).await.unwrap().unwrap();
            assert_eq!(message, decoded);
        }
    }

    #[tokio::test]
    async fn handshake_roundtrip() {
        let info_hash = [7u8; 20];
        let peer_id = [9u8; 20];
        let mut buf: Vec<u8> = Vec::new();
        write_handshake(&mut buf, &info_hash, &peer_id)
            .await
            .unwrap();
        let mut slice: &[u8] = &buf;
        let (hash, id) = read_handshake(&mut slice).await.unwrap();
        assert_eq!(hash, info_hash);
        assert_eq!(id, peer_id);
    }

    #[test]
    fn bitfield_bits() {
        let mut bits = bitfield_new(10);
        bitfield_set(&mut bits, 0);
        bitfield_set(&mut bits, 9);
        assert!(bitfield_get(&bits, 0));
        assert!(bitfield_get(&bits, 9));
        assert!(!bitfield_get(&bits, 1));
        assert!(!bitfield_get(&bits, 10));
    }

    #[test]
    fn piece_blocks_cover_piece() {
        let blocks = piece_blocks(262144, 40000);
        assert_eq!(blocks, vec![(0, 16384), (16384, 16384), (32768, 7232)]);
    }
}
