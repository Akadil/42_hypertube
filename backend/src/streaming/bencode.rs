//! Minimal bencode codec (BEP 3). Torrent metainfo files are bencoded
//! dictionaries; dictionaries encode with sorted keys, which makes the
//! re-encoded `info` dictionary byte-identical to the original, so its
//! SHA-1 is the infohash.

use std::collections::BTreeMap;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bencode {
    Int(i64),
    Bytes(Vec<u8>),
    List(Vec<Bencode>),
    Dict(BTreeMap<Vec<u8>, Bencode>),
}

impl Bencode {
    pub fn as_dict(&self) -> Option<&BTreeMap<Vec<u8>, Bencode>> {
        match self {
            Bencode::Dict(map) => Some(map),
            _ => None,
        }
    }

    pub fn get<'a>(&'a self, key: &str) -> Option<&'a Bencode> {
        self.as_dict().and_then(|map| map.get(key.as_bytes()))
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Bencode::Bytes(bytes) => std::str::from_utf8(bytes).ok(),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Bencode::Int(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Bencode::Bytes(bytes) => Some(bytes),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[Bencode]> {
        match self {
            Bencode::List(items) => Some(items),
            _ => None,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum BencodeError {
    #[error("unexpected end of input")]
    UnexpectedEof,
    #[error("invalid bencode at byte {0}")]
    Invalid(usize),
}

/// Decodes exactly one value and requires the whole input to be consumed.
pub fn decode(input: &[u8]) -> Result<Bencode, BencodeError> {
    let (value, consumed) = decode_at(input, 0)?;
    if consumed != input.len() {
        return Err(BencodeError::Invalid(consumed));
    }
    Ok(value)
}

fn decode_at(input: &[u8], pos: usize) -> Result<(Bencode, usize), BencodeError> {
    let byte = *input.get(pos).ok_or(BencodeError::UnexpectedEof)?;
    match byte {
        b'i' => {
            let end = input[pos..]
                .iter()
                .position(|b| *b == b'e')
                .map(|offset| pos + offset)
                .ok_or(BencodeError::UnexpectedEof)?;
            let text = std::str::from_utf8(&input[pos + 1..end]).map_err(|_| BencodeError::Invalid(pos))?;
            let value: i64 = text.parse().map_err(|_| BencodeError::Invalid(pos))?;
            Ok((Bencode::Int(value), end + 1))
        }
        b'0'..=b'9' => {
            let colon = input[pos..]
                .iter()
                .position(|b| *b == b':')
                .map(|offset| pos + offset)
                .ok_or(BencodeError::UnexpectedEof)?;
            let len_text = std::str::from_utf8(&input[pos..colon]).map_err(|_| BencodeError::Invalid(pos))?;
            let len: usize = len_text.parse().map_err(|_| BencodeError::Invalid(pos))?;
            let start = colon + 1;
            let end = start + len;
            if end > input.len() {
                return Err(BencodeError::UnexpectedEof);
            }
            Ok((Bencode::Bytes(input[start..end].to_vec()), end))
        }
        b'l' => {
            let mut items = Vec::new();
            let mut cursor = pos + 1;
            loop {
                let byte = *input.get(cursor).ok_or(BencodeError::UnexpectedEof)?;
                if byte == b'e' {
                    return Ok((Bencode::List(items), cursor + 1));
                }
                let (value, next) = decode_at(input, cursor)?;
                items.push(value);
                cursor = next;
            }
        }
        b'd' => {
            let mut map = BTreeMap::new();
            let mut cursor = pos + 1;
            loop {
                let byte = *input.get(cursor).ok_or(BencodeError::UnexpectedEof)?;
                if byte == b'e' {
                    return Ok((Bencode::Dict(map), cursor + 1));
                }
                let (key, next) = decode_at(input, cursor)?;
                let key = match key {
                    Bencode::Bytes(bytes) => bytes,
                    _ => return Err(BencodeError::Invalid(cursor)),
                };
                let (value, next) = decode_at(input, next)?;
                map.insert(key, value);
                cursor = next;
            }
        }
        _ => Err(BencodeError::Invalid(pos)),
    }
}

/// Encodes a value. Dictionary keys are written in sorted order, matching
/// the canonical form torrent files use.
pub fn encode(value: &Bencode) -> Vec<u8> {
    let mut out = Vec::new();
    encode_into(value, &mut out);
    out
}

fn encode_into(value: &Bencode, out: &mut Vec<u8>) {
    match value {
        Bencode::Int(int) => {
            out.push(b'i');
            out.extend_from_slice(int.to_string().as_bytes());
            out.push(b'e');
        }
        Bencode::Bytes(bytes) => {
            out.extend_from_slice(bytes.len().to_string().as_bytes());
            out.push(b':');
            out.extend_from_slice(bytes);
        }
        Bencode::List(items) => {
            out.push(b'l');
            for item in items {
                encode_into(item, out);
            }
            out.push(b'e');
        }
        Bencode::Dict(map) => {
            out.push(b'd');
            for (key, item) in map {
                out.extend_from_slice(key.len().to_string().as_bytes());
                out.push(b':');
                out.extend_from_slice(key);
                encode_into(item, out);
            }
            out.push(b'e');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Bencode {
        let mut info = BTreeMap::new();
        info.insert(b"name".to_vec(), Bencode::Bytes(b"movie.mkv".to_vec()));
        info.insert(b"piece length".to_vec(), Bencode::Int(262144));
        info.insert(
            b"pieces".to_vec(),
            Bencode::Bytes(vec![0u8; 20 * 3]),
        );
        let mut root = BTreeMap::new();
        root.insert(b"announce".to_vec(), Bencode::Bytes(b"http://tracker/announce".to_vec()));
        root.insert(b"info".to_vec(), Bencode::Dict(info));
        Bencode::Dict(root)
    }

    #[test]
    fn roundtrip() {
        let value = sample();
        let encoded = encode(&value);
        let decoded = decode(&encoded).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn decodes_int_and_string() {
        assert_eq!(decode(b"i42e").unwrap(), Bencode::Int(42));
        assert_eq!(
            decode(b"5:hello").unwrap(),
            Bencode::Bytes(b"hello".to_vec())
        );
        assert_eq!(
            decode(b"le").unwrap(),
            Bencode::List(vec![])
        );
    }

    #[test]
    fn rejects_garbage() {
        assert!(decode(b"x").is_err());
        assert!(decode(b"i12").is_err());
        assert!(decode(b"5:hi").is_err());
        assert!(decode(b"i1ei2e").is_err());
    }
}
