use serde_json::{Value, json};
use std::fmt::Write;
use std::path::{Component, Path, PathBuf};

pub(super) fn uri(path: &Path) -> String {
    let mut result = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            result.push(b as char);
        } else {
            write!(result, "%{b:02X}").unwrap();
        }
    }
    result
}
pub(super) fn path(uri: &str) -> Option<PathBuf> {
    let raw = uri.strip_prefix("file://")?;
    let raw = raw.strip_prefix("localhost").unwrap_or(raw);
    if !raw.starts_with('/') || raw.starts_with("//") || raw.contains(['?', '#']) {
        return None;
    }
    let mut bytes = vec![];
    let mut it = raw.bytes();
    while let Some(b) = it.next() {
        let c = if b == b'%' {
            let hi = (it.next()? as char).to_digit(16)?;
            let lo = (it.next()? as char).to_digit(16)?;
            (hi * 16 + lo) as u8
        } else {
            b
        };
        if c == 0 {
            return None;
        }
        bytes.push(c);
    }
    let path = PathBuf::from(String::from_utf8(bytes).ok()?);
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return None;
    }
    Some(path)
}

pub(super) fn position(text: &str, offset: usize) -> Option<Value> {
    let prefix = text.get(..offset)?;
    let line = prefix.bytes().filter(|&b| b == b'\n').count();
    let tail = prefix.rsplit('\n').next()?;
    let column = tail
        .strip_suffix('\r')
        .unwrap_or(tail)
        .encode_utf16()
        .count();
    Some(json!({"line":line,"character":column}))
}
fn offset(text: &str, pos: &Value) -> Option<usize> {
    let line = usize::try_from(pos["line"].as_u64()?).ok()?;
    let column = usize::try_from(pos["character"].as_u64()?).ok()?;
    let start = if line == 0 {
        0
    } else {
        text.match_indices('\n').nth(line - 1)?.0 + 1
    };
    let row = text[start..].split('\n').next()?;
    let row = row.strip_suffix('\r').unwrap_or(row);
    let mut units = 0;
    for (byte, c) in row.char_indices() {
        if units == column {
            return Some(start + byte);
        }
        units += c.len_utf16();
        if units > column {
            return None;
        }
    }
    (units == column).then_some(start + row.len())
}

pub(super) fn edited(original: &str, changes: &Value) -> Option<String> {
    let mut result = original.to_owned();
    for change in changes.as_array()? {
        let text = change["text"].as_str()?;
        if let Some(range) = change.get("range") {
            let start = offset(&result, &range["start"])?;
            let end = offset(&result, &range["end"])?;
            if start > end
                || result.len() - (end - start) + text.len() > crate::project::SOURCE_BYTES
            {
                return None;
            }
            result.replace_range(start..end, text);
        } else {
            result = text.into();
        }
        if result.len() > crate::project::SOURCE_BYTES {
            return None;
        }
    }
    Some(result)
}

#[test]
fn utf16_positions_and_sequential_ranges() {
    let text = "а🙂\r\nβ\n";
    for (offset, line, col) in [
        (0, 0, 0),
        (2, 0, 1),
        (6, 0, 3),
        (8, 1, 0),
        (10, 1, 1),
        (11, 2, 0),
    ] {
        let pos = position(text, offset).unwrap();
        assert_eq!(pos, json!({"line":line,"character":col}));
        assert_eq!(self::offset(text, &pos), Some(offset));
    }
    assert!(position(text, 4).is_none());
    let edit = |start, end, t: &str| json!({"range":{"start":{"line":0,"character":start},"end":{"line":1,"character":end}},"text":t});
    assert_eq!(
        edited(text, &json!([edit(1, 1, "X\nY"), edit(2, 1, "!")])).unwrap(),
        "аX!\n"
    );
    assert!(edited(text, &json!([edit(2, 1, "X")])).is_none());
    assert!(edited(text, &json!([edit(1, 2, "X")])).is_none());
}
#[test]
fn local_uri_roundtrip() {
    let p = Path::new("/tmp/a b/#%?я🙂.axv");
    assert_eq!(path(&uri(p)).as_deref(), Some(p));
    assert_eq!(path("file://localhost/x").unwrap(), Path::new("/x"));
    for s in [
        "file://other/root",
        "file:///p/%2e%2e/q",
        "file:///p/%",
        "file:///%FF",
        "file:///%00",
        "file:///a#b",
        "https://host",
    ] {
        assert!(path(s).is_none());
    }
}
