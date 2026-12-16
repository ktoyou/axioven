//! One deterministic project snapshot for the CLI and editor.
use axiovenc::Sources;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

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

fn discover(root: &Path, dir: &str, paths: &mut BTreeSet<PathBuf>) -> io::Result<()> {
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
        let mut entries = fs::read_dir(path)?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = folder.join(entry.file_name());
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_symlink() || source_path(&path) {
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
    if !root.join("axioven.toml").is_file() {
        return Err(io::Error::other(
            "Missing axioven.toml in working directory",
        ));
    }
    let mut sources = Sources::default();
    let graph = crate::packages::resolve(root, None)?;
    for (prefix, owner) in &graph {
        let package_root = root.join(prefix);
        for dir in ["specs", "src"] {
            let mut paths = BTreeSet::new();
            discover(&package_root, dir, &mut paths)?;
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
                    None => fs::read_to_string(file)
                        .map_err(|e| io::Error::other(format!("{path}: {e}")))?,
                };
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
