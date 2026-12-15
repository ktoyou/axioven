//! Project declarations share layout and token rules with operation specs.
use super::{K, Line, Result, Span, Token, lines, word};
use std::collections::BTreeMap;

type Names = BTreeMap<String, Span>;

#[derive(Debug)]
pub(crate) struct Layer {
    pub modules: Names,
    pub dependencies: Names,
    pub dependency_site: Span,
    pub console: bool,
    pub effect_site: Span,
}

#[derive(Debug)]
pub(crate) struct Policy {
    pub name: Token,
    pub layers: BTreeMap<String, Layer>,
    pub root: Option<Token>,
    pub console_grant: Option<Span>,
    pub bindings: BTreeMap<String, Token>,
}

pub(crate) fn invalid(span: Span, message: impl Into<String>) -> Box<crate::Diagnostic> {
    crate::error("E2601", "architecture", span, message)
}

fn path(tokens: &[Token], span: Span) -> Result<String> {
    crate::modules::path(tokens, span).map_err(|_| invalid(span, "Expected a dotted name"))
}

fn names(items: &[Token], span: Span) -> Result<Names> {
    let mut result = Names::new();
    for parts in items.split(|t| word(t) == ",") {
        let name = path(parts, span)?;
        if result.insert(name.clone(), span).is_some() {
            return Err(invalid(span, format!("Duplicate name {name}")));
        }
    }
    Ok(result)
}

fn layer(lines: &[Line], site: Span) -> Result<Layer> {
    let mut fields = BTreeMap::new();
    for line in lines {
        let [key, values @ ..] = line.items else {
            return Err(invalid(line.span, "Expected a layer field"));
        };
        let field = word(key);
        if !matches!(field, "modules" | "dependencies" | "effects") {
            return Err(invalid(line.span, "Unknown layer field"));
        }
        let entries = if field != "modules" && matches!(values,[v] if word(v)=="none") {
            Names::new()
        } else {
            names(values, line.span)?
        };
        if fields.insert(field, (entries, line.span)).is_some() {
            return Err(invalid(line.span, format!("Duplicate {field}")));
        }
    }
    let mut required = |key: &str| {
        fields
            .remove(key)
            .ok_or_else(|| invalid(site, format!("Missing {key}")))
    };
    let (modules, _) = required("modules")?;
    let (dependencies, dependency_site) = required("dependencies")?;
    let (effects, effect_site) = required("effects")?;
    if effects.keys().any(|e| e != "Console.Write") {
        return Err(invalid(effect_site, "Expected none or Console.Write"));
    }
    Ok(Layer {
        modules,
        dependencies,
        dependency_site,
        console: !effects.is_empty(),
        effect_site,
    })
}

fn binding(line: &Line) -> Result<(String, Token)> {
    let bad = || invalid(line.span, "Expected bind module.operation to provider");
    let [bind, rest @ ..] = line.items else {
        return Err(bad());
    };
    let split = rest
        .iter()
        .enumerate()
        .find(|(i, t)| i % 2 == 1 && word(t) == "to")
        .map(|(i, _)| i)
        .ok_or_else(bad)?;
    if word(bind) != "bind" || split < 3 {
        return Err(bad());
    }
    let operation = path(&rest[..split], line.span)?;
    let provider = path(&rest[split + 1..], line.span)?;
    Ok((operation, super::token(&provider, line.span)))
}

pub(crate) fn parse(text: &str, tokens: &[Token]) -> Result<Policy> {
    let layout = lines(text, tokens)?;
    let Some((head, mut rest)) = layout.split_first() else {
        return Err(invalid(Span::NONE, "Expected an architecture declaration"));
    };
    let [kind, name] = head.items else {
        return Err(invalid(head.span, "Expected architecture Name"));
    };
    if head.level != 0 || word(kind) != "architecture" || name.kind != K::Id {
        return Err(invalid(
            head.span,
            "Expected an unindented architecture declaration",
        ));
    }
    let mut policy = Policy {
        name: name.clone(),
        layers: BTreeMap::new(),
        root: None,
        console_grant: None,
        bindings: BTreeMap::new(),
    };
    while let Some((section, tail)) = rest.split_first() {
        if section.level != 1 {
            return Err(invalid(section.span, "Expected layer or composition root"));
        }
        let (body, next) = tail.split_at(tail.iter().take_while(|line| line.level == 2).count());
        rest = next;
        match section.items {
            [key, id] if word(key) == "layer" && id.kind == K::Id && word(id) != "none" => {
                let rule = layer(body, section.span)?;
                if policy.layers.insert(id.text.clone(), rule).is_some() {
                    return Err(invalid(id.span, "Duplicate layer"));
                }
            }
            [first, second, parts @ ..]
                if word(first) == "composition" && word(second) == "root" =>
            {
                let root = super::token(&path(parts, section.span)?, section.span);
                if policy.root.replace(root).is_some() {
                    return Err(invalid(section.span, "Duplicate composition root"));
                }
                for line in body {
                    if matches!(line.items.first(),Some(t) if word(t)=="grant") {
                        if !line
                            .items
                            .iter()
                            .map(word)
                            .eq(["grant", "Console", ".", "Write", "to", "main"])
                        {
                            return Err(invalid(line.span, "Expected grant Console.Write to main"));
                        }
                        if policy.console_grant.replace(line.span).is_some() {
                            return Err(invalid(line.span, "Duplicate Console.Write grant"));
                        }
                        continue;
                    }
                    let (operation, provider) = binding(line)?;
                    if policy.bindings.insert(operation, provider).is_some() {
                        return Err(invalid(line.span, "Duplicate provider binding"));
                    }
                }
            }
            _ => {
                return Err(invalid(
                    section.span,
                    "Expected layer Name or composition root module",
                ));
            }
        }
    }
    if policy.layers.is_empty() {
        return Err(invalid(name.span, "Expected at least one layer"));
    }
    Ok(policy)
}
