use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const BIN: &str = env!("CARGO_BIN_EXE_axioven");
const RULE: &str = "specs/account.spec.axv";

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}
fn run(root: &Path, args: &[&str], input: &str, ok: bool) -> Value {
    let mut child = Command::new(BIN)
        .current_dir(root)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert_eq!(
        result.status.code(),
        Some(if ok { 0 } else { 1 }),
        "{args:?} {result:?}"
    );
    assert!(result.stderr.is_empty(), "{result:?}");
    serde_json::from_slice(&result.stdout).unwrap()
}
fn edit(path: &str, text: &str) -> Value {
    json!({"changes":[{"path":path,"text":text}]})
}
fn compare(name: &str, file: &str, old: &str, new: &str) -> Value {
    let root = example(name);
    let text = fs::read_to_string(root.join(file)).unwrap();
    assert!(text.contains(old));
    let input = edit(file, &text.replacen(old, new, 1));
    run(
        &root,
        &["spec", "diff", "--stdin"],
        &input.to_string(),
        true,
    )
}

#[test]
fn proposals_pin_both_revisions_and_keep_the_original() {
    let root = example("bank");
    let original = fs::read_to_string(root.join(RULE)).unwrap();
    let graph = run(&root, &["agent", "graph"], "", true);
    let mut input = edit(RULE, &original.replace("amount > 0", "amount >= 0"));
    input["baseDigest"] = graph["digest"].clone();
    let report = run(
        &root,
        &[
            "spec",
            "propose",
            "--stdin",
            "--reason",
            "Review zero",
            "--format",
            "json",
        ],
        &input.to_string(),
        true,
    );
    assert_eq!(report["baseDigest"], graph["digest"]);
    assert_ne!(report["candidateDigest"], graph["digest"]);
    assert_eq!(report["status"], "PendingOwnerReview");
    assert_eq!(report["reason"], "Review zero");
    assert_eq!(report["formalVerification"], "Unknown");
    assert_eq!(report["requiresOwnerReview"], true);
    assert_eq!(report["applied"], false);
    assert_eq!(report["impact"]["symbols"], json!(["main", "withdraw"]));
    assert_eq!(report["changes"].as_array().unwrap().len(), 1);
    let change = &report["changes"][0];
    assert_eq!(change["facet"], "contract");
    assert_eq!(change["key"], "withdraw.1");
    assert_eq!(change["before"]["condition"], "amount > 0");
    assert_eq!(change["after"]["condition"], "amount >= 0");
    input["baseDigest"] = report["candidateDigest"].clone();
    let error = run(
        &root,
        &["spec", "propose", "--stdin"],
        &input.to_string(),
        false,
    );
    assert_eq!(error["code"], "E6402");
    assert_eq!(fs::read_to_string(root.join(RULE)).unwrap(), original);
}

#[test]
fn distinguish_layout_bodies_and_protected_literals() {
    let root = example("bank");
    let spec = fs::read_to_string(root.join(RULE)).unwrap();
    let layout = edit(
        RULE,
        &format!("// annotation\n\n{}", spec.replace(" > ", ">")),
    );
    let body = "src/account.axv";
    let impl_edit = edit(
        body,
        &fs::read_to_string(root.join(body))
            .unwrap()
            .replace("balance - amount", "balance + amount"),
    );
    for input in [&layout, &impl_edit] {
        let error = run(
            &root,
            &["spec", "propose", "--stdin"],
            &input.to_string(),
            false,
        );
        assert_eq!(error["code"], "E6403");
    }
    let report = run(
        &root,
        &["spec", "diff", "--stdin"],
        &layout.to_string(),
        true,
    );
    assert_eq!(report["status"], "Unchanged");
    assert_ne!(report["baseDigest"], report["candidateDigest"]);
    assert_eq!(report["changes"], json!([]));
    let report = run(
        &root,
        &["spec", "diff", "--stdin"],
        &impl_edit.to_string(),
        true,
    );
    assert_eq!(report["changes"][0]["facet"], "implementation");
    assert_eq!(report["requiresOwnerReview"], false);
    let report = compare(
        "protected",
        "src/main.axv",
        "fixture-only",
        "never-export-this",
    );
    assert_eq!(report["changes"][0]["facet"], "implementation");
    for token in ["fixture-only", "never-export-this"] {
        assert!(!report.to_string().contains(token));
    }
}

