//! Public signatures and clause locations, without implementation bodies.
use crate::{
    Program, Sources, Span,
    domain::Kind,
    lexer::Token,
    tree::{Decl, Role, Stmt},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Debug)]
pub(crate) struct Entry {
    pub name: String,
    pub category: &'static str,
    pub site: Span,
    pub signature: String,
    pub meanings: Vec<Span>,
    pub effects: Vec<String>,
    pub public: bool,
    pub types: Vec<String>,
}

impl Entry {
    pub fn domain(t: &Token, kind: &Kind, public: bool) -> Self {
        let join = |labels: &std::collections::BTreeSet<String>| {
            labels.iter().cloned().collect::<Vec<_>>().join(", ")
        };
        let name = t.text.clone();
        let (category, signature) = match kind {
            Kind::Refined { base, .. } => ("value", format!("{name} based on {base:?}")),
            Kind::Enumeration(labels) => ("enum", format!("{name} {{ {} }}", join(labels))),
            Kind::Lifecycle(g) => (
                "lifecycle",
                format!(
                    "{name} starts at {} · states {} · terminal {}",
                    g.initial,
                    join(&g.states),
                    join(&g.terminal)
                ),
            ),
            Kind::Outcome { .. } => ("outcome", name.clone()),
        };
        Self {
            name,
            category,
            site: t.span,
            public,
            types: vec![],
            signature,
            meanings: vec![],
            effects: vec![],
        }
    }

    pub fn declaration(d: &Decl, alias: Option<&String>, public: bool) -> Self {
        let name = d.name.text.trim_start_matches('@').to_owned();
        let mut signature = name.clone();
        if !d.params.is_empty() {
            signature.push_str(&format!(
                "<{}>",
                d.params
                    .iter()
                    .map(|t| t.text.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let args = d
            .args
            .iter()
            .map(|(n, t)| format!("{}: {}", n.text, t.text))
            .collect::<Vec<_>>()
            .join(", ");
        let category = match d.role {
            Role::Entity | Role::Struct => "entity",
            Role::Sum => "enum",
            Role::Spec => "spec",
            Role::Concept => "concept",
            _ => "fn",
        };
        let mut meanings = vec![];
        if matches!(d.role, Role::Entity | Role::Struct | Role::Sum) {
            signature.push_str(&format!(" {{ {args} }}"));
        } else {
            let output = alias.map_or_else(
                || d.output.text.clone(),
                |a| format!("{a}: {}", d.output.text),
            );
            signature.push_str(&format!("({args}) -> {output}"));
            if d.role == Role::Concept {
                for stmt in &d.body {
                    if let Stmt::If(test, ..) = stmt {
                        meanings.push(test.span);
                    }
                }
            }
        }
        Self {
            name,
            signature,
            category,
            site: d.name.span,
            public,
            types: d
                .args
                .iter()
                .map(|(_, t)| t)
                .chain(std::iter::once(&d.output))
                .flat_map(|t| t.text.split(['<', '>', ',']))
                .filter(|n| !n.is_empty() && !d.params.iter().any(|p| p.text == *n))
                .map(str::to_owned)
                .collect(),
            meanings,
            effects: d.effects.iter().map(|t| t.text.clone()).collect(),
        }
    }
}
impl Program {
    /// Public API only. No solver, case evaluation or application invocation.
    pub fn documentation(&self, sources: &Sources) -> Value {
        let mut clauses: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
        let offline = self.verification(sources);
        for row in offline["requirements"].as_array().into_iter().flatten() {
            if matches!(
                row["kind"].as_str(),
                Some("loopInvariant" | "loopProgress" | "transitionSite")
            ) {
                continue;
            }
            if let Some(symbol) = row["symbol"].as_str() {
                clauses.entry(symbol).or_default().push(json!({
                    "id":row["requirementId"],"kind":row["kind"],
                    "text":row["condition"],"location":row["specification"]
                }));
            }
        }
        let mut entries = self
            .0
            .reference
            .iter()
            .filter(|e| e.public)
            .collect::<Vec<_>>();
        entries.sort_by_key(|e| (&e.name, e.category));
        let mut items = Vec::new();
        for entry in entries {
            let package = sources.owner(entry.site.file).map(|p| &p.name);
            let mut rules = if entry.category == "concept" {
                vec![]
            } else {
                clauses.remove(entry.name.as_str()).unwrap_or_default()
            };
            if entry.category == "spec"
                && let Some(f) = self.0.functions.get(&entry.name)
            {
                for (rule, (reason, _)) in rules
                    .iter_mut()
                    .filter(|r| r["kind"] == "reject")
                    .zip(&f.branches.rejects)
                {
                    rule["reason"] = json!(reason.text);
                }
            }
            for &site in &entry.meanings {
                rules.push(json!({"kind":"means","text":sources.snippet(site),"location":sources.location(site)}));
            }
            let examples=self.0.cases.iter().filter(|case|case.operation.text==entry.name && entry.category=="spec")
                .map(|case|json!({"name":case.name.text,"location":sources.location(case.name.span)})).collect::<Vec<_>>();
            items.push(
                json!({"name":entry.name,"kind":entry.category,"package":package,
                "signature":entry.signature,"location":sources.location(entry.site),
                "effects":entry.effects,"clauses":rules,"examples":examples}),
            );
        }
        json!({"schemaVersion":1,"status":"StaticChecked","declarations":items})
    }
}
