use crate::{
    Result, Sources, Span, error,
    ir::{Program, Ty},
    tree::{Expr, Node, Stmt},
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
type Calls<'a> = Vec<(&'a str, Span)>;
fn calls<'a>(e: &'a Expr<Ty>, out: &mut Calls<'a>) {
    match &e.node {
        Node::List(items) => {
            for e in items {
                calls(e, out)
            }
        }
        Node::Match(subject, arms) => {
            calls(subject, out);
            for arm in arms {
                calls(&arm.value, out)
            }
        }
        Node::Transition(e, _) | Node::Tag(_, Some(e)) | Node::Ascribe(_, e) => calls(e, out),
        Node::Call(n, args) => {
            out.push((n, e.span));
            for a in args {
                calls(a, out)
            }
        }
        Node::Binary(_, a, b) => {
            calls(a, out);
            calls(b, out)
        }
        Node::Wrap(a) | Node::Unary(_, a) | Node::Field(a, _) => calls(a, out),
        _ => (),
    }
}
fn block<'a>(body: &'a [Stmt<Ty>], out: &mut Calls<'a>) {
    for s in body {
        match s {
            Stmt::Let(_, e) | Stmt::Eval(e) | Stmt::Return(_, Some(e)) => calls(e, out),
            Stmt::Return(_, None) => (),
            Stmt::For(_, e, b) => {
                calls(e, out);
                block(b, out)
            }
            Stmt::If(c, a, b) => {
                calls(c, out);
                block(a, out);
                block(b, out)
            }
        }
    }
}
/// Parse, bind, type check and enforce transitive permissions before execution.
pub fn check(files: &Sources) -> Result<Program> {
    let module = crate::binding::bind(files)?;
    let functions = &module.functions;
    let mut reverse: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut work = VecDeque::from(["print"]);
    let mut edges = BTreeMap::new();
    for (name, f) in functions {
        let mut direct = vec![];
        block(&f.body, &mut direct);
        if f.sig.console {
            work.push_back(name)
        }
        for (target, _) in &direct {
            reverse.entry(target).or_default().push(name)
        }
        edges.insert(name, direct);
    }
    // A concept is a definition, so any recursive dependency is invalid,
    // including an unused one. Topologically remove leaves without recursion.
    let mut dependencies: BTreeMap<&str, usize> = edges
        .iter()
        .filter(|(name, _)| name.starts_with('@'))
        .map(|(name, calls)| {
            (
                name.as_str(),
                calls
                    .iter()
                    .filter(|(target, _)| target.starts_with('@'))
                    .count(),
            )
        })
        .collect();
    let mut leaves: Vec<_> = dependencies
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(name, _)| *name)
        .collect();
    while let Some(done) = leaves.pop() {
        if let Some(parents) = reverse.get(done) {
            for parent in parents {
                if let Some(count) = dependencies.get_mut(parent) {
                    *count -= 1;
                    if *count == 0 {
                        leaves.push(*parent)
                    }
                }
            }
        }
    }
    for (name, count) in dependencies {
        if count > 0
            && let Some(f) = functions.get(name)
        {
            return Err(error(
                "E2011",
                "resolution",
                f.sig.span,
                format!(
                    "Concept {} depends on a cycle",
                    name.trim_start_matches('@')
                ),
            ));
        }
    }
    // Visit each reachable caller once, even inside recursive components.
    let mut writes = BTreeSet::new();
    while let Some(n) = work.pop_front() {
        if writes.insert(n)
            && let Some(parents) = reverse.get(n)
        {
            work.extend(parents)
        }
    }
    for (name, f) in functions {
        let mut forbidden = vec![];
        for (_, e) in &f.contracts {
            calls(e, &mut forbidden)
        }
        for (_, e) in &f.branches.rejects {
            calls(e, &mut forbidden)
        }
        for e in &f.branches.failure {
            calls(e, &mut forbidden)
        }
        let predicates = forbidden.len();
        if !f.sig.console
            && let Some(body) = edges.get(name)
        {
            forbidden.extend(body)
        }
        for (i, (target, span)) in forbidden.into_iter().enumerate() {
            if writes.contains(target) {
                let contract = i < predicates;
                let mut e = error(
                    "E3001",
                    "effect-analysis",
                    span,
                    if contract {
                        "Contract must be pure"
                    } else {
                        "Undeclared effect Console.Write"
                    },
                );
                e.symbol = Some(name.clone());
                e.related = functions.get(target).map(|g| g.sig.span).or(f.spec);
                e.details = serde_json::json!({
                    "requiredEffect": "Console.Write", "declaredEffects": [],
                    "origin": target, "contract": contract
                });
                let help = if contract {
                    "Use a pure predicate"
                } else {
                    "Remove the effect or request a permission change from the specification owner"
                };
                e.help = Some(help.into());
                return Err(e);
            }
        }
    }
    Ok(Program(module))
}
#[test]
fn effects() {
    use crate::binding::pair;
    check(&pair("", "fn f()->Unit effects [Console.Write]{print(1);}")).unwrap();
    check(&pair(
        "spec fn f()->Unit{effects [Console.Write];}",
        "implement f()->Unit{print(1);}",
    ))
    .unwrap();
    let e = check(&pair(
        "",
        "fn a()->Unit{b();}fn b()->Unit{c();}fn c()->Unit{b();print(1);}",
    ))
    .unwrap_err();
    assert_eq!(e.symbol.as_deref(), Some("a"));
    assert_eq!(e.code, "E3001");
    assert!(
        check(&pair(
            "spec fn f()->Unit{requires g(); effects [Console.Write];}",
            "implement f()->Unit{} fn g()->Bool effects [Console.Write]{return true;}"
        ))
        .is_err()
    );
    for s in [
        "fn f()->Unit{print(1);}",
        "fn f()->Unit effects [Foo.Bar]{}",
        "fn f()->Unit effects [Console.Write,Console.Write]{}",
    ] {
        assert!(check(&pair("", s)).is_err())
    }
}
