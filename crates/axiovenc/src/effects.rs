use crate::{
    Result, Sources, error,
    ir::{Program, Ty},
    tree::{Expr, Iteration, Node, Stmt},
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
type Calls<'a> = Vec<(&'a str, &'a Expr<Ty>)>;
pub(crate) fn visit<'a>(e: &'a Expr<Ty>, out: &mut impl FnMut(&'a Expr<Ty>)) {
    out(e);
    match &e.node {
        Node::List(items) => {
            for e in items {
                visit(e, out)
            }
        }
        Node::Match(subject, arms) => {
            visit(subject, out);
            for arm in arms {
                visit(&arm.value, out)
            }
        }
        Node::InState(e, _)
        | Node::Transition(e, _)
        | Node::Tag(_, Some(e))
        | Node::Ascribe(_, e) => visit(e, out),
        Node::Call(_, args) => {
            for a in args {
                visit(a, out)
            }
        }
        Node::Binary(_, a, b) | Node::PrefixCount(a, b) => {
            visit(a, out);
            visit(b, out)
        }
        Node::Wrap(a) | Node::Unary(_, a) | Node::Field(a, _) => visit(a, out),
        _ => (),
    }
}
fn visit_block<'a>(body: &'a [Stmt<Ty>], out: &mut impl FnMut(&'a Expr<Ty>)) {
    for s in body {
        match s {
            Stmt::Let(_, e) | Stmt::Eval(e) | Stmt::Return(_, Some(e)) => visit(e, out),
            Stmt::Return(_, None) => (),
            Stmt::For(loop_) => {
                visit(&loop_.list, out);
                for pred in &loop_.invariants {
                    visit(pred, out);
                }
                visit_block(&loop_.body, out)
            }
            Stmt::If(c, a, b) => {
                visit(c, out);
                visit_block(a, out);
                visit_block(b, out)
            }
        }
    }
}
pub(crate) fn loops<'a>(body: &'a [Stmt<Ty>], out: &mut impl FnMut(&'a Iteration<Ty>)) {
    for stmt in body {
        match stmt {
            Stmt::For(loop_) => {
                out(loop_);
                loops(&loop_.body, out);
            }
            Stmt::If(_, yes, no) => {
                loops(yes, out);
                loops(no, out);
            }
            _ => (),
        }
    }
}
fn record_call<'a>(e: &'a Expr<Ty>, out: &mut Calls<'a>) {
    if let Node::Call(n, _) = &e.node {
        out.push((n, e))
    }
}
fn calls<'a>(e: &'a Expr<Ty>, out: &mut Calls<'a>) {
    visit(e, &mut |e| record_call(e, out))
}
fn block<'a>(b: &'a [Stmt<Ty>], out: &mut Calls<'a>) {
    visit_block(b, &mut |e| record_call(e, out))
}

pub(crate) fn contains(root: &Expr<Ty>, target: &Expr<Ty>) -> bool {
    let mut found = false;
    visit(root, &mut |e| found |= std::ptr::eq(e, target));
    found
}

/// Independent coverage inventory. A partial symbolic walk cannot silently skip a site.
pub(crate) fn expressions<'a>(f: &'a crate::ir::Function, mut emit: impl FnMut(&'a Expr<Ty>)) {
    visit_block(&f.body, &mut emit);
    for (_, e) in &f.contracts {
        visit(e, &mut emit)
    }
    for (_, e) in &f.branches.rejects {
        visit(e, &mut emit)
    }
    for e in &f.branches.failure {
        visit(e, &mut emit)
    }
}
/// Parse, bind, type check and enforce transitive permissions before execution.
pub fn check(files: &Sources) -> Result<Program> {
    let module = crate::binding::bind(files)?;
    check_effects(&module)?;
    Ok(Program(module))
}

/// Check a proposed contract without constructing an executable program.
/// Missing root implementations are reported by resolved name.
pub fn check_draft(files: &Sources, target: &str) -> Result<Vec<String>> {
    let (module, missing) = crate::binding::bind_for_review(files, target)?;
    check_effects(&module)?;
    Ok(missing)
}

fn check_effects(module: &crate::ir::TypedModule) -> Result<()> {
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
        loops(&f.body, &mut |loop_| {
            for pred in &loop_.invariants {
                calls(pred, &mut forbidden);
            }
        });
        let predicates = forbidden.len();
        if !f.sig.console
            && let Some(body) = edges.get(name)
        {
            forbidden.extend(body)
        }
        for (i, (target, call)) in forbidden.into_iter().enumerate() {
            if writes.contains(target) {
                let contract = i < predicates;
                let mut e = error(
                    "E3001",
                    "effect-analysis",
                    call.span,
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
    Ok(())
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
