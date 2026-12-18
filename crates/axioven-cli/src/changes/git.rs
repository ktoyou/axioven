//! Fixed local HEAD only. No checkout, filters, index update, revision arguments or shell.
use super::{Snapshot, invalid};
use crate::{packages, project};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::{self, Read},
    path::PathBuf,
    process::{Command, Stdio},
};

fn git(args: &[&str], limit: usize) -> io::Result<Vec<u8>> {
    let mut child = Command::new("git")
        .args(["--no-pager", "--no-optional-locks", "--no-replace-objects"])
        .args(args)
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut bytes = Vec::new();
    let result = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("Git stdout unavailable"))
        .and_then(|stream| stream.take(limit as u64 + 1).read_to_end(&mut bytes));
    if result.is_err() || bytes.len() > limit {
        let _ = child.kill();
        let _ = child.wait();
        result?;
        return Err(io::Error::other("Git input exceeds size limit"));
    }
    if !child.wait()?.success() {
        return Err(io::Error::other("Local HEAD unavailable"));
    }
    Ok(bytes)
}
fn blob(id: &str, limit: usize) -> io::Result<String> {
    if !matches!(id.len(), 40 | 64) || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::other("Invalid Git object"));
    }
    String::from_utf8(git(&["cat-file", "blob", id], limit)?)
        .map_err(|_| io::Error::other("Expected UTF-8 project file"))
}
pub(super) fn baseline() -> Result<Snapshot, Value> {
    let listing = git(
        &["ls-tree", "-r", "-z", "HEAD", "--", "."],
        32 * 1024 * 1024,
    )
    .map_err(|_| invalid("Cannot read local HEAD. Use --against DIR or --stdin"))?;
    let mut tree = BTreeMap::new();
    for line in listing.split(|b| *b == 0).filter(|s| !s.is_empty()) {
        let text =
            std::str::from_utf8(line).map_err(|_| invalid("Expected UTF-8 project paths"))?;
        let (meta, path) = text
            .split_once('\t')
            .ok_or_else(|| invalid("Invalid Git tree entry"))?;
        let mut attrs = meta.split_whitespace();
        let regular =
            matches!(attrs.next(), Some("100644" | "100755")) && attrs.next() == Some("blob");
        let object = attrs
            .next()
            .ok_or_else(|| invalid("Invalid Git tree entry"))?;
        tree.insert(PathBuf::from(path), regular.then_some(object));
    }
    let packages = packages::resolve_with(&|dir| {
        let path = dir.join("axioven.toml");
        let id = tree
            .get(&path)
            .copied()
            .flatten()
            .ok_or_else(|| io::Error::other("Missing regular manifest in HEAD"))?;
        blob(id, project::MANIFEST_BYTES)
    })
    .map_err(packages::diagnostic)?;
    let mut docs = BTreeMap::new();
    let mut budget = project::Budget::default();
    for (path, object) in &tree {
        for prefix in packages.keys() {
            if let Ok(rel) = path.strip_prefix(prefix)
                && (rel.starts_with("src") || rel.starts_with("specs"))
            {
                let id = object.ok_or_else(|| invalid("Linked source in HEAD"))?;
                if project::source_path(rel) {
                    let text = blob(id, project::SOURCE_BYTES)
                        .map_err(|_| invalid("Cannot load source from local HEAD"))?;
                    budget
                        .source(text.len())
                        .map_err(|e| invalid(&e.to_string()))?;
                    docs.insert(path.clone(), text);
                }
                break;
            }
        }
    }
    super::from_documents(packages, docs)
}
