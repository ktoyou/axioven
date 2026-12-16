//! Read-only project queries. All front ends use the same checked snapshot.
use crate::{USAGE, issue, packages, project, string};
use axiovenc::{Program, Sources, check};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    io::{self, Write},
    path::Path,
};

pub type Response = Result<Value, Value>;

pub fn error(code: &str, message: impl ToString) -> Value {
    let mut e = issue(message);
    e["code"] = json!(code);
    e["phase"] = json!("agent");
    e
}
pub fn diagnostic(mut e: Value) -> Value {
    let (category, action) = match string(&e["code"]) {
        "E6401" => ("selector", "Select an exact id from agent graph"),
        "E6404" => ("arguments", "Check the tool's inputSchema in tools/list"),
        "E6402" | "E6403" => (
            "candidate",
            "Check the proposed input without changing the owner specification",
        ),
        "E6201" | "E6202" => (
            "package",
            "Check the local manifests, package names and direct dependency declarations",
        ),
        "E2101" | "E2102" | "E2103" | "E2104" | "E2105" => (
            "binding",
            "Match the implementation to the owning declaration",
        ),
        "E2003" | "E2006" | "E2401" => (
            "types",
            "Check the declared signature, arguments and type parameters",
        ),
        "E2005" | "E2009" | "E2301" | "E2302" => (
            "resolution",
            "Check qualified names, imports and declaration visibility",
        ),
        "E3101" => (
            "protection",
            "Keep protected values opaque and remove the observation",
        ),
        code if code.starts_with("E26") || code.starts_with("E3") => (
            "policy",
            "Inspect the policy and related declaration before changing the implementation",
        ),
        _ => (
            "project",
            "Inspect the reported location and repeat the static check",
        ),
    };
    e["recovery"] = json!({"category":category,"action":action,"specificationEdits":"ownerReview"});
    e
}

pub struct Snapshot {
    pub sources: Sources,
    pub program: Program,
    pub graph: Value,
    pub packages: packages::Graph,
}
impl Snapshot {
    pub fn load(root: &Path) -> Result<Self, Value> {
        let (sources, packages) = project::snapshot_with_packages(root, &Default::default())
            .map_err(|e| {
                if e.kind() == io::ErrorKind::InvalidInput {
                    packages::diagnostic(e)
                } else {
                    issue(e)
                }
            })?;
        Self::checked(sources, packages)
    }
    pub fn checked(sources: Sources, packages: packages::Graph) -> Result<Self, Value> {
        let program = check(&sources).map_err(|e| e.json(&sources))?;
        let mut graph = program.project_graph(&sources);
        graph["packages"] = packages::describe(&packages);
        graph["digest"] = json!(crate::changes::digest(&sources, &graph["packages"]));
        Ok(Self {
            sources,
            program,
            graph,
            packages,
        })
    }
}
pub fn rows<'a>(graph: &'a Value, key: &str) -> &'a [Value] {
    graph[key].as_array().map_or(&[], Vec::as_slice)
}
fn select<'a>(graph: &'a Value, selector: &str) -> Result<&'a Value, Value> {
    let symbols = rows(graph, "symbols");
    if let Some(s) = symbols.iter().find(|s| s["id"] == selector) {
        return Ok(s);
    }
    let mut candidates: Vec<_> = symbols
        .iter()
        .filter(|s| {
            let name = string(&s["name"]);
            name == selector || name.rsplit('.').next() == Some(selector)
        })
        .collect();
    if candidates.len() == 1 {
        return Ok(candidates.remove(0));
    }
    let mut e = error(
        "E6401",
        if candidates.is_empty() {
            "Unknown symbol"
        } else {
            "Ambiguous symbol"
        },
    );
    e["details"] = json!({"candidates": candidates.iter().map(|s|&s["id"]).collect::<Vec<_>>()});
    Err(e)
}

/// Parent pointers keep traversal linear, including recursive components.
pub fn walk<'a>(graph: &'a Value, root: &'a str, reverse: bool) -> BTreeMap<&'a str, &'a str> {
    let mut adjacent = BTreeMap::<_, BTreeSet<_>>::new();
    for edge in rows(graph, "edges") {
        let (a, b) = (string(&edge["from"]), string(&edge["to"]));
        let (source, target) = if reverse { (b, a) } else { (a, b) };
        adjacent.entry(source).or_default().insert(target);
    }
    let mut parents = BTreeMap::from([(root, root)]);
    let mut todo = VecDeque::from([root]);
    while let Some(node) = todo.pop_front() {
        for &next in adjacent.get(node).into_iter().flatten() {
            if let std::collections::btree_map::Entry::Vacant(slot) = parents.entry(next) {
                slot.insert(node);
                todo.push_back(next);
            }
        }
    }
    parents
}

