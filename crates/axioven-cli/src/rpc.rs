//! Bounded Content-Length framing shared by editor transports.
use serde_json::Value;
use std::io::{self, BufRead, Read, Write};

pub fn read(input: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut remaining = 8192;
    let mut length = None;
    loop {
        let mut line = String::new();
        let n = input.by_ref().take(remaining).read_line(&mut line)?;
        if n == 0 && remaining == 8192 {
            return Ok(None);
        }
        if !line.ends_with("\r\n") || !line.is_ascii() {
            return Err(io::Error::other("Invalid or oversized protocol header"));
        }
        remaining -= n as u64;
        if line == "\r\n" {
            break;
        }
        let (key, value) = line
            .split_once(':')
            .ok_or_else(|| io::Error::other("Malformed protocol header"))?;
        if key.eq_ignore_ascii_case("Content-Length") {
            if length.is_some() {
                return Err(io::Error::other("Duplicate Content-Length"));
            }
            length = Some(
                value
                    .trim()
                    .parse::<usize>()
                    .ok()
                    .filter(|n| *n <= 16 * 1024 * 1024)
                    .ok_or_else(|| io::Error::other("Invalid Content-Length"))?,
            );
        }
    }
    let mut bytes = vec![0; length.ok_or_else(|| io::Error::other("Missing Content-Length"))?];
    input.read_exact(&mut bytes)?;
    Ok(Some(bytes))
}
pub fn send(out: &mut impl Write, message: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(message)?;
    write!(out, "Content-Length: {}\r\n\r\n", body.len())?;
    out.write_all(&body)?;
    out.flush()
}
#[test]
fn bounds_and_short_reads() {
    for s in [
        "Content-Length: 16777217\r\n\r\n",
        "Content-Length: 1\r\nContent-Length: 1\r\n\r\nx",
        "Content-Length: 3\r\n\r\n{}",
        &"a".repeat(8193),
    ] {
        assert!(read(&mut s.as_bytes()).is_err());
    }
    let mut frame = vec![];
    let message = serde_json::json!({"s":"к🙂"});
    send(&mut frame, &message).unwrap();
    let mut stream = &frame[..];
    assert_eq!(
        serde_json::from_slice::<Value>(&read(&mut stream).unwrap().unwrap()).unwrap(),
        message
    );
    assert!(read(&mut stream).unwrap().is_none());
}
