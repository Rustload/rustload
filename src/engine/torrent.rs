//! `.torrent` files: info-hash and name, read without a full bencode parser.

use sha1::{Digest, Sha1};

/// Nested lists and dictionaries accepted: the format needs four, a hostile file could have millions.
const MAX_DEPTH: usize = 32;

#[derive(Debug, PartialEq)]
pub struct Torrent {
    /// BitTorrent v1 info-hash, lowercase hex.
    pub info_hash: String,
    pub name: Option<String>,
    /// The name is the one of its only file, not of a folder.
    pub single_file: bool,
}

/// Reads a `.torrent` file; `None` if it is not one, or only has the v2 format (which debrid
/// services do not take).
pub fn parse(data: &[u8]) -> Option<Torrent> {
    let (_, info) = entries(data)?.into_iter().find(|(key, _)| *key == b"info")?;
    let fields = entries(info)?;
    let field = |name: &[u8]| fields.iter().find(|(key, _)| *key == name).map(|(_, value)| *value);
    field(b"pieces")?;
    let name = field(b"name.utf-8").or_else(|| field(b"name")).and_then(string).map(|(name, _)| name);
    Some(Torrent {
        info_hash: hex::encode(Sha1::digest(info)),
        name: name.map(|name| String::from_utf8_lossy(name).into_owned()).filter(|name| !name.trim().is_empty()),
        single_file: field(b"files").is_none(),
    })
}

/// Keys of the dictionary filling `data`, with their encoded values.
fn entries(data: &[u8]) -> Option<Vec<(&[u8], &[u8])>> {
    let mut rest = data.strip_prefix(b"d")?;
    let mut entries = Vec::new();
    while !rest.starts_with(b"e") {
        let (key, after) = string(rest)?;
        let end = after.len() - skip(after, 0)?.len();
        entries.push((key, &after[..end]));
        rest = &after[end..];
    }
    Some(entries)
}

/// `<length>:<bytes>`, and what follows.
fn string(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let colon = data.iter().take(12).position(|byte| *byte == b':')?;
    let digits = &data[..colon];
    if !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let length: usize = std::str::from_utf8(digits).ok()?.parse().ok()?;
    data[colon + 1..].split_at_checked(length)
}

/// What follows the value at the start of `data`.
fn skip(data: &[u8], depth: usize) -> Option<&[u8]> {
    if depth > MAX_DEPTH {
        return None;
    }
    match data.first()? {
        b'i' => data.iter().position(|byte| *byte == b'e').map(|end| &data[end + 1..]),
        // The keys of a dictionary are values too.
        b'l' | b'd' => {
            let mut rest = &data[1..];
            while !rest.starts_with(b"e") {
                rest = skip(rest, depth + 1)?;
            }
            Some(&rest[1..])
        }
        _ => string(data).map(|(_, rest)| rest),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn torrent(info: &str) -> Vec<u8> {
        format!("d8:announce14:http://tracker7:comment0:4:info{info}8:url-listl1:ae1:zi-3ee").into_bytes()
    }

    #[test]
    fn hashes_the_info_dictionary() {
        let info = "d5:filesld6:lengthi5e4:pathl5:a.mkveee4:name8:Show.S0112:piece lengthi16384e6:pieces2:\u{1}\u{2}e";
        let parsed = parse(&torrent(info)).unwrap();
        assert_eq!(parsed.info_hash, hex::encode(Sha1::digest(info)));
        assert_eq!((parsed.name.as_deref(), parsed.single_file), (Some("Show.S01"), false));

        let single = parse(&torrent("d6:lengthi5e4:name5:a.mkv6:pieces1:xe")).unwrap();
        assert_eq!((single.name.as_deref(), single.single_file), (Some("a.mkv"), true));
    }

    #[test]
    fn refuses_anything_else() {
        let nested = format!("d4:info{}", "l".repeat(100_000));
        for data in [
            "",
            "d",
            "de",
            "hello",
            "<html></html>",
            "d4:infoi3ee",
            "d4:info99:abce",
            "d4:info99999999999999999999:abce",
            "d4:infod4:name1:aee",
            nested.as_str(),
        ] {
            assert_eq!(parse(data.as_bytes()), None, "{}", &data[..data.len().min(40)]);
        }
        let whole = torrent("d6:lengthi5e4:name5:a.mkv6:pieces1:xe");
        // Cut anywhere before the end of the file, it is refused, without panicking.
        assert!((0..whole.len()).all(|end| parse(&whole[..end]).is_none()));
    }
}
