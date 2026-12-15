//! Indentation-sensitive specification files. Keep token spans from the original source.
pub(crate) mod architecture;
mod extensions;
mod predicate;
use crate::domain::Extras;
use crate::{
    Result, Span, error,
    lexer::{Token, TokenKind as K},
    tree::{Decl, Expr, Node, Op, Role, Stmt},
};
use predicate::Context;
use std::collections::BTreeMap;

pub fn recognizes(tokens: &[Token]) -> bool {
    match tokens {
        [first, second, ..] if word(first) == "spec" => word(second) != "fn",
        [first, ..] => !matches!(word(first), "fn" | "implement"),
        [] => false,
    }
}
fn invalid(span: Span, message: impl Into<String>) -> Box<crate::Diagnostic> {
    error("E1201", "spec-parser", span, message)
}
fn word(t: &Token) -> &str {
    match t.kind {
        K::Id | K::Keyword | K::Symbol => &t.text,
        _ => "",
    }
}
fn token(text: &str, span: Span) -> Token {
    Token {
        kind: K::Id,
        text: text.into(),
        span,
    }
}

struct Line<'a> {
    level: usize,
    span: Span,
    items: &'a [Token],
}
fn lines<'a>(text: &str, mut tokens: &'a [Token]) -> Result<Vec<Line<'a>>> {
    let mut out = vec![];
    let mut start = 0;
    for raw in text.split_inclusive('\n') {
        let end = start + raw.len();
        let count = tokens.partition_point(|t| t.span.start < end);
        let (items, rest) = tokens.split_at(count);
        tokens = rest;
        if let (Some(first), Some(last)) = (items.first(), items.last()) {
            let span = Span {
                end: last.span.end,
                ..first.span
            };
            let prefix = text
                .get(start..span.start)
                .ok_or_else(|| invalid(span, "Invalid line boundary"))?;
            if !matches!(prefix, "" | "    " | "        " | "            ") {
                return Err(invalid(span, "Use four spaces per indentation level"));
            }
            out.push(Line {
                level: prefix.len() / 4,
                span,
                items,
            });
        }
        start = end;
    }
    Ok(out)
}

