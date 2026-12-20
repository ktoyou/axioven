//! One deterministic project snapshot for the CLI and editor.
use axiovenc::Sources;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    io::Read,
    path::{Path, PathBuf},
};

pub const MANIFEST_BYTES: usize = 1024 * 1024;
pub const SOURCE_BYTES: usize = 16 * 1024 * 1024;
const PROJECT_BYTES: usize = 64 * 1024 * 1024;
const SOURCES: usize = 4096;
const ENTRIES: usize = 65_536;

#[derive(Default)]
pub struct Budget {
    files: usize,
    bytes: usize,
    entries: usize,
}
impl Budget {
    pub fn check(sources: &Sources) -> io::Result<()> {
        let mut budget = Self::default();
        sources
            .documents()
            .try_for_each(|(_, text)| budget.source(text.len()))
    }

    pub fn source(&mut self, len: usize) -> io::Result<()> {
        if len > SOURCE_BYTES {
            return Err(io::Error::other("Source exceeds 16 MiB"));
        }
        if self.files >= SOURCES || len > PROJECT_BYTES - self.bytes {
            return Err(io::Error::other("Project exceeds 4096 sources or 64 MiB"));
        }
        self.files += 1;
        self.bytes += len;
        Ok(())
    }
}

// Bound the actual stream too. A size observed before opening is only a preflight.
pub fn read_text(path: &Path, limit: usize) -> io::Result<String> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() {
        return Err(io::Error::other("Expected a regular file"));
    }
    let oversize = || io::Error::other(format!("Input exceeds {limit} bytes"));
    if meta.len() > limit as u64 {
        return Err(oversize());
    }
    let mut text = String::new();
    fs::File::open(path)?
        .take(limit as u64 + 1)
        .read_to_string(&mut text)?;
    if text.len() > limit {
        return Err(oversize());
    }
    Ok(text)
}

pub struct Document {
    pub version: i64,
    pub text: String,
    pub uri: String,
}
pub type Overlays = BTreeMap<PathBuf, Document>;

pub fn source_path(path: &Path) -> bool {
    (path.starts_with("src") || path.starts_with("specs"))
        && path.extension().is_some_and(|ext| ext == "axv")
}

pub fn root_for(path: &Path, roots: &[PathBuf]) -> Option<PathBuf> {
    let workspace = roots
        .iter()
        .filter(|r| path.starts_with(r))
        .max_by_key(|r| r.components().count())?;
    let mut prefix = workspace.clone();
    for component in path.strip_prefix(workspace).ok()? {
        prefix.push(component);
        if prefix.is_symlink() {
            return None;
        }
    }
    let mut chosen = None;
    for parent in path
        .ancestors()
        .skip(1)
        .take_while(|p| p.starts_with(workspace))
    {
        if parent.join("axioven.toml").is_file() {
            let local = path.strip_prefix(parent).ok()?;
            if source_path(local)
                || chosen.as_ref().is_some_and(|child: &PathBuf| {
                    crate::packages::resolve(parent, None)
                        .is_ok_and(|g| g.contains_key(child.strip_prefix(parent).unwrap_or(child)))
                })
            {
                chosen = Some(parent.to_owned());
            }
        }
    }
    chosen
}

pub fn discover(
    root: &Path,
    dir: &str,
    accepts: fn(&Path) -> bool,
    paths: &mut BTreeSet<PathBuf>,
    budget: &mut Budget,
) -> io::Result<()> {
    let mut pending = vec![PathBuf::from(dir)];
    while let Some(folder) = pending.pop() {
        let path = root.join(&folder);
        match fs::symlink_metadata(&path) {
            Err(e) if folder == Path::new("specs") && e.kind() == io::ErrorKind::NotFound => {
                continue;
            }
            Ok(meta) if meta.is_dir() => (),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "Expected directory at {}",
                    folder.display()
                )));
            }
            Err(e) => return Err(e),
        }
        let mut entries = Vec::new();
        for entry in fs::read_dir(path)? {
            if budget.entries == ENTRIES {
                return Err(io::Error::other("Project exceeds 65536 directory entries"));
            }
            budget.entries += 1;
            entries.push(entry?);
        }
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = folder.join(entry.file_name());
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_symlink() || accepts(&path) {
                if !kind.is_file() {
                    return Err(io::Error::other(format!(
                        "Expected regular file at {}",
                        path.display()
                    )));
                }
                paths.insert(path);
            }
        }
    }
    Ok(())
}

pub fn snapshot(root: &Path, overlays: &Overlays) -> io::Result<Sources> {
    snapshot_with_packages(root, overlays).map(|(sources, _)| sources)
}

pub fn snapshot_with_packages(
    root: &Path,
    overlays: &Overlays,
) -> io::Result<(Sources, crate::packages::Graph)> {
    collect(root, overlays, false)
}

pub fn draft_snapshot() -> io::Result<(Sources, crate::packages::Graph)> {
    collect(Path::new("."), &Overlays::new(), true)
}

fn collect(
    root: &Path,
    overlays: &Overlays,
    draft: bool,
) -> io::Result<(Sources, crate::packages::Graph)> {
    if !root.join("axioven.toml").is_file() {
        return Err(io::Error::other(
            "Missing axioven.toml in working directory",
        ));
    }
    let mut sources = Sources::default();
    let graph = crate::packages::resolve(root, None)?;
    let mut budget = Budget::default();
    for (prefix, owner) in &graph {
        let package_root = root.join(prefix);
        for dir in ["specs", "src"] {
            if draft
                && owner.root
                && dir == "src"
                && fs::symlink_metadata(package_root.join(dir))
                    .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
            {
                continue;
            }
            let mut paths = BTreeSet::new();
            discover(&package_root, dir, source_path, &mut paths, &mut budget)?;
            for path in overlays.keys() {
                if let Ok(rel) = path.strip_prefix(&package_root)
                    && rel.starts_with(dir)
                    && source_path(rel)
                {
                    paths.insert(rel.into());
                }
            }
            for rel in paths {
                let path = rel
                    .to_str()
                    .ok_or_else(|| io::Error::other("Source path must be UTF-8"))?;
                if path.ends_with(".spec.axv") != (dir == "specs") {
                    return Err(io::Error::other(format!(
                        "Wrong source directory for {path}"
                    )));
                }
                let file = package_root.join(&rel);
                let text = match overlays.get(&file) {
                    Some(doc) => doc.text.clone(),
                    None => read_text(&file, SOURCE_BYTES)
                        .map_err(|e| io::Error::other(format!("{path}: {e}")))?,
                };
                budget.source(text.len())?;
                sources.add_owned(
                    prefix.join(path).to_string_lossy().into_owned(),
                    text,
                    Some(owner.clone()),
                );
            }
        }
    }
    Ok((sources, graph))
}

#[test]
fn snapshot_budgets_are_inclusive_and_reject_before_charging() {
    let mut budget = Budget::default();
    assert!(budget.source(SOURCE_BYTES + 1).is_err());
    for _ in 0..4 {
        budget.source(SOURCE_BYTES).unwrap();
    }
    assert!(budget.source(1).is_err());
    for _ in 4..SOURCES {
        budget.source(0).unwrap();
    }
    assert!(budget.source(0).is_err());
    assert_eq!((budget.bytes, budget.files), (PROJECT_BYTES, SOURCES));
}
