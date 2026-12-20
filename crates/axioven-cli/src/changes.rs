//! Compare independently checked snapshots. All candidates stay in memory.
mod git;
use crate::{
    USAGE,
    agent::{self, Response, Snapshot, rows},
    issue, packages, project, string,
};
use axiovenc::Sources;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const LIMIT: usize = 1024 * 1024;

pub fn digest(sources: &Sources, packages: &Value) -> String {
    let mut hash = Sha256::new();
    let mut add = |bytes: &[u8]| {
        hash.update((bytes.len() as u64).to_be_bytes());
        hash.update(bytes);
    };
    add(b"axioven.snapshot.v1");
    add(packages.to_string().as_bytes());
    for (path, text) in sources.documents() {
        add(path.as_bytes());
        add(text.as_bytes());
    }
    let hex: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{hex}")
}
fn invalid(reason: &str) -> Value {
    agent::error("E6402", reason)
}
fn revision(mut e: Value, side: &str) -> Value {
    e["revision"] = json!(side);
    e
}

fn from_documents(
    packages: packages::Graph,
    docs: BTreeMap<PathBuf, String>,
) -> Result<Snapshot, Value> {
    let sources = assemble(&packages, docs)?;
    Snapshot::checked(sources, packages)
}

pub(crate) fn assemble(
    packages: &packages::Graph,
    mut docs: BTreeMap<PathBuf, String>,
) -> Result<Sources, Value> {
    let mut sources = Sources::default();
    let mut budget = project::Budget::default();
    for (prefix, owner) in packages {
        for dir in ["specs", "src"] {
            let folder = prefix.join(dir);
            let paths = docs
                .keys()
                .filter(|p| p.starts_with(&folder))
                .cloned()
                .collect::<Vec<_>>();
            for path in paths {
                let name = path
                    .to_str()
                    .ok_or_else(|| invalid("Source path must be UTF-8"))?;
                if name.ends_with(".spec.axv") != (dir == "specs") {
                    return Err(invalid("Wrong source directory"));
                }
                let text = docs
                    .remove(&path)
                    .ok_or_else(|| invalid("Missing source"))?;
                budget
                    .source(text.len())
                    .map_err(|e| invalid(&e.to_string()))?;
                sources.add_owned(name.into(), text, Some(owner.clone()));
            }
        }
    }
    if !docs.is_empty() {
        return Err(invalid("Unowned source path"));
    }
    Ok(sources)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Candidate {
    changes: Vec<Edit>,
    base_digest: Option<String>,
    reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    path: String,
    text: Value,
}

impl Candidate {
    pub fn parse(bytes: &[u8]) -> Result<Self, Value> {
        let malformed = || invalid("Invalid candidate object");
        // Serde also accepts positional arrays for structs. Only named JSON fields are valid here.
        let shape: Value = serde_json::from_slice(bytes).map_err(|_| malformed())?;
        if !shape["changes"]
            .as_array()
            .is_some_and(|edits| edits.iter().all(Value::is_object))
            || ["baseDigest", "reason"]
                .iter()
                .any(|key| shape.get(key).is_some_and(|v| !v.is_string()))
        {
            return Err(malformed());
        }
        // Deserialize from the original bytes so duplicate fields are diagnosed too.
        serde_json::from_slice(bytes).map_err(|_| malformed())
    }
}

fn overlay(base: &Snapshot, edits: Vec<Edit>) -> Result<Snapshot, Value> {
    if !(1..=128).contains(&edits.len()) {
        return Err(invalid("Expected 1 to 128 edits"));
    }
    let mut docs = base
        .sources
        .documents()
        .map(|(p, t)| (PathBuf::from(p), t.to_owned()))
        .collect::<BTreeMap<_, _>>();
    let mut seen = BTreeSet::new();
    for edit in edits {
        let name = edit.path;
        let path = Path::new(&name);
        if name.len() > 1024
            || name.contains(['\\', ':'])
            || name.chars().any(char::is_control)
            || name
                .split('/')
                .any(|p| matches!(p, "" | "." | ".." | ".git"))
            || !project::source_path(path)
            || path.is_absolute()
            || path.starts_with("specs") != name.ends_with(".spec.axv")
            || !seen.insert(name.clone())
        {
            return Err(invalid("Expected distinct normalized root source paths"));
        }
        match edit.text {
            Value::Null if docs.remove(path).is_some() => (),
            Value::String(text) => {
                docs.insert(path.into(), text);
            }
            _ => {
                return Err(invalid(
                    "Expected source text or null for an existing document",
                ));
            }
        }
    }
    for path in docs.keys() {
        if path.ancestors().skip(1).any(|p| docs.contains_key(p)) {
            return Err(invalid("Source file used as a directory"));
        }
    }
    from_documents(base.packages.clone(), docs)
}

fn files(base: &Snapshot, next: &Snapshot) -> Vec<Value> {
    let a = base.sources.documents().collect::<BTreeMap<_, _>>();
    let b = next.sources.documents().collect::<BTreeMap<_, _>>();
    let mut out = vec![];
    for &path in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
        let change = match (a.get(path), b.get(path)) {
            (Some(x), Some(y)) if x == y => continue,
            (None, _) => "Added",
            (_, None) => "Removed",
            _ => "Modified",
        };
        out.push(json!({"path":path,"change":change}));
    }
    out
}

