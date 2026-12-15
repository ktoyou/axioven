//! Validate the physical modules before qualification merges providers with contracts.
use super::{File, Role};
use crate::{
    Program, Result, Sources, Span,
    declarative::architecture::{Policy, invalid},
    error,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug)]
struct Edge {
    site: Span,
    kind: &'static str,
}

type Graph = BTreeMap<String, BTreeMap<String, Edge>>;

#[derive(Debug)]
pub(crate) struct Evidence {
    policy: Policy,
    membership: BTreeMap<String, String>,
    graph: Graph,
    providers: BTreeMap<String, Span>,
}

fn composition(site: Span, rule: Span, message: impl Into<String>) -> Box<crate::Diagnostic> {
    let mut e = error("E2604", "architecture", site, message);
    e.related = Some(rule);
    e
}

fn membership(policy: &Policy, files: &[File]) -> Result<BTreeMap<String, String>> {
    let modules: BTreeSet<_> = files.iter().map(|f| f.header.module.as_str()).collect();
    let mut owners = BTreeMap::new();
    for (name, layer) in &policy.layers {
        for (dep, site) in &layer.dependencies {
            if dep == name || !policy.layers.contains_key(dep) {
                return Err(invalid(
                    *site,
                    format!("Invalid dependency from {name} to {dep}"),
                ));
            }
        }
        for (module, site) in &layer.modules {
            if !modules.contains(module.as_str()) {
                return Err(invalid(*site, format!("Unknown module {module}")));
            }
            if let Some(first) = owners.insert(module.clone(), name.clone()) {
                let mut e = invalid(*site, format!("Module {module} belongs to two layers"));
                e.related = Some(policy.layers[&first].modules[module]);
                return Err(e);
            }
        }
    }
    for file in files {
        let module = &file.header.module;
        if !owners.contains_key(module) {
            let mut e = invalid(
                file.origin,
                if module.is_empty() {
                    "Architecture requires a named module".into()
                } else {
                    format!("Module {module} has no layer")
                },
            );
            e.related = Some(policy.name.span);
            return Err(e);
        }
    }
    if let Some(root) = &policy.root
        && !owners.contains_key(&root.text)
    {
        return Err(composition(
            root.span,
            policy.name.span,
            format!("Unknown composition root {}", root.text),
        ));
    }
    Ok(owners)
}

pub(super) fn check(policy: Policy, files: &[File]) -> Result<Evidence> {
    let membership = membership(&policy, files)?;
    let mut graph = Graph::new();
    let mut providers = BTreeMap::new();
    let mut permissions = BTreeSet::new();
    for file in files {
        let h = &file.header;
        for d in &file.decls {
            if d.role == Role::Spec && d.effects.iter().any(|e| e.text == "Console.Write") {
                permissions.insert(h.resolve(&d.name.text));
            }
        }
    }
    for file in files {
        let h = &file.header;
        let module = &h.module;
        let layer_name = &membership[module];
        let layer = &policy.layers[layer_name];
        let imports = graph.entry(module.clone()).or_default();
        for import in h.imports.values() {
            let Some((target, _)) = import.text.rsplit_once('.') else {
                continue;
            };
            if let Some(root) = &policy.root
                && root.text == target
            {
                return Err(composition(
                    import.span,
                    root.span,
                    "A module cannot import the composition root",
                ));
            }
            imports.entry(target.to_owned()).or_insert(Edge {
                site: import.span,
                kind: "import",
            });
        }
        for decl in &file.decls {
            let name = h.resolve(&decl.name.text);
            if let Some(root) = &policy.root
                && decl.name.text == "main"
                && matches!(decl.role, Role::Function | Role::Impl)
                && root.text != *module
            {
                return Err(composition(
                    decl.name.span,
                    root.span,
                    "main must belong to the composition root",
                ));
            }
            if decl.role == Role::Impl && h.imports.contains_key(&decl.name.text) {
                let Some(rule) = policy.bindings.get(&name) else {
                    let site = policy
                        .root
                        .as_ref()
                        .map_or(policy.name.span, |root| root.span);
                    return Err(composition(
                        decl.name.span,
                        site,
                        format!("Missing root binding for {name} in {module}"),
                    ));
                };
                if rule.text != *module {
                    return Err(composition(
                        decl.name.span,
                        rule.span,
                        format!("Expected {} to implement {name}, found {module}", rule.text),
                    ));
                }
                providers.insert(name.clone(), decl.name.span);
            }
            let direct = decl.effects.iter().find(|e| e.text == "Console.Write");
            let inherited = decl.role == Role::Impl && permissions.contains(&name);
            if !layer.console && (direct.is_some() || inherited) {
                let mut e = error(
                    "E2603",
                    "architecture",
                    direct.map_or(decl.name.span, |e| e.span),
                    format!("Layer {layer_name} forbids Console.Write in {module}"),
                );
                e.related = Some(layer.effect_site);
                e.symbol = Some(name);
                e.details = json!({
                    "module": module, "layer": layer_name,
                    "requiredEffect": "Console.Write", "inherited": inherited
                });
                return Err(e);
            }
        }
    }
    if let Some(root) = &policy.root {
        for (operation, binding) in &policy.bindings {
            if !providers.contains_key(operation) {
                return Err(composition(
                    binding.span,
                    root.span,
                    format!("No matching cross-module implementation for {operation}"),
                ));
            }
            if binding.text != root.text {
                graph
                    .entry(root.text.clone())
                    .or_default()
                    .entry(binding.text.clone())
                    .or_insert(Edge {
                        site: binding.span,
                        kind: "composition",
                    });
            }
        }
    }
    let evidence = Evidence {
        policy,
        membership,
        graph,
        providers,
    };
    evidence.check_paths()?;
    Ok(evidence)
}

