//! Resolve one local, deterministic graph. No registry, installer or build hooks.
use crate::{USAGE, issue, publish::publish};
use axiovenc::Package;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Write},
    path::{Component, Path, PathBuf},
    sync::Arc,
};
use toml_edit::{DocumentMut, Item, Table, value};

const MARKER: &str = "axioven.toml";
pub type Graph = BTreeMap<PathBuf, Arc<Package>>;

pub fn diagnostic(reason: impl ToString) -> Value {
    let mut e = issue(reason);
    e["code"] = json!("E6201");
    e["phase"] = json!("packages");
    e
}
fn invalid(reason: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, reason.into())
}
fn relative(base: &Path, raw: &str) -> io::Result<PathBuf> {
    let mut result = base.to_owned();
    for part in Path::new(raw).components() {
        match part {
            Component::CurDir => (),
            Component::Normal(name) if name != "src" && name != "specs" && name != ".git" => {
                result.push(name)
            }
            Component::ParentDir if result.pop() => (),
            _ => return Err(invalid(format!("Invalid local dependency path {raw}"))),
        }
    }
    if raw.is_empty() {
        return Err(invalid("Empty dependency path"));
    }
    Ok(result)
}
fn read(root: &Path, relative: &Path) -> io::Result<String> {
    let mut path = root.to_owned();
    for component in relative
        .iter()
        .chain(std::iter::once(std::ffi::OsStr::new(MARKER)))
    {
        path.push(component);
        if path.is_symlink() {
            return Err(invalid(format!("Linked package path {}", path.display())));
        }
    }
    if !path.is_file() {
        return Err(invalid(format!("Missing manifest at {}", path.display())));
    }
    crate::project::read_text(&path, crate::project::MANIFEST_BYTES)
        .map_err(|e| invalid(format!("{} ({e})", path.display())))
}
fn parse(raw: &str) -> io::Result<DocumentMut> {
    if raw.len() > crate::project::MANIFEST_BYTES {
        return Err(invalid("Manifest exceeds 1 MiB"));
    }
    raw.parse().map_err(|e: toml_edit::TomlError| {
        invalid(format!("Invalid axioven.toml ({})", e.message()))
    })
}
fn name(doc: &DocumentMut, root: bool) -> io::Result<String> {
    match doc.get("package") {
        None if root && !doc.contains_key("dependencies") => Ok("root".into()),
        Some(p)
            if let Some(n) = p.get("name").and_then(Item::as_str)
                && !n.is_empty()
                && n.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')) =>
        {
            Ok(n.into())
        }
        _ => Err(invalid("Expected a valid [package] name")),
    }
}

struct Resolver<'a> {
    manifest: &'a dyn Fn(&Path) -> io::Result<String>,
    graph: Graph,
    names: BTreeSet<String>,
    active: BTreeSet<PathBuf>,
}
impl Resolver<'_> {
    fn visit(&mut self, path: PathBuf, expected: Option<&str>, doc: DocumentMut) -> io::Result<()> {
        let root = path.as_os_str().is_empty();
        let name = name(&doc, root)?;
        if expected.is_some_and(|s| s != name) {
            return Err(invalid(format!(
                "Dependency {} resolves to package {name}",
                expected.unwrap_or_default()
            )));
        }
        if self.graph.contains_key(&path) {
            return Ok(());
        }
        if !self.active.insert(path.clone()) {
            return Err(invalid(format!("Dependency cycle at {name}")));
        }
        if !self.names.insert(name.clone()) {
            return Err(invalid(format!("Ambiguous package {name}")));
        }
        if self.names.len() > 256 {
            return Err(invalid("More than 256 local packages"));
        }
        let mut direct = BTreeSet::new();
        if let Some(deps) = doc.get("dependencies") {
            let entries = deps
                .as_table_like()
                .ok_or_else(|| invalid("Expected a dependencies table"))?;
            for (key, item) in entries.iter() {
                let raw = item
                    .as_str()
                    .ok_or_else(|| invalid("Dependency must be a local path string"))?;
                let child = relative(&path, raw)?;
                let manifest = parse(&(self.manifest)(&child)?)?;
                self.visit(child, Some(key), manifest)?;
                direct.insert(key.into());
            }
        }
        self.active.remove(&path);
        self.graph
            .insert(path, Arc::new(Package { name, direct, root }));
        Ok(())
    }
}
pub fn resolve(root: &Path, raw: Option<&str>) -> io::Result<Graph> {
    resolve_with(&|path| {
        if path.as_os_str().is_empty()
            && let Some(text) = raw
        {
            return Ok(text.to_owned());
        }
        read(root, path)
    })
}

pub fn resolve_with(manifest: &dyn Fn(&Path) -> io::Result<String>) -> io::Result<Graph> {
    let doc = parse(&manifest(Path::new(""))?)?;
    let mut resolver = Resolver {
        manifest,
        graph: Graph::new(),
        names: BTreeSet::new(),
        active: BTreeSet::new(),
    };
    resolver.visit(PathBuf::new(), None, doc)?;
    Ok(resolver.graph)
}
fn update(action: &str, arg: &str) -> io::Result<Graph> {
    let root = Path::new(".");
    let original = read(root, Path::new(""))?;
    let mut doc = parse(&original)?;
    if action == "add" {
        let path = relative(Path::new(""), arg)?;
        let dep = name(&parse(&read(root, &path)?)?, false)?;
        if !doc.contains_key("dependencies") {
            doc["dependencies"] = Item::Table(Table::new());
        }
        let table = doc["dependencies"]
            .as_table_like_mut()
            .ok_or_else(|| invalid("Expected a dependencies table"))?;
        if table.contains_key(&dep) {
            return Err(invalid(format!("Already depends on {dep}")));
        }
        table.insert(&dep, value(arg));
    } else {
        doc.get_mut("dependencies")
            .and_then(Item::as_table_like_mut)
            .and_then(|t| t.remove(arg))
            .ok_or_else(|| invalid(format!("Unknown direct dependency {arg}")))?;
    }
    let candidate = doc.to_string();
    let graph = resolve(root, Some(&candidate))?;
    publish(&[(MARKER, &original, &candidate)])?;
    Ok(graph)
}
pub fn describe(graph: &Graph) -> Value {
    Value::Array(
        graph
            .iter()
            .map(|(dir, p)| {
                let path = if p.root {
                    Path::new(".")
                } else {
                    dir.as_path()
                };
                json!({"name":p.name,"path":path,"root":p.root,"dependencies":p.direct})
            })
            .collect(),
    )
}
pub fn command(args: &[String], out: &mut impl Write) -> Result<bool, Value> {
    let (args, json) = match args {
        [rest @ .., flag, style] if flag == "--format" && style == "json" => (rest, true),
        _ => (args, false),
    };
    let graph = match args {
        [cmd] if cmd == "list" => resolve(Path::new("."), None),
        [cmd, arg] if matches!(cmd.as_str(), "add" | "remove") => update(cmd, arg),
        _ => return Err(issue(USAGE)),
    }
    .map_err(diagnostic)?;
    if json {
        writeln!(
            out,
            "{}",
            json!({"schemaVersion":1,"packages":describe(&graph)})
        )
        .map_err(issue)?;
        return Ok(true);
    }
    for (dir, p) in graph {
        let path = if p.root {
            Path::new(".")
        } else {
            dir.as_path()
        };
        let deps = p.direct.iter().cloned().collect::<Vec<_>>().join(", ");
        writeln!(out, "{} ({}) [{}]", p.name, path.display(), deps).map_err(issue)?;
    }
    Ok(true)
}
