//! W3C version 00 correlation. Identifiers never confer authority.
use crate::Reply;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn random<const N: usize>() -> Result<String, Reply> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|_| Reply::Unavailable)?;
    if bytes.iter().all(|n| *n == 0) {
        return Err(Reply::Unavailable);
    }
    Ok(bytes.iter().map(|n| format!("{n:02x}")).collect())
}
pub fn event_id() -> Result<String, Reply> {
    random::<16>()
}

fn hex(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
}
pub fn valid_id(s: &str) -> bool {
    hex(s, 32) && s.bytes().any(|b| b != b'0')
}

#[derive(Clone, Debug)]
pub struct Trace {
    trace: String,
    span: String,
    parent: Option<String>,
    flags: String,
    start: i64,
    timer: Instant,
}

impl Trace {
    pub fn valid(parent: &str) -> bool {
        let mut parts = parent.split('-');
        matches!((parts.next(),parts.next(),parts.next(),parts.next(),parts.next()),
            (Some("00"),Some(id),Some(span),Some(flags),None)
            if valid_id(id) && hex(span,16) && span.bytes().any(|b|b!=b'0') && hex(flags,2))
    }

    pub fn start(parent: Option<&str>) -> Result<Self, Reply> {
        let (trace, parent, flags) = if let Some(s) = parent.filter(|s| Self::valid(s)) {
            (
                s[3..35].to_owned(),
                Some(s[36..52].to_owned()),
                s[53..55].to_owned(),
            )
        } else {
            (event_id()?, None, "01".to_owned())
        };
        let start = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Reply::Unavailable)?
            .as_micros() as i64;
        Ok(Self {
            trace,
            span: random::<8>()?,
            parent,
            flags,
            start,
            timer: Instant::now(),
        })
    }
    pub fn header(&self) -> String {
        format!("00-{}-{}-{}", self.trace, self.span, self.flags)
    }
    pub fn id(&self) -> &str {
        &self.trace
    }
    pub fn span(&self) -> &str {
        &self.span
    }
    pub fn parent(&self) -> Option<&str> {
        self.parent.as_deref()
    }
    pub fn start_us(&self) -> i64 {
        self.start
    }
    pub fn elapsed_us(&self) -> i64 {
        self.timer.elapsed().as_micros() as i64
    }
}