fn policy(graph: &Value) -> Value {
    let mut value = graph["architecture"].clone();
    if let Some(obj) = value.as_object_mut() {
        obj.remove("specification");
        for (collection, exclude) in [
            ("layers", &["effectRule", "dependencyRule"][..]),
            ("grants", &["specification"]),
            ("bindings", &["implementation", "specification"]),
            ("edges", &["location"]),
        ] {
            for row in obj
                .get_mut(collection)
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                if let Some(fields) = row.as_object_mut() {
                    for &key in exclude {
                        fields.remove(key);
                    }
                }
            }
        }
    }
    value
}
fn imports(graph: &Value) -> BTreeSet<(&str, &str)> {
    rows(graph, "files")
        .iter()
        .flat_map(|file| {
            rows(file, "imports")
                .iter()
                .map(move |i| (string(&file["module"]), string(&i["symbol"])))
        })
        .collect()
}
fn symbol<'a>(graph: &'a Value, id: &str) -> Option<&'a Value> {
    rows(graph, "symbols").iter().find(|s| s["id"] == id)
}
fn detail(graph: &Value, change: &Value) -> Value {
    let key = string(&change["key"]);
    let id = string(&change["symbol"]);
    match string(&change["facet"]) {
        "contract" | "loopInvariant" => {
            let Some(r) = rows(graph, "requirements")
                .iter()
                .find(|r| r["requirementId"] == key)
            else {
                return Value::Null;
            };
            let reason = symbol(graph, id)
                .and_then(|s| {
                    rows(s, "rejections")
                        .iter()
                        .find(|r| r["requirementId"] == key)
                })
                .map(|r| &r["reason"]);
            json!({"kind":r["kind"],"condition":r["condition"],"location":r["specification"],"reason":reason})
        }
        "case" => rows(graph, "tests")
            .iter()
            .find(|t| t["id"] == key)
            .cloned()
            .unwrap_or_default(),
        "architecture" => graph["architecture"].clone(),
        "packages" => graph["packages"].clone(),
        "imports" => json!(imports(graph)),
        facet => {
            let Some(s) = symbol(graph, id) else {
                return Value::Null;
            };
            match facet {
                "implementation" | "provider" => {
                    json!({"module":s["implementationModule"],"location":s["implementation"]})
                }
                "meaning" => s["meanings"].clone(),
                "visibility" => s["public"].clone(),
                "effects" => s["effects"].clone(),
                "ownership" => s["package"].clone(),
                _ => {
                    json!({"signature":s["signature"],"kind":s["kind"],"location":s["declaration"]})
                }
            }
        }
    }
}

