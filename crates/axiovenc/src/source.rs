use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::Arc};

/// Ownership assigned by a package resolver before module collection.
pub struct Package {
    pub name: String,
    pub direct: BTreeSet<String>,
    pub root: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SourceId(usize);
impl SourceId {
    pub(crate) fn number(self) -> usize {
        self.0.saturating_add(1)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Span {
    pub file: SourceId,
    pub start: usize,
    pub end: usize,
}
struct SourceFile {
    owner: Option<Arc<Package>>,
    path: String,
    text: String,
    lines: Vec<usize>,
}
/// Immutable source text is retained for diagnostic rendering.
#[derive(Default)]
pub struct Sources(Vec<SourceFile>);
impl Sources {
    /// Append one UTF-8 source in compilation order.
    pub fn add(&mut self, path: String, text: String) {
        self.add_owned(path, text, None);
    }
    /// Append a document with its resolved package and direct dependencies.
    pub fn add_owned(&mut self, path: String, text: String, owner: Option<Arc<Package>>) {
        let lines = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        self.0.push(SourceFile {
            path,
            text,
            lines,
            owner,
        })
    }
    pub(crate) fn owner(&self, id: SourceId) -> Option<&Arc<Package>> {
        self.0.get(id.0)?.owner.as_ref()
    }
    pub(crate) fn text(&self, id: SourceId) -> &str {
        self.0.get(id.0).map_or("", |file| file.text.as_str())
    }
    /// Ordered paths and UTF-8 text used by this compilation.
    pub fn documents(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|f| (f.path.as_str(), f.text.as_str()))
    }
    pub(crate) fn files(&self) -> impl Iterator<Item = (SourceId, &str, &str)> {
        self.0
            .iter()
            .enumerate()
            .map(|(i, f)| (SourceId(i), f.path.as_str(), f.text.as_str()))
    }
    pub(crate) fn snippet(&self, s: Span) -> Option<&str> {
        let text = self.0.get(s.file.0)?.text.get(s.start..s.end)?;
        // Reports can include entire predicates or loop headers. Hide a
        // protection call even with whitespace or comments before its argument.
        if text.contains("protect") {
            let tokens = crate::lexer::lex(s.file, text).ok()?;
            if tokens.windows(2).any(|p| {
                p[0].kind == crate::lexer::TokenKind::Id
                    && p[0].text == "protect"
                    && p[1].text == "("
            }) {
                return Some("[protected expression]");
            }
        }
        Some(text)
    }
    pub(crate) fn coordinates(&self, s: Span) -> Option<(&str, usize, usize)> {
        let f = self.0.get(s.file.0)?;
        let line = f.lines.partition_point(|&start| start <= s.start);
        let start = f
            .lines
            .get(line.saturating_sub(1))
            .copied()
            .unwrap_or_default();
        let column = 1 + f
            .text
            .get(start..s.start)
            .unwrap_or_default()
            .chars()
            .count();
        Some((&f.path, line, column))
    }
    pub(crate) fn location(&self, s: Span) -> Value {
        let Some((file, line, column)) = self.coordinates(s) else {
            return Value::Null;
        };
        json!({
            "file": file, "line": line, "column": column,
            "start": s.start, "end": s.end
        })
    }
}
/// A located compiler or execution failure.
#[derive(Debug)]
pub struct Diagnostic {
    pub(crate) code: &'static str,
    phase: &'static str,
    message: String,
    span: Span,
    pub(crate) related: Option<Span>,
    pub(crate) loop_predicate: Option<Span>,
    pub(crate) symbol: Option<String>,
    pub(crate) details: Value,
    pub(crate) help: Option<String>,
}
pub(crate) type Result<T> = std::result::Result<T, Box<Diagnostic>>;
pub(crate) fn error(
    code: &'static str,
    phase: &'static str,
    span: Span,
    message: impl Into<String>,
) -> Box<Diagnostic> {
    Box::new(Diagnostic {
        code,
        phase,
        span,
        message: message.into(),
        related: None,
        loop_predicate: None,
        symbol: None,
        details: json!({}),
        help: None,
    })
}
impl Diagnostic {
    /// Render schema version 1 against the originating source collection.
    pub fn json(&self, s: &Sources) -> Value {
        json!({
            "schemaVersion": 1, "code": self.code, "phase": self.phase,
            "severity": "error", "message": self.message,
            "location": s.location(self.span),
            "condition": if self.details.get("evidence").is_some(){s.snippet(self.span)}else{None},
            "related": self.related.iter().map(|r| s.location(*r)).collect::<Vec<_>>(),
            "symbol": self.symbol, "details": self.details, "help": self.help
        })
    }
}
impl Span {
    pub(crate) const NONE: Self = Self {
        file: SourceId(usize::MAX),
        start: 0,
        end: 0,
    };
}