pub fn related_tests<'a>(graph: &'a Value, names: &BTreeSet<&str>) -> Vec<&'a Value> {
    rows(graph, "tests")
        .iter()
        .filter(|t| rows(t, "uses").iter().any(|id| names.contains(string(id))))
        .collect()
}

pub fn impact(graph: &Value, root: &str) -> Value {
    let parents = walk(graph, root, true);
    let affected = parents.keys().copied().collect::<BTreeSet<_>>();
    let mut dependents = vec![];
    let mut modules = BTreeSet::new();
    let mut requirements = BTreeSet::new();
    for s in rows(graph, "symbols") {
        let id = string(&s["id"]);
        if !affected.contains(id) {
            continue;
        }
        modules.extend(
            [s["module"].as_str(), s["implementationModule"].as_str()]
                .into_iter()
                .flatten(),
        );
        requirements.extend(rows(s, "requirements").iter().map(string));
        if id == root {
            continue;
        }
        let mut path = vec![id];
        let mut current = id;
        while current != root {
            current = parents[current];
            path.push(current);
        }
        dependents
            .push(json!({"id":id,"direct":path.len()==2,"path":path,"location":s["declaration"]}));
    }
    let tests = related_tests(graph, &affected);
    modules.extend(tests.iter().filter_map(|t| t["module"].as_str()));
    json!({"schemaVersion":1,"status":"StaticChecked","digest":graph["digest"],"symbol":root,"dependents":dependents,
        "modules":modules,"requirements":requirements,"tests":tests,
        "scope":"Conservative static references within this project"})
}

pub fn query(graph: &Value, kind: &str, selector: Option<&str>) -> Response {
    match (kind, selector) {
        ("graph", None) => Ok(graph.clone()),
        ("context", None) => {
            let mut context = graph.clone();
            if let Some(fields) = context.as_object_mut() {
                fields.remove("edges");
                fields.remove("files");
            }
            Ok(context)
        }
        ("context" | "constraints" | "impact", Some(name)) => {
            let symbol = select(graph, name)?;
            let id = string(&symbol["id"]);
            if kind == "impact" {
                return Ok(impact(graph, id));
            }
            let names = walk(graph, id, false).into_keys().collect::<BTreeSet<_>>();
            let dependencies = rows(graph, "symbols")
                .iter()
                .filter(|s| s["id"] != id && names.contains(string(&s["id"])))
                .collect::<Vec<_>>();
            let requirements = rows(graph, "requirements")
                .iter()
                .filter(|r| names.contains(string(&r["symbol"])))
                .collect::<Vec<_>>();
            let tests = rows(graph, "tests")
                .iter()
                .filter(|t| names.contains(string(&t["operation"])))
                .collect::<Vec<_>>();
            let mut output = json!({"schemaVersion":1,"status":"StaticChecked","digest":graph["digest"],"symbol":symbol,
                "dependencies":dependencies,"requirements":requirements,"tests":tests,
                "architecture":graph["architecture"],"protectedValues":graph["protectedValues"],
                "allowedEffects":symbol["effects"]});
            if kind == "context" {
                output["references"] = json!(
                    rows(graph, "edges")
                        .iter()
                        .filter(|e| e["from"] == id || e["to"] == id)
                        .collect::<Vec<_>>()
                );
                output["packages"] = graph["packages"].clone();
            }
            Ok(output)
        }
        _ => Err(issue(USAGE)),
    }
}

pub fn diagnostics(root: &Path) -> Value {
    match Snapshot::load(root) {
        Ok(snapshot) => json!({"schemaVersion":1,"status":"StaticChecked","diagnostics":[],
            "filesChecked":snapshot.sources.documents().count(),"checks":snapshot.graph["checks"],
            "protectedValues":snapshot.program.protected_values()}),
        Err(e) => json!({"schemaVersion":1,"status":"Invalid","diagnostics":[diagnostic(e)]}),
    }
}
pub fn arguments(args: &[String]) -> &[String] {
    match args {
        [rest @ .., flag, style] if flag == "--format" && style == "json" => rest,
        _ => args,
    }
}
pub fn command(args: &[String], out: &mut impl Write) -> Result<bool, Value> {
    let root = Path::new(".");
    let (kind, selector) = match arguments(args) {
        [name] if name == "diagnostics" => {
            let report = diagnostics(root);
            writeln!(out, "{report}").map_err(issue)?;
            return Ok(report["status"] == "StaticChecked");
        }
        [name] if matches!(name.as_str(), "graph" | "context") => (name.as_str(), None),
        [name, flag, selector]
            if flag == "--symbol"
                && matches!(name.as_str(), "context" | "impact" | "constraints") =>
        {
            (name.as_str(), Some(selector.as_str()))
        }
        _ => return Err(issue(USAGE)),
    };
    let snapshot = Snapshot::load(root)?;
    let result = query(&snapshot.graph, kind, selector)?;
    writeln!(out, "{result}").map_err(issue)?;
    Ok(true)
}
