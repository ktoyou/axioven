use crate::{
    Result, Sources, error,
    ir::Function,
    sema::{Checker, Symbols, Types},
    tree::{Decl, Role},
};
use std::collections::BTreeMap;
type Table = BTreeMap<String, Decl>;
pub fn bind(files: &Sources) -> Result<BTreeMap<String, Function>> {
    let mut specs = Table::new();
    let mut bodies = Table::new();
    for (id, path, text) in files.files() {
        let tokens = crate::lexer::lex(id, text)?;
        let decls = if path.ends_with(".spec.axv") && crate::declarative::recognizes(&tokens) {
            crate::declarative::parse(text, tokens)?
        } else {
            crate::parser::parse(tokens)?
        };
        for d in decls {
            if path.ends_with(".spec.axv")
                != matches!(d.role, Role::Spec | Role::Concept | Role::Entity)
            {
                return Err(error(
                    "E2101",
                    "binding",
                    d.name.span,
                    "Only spec declarations belong in .spec.axv files",
                ));
            }
            if d.name.text == "print" {
                return Err(error("E2102", "binding", d.name.span, "print is reserved"));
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
    }
    for (n, s) in &specs {
        if !bodies.contains_key(n) {
            return Err(error(
                "E2103",
                "binding",
                s.name.span,
                format!("Missing implementation of {n}"),
            ));
        }
    }
    let types = Types::collect(&bodies)?;
    let mut symbols = Symbols::new();
    for (n, d) in &bodies {
        let mut sig = types.signature(d)?;
        if let Some(s) = specs.get(n) {
            let required = types.signature(s)?;
            if d.role != Role::Impl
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
    let mut out = BTreeMap::new();
    for (n, d) in bodies {
        let Some(sig) = symbols.get(&n) else {
            return Err(error("E2105", "binding", d.name.span, "Missing signature"));
        };
        let mut checker = Checker::new(&symbols, sig, &types);
        let mut contracts = vec![];
        let mut spec = None;
        if let Some(s) = specs.remove(&n) {
            spec = Some(s.name.span);
            for (post, e) in s.contracts {
                contracts.push((post, checker.predicate(post, e)?))
            }
        }
        let constructor = d.role == Role::Entity;
        let body = if constructor {
            spec = Some(d.name.span);
            for (_, pred) in d.contracts {
                contracts.push((false, checker.predicate(false, pred)?))
            }
            vec![]
        } else {
            checker.body(d.body, d.name.span)?
        };
        out.insert(
            n,
            Function {
                constructor,
                sig: sig.clone(),
                spec,
                contracts,
                body,
            },
        );
    }
    Ok(out)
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