#[test]
fn concept_case_and_policy_impact_are_separate() {
    let report = compare("verified", RULE, "balance - reserve", "balance");
    assert!(
        report["changes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["facet"] == "meaning" && c["symbol"] == "@bank.domain.CanWithdraw"),
        "{report}"
    );
    assert!(
        report["impact"]["symbols"]
            .as_array()
            .unwrap()
            .contains(&json!("bank.api.Transfer"))
    );
    let case = compare("verified", "specs/scenarios.spec.axv", "100.49", "100.48");
    assert_eq!(case["changes"].as_array().unwrap().len(), 1);
    assert_eq!(case["changes"][0]["facet"], "case");
    assert!(
        case["changes"][0]["key"]
            .as_str()
            .unwrap()
            .ends_with("::LastCentFits")
    );
    assert!(!case.to_string().contains("100.4"));
    let policy = compare(
        "verified",
        "specs/architecture.spec.axv",
        "effects none",
        "effects Console.Write",
    );
    assert_eq!(policy["changes"][0]["facet"], "architecture");
    assert_eq!(policy["impact"]["projectWide"], true);
    assert_eq!(policy["requiresOwnerReview"], true);
    let layout = compare(
        "verified",
        "specs/architecture.spec.axv",
        "architecture",
        "\narchitecture",
    );
    assert_eq!(layout["status"], "Unchanged");
}

#[test]
fn rejection_order_is_observable() {
    let first = "        when amount is zero\n            InvalidAmount\n";
    let second = "        when sender.id = receiver.id\n            SameAccount\n";
    let report = compare(
        "rejections",
        "specs/transfer.spec.axv",
        &format!("{first}{second}"),
        &format!("{second}{first}"),
    );
    let change = &report["changes"][0];
    assert_eq!(change["key"], "Transfer.reject.1", "{report}");
    assert_eq!(change["before"]["reason"], "InvalidAmount");
    assert_eq!(change["after"]["reason"], "SameAccount");
    assert_eq!(report["changes"][1]["key"], "Transfer.reject.2");
}

#[test]
fn only_distinct_in_memory_project_sources_are_accepted() {
    let root = example("bank");
    let malformed = |input: &str| {
        let e = run(&root, &["spec", "diff", "--stdin"], input, false);
        assert_eq!(e["code"], "E6402", "{input} {e}");
    };
    for path in [
        "src/../file.axv",
        "src//a.axv",
        "src/./a.axv",
        "/src/a.axv",
        "src\\a.axv",
        "src/.git/a.axv",
        "packages/a/src/a.axv",
        "specs/a.axv",
        "src/a.spec.axv",
        "axioven.toml",
    ] {
        malformed(&edit(path, "").to_string());
    }
    for value in [
        json!({"changes":[]}),
        json!({"changes":[{"path":"src/a.axv","text":null}]}),
        json!({"changes":[{"path":"src/a.axv"}]}),
        json!({"changes":[{"path":"src/a.axv","text":"","x":0}]}),
        json!({"changes":[{"path":"src/a.axv","text":""}],"baseDigest":null}),
        json!({"changes":[{"path":"src/a.axv","text":""},{"path":"src/a.axv","text":""}]}),
        json!({"changes":[["src/a.axv",""]]}),
        json!({"changes":[{"path":"src/a.axv","text":""}],"apply":true}),
    ] {
        malformed(&value.to_string());
    }
    malformed(r#"{"changes":[],"changes":[{"path":"src/a.axv","text":""}]}"#);
    let missing = json!({"changes":[{"path":"src/account.axv","text":null}]});
    let error = run(
        &root,
        &["spec", "diff", "--stdin"],
        &missing.to_string(),
        false,
    );
    assert_eq!(error["revision"], "candidate");
    assert_eq!(error["code"], "E2103");
    let multi = json!({"changes":[{"path":"src/account.axv","text":null},{"path":"src/other.axv","text":fs::read_to_string(root.join("src/account.axv")).unwrap()}]});
    let renamed = run(
        &root,
        &["spec", "diff", "--stdin"],
        &multi.to_string(),
        true,
    );
    assert_eq!(renamed["files"][0]["change"], "Removed");
    assert_eq!(renamed["files"][1]["change"], "Added");
    assert_eq!(renamed["status"], "Unchanged");
}

struct Project(PathBuf);
impl Project {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("axioven-changes-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        fs::create_dir_all(path.join("nested/src")).unwrap();
        fs::write(path.join("nested/axioven.toml"), "").unwrap();
        fs::write(path.join("nested/src/main.axv"), "fn main() -> Unit {}").unwrap();
        Self(path)
    }
    fn root(&self) -> PathBuf {
        self.0.join("nested")
    }
    fn git(&self, args: &[&str]) -> Vec<u8> {
        let r = Command::new("git")
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        assert!(r.status.success(), "{r:?}");
        r.stdout
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn directory_pair_covers_both_impact_sets_and_rejects_bad_base() {
    let old = Project::new("before");
    let new = Project::new("after");
    let file = old.root().join("src/old.axv");
    fs::write(&file, "fn removed() -> Int { return 1; }").unwrap();
    fs::write(
        new.root().join("src/new.axv"),
        "fn added() -> Int { return 2; }",
    )
    .unwrap();
    let dir = old.root();
    let args = ["spec", "diff", "--against", dir.to_str().unwrap()];
    let report = run(&new.root(), &args, "", true);
    assert_eq!(report["impact"]["symbols"], json!(["added", "removed"]));
    assert_eq!(report["requiresOwnerReview"], false);
    fs::write(file, "fn broken(").unwrap();
    let invalid = run(&new.root(), &args, "", false);
    assert_eq!(invalid["revision"], "base");
}

#[test]
fn git_compares_nested_head_with_worktree_without_touching_index() {
    let p = Project::new("git");
    p.git(&["init", "-q"]);
    p.git(&["add", "nested"]);
    p.git(&[
        "-c",
        "user.name=Axioven Tests",
        "-c",
        "user.email=tests@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-qm",
        "fixture",
    ]);
    let path = p.root().join("src/main.axv");
    fs::write(&path, "fn main() -> Unit { let x = 1; }").unwrap();
    p.git(&["add", "nested/src/main.axv"]);
    let working = "fn main() -> Unit { let x = 2; }";
    fs::write(&path, working).unwrap();
    fs::write(
        p.root().join("src/untracked.axv"),
        "fn local() -> Int { return 3; }",
    )
    .unwrap();
    let index = p.git(&["ls-files", "--stage"]);
    let status = p.git(&["status", "--porcelain"]);
    let report = run(&p.root(), &["spec", "diff"], "", true);
    assert_eq!(report["impact"]["symbols"], json!(["local", "main"]));
    assert_eq!(report["files"].as_array().unwrap().len(), 2);
    assert_eq!(index, p.git(&["ls-files", "--stage"]));
    assert_eq!(status, p.git(&["status", "--porcelain"]));
    assert_eq!(fs::read_to_string(path).unwrap(), working);
}
