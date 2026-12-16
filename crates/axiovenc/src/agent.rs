//! Project evidence derived from the same qualification and type check as execution.
mod compare;
use crate::{
    Program, Sources, Span,
    documentation::Entry,
    effects,
    ir::Ty,
    lexer::Token,
    tree::{Expr, Node},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub(crate) struct Unit {
    pub origin: Span,
    pub module: String,
    pub imports: Vec<Token>,
}

impl Entry {
    pub(crate) fn id(&self) -> String {
        if self.category == "concept" {
            format!("@{}", self.name)
        } else {
            self.name.clone()
        }
    }
}

struct Index<'a> {
    program: &'a Program,
    owners: BTreeMap<Ty, &'a str>,
    entries: BTreeMap<String, &'a Entry>,
    modules: BTreeMap<usize, &'a str>,
}
impl<'a> Index<'a> {
    fn new(program: &'a Program) -> Self {
        let typed = &program.0;
        let mut owners: BTreeMap<_, _> = typed
            .domain
            .names
            .iter()
            .map(|(name, ty)| (*ty, name.as_str()))
            .collect();
        for (name, f) in &typed.functions {
            if f.constructor {
                owners.insert(f.sig.output, name);
            }
        }
        Self {
            program,
            owners,
            entries: typed.reference.iter().map(|e| (e.id(), e)).collect(),
            modules: typed
                .units
                .iter()
                .map(|u| (u.origin.file.number(), u.module.as_str()))
                .collect(),
        }
    }

    fn types(&self, ty: Ty, emit: &mut impl FnMut(&str)) {
        if let Some((family, args)) = self.program.0.applications.get(&ty) {
            emit(family);
            for &arg in args {
                self.types(arg, emit);
            }
        } else if let Some(name) = self.owners.get(&ty) {
            emit(name);
        }
    }

    fn references(&self, expr: &Expr<Ty>, emit: &mut impl FnMut(&str, &'static str)) {
        if let Node::Call(name, _) = &expr.node {
            emit(
                name,
                if name.starts_with('@') {
                    "concept"
                } else {
                    "call"
                },
            );
        }
        self.types(expr.ty, &mut |name| emit(name, "type"));
    }

    fn module(&self, span: Span) -> Option<&str> {
        self.modules.get(&span.file.number()).copied()
    }
}

impl Program {
    /// Build a deterministic graph for the supplied checked sources, including private helpers.
    /// No implementation text, fixture inputs, application results or solver calls are included.
    pub fn project_graph(&self, sources: &Sources) -> Value {
        let index = Index::new(self);
        let mut report = self.verification(sources);
        let mut requirements = BTreeMap::<String, Vec<String>>::new();
        for row in report["requirements"].as_array_mut().into_iter().flatten() {
            if let (Some(name), Some(id)) = (row["symbol"].as_str(), row["requirementId"].as_str())
            {
                requirements
                    .entry(name.to_owned())
                    .or_default()
                    .push(id.to_owned());
            }
        }
        let mut symbols = Vec::new();
        let mut edges = Vec::new();
        for (id, entry) in &index.entries {
            let f = self.0.functions.get(id);
            let implementation = f
                .filter(|f| !f.constructor && entry.category != "concept")
                .map(|f| f.sig.span);
            let meanings = entry
                .meanings
                .iter()
                .map(|&s| {
                    json!({
                        "condition":sources.snippet(s),"location":sources.location(s)
                    })
                })
                .collect::<Vec<_>>();
            let reasons = f.into_iter().flat_map(|f| &f.branches.rejects).enumerate()
                .map(|(i,(reason,_))|json!({"requirementId":format!("{id}.reject.{}",i+1),"reason":reason.text}))
                .collect::<Vec<_>>();
            let mut refs = BTreeMap::new();
            let mut link = |target: &str, kind: &'static str, span: Span| {
                if index.entries.contains_key(target) && (target != id || kind == "call") {
                    refs.entry((target.to_owned(), kind)).or_insert(span);
                }
            };
            for ty in &entry.types {
                link(ty, "signature", entry.site);
            }
            if let Some(f) = f {
                if !f.branches.rejects.is_empty() {
                    link(&format!("{id}Error"), "rejection", entry.site);
                }
                effects::expressions(f, |e| {
                    index.references(e, &mut |name, kind| link(name, kind, e.span))
                });
            }
            for ((target, kind), site) in refs {
                edges.push(
                    json!({"from":id,"to":target,"kind":kind,"location":sources.location(site)}),
                );
            }
            symbols.push(json!({
                "id":id, "name":entry.name, "kind":entry.category, "public":entry.public,
                "signature":entry.signature, "effects":entry.effects, "meanings":meanings,
                "rejections":reasons, "package":sources.owner(entry.site.file).map(|p|&p.name),
                "module":index.module(entry.site), "implementationModule":implementation.and_then(|s|index.module(s)),
                "declaration":sources.location(entry.site), "implementation":implementation.map(|s|sources.location(s)),
                "requirements":requirements.remove(id).unwrap_or_default()
            }));
        }
        let mut tests = vec![];
        for case in &self.0.cases {
            let operation = &case.operation.text;
            let mut uses = BTreeSet::from([operation.clone()]);
            for root in case.given.iter().map(|(_, e)| e).chain(&case.expected) {
                effects::visit(root, &mut |e| {
                    index.references(e, &mut |name, _| {
                        if index.entries.contains_key(name) {
                            uses.insert(name.to_owned());
                        }
                    })
                });
            }
            tests.push(json!({
                "id":format!("{operation}::{}",case.name.text),
                "operation":operation,"name":case.name.text,"uses":uses,"status":"Declared",
                "module":index.module(case.name.span),"location":sources.location(case.name.span)
            }));
        }
        let units: BTreeMap<_, _> = self
            .0
            .units
            .iter()
            .map(|u| (u.origin.file.number(), u))
            .collect();
        let files = sources.files().map(|(id,path,_)| {
            let unit = units.get(&id.number());
            let imports = unit.into_iter().flat_map(|u| &u.imports)
                .map(|t|json!({"symbol":t.text,"location":sources.location(t.span)})).collect::<Vec<_>>();
            json!({"file":path,"module":unit.map(|u|&u.module),"package":sources.owner(id).map(|p|&p.name),"imports":imports})
        }).collect::<Vec<_>>();
        json!({"schemaVersion":1,"status":"StaticChecked","files":files,"symbols":symbols,
            "edges":edges,"requirements":report["requirements"].take(),"tests":tests,
            "architecture":self.architecture(sources),"protectedValues":self.protected_values(),
            "checks":report["checks"].take(),"formalVerification":"Unknown"})
    }
}
