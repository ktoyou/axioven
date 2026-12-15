use super::{USAGE, issue, load};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

struct Replacement {
    temp: PathBuf,
    path: PathBuf,
}
impl Drop for Replacement {
    fn drop(&mut self) {
        if !self.temp.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.temp);
        }
    }
}
fn publish(changes: &[(&str, &str, &str)]) -> io::Result<()> {
    let mut pending = Vec::new();
    for (i, &(name, old, new)) in changes.iter().enumerate() {
        let path = Path::new(name);
        let meta = fs::symlink_metadata(path)?;
        if !meta.is_file() || meta.permissions().readonly() || fs::read_to_string(path)? != old {
            return Err(io::Error::other(format!(
                "Refusing to overwrite changed or read-only file {name}"
            )));
        }
        let temp = path.with_file_name(format!(".axioven-format-{}-{i}", std::process::id()));
        let mut options = fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        pending.push(Replacement {
            temp,
            path: path.into(),
        });
        file.write_all(new.as_bytes())?;
        file.set_permissions(meta.permissions())?;
        file.sync_all()?;
    }
    for (mut item, &(_, old, _)) in pending.into_iter().zip(changes) {
        if !fs::symlink_metadata(&item.path)?.is_file() || fs::read_to_string(&item.path)? != old {
            return Err(io::Error::other(format!(
                "Source changed during formatting at {}",
                item.path.display()
            )));
        }
        fs::rename(&item.temp, &item.path)?;
        item.temp.clear();
    }
    Ok(())
}

pub fn command(args: &[String], out: &mut impl Write) -> Result<bool, Value> {
    let mut check = false;
    let mut json = false;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--check" if !check => check = true,
            "--format" if !json && args.next().is_some_and(|v| v == "json") => json = true,
            _ => return Err(issue(USAGE)),
        }
    }
    let original = load().map_err(issue)?;
    let candidate = axiovenc::format_project(&original).map_err(|e| e.json(&original))?;
    let changes = original
        .documents()
        .zip(candidate.documents())
        .filter_map(|((path, old), (_, new))| (old != new).then_some((path, old, new)))
        .collect::<Vec<_>>();
    let files = changes.iter().map(|(p, _, _)| *p).collect::<Vec<_>>();
    let status = if files.is_empty() {
        "Clean"
    } else if check {
        "WouldFormat"
    } else {
        publish(&changes).map_err(issue)?;
        "Formatted"
    };
    if json {
        let report = json!({"schemaVersion":1,"status":status,"files":files});
        writeln!(out, "{report}").map_err(issue)?;
    } else {
        for name in &files {
            writeln!(out, "{status} {name}").map_err(issue)?;
        }
    }
    Ok(!check || files.is_empty())
}

#[test]
fn format_all_example_snapshots_in_memory() {
    use axiovenc::check;
    use std::{fs, path::Path};
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut projects = 0;
    for folder in fs::read_dir(examples).unwrap() {
        let root = folder.unwrap().path();
        if !root.join("axioven.toml").is_file() {
            continue;
        }
        let s = crate::project::snapshot(&root, &Default::default()).unwrap();
        let candidate = axiovenc::format_project(&s).unwrap();
        let again = axiovenc::format_project(&candidate).unwrap();
        assert!(
            candidate.documents().eq(again.documents()),
            "{}",
            root.display()
        );
        let execute = |src: &axiovenc::Sources| {
            let p = check(src).unwrap();
            let mut out = vec![];
            p.run(&mut out).unwrap();
            let cases = p.test(src).unwrap();
            let report = p.verification(src);
            let requirements = report["requirements"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| json!([r["requirementId"], r["kind"], r["formalVerification"]]))
                .collect::<Vec<_>>();
            (
                out,
                cases["total"].clone(),
                cases["failed"].clone(),
                requirements,
            )
        };
        let expected = execute(&s);
        assert_eq!(expected.2, 0);
        assert_eq!(expected, execute(&candidate), "{}", root.display());
        projects += 1;
    }
    assert!(projects >= 9);
}
