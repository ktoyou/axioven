//! Format source slices, keeping lexical data and layout-sensitive lines intact.
use crate::{
    Result, Sources, Span, check, error,
    lexer::{self, Token, TokenKind},
    source::SourceId,
};

fn raw<'a>(input: &'a str, token: &Token) -> &'a str {
    &input[token.span.start..token.span.end]
}

fn adjacent(left: &str, right: &str) -> bool {
    matches!(right, "," | ";" | ":" | ")" | "]" | ".")
        || matches!(left, "(" | "[" | ".")
        || (right == "("
            && !matches!(
                left,
                "return"
                    | "if"
                    | "match"
                    | "in"
                    | "requires"
                    | "ensures"
                    | "invariant"
                    | "is"
                    | "by"
                    | "not"
                    | "and"
                    | "or"
            )
            && (left.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_') || left == ">"))
}

#[derive(Default)]
struct Indent {
    // A match block inside a call indents relative to its own opening line.
    braces: Vec<usize>,
    continuation: usize,
    angles: usize,
}

fn render(input: &str, mut tokens: &[Token], layout: bool) -> String {
    let newline = if input.contains("\r\n") { "\r\n" } else { "\n" };
    let mut result = String::new();
    let mut indent = Indent::default();
    let mut start = 0;
    let mut blank = false;
    for line in input.split_inclusive('\n') {
        let end = start + line.len();
        let (items, rest) = tokens.split_at(tokens.partition_point(|t| t.span.start < end));
        tokens = rest;
        let suffix =
            input[items.last().map_or(start, |t| t.span.end)..end].trim_end_matches(['\n', '\r']);
        let comment = suffix.trim_start_matches(|c: char| c.is_ascii_whitespace());
        if items.is_empty() && comment.is_empty() {
            blank = !result.is_empty();
            start = end;
            continue;
        }
        if blank {
            result.push_str(newline);
            blank = false;
        }
        let mut prev = "";
        let mut before = "";
        let mut glue = false;
        for (i, token) in items.iter().enumerate() {
            let word = raw(input, token);
            let close = word == "}";
            let split = !layout
                && i > 0
                && (prev == ";"
                    || (prev == ","
                        && !indent.braces.is_empty()
                        && indent.continuation == 0
                        && indent.angles == 0)
                    || (prev == "{" && !close)
                    || (close && prev != "{")
                    || (prev == "}"
                        && matches!(
                            word,
                            "fn" | "implement"
                                | "pub"
                                | "struct"
                                | "spec"
                                | "return"
                                | "let"
                                | "if"
                                | "for"
                        )));
            let restore = if close { indent.braces.pop() } else { None };
            if matches!(word, ")" | "]") {
                indent.continuation = indent.continuation.saturating_sub(1);
            }
            let angle_open = word == "<"
                && (indent.angles > 0
                    || matches!(before, "fn" | "implement" | "struct" | ":" | "->" | "as"));
            let angle_close = word == ">" && indent.angles > 0;
            let hyphen = layout
                && prev == "non"
                && word == "-"
                && items
                    .get(i + 1)
                    .is_some_and(|t| raw(input, t) == "negative");
            if i == 0 && layout {
                result.push_str(&input[start..token.span.start]);
            } else if i == 0 || split {
                if split {
                    result.push_str(newline);
                }
                let extra = usize::from(
                    word == "invariant" || (word == "effects" && indent.braces.is_empty()),
                );
                result.push_str(&"    ".repeat(indent.braces.len() + indent.continuation + extra));
            } else if !glue
                && !hyphen
                && !angle_open
                && !angle_close
                && !adjacent(prev, word)
                && !(prev == "{" && close)
            {
                result.push(' ');
            }
            result.push_str(word);
            let negative = word == "-"
                && (prev.is_empty()
                    || matches!(
                        prev,
                        "(" | "["
                            | "="
                            | ","
                            | "=>"
                            | "return"
                            | "if"
                            | "=="
                            | "!="
                            | "<"
                            | ">"
                            | ">="
                            | "<="
                            | "+"
                            | "-"
                            | "*"
                            | "/"
                            | "%"
                            | "by"
                            | "is"
                    ));
            glue = negative || word == "!" || angle_open || hyphen;
            if let Some(depth) = restore {
                indent.continuation = depth;
            }
            if word == "{" {
                indent.braces.push(std::mem::take(&mut indent.continuation));
            }
            if matches!(word, "(" | "[") {
                indent.continuation += 1;
            }
            if angle_open {
                indent.angles += 1;
            }
            if angle_close {
                indent.angles -= 1;
            }
            before = prev;
            prev = word;
        }
        if !comment.is_empty() {
            if !items.is_empty() {
                result.push(' ');
            } else if layout {
                result.push_str(
                    &line[..line.len()
                        - line
                            .trim_start_matches(|c: char| c.is_ascii_whitespace())
                            .len()],
                );
            } else {
                result.push_str(&"    ".repeat(indent.braces.len() + indent.continuation));
            }
            result.push_str(comment);
        }
        result.push_str(newline);
        start = end;
    }
    result
}

fn formatted(id: SourceId, path: &str, input: &str) -> Result<String> {
    let original = lexer::lex(id, input)?;
    let layout = path.ends_with(".spec.axv")
        && !original
            .iter()
            .any(|t| t.kind == TokenKind::Keyword && t.text == "fn");
    let output = render(input, &original, layout);
    let fail = || {
        error(
            "E6101",
            "format",
            Span {
                file: id,
                start: 0,
                end: 0,
            },
            "Cannot preserve token spellings and stable layout",
        )
    };
    let next = lexer::lex(id, &output).map_err(|_| fail())?;
    if !original
        .iter()
        .map(|t| raw(input, t))
        .eq(next.iter().map(|t| raw(&output, t)))
        || render(&output, &next, layout) != output
    {
        return Err(fail());
    }
    Ok(output)
}

/// Check the original and the complete formatted project before returning any edits.
pub fn format_project(sources: &Sources) -> Result<Sources> {
    format_selection(sources, None)
}

/// Format just one explicitly selected document in an editor snapshot.
pub fn format_document(sources: &Sources, selected: &str) -> Result<Sources> {
    format_selection(sources, Some(selected))
}

fn format_selection(sources: &Sources, selected: Option<&str>) -> Result<Sources> {
    check(sources)?;
    let mut candidate = Sources::default();
    for (id, path, text) in sources.files() {
        let owner = sources.owner(id).cloned();
        let skip = selected.map_or_else(
            || owner.as_ref().is_some_and(|p| !p.root),
            |name| name != path,
        );
        let output = if skip {
            text.to_owned()
        } else {
            formatted(id, path, text)?
        };
        candidate.add_owned(path.into(), output, owner);
    }
    check(&candidate).map_err(|_| {
        error(
            "E6101",
            "format",
            Span::NONE,
            "Formatted project failed static checks",
        )
    })?;
    Ok(candidate)
}
