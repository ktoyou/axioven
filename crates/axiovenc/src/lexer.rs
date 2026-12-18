use crate::{Result, Span, error, source::SourceId};
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum TokenKind {
    Id,
    Keyword,
    Int,
    Decimal,
    Str,
    Bool,
    Symbol,
    Eof,
}
#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub text: String,
    pub span: Span,
}
pub fn lex(file: SourceId, input: &str) -> Result<Vec<Token>> {
    let mut it = input.char_indices().peekable();
    let mut tokens = Vec::new();
    while let Some((start, c)) = it.next() {
        let at = |end| Span { file, start, end };
        let mut text = c.to_string();
        let kind = match c {
            c if c.is_ascii_whitespace() => continue,
            '/' if it.next_if(|(_, x)| *x == '/').is_some() => {
                for (_, x) in it.by_ref() {
                    if x == '\n' {
                        break;
                    }
                }
                continue;
            }
            'a'..='z' | 'A'..='Z' | '_' => {
                while let Some((_, x)) = it.next_if(|(_, x)| x.is_ascii_alphanumeric() || *x == '_')
                {
                    text.push(x)
                }
                match text.as_str() {
                    "true" | "false" => TokenKind::Bool,
                    "fn" | "let" | "return" | "if" | "else" | "spec" | "implement" | "requires"
                    | "ensures" | "effects" | "result" | "match" | "for" | "in" | "struct" => {
                        TokenKind::Keyword
                    }
                    _ => TokenKind::Id,
                }
            }
            '0'..='9' => {
                while let Some((_, x)) = it.next_if(|(_, x)| x.is_ascii_digit()) {
                    text.push(x)
                }
                let mut look = it.clone();
                if matches!(look.next(), Some((_, '.')))
                    && look.next().is_some_and(|(_, x)| x.is_ascii_digit())
                {
                    it.next();
                    text.push('.');
                    while let Some((_, x)) = it.next_if(|(_, x)| x.is_ascii_digit()) {
                        text.push(x)
                    }
                    TokenKind::Decimal
                } else {
                    TokenKind::Int
                }
            }
            '"' => {
                text.clear();
                loop {
                    match it.next() {
                        Some((_, '"')) => break,
                        Some((i, '\\')) => text.push(match it.next() {
                            Some((_, 'n')) => '\n',
                            Some((_, 't')) => '\t',
                            Some((_, 'r')) => '\r',
                            Some((_, x @ ('"' | '\\'))) => x,
                            _ => {
                                return Err(error(
                                    "E1003",
                                    "lexer",
                                    at(i + 1),
                                    "Invalid string escape",
                                ));
                            }
                        }),
                        None | Some((_, '\n' | '\r')) => {
                            return Err(error(
                                "E1002",
                                "lexer",
                                at(start + 1),
                                "Unterminated string",
                            ));
                        }
                        Some((_, x)) => text.push(x),
                    }
                }
                TokenKind::Str
            }
            _ => {
                if let Some((_, x)) = it.next_if(|(_, x)| {
                    matches!(
                        (c, *x),
                        ('-' | '=', '>') | ('=' | '!' | '<' | '>', '=') | ('&', '&') | ('|', '|')
                    )
                }) {
                    text.push(x)
                } else if !"(){}[],;:.+-*/%!=<>".contains(c) {
                    return Err(error(
                        "E1001",
                        "lexer",
                        at(start + c.len_utf8()),
                        format!("Unexpected character {c:?}"),
                    ));
                }
                TokenKind::Symbol
            }
        };
        if tokens.len() == 262_144 {
            return Err(error(
                "E1004",
                "lexer",
                at(it.peek().map_or(input.len(), |p| p.0)),
                "Lexical input exceeds 262144 tokens",
            ));
        }
        tokens.push(Token {
            kind,
            text,
            span: at(it.peek().map_or(input.len(), |p| p.0)),
        })
    }
    tokens.push(Token {
        kind: TokenKind::Eof,
        text: String::new(),
        span: Span {
            file,
            start: input.len(),
            end: input.len(),
        },
    });
    Ok(tokens)
}

#[test]
fn lexer() {
    let mut sources = crate::Sources::default();
    sources.add("test".into(), "\"я\" @".into());
    let (id, _, s) = sources.files().next().unwrap();
    let e = lex(id, s).unwrap_err();
    assert_eq!(e.json(&sources)["location"]["column"], 5);
    assert_eq!(e.code, "E1001");
    assert_eq!(lex(id, "let x = true; // ok").unwrap().len(), 6);
    assert!(lex(id, "\"abc").is_err());
    assert!(lex(id, "\"\\q\"").is_err());
}
