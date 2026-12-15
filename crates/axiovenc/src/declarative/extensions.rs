use super::{Context, Decl, Extras, K, Line, Sections, Token, invalid, sections, token, word};
use crate::{
    Result,
    decimal::Decimal,
    domain::{Bound, Branches, Case, Constraint, Kind},
    ir::Ty,
};
use std::collections::BTreeSet;

pub(super) fn declaration(
    kind: &str,
    name: &Token,
    body: &[Line],
    extra: &mut Extras,
) -> Result<()> {
    if body.is_empty() {
        return Err(invalid(name.span, "Empty declaration"));
    }
    match kind {
        "lifecycle" => lifecycle(name, body, extra)?,
        "enum" => {
            let mut members = BTreeSet::new();
            for line in body {
                let [member] = line.items else {
                    return Err(invalid(line.span, "Expected an enum member"));
                };
                if line.level != 1 || member.kind != K::Id || !members.insert(member.text.clone()) {
                    return Err(invalid(line.span, "Invalid or duplicate enum member"));
                }
            }
            extra.domain.register(name, Kind::Enumeration(members))?;
        }
        "value" => {
            let Some((header, rest)) = body.split_first() else {
                return Err(invalid(name.span, "Missing base"));
            };
            let base = match header.items {
                [a, b, t] if header.level == 1 && word(a) == "based" && word(b) == "on" => {
                    match word(t) {
                        "Decimal" => Ty::Decimal,
                        "Int" => Ty::Int,
                        "String" => Ty::String,
                        _ => return Err(invalid(t.span, "Expected Decimal, Int or String")),
                    }
                }
                _ => return Err(invalid(header.span, "Expected based on Type")),
            };
            let mut s = sections(rest, &["constraints"])?;
            let lines = s
                .remove("constraints")
                .ok_or_else(|| invalid(name.span, "Missing constraints"))?;
            extra.domain.register(
                name,
                Kind::Refined {
                    base,
                    checks: constraints(base, lines)?,
                },
            )?;
        }
        _ => examples(name, body, extra)?,
    }
    Ok(())
}
fn constraints(base: Ty, lines: &[Line]) -> Result<Vec<Constraint>> {
    let mut checks = vec![];
    let mut seen = BTreeSet::new();
    let (mut min, mut max) = (i64::MIN, i64::MAX);
    for l in lines {
        let span = l.span;
        let bad = || invalid(span, "Invalid constraint for this base type");
        let kind = match l.items {
            [a, b, c]
                if base == Ty::Decimal
                    && word(a) == "precision"
                    && word(b) == "is"
                    && c.kind == K::Int =>
            {
                let places = c.text.parse().map_err(|_| bad())?;
                if places > 6 {
                    return Err(bad());
                }
                Bound::Precision(places)
            }
            [a, b, rest @ ..]
                if base != Ty::String
                    && matches!(word(a), "minimum" | "maximum")
                    && word(b) == "is" =>
            {
                let literal = match rest {
                    [n] if matches!(n.kind, K::Int | K::Decimal) => n.text.clone(),
                    [m, n] if word(m) == "-" && matches!(n.kind, K::Int | K::Decimal) => {
                        format!("-{}", n.text)
                    }
                    _ => return Err(bad()),
                };
                let n = if base == Ty::Decimal {
                    Decimal::parse(&literal, span)?.0
                } else {
                    literal.parse().map_err(|_| bad())?
                };
                if word(a) == "minimum" {
                    min = n;
                    Bound::Minimum(n)
                } else {
                    max = n;
                    Bound::Maximum(n)
                }
            }
            [a, b, c]
                if base == Ty::String
                    && word(a) == "is"
                    && word(b) == "not"
                    && word(c) == "empty" =>
            {
                Bound::Nonempty
            }
            [a, b, c, d, n]
                if base == Ty::String
                    && word(a) == "length"
                    && word(b) == "must"
                    && word(c) == "not"
                    && word(d) == "exceed"
                    && n.kind == K::Int =>
            {
                Bound::Length(n.text.parse().map_err(|_| bad())?)
            }
            _ => return Err(bad()),
        };
        if min > max || !seen.insert(l.items.first().map(word)) {
            return Err(invalid(span, "Contradictory or duplicate constraint"));
        }
        checks.push(Constraint { span, kind })
    }
    Ok(checks)
}
fn unchanged(line: &Line) -> Option<Token> {
    match line.items {
        [n, r, u] if n.kind == K::Id && word(r) == "remains" && word(u) == "unchanged" => {
            Some(token(&n.text, line.span))
        }
        _ => None,
    }
}
pub(super) fn branches(d: &Decl, s: &mut Sections, extra: &mut Extras) -> Result<()> {
    let Some(mut lines) = s.remove("reject") else {
        if s.contains_key("failure") {
            return Err(invalid(d.name.span, "failure requires reject"));
        }
        return Ok(());
    };
    let ctx = Context::Operation {
        output: None,
        inputs: &d.args,
    };
    let mut branches = Branches::default();
    let mut reasons = BTreeSet::new();
    while let Some((guard, rest)) = lines.split_first() {
        let [when, items @ ..] = guard.items else {
            return Err(invalid(guard.span, "Missing guard"));
        };
        let Some((reason, next)) = rest.split_first() else {
            return Err(invalid(guard.span, "Missing rejection reason"));
        };
        if guard.level != 2 || word(when) != "when" || items.is_empty() {
            return Err(invalid(guard.span, "Expected when followed by a predicate"));
        }
        let [id] = reason.items else {
            return Err(invalid(reason.span, "Expected one rejection identifier"));
        };
        if reason.level != 3 || id.kind != K::Id {
            return Err(invalid(
                reason.span,
                "Indent the rejection identifier by twelve spaces",
            ));
        }
        reasons.insert(id.text.clone());
        let mut pred = ctx.predicate(&Line {
            level: 2,
            span: guard.span,
            items,
        })?;
        pred.span = guard.span;
        branches.rejects.push((id.clone(), pred));
        lines = next;
    }
    for line in s.remove("failure").unwrap_or_default() {
        if let Some(n) = unchanged(line) {
            if !d.args.iter().any(|(arg, _)| arg.text == n.text) {
                return Err(invalid(n.span, "Unknown failure input"));
            }
            if branches.unchanged.iter().any(|t| t.text == n.text) {
                return Err(invalid(n.span, "Duplicate unchanged clause"));
            }
            branches.unchanged.push(n)
        } else {
            branches.failure.push(ctx.predicate(line)?)
        }
    }
    extra.domain.register(
        &token(&format!("{}Error", d.name.text), d.name.span),
        Kind::Enumeration(reasons),
    )?;
    extra.branches.insert(d.name.text.clone(), branches);
    Ok(())
}
fn examples(operation: &Token, mut body: &[Line], extra: &mut Extras) -> Result<()> {
    while let Some((head, rest)) = body.split_first() {
        let name = match head.items {
            [a, b] if head.level == 1 && word(a) == "case" && b.kind == K::Id => b.clone(),
            _ => return Err(invalid(head.span, "Expected case Name")),
        };
        let (lines, next) = rest.split_at(rest.iter().take_while(|l| l.level > 1).count());
        body = next;
        let nested: Vec<_> = lines
            .iter()
            .map(|l| Line {
                items: l.items,
                span: l.span,
                level: l.level - 1,
            })
            .collect();
        let mut sections = sections(&nested, &["given", "expect"])?;
        let mut case = Case {
            alias: String::new(),
            operation: operation.clone(),
            name,
            given: vec![],
            expected: vec![],
            rejection: None,
            unchanged: vec![],
        };
        for l in sections.remove("given").unwrap_or_default() {
            let mut input = l.items.iter();
            let Some(first) = input.next().filter(|t| t.kind == K::Id) else {
                return Err(invalid(l.span, "Expected an input name"));
            };
            let mut id = first.clone();
            while let Some(t) = input.next() {
                match word(t) {
                    "=" => break,
                    "." => {
                        let Some(field) = input.next().filter(|t| t.kind == K::Id) else {
                            return Err(invalid(l.span, "Expected a field name"));
                        };
                        id.text.push('.');
                        id.text.push_str(&field.text);
                        id.span.end = field.span.end;
                    }
                    _ => return Err(invalid(l.span, "Expected input = fixture")),
                }
            }
            case.given
                .push((id, crate::parser::operand(input.as_slice(), l.span)?));
        }
        for l in sections
            .remove("expect")
            .ok_or_else(|| invalid(head.span, "Missing expect"))?
        {
            if let [r, is, reason] = l.items
                && word(r) == "rejection"
                && word(is) == "is"
            {
                if reason.kind != K::Id || case.rejection.replace(reason.clone()).is_some() {
                    return Err(invalid(l.span, "Expected a single rejection reason"));
                }
            } else if let Some(n) = unchanged(l) {
                case.unchanged.push(n)
            } else {
                case.expected.push(Context::Example.predicate(l)?)
            }
        }
        extra.cases.push(case)
    }
    Ok(())
}

