use crate::domain::{Branches, Extras, Kind};
use crate::ir::TypedModule;
use crate::{
    Result, Sources, error,
    ir::Function,
    sema::{Checker, Symbols, Types},
    tree::{Decl, Role},
};
use std::collections::BTreeMap;
type Table = BTreeMap<String, Decl>;
pub fn bind(files: &Sources) -> Result<TypedModule> {
    bind_inner(files, None).map(|(module, _)| module)
}

pub(crate) fn bind_for_review(files: &Sources, target: &str) -> Result<(TypedModule, Vec<String>)> {
    bind_inner(files, Some(target))
}

fn bind_inner(files: &Sources, review: Option<&str>) -> Result<(TypedModule, Vec<String>)> {
    let mut extra = Extras::default();
    let mut specs = Table::new();
    let mut bodies = Table::new();
    let mut sums = crate::parser::parse(crate::lexer::lex(
        crate::Span::NONE.file,
        include_str!("prelude.axv"),
    )?)?;
    let (decls, architecture) = crate::modules::collect(files, &mut extra)?;
    for d in decls {
        if d.role == Role::Sum {
            sums.push(d);
            continue;
        }
        let table = if d.role == Role::Spec {
            &mut specs
        } else {
            &mut bodies
        };
        if let Some(old) = table.get(&d.name.text) {
            let mut e = error(
                "E2102",
                "binding",
                d.name.span,
                format!("Duplicate declaration of {}", d.name.text),
            );
            e.related = Some(old.name.span);
            return Err(e);
        }
        table.insert(d.name.text.clone(), d);
    }
    if let Some(target) = review
        && !specs.values().any(|d| {
            files
                .coordinates(d.name.span)
                .is_some_and(|(path, _, _)| path == target)
        })
    {
        return Err(error(
            "E6502",
            "translation",
            crate::Span::NONE,
            "The proposed contract must declare an operation in the target file",
        ));
    }
    let mut missing = vec![];
    for (n, s) in &specs {
        if !bodies.contains_key(n) {
            if review.is_some() && files.owner(s.name.span.file).is_none_or(|owner| owner.root) {
                missing.push(n.clone());
                continue;
            }
            return Err(error(
                "E2103",
                "binding",
                s.name.span,
                format!("Missing implementation of {n}"),
            ));
        }
    }
    // Keep Role::Spec on declarations without bodies. They contribute signatures
    // to resolution and fixtures, but can never enter the executable checker.
    for n in &missing {
        bodies.insert(n.clone(), specs.remove(n).expect("collected specification"));
    }
    let grant = architecture.as_ref().and_then(|a| a.console_grant());
    let mut types = Types::collect(&bodies, std::mem::take(&mut extra.domain), &sums, grant)?;
    let mut symbols = Symbols::new();
    for (n, d) in &bodies {
        let mut sig = types.signature(d)?;
        if let Some(s) = specs.get(n) {
            let required = types.signature(s)?;
            if d.role != Role::Impl
                || required.generics.len() != sig.generics.len()
                || required.params != sig.params
                || required.output != sig.output
            {
                let mut e = error(
                    "E2104",
                    "binding",
                    d.name.span,
                    format!("Implementation of {n} must match its specification"),
                );
                e.related = Some(s.name.span);
                e.help = Some(
                    "Match parameter names, order, types and return type using implement".into(),
                );
                return Err(e);
            }
        } else if d.role == Role::Impl {
            return Err(error(
                "E2105",
                "binding",
                d.name.span,
                format!("Missing specification for {n}"),
            ));
        }
        let decl = specs.get(n).unwrap_or(d);
        for effect in &decl.effects {
            if effect.text != "Console.Write" || sig.console {
                return Err(error(
                    "E3002",
                    "effect-analysis",
                    effect.span,
                    format!("Unknown or duplicate effect {}", effect.text),
                ));
            }
            sig.console = true;
        }
        symbols.insert(n.clone(), sig);
    }
    if let Some(site) = grant {
        let Some((name, entry)) = symbols
            .iter()
            .find(|(name, _)| !name.starts_with('@') && name.rsplit('.').next() == Some("main"))
        else {
            return Err(error(
                "E3201",
                "capabilities",
                site,
                "Console.Write grant requires a main entry point",
            ));
        };
        if !matches!(entry.params.as_slice(), [(_, crate::ir::Ty::ConsoleWriter)])
            || entry.output != crate::ir::Ty::Unit
            || !entry.console
            || extra.branches.contains_key(name)
        {
            let mut e = error(
                "E3201",
                "capabilities",
                entry.span,
                "Expected non-rejecting main(writer: ConsoleWriter) -> Unit effects [Console.Write]",
            );
            e.related = Some(site);
            return Err(e);
        }
    }
    for (name, branch) in &extra.branches {
        let Some(sig) = symbols.get(name) else {
            continue;
        };
        let err_name = format!("{name}Error");
        let err = *types
            .domain
            .names
            .get(&err_name)
            .ok_or_else(|| error("E2012", "types", sig.span, "Missing error type"))?;
        let mut outcome = crate::lexer::Token {
            kind: crate::lexer::TokenKind::Id,
            text: format!("{name}Outcome"),
            span: sig.span,
        };
        if let Some((reason, _)) = branch.rejects.first() {
            outcome.span = reason.span;
        }
        if symbols.contains_key(&outcome.text) {
            return Err(error(
                "E2002",
                "types",
                outcome.span,
                "Outcome name already used",
            ));
        }
        let ty = types.domain.register(
            &outcome,
            Kind::Outcome {
                value: sig.output,
                error: err,
            },
        )?;
        types.outcomes.insert(name.clone(), ty);
    }
    let cases = crate::cases::check_cases(&mut extra, &symbols, &types, &bodies)?;
    let mut out = BTreeMap::new();
    for (n, d) in bodies {
        let Some(sig) = symbols.get(&n) else {
            return Err(error("E2105", "binding", d.name.span, "Missing signature"));
        };
        let mut checker = Checker::new(&symbols, sig, &types);
        checker.implicit_receiver = d.role == Role::Concept;
        let mut contracts = vec![];
        let mut spec = None;
        if let Some(s) = specs.remove(&n) {
            spec = Some(s.name.span);
            for (post, e) in s.contracts {
                contracts.push((post, checker.predicate(post, e)?))
            }
        }
        let mut branches = Branches::default();
        if let Some(raw) = extra.branches.remove(&n) {
            for (reason, pred) in raw.rejects {
                branches
                    .rejects
                    .push((reason, checker.predicate(false, pred)?))
            }
            for pred in raw.failure {
                branches.failure.push(checker.predicate(false, pred)?)
            }
            branches.unchanged = raw.unchanged;
        }
        let constructor = d.role == Role::Entity;
        let body = if constructor || d.role == Role::Spec {
            spec = Some(d.name.span);
            for (post, pred) in d.contracts {
                let post = !constructor && post;
                contracts.push((post, checker.predicate(post, pred)?))
            }
            vec![]
        } else {
            checker.body(d.body, d.name.span)?
        };
        out.insert(
            n,
            Function {
                constructor,
                branches,
                sig: sig.clone(),
                spec,
                contracts,
                body,
            },
        );
    }
    let protected = crate::secrets::check(&types, &out, &cases)?;
    let mut applications = BTreeMap::new();
    types.generic.applications(|ty, name, args| {
        applications.insert(ty, (name.to_owned(), args.to_vec()));
    });
    Ok((
        TypedModule {
            units: extra.units,
            applications,
            reference: extra.reference,
            public_specs: extra.public_specs,
            protected,
            architecture,
            lists: types.generic.list_elements(),
            functions: out,
            domain: types.domain,
            cases,
        },
        missing,
    ))
}
#[cfg(test)]
pub fn pair(spec: &str, body: &str) -> Sources {
    let mut f = Sources::default();
    f.add("t.spec.axv".into(), spec.into());
    f.add("t.axv".into(), body.into());
    f
}
#[test]
fn binding() {
    let s = "spec fn f()->Int{ensures result>0;}";
    let b = "implement f()->Int{return 1;}";
    bind(&pair(s, b)).unwrap();
    for (spec, body, code) in [
        (s, "", "E2103"),
        ("", b, "E2105"),
        (s, "implement f()->Bool{return true;}", "E2104"),
        ("spec fn f()->Int{requires result>0;}", b, "E2004"),
        ("spec fn f()->Int{ensures 1;}", b, "E2003"),
        (s, "fn f()->Int{return 1;}", "E2104"),
    ] {
        assert_eq!(bind(&pair(spec, body)).unwrap_err().code, code)
    }
    assert_eq!(bind(&pair(s, &b.repeat(2))).unwrap_err().code, "E2102");
}
