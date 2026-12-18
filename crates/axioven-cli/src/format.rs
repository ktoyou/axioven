use super::{USAGE, issue, load};
use crate::publish::publish;
use serde_json::{Value, json};
use std::io::Write;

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
    let original = load()?;
    let candidate = axiovenc::format_project(&original).map_err(|e| e.json(&original))?;
    crate::project::Budget::check(&candidate).map_err(issue)?;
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
