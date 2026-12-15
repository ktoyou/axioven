use crate::{
    Result, Span,
    domain::{Case, Extras, Kind},
    error,
    ir::Ty,
    lexer::Token,
    sema::{Checker, Symbols, Types},
    tree::{Decl, Expr, Node, Role},
};
use std::collections::{BTreeMap, BTreeSet};

/// Fixtures may construct immutable data, but cannot run arbitrary application code.
fn fixture(e: &Expr, decls: &BTreeMap<String, Decl>, types: &Types) -> Result<()> {
    match &e.node {
        Node::Match(..) => {
            return Err(error(
                "E2201",
                "examples",
                e.span,
                "Match belongs in the implementation",
            ));
        }
        Node::List(items) => {
            for item in items {
                fixture(item, decls, types)?
            }
        }
        Node::PrefixCount(xs, check) => {
            fixture(xs, decls, types)?;
            let Node::Call(_, args) = &check.node else {
                return Err(error("E2201", "examples", e.span, "Expected a concept"));
            };
            for arg in args {
                fixture(arg, decls, types)?;
            }
        }
        Node::Call(n, args) => {
            if !matches!(
                n.as_str(),
                "Some" | "Ok" | "Err" | "None" | "initial" | "transition" | "protect"
            ) && !n
                .split_once("::")
                .is_some_and(|(family, _)| types.generic.variants.contains_key(family))
                && !decls.get(n).is_some_and(|d| d.role == Role::Entity)
                && !types
                    .domain
                    .names
                    .get(n)
                    .is_some_and(|t| matches!(types.domain.kind(*t), Some(Kind::Refined { .. })))
            {
                return Err(error(
                    "E2201",
                    "examples",
                    e.span,
                    "Only data constructors are permitted in examples",
                ));
            }
            for a in args {
                fixture(a, decls, types)?
            }
        }
        Node::InState(x, _) | Node::Unary(_, x) | Node::Field(x, _) => fixture(x, decls, types)?,
        Node::Binary(_, a, b) => {
            fixture(a, decls, types)?;
            fixture(b, decls, types)?
        }
        _ => (),
    }
    Ok(())
}
// Expand complete field assignments in constructor order. No implicit defaults.
fn assemble(
    path: &str,
    ty: &Token,
    span: Span,
    values: &mut BTreeMap<String, (Token, Expr)>,
    decls: &BTreeMap<String, Decl>,
) -> Result<Expr> {
    if let Some((_, expr)) = values.remove(path) {
        return Ok(expr);
    }
    let prefix = format!("{path}.");
    if let Some(decl) = decls.get(&ty.text).filter(|d| d.role == Role::Entity)
        && values
            .range(prefix.clone()..)
            .next()
            .is_some_and(|(key, _)| key.starts_with(&prefix))
    {
        let mut args = vec![];
        for (field, field_ty) in &decl.args {
            args.push(assemble(
                &format!("{prefix}{}", field.text),
                field_ty,
                span,
                values,
                decls,
            )?)
        }
        return Ok(Expr {
            span,
            ty: (),
            node: Node::Call(ty.text.clone(), args),
        });
    }
    Err(error(
        "E2201",
        "examples",
        span,
        format!("Missing input {path}"),
    ))
}

// In a successful case, an input that is also a returned field denotes its new snapshot.
fn project(e: &mut Expr, alias: &str, fields: &BTreeMap<String, Ty>, params: &[(String, Ty)]) {
    match &mut e.node {
        Node::Name(n)
            if params
                .iter()
                .any(|(name, t)| name == n && fields.get(name) == Some(t)) =>
        {
            let base = Expr {
                span: e.span,
                ty: (),
                node: Node::Name(alias.into()),
            };
            e.node = Node::Field(Box::new(base), n.clone())
        }
        Node::InState(a, _) | Node::Unary(_, a) | Node::Field(a, _) => {
            project(a, alias, fields, params)
        }
        Node::Binary(_, a, b) | Node::PrefixCount(a, b) => {
            project(a, alias, fields, params);
            project(b, alias, fields, params)
        }
        Node::List(args) | Node::Call(_, args) => {
            for a in args {
                project(a, alias, fields, params)
            }
        }
        _ => (),
    }
}
pub fn check_cases(
    extra: &mut Extras,
    symbols: &Symbols,
    types: &Types,
    decls: &BTreeMap<String, Decl>,
) -> Result<Vec<Case<Ty>>> {
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    for case in std::mem::take(&mut extra.cases) {
        let n = &case.operation.text;
        let span = case.name.span;
        let bad = |msg| error("E2201", "examples", span, msg);
        if !seen.insert((n.clone(), case.name.text.clone())) {
            return Err(bad("Duplicate case"));
        }
        let sig = symbols.get(n).ok_or_else(|| bad("Unknown operation"))?;
        let alias = extra
            .aliases
            .get(n)
            .ok_or_else(|| bad("Examples require a declarative spec"))?;
        let mut checker = Checker::new(symbols, sig, types);
        let mut givens = BTreeMap::new();
        for (id, e) in case.given {
            if givens.insert(id.text.clone(), (id, e)).is_some() {
                return Err(bad("Duplicate input"));
            }
        }
        let mut given = vec![];
        let implementation = decls.get(n).ok_or_else(|| bad("Missing implementation"))?;
        for ((name, t), (param, ty)) in sig.params.iter().zip(&implementation.args) {
            let mut id = param.clone();
            id.span = span;
            let e = assemble(name, ty, span, &mut givens, decls)?;
            fixture(&e, decls, types)?;
            let typed = checker.fixture(e, *t)?;
            types.expect(typed.span, typed.ty, *t)?;
            given.push((id, typed))
        }
        if !givens.is_empty() {
            return Err(bad("Unexpected example input"));
        }
        if let Some(reason) = &case.rejection {
            let Some(Kind::Enumeration(members)) = types
                .domain
                .names
                .get(&format!("{n}Error"))
                .and_then(|t| types.domain.kind(*t))
            else {
                return Err(bad("Operation does not reject"));
            };
            if !types.outcomes.contains_key(n) || !members.contains(&reason.text) {
                return Err(bad("Unknown rejection reason"));
            }
        } else {
            checker.bind_local(alias.clone(), sig.output);
        }
        for input in &case.unchanged {
            if case.rejection.is_none() || !sig.params.iter().any(|(name, _)| *name == input.text) {
                return Err(bad(
                    "Unchanged assertions require a rejected case and a known input",
                ));
            }
        }
        let mut expected = vec![];
        for mut e in case.expected {
            if case.rejection.is_none()
                && let Ty::Entity(id) = sig.output
                && let Some(fields) = types.fields.get(id)
            {
                project(&mut e, alias, fields, &sig.params)
            }
            fixture(&e, decls, types)?;
            expected.push(checker.predicate(false, e)?)
        }
        out.push(Case {
            operation: case.operation,
            name: case.name,
            given,
            expected,
            rejection: case.rejection,
            unchanged: case.unchanged,
            alias: alias.clone(),
        })
    }
    Ok(out)
}