fn compare(base: &Snapshot, next: &Snapshot, propose: bool, reason: Option<String>) -> Response {
    if reason
        .as_ref()
        .is_some_and(|s| !propose || s.trim().is_empty() || s.len() > 4096)
    {
        return Err(invalid(
            "Use a nonempty proposal reason of at most 4096 bytes",
        ));
    }
    let (a, b) = (&base.graph, &next.graph);
    let mut changes = base.program.semantic_changes(&next.program);
    let mut project_wide = false;
    for (facet, different) in [
        ("packages", a["packages"] != b["packages"]),
        ("architecture", policy(a) != policy(b)),
        ("imports", imports(a) != imports(b)),
    ] {
        if different {
            changes.push(json!({"facet":facet,"change":"Modified"}));
            project_wide = true;
        }
    }
    for old in rows(a, "symbols") {
        let id = string(&old["id"]);
        if let Some(new) = symbol(b, id)
            && old["package"] != new["package"]
        {
            changes.push(json!({"symbol":id,"facet":"ownership","change":"Modified"}));
        }
    }
    let mut review = false;
    let mut roots = BTreeSet::new();
    for change in &mut changes {
        let id = string(&change["symbol"]).to_owned();
        if !id.is_empty() {
            roots.insert(id.clone());
        }
        let interface = [a, b].iter().filter_map(|g| symbol(g, &id)).any(|s| {
            s["public"] == true || string(&s["declaration"]["file"]).ends_with(".spec.axv")
        });
        review |= match string(&change["facet"]) {
            "implementation" | "provider" | "imports" => false,
            "signature" | "visibility" | "effects" => interface,
            _ => true,
        };
        change["before"] = detail(a, change);
        change["after"] = detail(b, change);
    }
    if propose && !review {
        return Err(agent::error(
            "E6403",
            "No specification, policy, interface or scenario change to review",
        ));
    }
    let mut symbols = BTreeSet::new();
    let mut tests = BTreeSet::new();
    let mut requirements = BTreeSet::new();
    for graph in [a, b] {
        let mut affected = BTreeSet::new();
        if project_wide {
            affected.extend(rows(graph, "symbols").iter().map(|s| string(&s["id"])));
        } else {
            for id in &roots {
                if symbol(graph, id).is_some() {
                    affected.extend(agent::walk(graph, id, true).into_keys());
                }
            }
        }
        for item in rows(graph, "symbols")
            .iter()
            .filter(|s| affected.contains(string(&s["id"])))
        {
            requirements.extend(rows(item, "requirements").iter().map(string));
        }
        tests.extend(
            agent::related_tests(graph, &affected)
                .iter()
                .map(|t| string(&t["id"])),
        );
        symbols.extend(affected);
    }
    let mut result = json!({"schemaVersion":1,"status":if changes.is_empty(){"Unchanged"}else{"Changed"},
        "baseDigest":a["digest"],"candidateDigest":b["digest"],"files":files(base,next),"changes":changes,
        "impact":{"symbols":symbols,"requirements":requirements,"tests":tests,"projectWide":project_wide},
        "requiresOwnerReview":review,"staticChecks":"StaticChecked","formalVerification":"Unknown",
        "applied":false});
    if propose {
        result["status"] = json!("PendingOwnerReview");
        result["reason"] = json!(reason);
    }
    Ok(result)
}

pub fn candidate(base: &Snapshot, input: Candidate, propose: bool) -> Response {
    if let Some(expected) = input.base_digest
        && base.graph["digest"] != expected
    {
        return Err(invalid("Stale baseDigest. Refresh agent context"));
    }
    let next = overlay(base, input.changes).map_err(|e| revision(e, "candidate"))?;
    compare(base, &next, propose, input.reason)
}

pub fn command(args: &[String], out: &mut impl Write) -> Result<bool, Value> {
    let Some((action, flags)) = agent::arguments(args).split_first() else {
        return Err(issue(USAGE));
    };
    let propose = match action.as_str() {
        "propose" => true,
        "diff" => false,
        _ => return Err(issue(USAGE)),
    };
    let mut against = None;
    let mut stdin = false;
    let mut reason = None;
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        match flag.as_str() {
            "--against" if !stdin && against.is_none() => {
                against = Some(flags.next().ok_or_else(|| issue(USAGE))?)
            }
            "--stdin" if !stdin && against.is_none() => stdin = true,
            "--reason" if propose && reason.is_none() => {
                reason = Some(flags.next().ok_or_else(|| issue(USAGE))?.clone())
            }
            _ => return Err(issue(USAGE)),
        }
    }
    let root = Path::new(".");
    let result = if stdin {
        let base = Snapshot::load(root).map_err(|e| revision(e, "base"))?;
        let mut data = vec![];
        io::stdin()
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut data)
            .map_err(issue)?;
        if data.len() > LIMIT {
            return Err(invalid("Candidate exceeds 1 MiB"));
        }
        let mut input = Candidate::parse(&data)?;
        if reason.is_some() && input.reason.is_some() {
            return Err(invalid("Duplicate proposal reason"));
        }
        input.reason = input.reason.or(reason);
        candidate(&base, input, propose)?
    } else {
        let base = match against {
            Some(path) => Snapshot::load(Path::new(path)),
            None => git::baseline(),
        }
        .map_err(|e| revision(e, "base"))?;
        let next = Snapshot::load(root).map_err(|e| revision(e, "candidate"))?;
        compare(&base, &next, propose, reason)?
    };
    writeln!(out, "{result}").map_err(issue)?;
    Ok(true)
}