fn lifecycle(name: &Token, body: &[Line], extra: &mut Extras) -> Result<()> {
    use crate::lifecycle::{Lifecycle, invalid};
    let mut parts = sections(body, &["initial", "transitions", "terminal"])?;
    let single = |l: &Line| -> Result<String> {
        match l.items {
            [id] if id.kind == K::Id => Ok(id.text.clone()),
            _ => Err(invalid(l.span, "Expected a state identifier")),
        }
    };
    let [start] = parts.remove("initial").unwrap_or_default() else {
        return Err(invalid(name.span, "Expected exactly one initial state"));
    };
    let initial = single(start)?;
    let mut graph = Lifecycle {
        states: BTreeSet::from([initial.clone()]),
        initial,
        edges: Default::default(),
        terminal: BTreeSet::new(),
    };
    for l in parts
        .remove("terminal")
        .ok_or_else(|| invalid(name.span, "Missing terminal states"))?
    {
        let state = single(l)?;
        graph.states.insert(state.clone());
        if !graph.terminal.insert(state) {
            return Err(invalid(l.span, "Repeated terminal state"));
        }
    }
    for l in parts
        .remove("transitions")
        .ok_or_else(|| invalid(name.span, "Missing transitions"))?
    {
        let [a, arrow, b] = l.items else {
            return Err(invalid(l.span, "Expected State -> State"));
        };
        if a.kind != K::Id || word(arrow) != "->" || b.kind != K::Id {
            return Err(invalid(l.span, "Invalid transition"));
        }
        graph.states.extend([a.text.clone(), b.text.clone()]);
        if graph
            .edges
            .insert((a.text.clone(), b.text.clone()), l.span)
            .is_some()
        {
            return Err(invalid(l.span, "Duplicate transition"));
        }
    }
    graph.validate(name.span)?;
    extra.domain.register(name, Kind::Lifecycle(graph))?;
    Ok(())
}