type Sections<'a> = BTreeMap<&'a str, &'a [Line<'a>]>;
fn sections<'a>(mut lines: &'a [Line<'a>], allowed: &[&str]) -> Result<Sections<'a>> {
    let mut out = Sections::new();
    while let Some((head, rest)) = lines.split_first() {
        let [name] = head.items else {
            return Err(invalid(head.span, "Expected a section name"));
        };
        let key = word(name);
        if head.level != 1 || !allowed.contains(&key) {
            return Err(invalid(
                head.span,
                format!("Unexpected section {}", name.text),
            ));
        }
        let n = rest
            .iter()
            .take_while(|line| line.level == 2 || (key == "reject" && line.level == 3))
            .count();
        let (body, next) = rest.split_at(n);
        if body.is_empty() {
            return Err(invalid(head.span, format!("Empty section {key}")));
        }
        if out.insert(key, body).is_some() {
            return Err(invalid(head.span, format!("Duplicate section {key}")));
        }
        lines = next;
    }
    Ok(out)
}
fn params(lines: &[Line]) -> Result<Vec<(Token, Token)>> {
    lines
        .iter()
        .map(|l| match l.items {
            [n, c, t @ ..] if n.kind == K::Id && word(c) == ":" => {
                Ok((n.clone(), crate::parser::type_operand(t, l.span)?))
            }
            _ => Err(invalid(l.span, "Expected name: Type")),
        })
        .collect()
}
fn permissions(lines: &[Line]) -> Result<Vec<Token>> {
    match lines {
        [] => Ok(vec![]),
        [line] => match line.items {
            [n] if word(n) == "none" => Ok(vec![]),
            [a, n, d, m]
                if word(a) == "allow" && n.kind == K::Id && word(d) == "." && m.kind == K::Id =>
            {
                Ok(vec![token(&format!("{}.{}", n.text, m.text), line.span)])
            }
            _ => Err(invalid(line.span, "Expected none or allow Console.Write")),
        },
        [first, ..] => Err(invalid(first.span, "Only one effect clause is supported")),
    }
}
pub fn parse(text: &str, tokens: Vec<Token>, extras: &mut Extras) -> Result<Vec<Decl>> {
    let layout = lines(text, &tokens)?;
    let mut remaining = layout.as_slice();
    let mut out = vec![];
    while let Some((head, rest)) = remaining.split_first() {
        let [kind, name] = head.items else {
            return Err(invalid(head.span, "Expected a declaration and its name"));
        };
        if head.level != 0 || name.kind != K::Id {
            return Err(invalid(head.span, "Expected an unindented declaration"));
        }
        let (body, next) = rest.split_at(rest.iter().take_while(|l| l.level != 0).count());
        remaining = next;
        let mut d = Decl {
            role: Role::Spec,
            params: vec![],
            name: name.clone(),
            args: vec![],
            output: name.clone(),
            contracts: vec![],
            effects: vec![],
            body: vec![],
        };
        match word(kind) {
            "enum" | "value" | "examples" | "lifecycle" => {
                extensions::declaration(word(kind), name, body, extras)?;
                continue;
            }
            "spec" => {
                let mut s = sections(
                    body,
                    &[
                        "input",
                        "output",
                        "rules",
                        "reject",
                        "failure",
                        "success",
                        "guarantees",
                        "effects",
                    ],
                )?;
                d.args = params(s.remove("input").unwrap_or_default())?;
                let output = params(s.remove("output").unwrap_or_default())?;
                let [(alias, ty)] = output.as_slice() else {
                    return Err(invalid(head.span, "Expected one named output"));
                };
                if d.args.iter().any(|(n, _)| n.text == alias.text) {
                    return Err(invalid(alias.span, "Output shadows an input"));
                }
                d.output = ty.clone();
                extras.aliases.insert(name.text.clone(), alias.text.clone());
                extensions::branches(&d, &mut s, extras)?;
                d.effects = permissions(s.remove("effects").unwrap_or_default())?;
                for key in ["rules", "success", "guarantees"] {
                    let post = key != "rules";
                    let ctx = Context::Operation {
                        output: post.then_some(&alias.text),
                        inputs: &d.args,
                    };
                    for line in s.remove(key).unwrap_or_default() {
                        d.contracts.push((post, ctx.predicate(line)?))
                    }
                }
            }
            "entity" => {
                d.role = Role::Entity;
                let mut s = sections(body, &["fields", "invariants"])?;
                d.args = params(
                    s.remove("fields")
                        .ok_or_else(|| invalid(head.span, "Missing fields"))?,
                )?;
                for line in s.remove("invariants").unwrap_or_default() {
                    d.contracts
                        .push((false, Context::Invariant.predicate(line)?))
                }
            }
            "concept" => {
                d.role = Role::Concept;
                if matches!(name.text.as_str(), "positive" | "negative" | "zero") {
                    return Err(invalid(
                        name.span,
                        "Concept name conflicts with a built-in property",
                    ));
                }
                // The lexer rejects @ in identifiers, keeping lowered concepts private.
                d.name.text.insert(0, '@');
                let Some((applies, rest)) = body.split_first() else {
                    return Err(invalid(head.span, "Missing applies to Type"));
                };
                let subject = match applies.items {
                    [a, b, t]
                        if applies.level == 1
                            && word(a) == "applies"
                            && word(b) == "to"
                            && t.kind == K::Id =>
                    {
                        t
                    }
                    _ => return Err(invalid(applies.span, "Expected applies to Type")),
                };
                let mut s = sections(rest, &["input", "means"])?;
                d.args.push((token("self", subject.span), subject.clone()));
                d.args
                    .extend(params(s.remove("input").unwrap_or_default())?);
                d.output = token("Bool", name.span);
                let ctx = Context::Concept;
                let clauses = s
                    .remove("means")
                    .ok_or_else(|| invalid(head.span, "Missing means"))?;
                // Lower each condition separately to avoid an unbounded nested conjunction.
                for clause in clauses {
                    let test = ctx.predicate(clause)?;
                    let span = test.span;
                    let neg = Expr {
                        span,
                        ty: (),
                        node: Node::Unary(Op::Not, Box::new(test)),
                    };
                    let no = Expr {
                        span,
                        ty: (),
                        node: Node::Bool(false),
                    };
                    d.body
                        .push(Stmt::If(neg, vec![Stmt::Return(span, Some(no))], vec![]));
                }
                d.body.push(Stmt::Return(
                    head.span,
                    Some(Expr {
                        span: head.span,
                        ty: (),
                        node: Node::Bool(true),
                    }),
                ));
            }
            _ => return Err(invalid(head.span, "Expected spec, entity or concept")),
        }
        out.push(d)
    }
    Ok(out)
}