impl Evidence {
    pub(crate) fn console_grant(&self) -> Option<Span> {
        self.policy.console_grant
    }

    // Keep the original layer for the entire walk. An intermediate module's
    // permissions never extend those of a caller.
    fn check_paths(&self) -> Result<()> {
        for (source, owner) in &self.membership {
            let layer = &self.policy.layers[owner];
            let mut parents = BTreeMap::from([(source, source)]);
            let mut queue = VecDeque::from([source]);
            while let Some(from) = queue.pop_front() {
                for (to, edge) in &self.graph[from] {
                    if parents.contains_key(to) {
                        continue;
                    }
                    parents.insert(to, from);
                    let target = &self.membership[to];
                    if target != owner && !layer.dependencies.contains_key(target) {
                        let mut path = vec![to];
                        let mut current = to;
                        while current != source {
                            current = parents[current];
                            path.push(current);
                        }
                        path.reverse();
                        let chain = path
                            .iter()
                            .map(|s| s.as_str())
                            .collect::<Vec<_>>()
                            .join(" -> ");
                        let mut e = error(
                            "E2602",
                            "architecture",
                            edge.site,
                            format!("Layer {owner} cannot depend on {target} through {chain}"),
                        );
                        e.related = Some(layer.dependency_site);
                        e.details = json!({
                            "sourceLayer": owner, "targetLayer": target, "path": path,
                            "edgeKind": edge.kind, "transitive": path.len() > 2
                        });
                        return Err(e);
                    }
                    queue.push_back(to);
                }
            }
        }
        Ok(())
    }
}

impl Program {
    pub(crate) fn explicit_console(&self) -> bool {
        self.0
            .architecture
            .as_ref()
            .and_then(Evidence::console_grant)
            .is_some()
    }

    /// Return static project policy evidence independently of formal obligations.
    pub fn architecture(&self, sources: &Sources) -> Option<Value> {
        let evidence = self.0.architecture.as_ref()?;
        let policy = &evidence.policy;
        let mut edges = vec![];
        for (from, targets) in &evidence.graph {
            for (to, edge) in targets {
                edges.push(json!({
                    "from": from, "to": to, "kind": edge.kind,
                    "location": sources.location(edge.site)
                }));
            }
        }
        let mut bindings = vec![];
        for (op, rule) in &policy.bindings {
            bindings.push(json!({
                "operation": op, "provider": rule.text,
                "specification": sources.location(rule.span),
                "implementation": sources.location(evidence.providers[op])
            }));
        }
        let mut layers = vec![];
        for (name, layer) in &policy.layers {
            layers.push(json!({
                "name": name, "dependencies": layer.dependencies.keys().collect::<Vec<_>>(),
                "effects": if layer.console { vec!["Console.Write"] } else { vec![] },
                "dependencyRule": sources.location(layer.dependency_site),
                "effectRule": sources.location(layer.effect_site)
            }));
        }
        let grants = policy
            .console_grant
            .iter()
            .map(|span| {
                json!({
                    "effect": "Console.Write", "recipient": "main", "type": "ConsoleWriter",
                    "specification": sources.location(*span)
                })
            })
            .collect::<Vec<_>>();
        Some(json!({
            "name": policy.name.text, "status": "StaticChecked",
            "specification": sources.location(policy.name.span),
            "modules": evidence.membership, "layers": layers,
            "dependencyScope": "directAndTransitive",
            "compositionRoot": policy.root.as_ref().map(|r| &r.text),
            "edges": edges, "bindings": bindings, "grants": grants
        }))
    }
}
