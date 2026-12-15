//! A sealed value may flow through generic code. Only parameters actually
//! observed by that code impose restrictions on the caller's substitutions.
use crate::{
    Result, Span,
    domain::{Case, Kind},
    effects::{expressions, visit},
    error,
    ir::{Function, Ty},
    sema::Types,
    tree::{Node, Op},
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Propagate protection to aggregates over the finite set of interned types.
/// Visiting a template's fixed fields catches hidden payloads, even for
/// families with no arguments. Actual arguments are included conservatively.
fn protected_types(types: &Types) -> BTreeSet<Ty> {
    let mut parents = BTreeMap::<Ty, Vec<Ty>>::new();
    let mut pending = VecDeque::new();
    for (i, fields) in types.fields.iter().enumerate() {
        for field in fields.values() {
            parents.entry(*field).or_default().push(Ty::Entity(i));
        }
    }
    for (id, kind) in types.domain.kinds.iter().enumerate() {
        if let Kind::Outcome { value, error } = kind {
            for child in [value, error] {
                parents.entry(*child).or_default().push(Ty::Named(id));
            }
        }
    }
    types.generic.applications(|ty, family, args| {
        if family == "Secret" {
            pending.push_back(ty);
        }
        for child in args {
            parents.entry(*child).or_default().push(ty);
        }
        if let Some(id) = types.names.get(family) {
            parents.entry(Ty::Entity(*id)).or_default().push(ty);
        }
        if let Some(variants) = types.generic.variants.get(family) {
            for payload in variants.values().flatten() {
                parents.entry(*payload).or_default().push(ty);
            }
        }
    });
    let mut protected = BTreeSet::new();
    while let Some(ty) = pending.pop_front() {
        if protected.insert(ty)
            && let Some(containers) = parents.get(&ty)
        {
            pending.extend(containers);
        }
    }
    protected
}

#[derive(Clone, Copy)]
struct Use<'a> {
    owner: &'a str,
    ty: Ty,
    site: Span,
}

pub(crate) fn check(
    types: &Types,
    functions: &BTreeMap<String, Function>,
    cases: &[Case<Ty>],
) -> Result<BTreeSet<Ty>> {
    let protected = protected_types(types);
    if protected.is_empty() {
        return Ok(protected);
    }
    let mut nodes = vec![];
    for (name, f) in functions {
        expressions(f, |e| nodes.push((name.as_str(), e)));
    }
    for case in cases {
        for e in case.given.iter().map(|(_, e)| e).chain(&case.expected) {
            visit(e, &mut |e| nodes.push((case.operation.text.as_str(), e)));
        }
    }
    let mut callers = BTreeMap::<(&str, usize), Vec<Use>>::new();
    let mut pending = VecDeque::new();
    for (owner, e) in nodes {
        let at = |ty| Use {
            owner,
            ty,
            site: e.span,
        };
        match &e.node {
            Node::Binary(Op::Eq | Op::Ne, left, _) => {
                pending.push_back((at(left.ty), e.span, "equality"))
            }
            Node::Call(n, args) if n == "print" => {
                // In explicit mode the writer precedes the observed payload.
                if let Some(payload) = args.last() {
                    pending.push_back((at(payload.ty), e.span, "print"));
                }
            }
            Node::Call(n, args)
                if let Some(target) = functions.get(n)
                    && !target.sig.generics.is_empty() =>
            {
                let sig = &target.sig;
                // Reconstruct the checked substitutions, including parameters
                // inferred from a contextual result instead of an argument.
                let mut slots = vec![None; sig.generics.len()];
                types.generic.unify(sig.output, e.ty, &mut slots, e.span)?;
                for ((_, formal), actual) in sig.params.iter().zip(args) {
                    types
                        .generic
                        .unify(*formal, actual.ty, &mut slots, actual.span)?;
                }
                for (i, value) in slots.into_iter().enumerate() {
                    let ty = value
                        .ok_or_else(|| crate::generics::bad(e.span, "Missing type argument"))?;
                    callers.entry((n, i)).or_default().push(at(ty));
                }
            }
            _ => (),
        }
    }
    // Each observed slot is propagated once, even through recursive calls
    // that wrap the type argument in another list at every step.
    let mut seen = BTreeSet::new();
    while let Some((usage, origin, operation)) = pending.pop_front() {
        if protected.contains(&usage.ty) {
            let mut err = error(
                "E3101",
                "information-flow",
                usage.site,
                format!("Protected data cannot be observed by {operation}"),
            );
            err.symbol = Some(usage.owner.to_owned());
            err.related = (origin != usage.site).then_some(origin);
            err.details =
                serde_json::json!({"observation":operation,"indirect":origin!=usage.site});
            return Err(err);
        }
        let mut types_to_check = vec![usage.ty];
        while let Some(ty) = types_to_check.pop() {
            if let Ty::Param(i) = ty {
                let slot = (usage.owner, i);
                if seen.insert(slot)
                    && let Some(sites) = callers.get(&slot)
                {
                    pending.extend(sites.iter().map(|site| (*site, origin, operation)));
                }
            } else if let Some((_, args)) = types.generic.shape(ty) {
                types_to_check.extend(args);
            }
        }
    }
    Ok(protected)
}
