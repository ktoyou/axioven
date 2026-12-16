use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const BIN: &str = env!("CARGO_BIN_EXE_axioven");
fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}
fn run(root: &Path, args: &[&str], success: bool) -> Value {
    let output = Command::new(BIN)
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(if success { 0 } else { 1 }),
        "{args:?} {output:?}"
    );
    assert!(output.stderr.is_empty(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}
struct Project(PathBuf);
impl Project {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("axioven-agent-{}-{name}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("src")).unwrap();
        fs::create_dir(root.join("specs")).unwrap();
        fs::write(root.join("axioven.toml"), "").unwrap();
        Self(root)
    }
    fn put(&self, path: &str, data: &str) {
        fs::write(self.0.join(path), data).unwrap();
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn graph_is_deterministic_located_and_agrees_with_public_tools() {
    for name in [
        "bank",
        "batch",
        "foundations",
        "lifecycle",
        "packages",
        "payments",
        "protected",
        "rejections",
        "transfer",
        "verified",
    ] {
        let dir = example(name);
        let graph = run(&dir, &["agent", "graph"], true);
        assert_eq!(
            graph,
            run(&dir, &["agent", "graph", "--format", "json"], true)
        );
        assert_eq!(
            graph["packages"],
            run(&dir, &["package", "list", "--format", "json"], true)["packages"]
        );
        let offline = run(&dir, &["verify", "--format", "json"], true);
        assert_eq!(graph["requirements"], offline["requirements"]);
        assert_eq!(
            graph["tests"].as_array().unwrap().len() as u64,
            offline["examplesDeclared"].as_u64().unwrap()
        );
        assert_eq!(graph["architecture"], offline["architecture"]);
        let public = run(&dir, &["doc", "--format", "json"], true);
        let symbols = graph["symbols"].as_array().unwrap();
        assert_eq!(
            symbols.iter().filter(|s| s["public"] == true).count(),
            public["declarations"].as_array().unwrap().len()
        );
        for s in symbols {
            assert!(
                dir.join(s["declaration"]["file"].as_str().unwrap())
                    .is_file()
            );
            for id in s["requirements"].as_array().unwrap() {
                assert!(
                    graph["requirements"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| &r["requirementId"] == id && r["symbol"] == s["id"])
                );
            }
        }
        for r in graph["requirements"].as_array().unwrap() {
            assert!(symbols.iter().any(|s| {
                s["requirements"]
                    .as_array()
                    .unwrap()
                    .contains(&r["requirementId"])
            }));
        }
        for edge in graph["edges"].as_array().unwrap() {
            for field in ["from", "to"] {
                assert!(symbols.iter().any(|s| s["id"] == edge[field]));
            }
        }
        let text = graph.to_string();
        assert!(!text.contains("fixture-only"));
        assert!(!text.contains("100.49"));
        assert!(!text.contains("return Transfer("));
    }
}

#[test]
fn context_resolves_concepts_permissions_and_the_real_provider() {
    let root = example("verified");
    let result = run(&root, &["agent", "context", "--symbol", "Transfer"], true);
    let s = &result["symbol"];
    assert_eq!(s["id"], "bank.api.Transfer");
    assert_eq!(s["module"], "bank.api");
    assert_eq!(s["implementationModule"], "bank.ledger");
    assert_eq!(s["implementation"]["file"], "src/transfer.axv");
    assert_eq!(result["allowedEffects"], json!([]));
    assert_eq!(result["architecture"]["modules"]["bank.ledger"], "Ledger");
    let deps = result["dependencies"].as_array().unwrap();
    for dep in [
        "@bank.domain.CanWithdraw",
        "bank.domain.Money",
        "bank.domain.Account",
        "bank.api.Withdraw",
    ] {
        assert!(deps.iter().any(|s| s["id"] == dep));
    }
    assert!(deps.iter().all(|d| d["id"] != "app.main"));
    assert!(
        result["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["requirementId"] == "bank.domain.Money.constraint.1")
    );
    let c = run(
        &root,
        &[
            "agent",
            "constraints",
            "--symbol",
            "bank.domain.CanWithdraw",
        ],
        true,
    );
    assert_eq!(
        c["symbol"]["meanings"][0]["condition"],
        "amount is positive"
    );
    assert_eq!(c["symbol"]["id"], "@bank.domain.CanWithdraw");
    let r = run(
        &example("rejections"),
        &["agent", "constraints", "--symbol", "Transfer"],
        true,
    );
    assert_eq!(r["symbol"]["rejections"][0]["reason"], "InvalidAmount");
    let r = run(&example("protected"), &["agent", "context"], true);
    assert_eq!(r["architecture"]["grants"][0]["effect"], "Console.Write");
    assert!(!r.to_string().contains("fixture-only"));
}

#[test]
fn impact_follows_contract_calls_types_and_package_edges() {
    let impact = |name: &str, symbol: &str| {
        run(
            &example(name),
            &["agent", "impact", "--symbol", symbol],
            true,
        )
    };
    let report = impact("verified", "Withdraw");
    assert_eq!(report["tests"].as_array().unwrap().len(), 2);
    assert!(
        report["dependents"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["path"]
                == json!(["app.tryTransfer", "bank.api.Transfer", "bank.api.Withdraw"])
                && d["direct"] == false)
    );
    assert!(
        impact("verified", "CanWithdraw")["dependents"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["id"] == "bank.api.Transfer")
    );
    assert_eq!(
        impact("packages", "available")["dependents"][0]["id"],
        "wallet.main"
    );
    assert!(
        impact("verified", "Money")["modules"]
            .as_array()
            .unwrap()
            .contains(&json!("bank.ledger"))
    );
    assert_eq!(impact("verified", "app.tryTransfer")["tests"], json!([]));
}

#[test]
fn recursion_and_ambiguous_names_never_guess_or_run_code() {
    let dir = Project::new("cycle");
    dir.put("src/start.axv","module a\nfn f()->Int{return g();}\nfn g()->Int{return f();}\nfn main()->Unit effects [Console.Write]{print(f());}");
    dir.put("src/other.axv", "module b\nfn f()->Int{return 12;}");
    let result = run(&dir.0, &["agent", "context", "--symbol", "f"], false);
    assert_eq!(result["code"], "E6401");
    assert_eq!(result["details"]["candidates"], json!(["a.f", "b.f"]));
    assert_eq!(
        run(&dir.0, &["agent", "impact", "--symbol", "a.f"], true)["dependents"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        run(&dir.0, &["agent", "impact", "--symbol", "typo"], false)["details"]["candidates"],
        json!([])
    );
    assert_eq!(
        run(&dir.0, &["agent", "diagnostics"], true)["status"],
        "StaticChecked"
    );
    assert_eq!(
        run(&dir.0, &["doc", "--format", "json"], true)["declarations"],
        json!([])
    );
}

#[test]
fn invalid_project_returns_actionable_diagnostic_without_partial_graph() {
    let dir = Project::new("invalid");
    dir.put("specs/c.spec.axv", "spec fn pay(n:Int)->Int{requires n>0;}");
    let invalid = run(&dir.0, &["agent", "graph"], false);
    assert_eq!(invalid["code"], "E2103");
    assert_eq!(invalid["location"]["file"], "specs/c.spec.axv");
    assert_eq!(invalid["recovery"]["category"], "binding");
    assert!(invalid.get("symbols").is_none());
    assert_eq!(
        run(&dir.0, &["agent", "diagnostics"], false)["diagnostics"][0],
        invalid
    );
    for args in [
        vec!["agent", "impact"],
        vec!["agent", "graph", "--symbol", "pay"],
        vec!["agent", "constraints", "--symbol", "a", "--symbol", "b"],
    ] {
        assert_eq!(run(&dir.0, &args, false)["code"], "E0001");
    }
}
