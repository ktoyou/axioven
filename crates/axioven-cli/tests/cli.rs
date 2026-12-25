#[path = "cli/artifacts.rs"]
mod artifacts;
#[cfg(unix)]
#[path = "cli/foreign.rs"]
mod foreign;
#[path = "cli/markdown.rs"]
mod markdown;
#[path = "cli/packages.rs"]
mod packages;
use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};
const BIN: &str = env!("CARGO_BIN_EXE_axioven");
const SPEC: &str = include_str!("../../../examples/bank/specs/account.spec.axv");
const IMPL: &str = include_str!("../../../examples/bank/src/account.axv");
const MAIN: &str = include_str!("../../../examples/bank/src/main.axv");
struct Project(PathBuf);
impl Project {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("axioven-{}-{name}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let p = Self(root);
        p.command(&["new", "bank"], true);
        p
    }
    fn write(&self, file: &str, data: impl AsRef<[u8]>) {
        fs::write(self.0.join("bank").join(file), data).unwrap()
    }
    fn bank(&self) {
        self.write("specs/account.spec.axv", SPEC);
        self.write("src/account.axv", IMPL);
        self.write("src/main.axv", MAIN);
    }
    fn command(&self, args: &[&str], ok: bool) -> Output {
        let dir = if args.first() == Some(&"new") {
            self.0.clone()
        } else {
            self.0.join("bank")
        };
        let result = Command::new(BIN)
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            result.status.code(),
            Some(if ok { 0 } else { 1 }),
            "{args:?} {result:?}"
        );
        result
    }
    fn json(&self, args: &[&str], ok: bool) -> Value {
        let o = self.command(args, ok);
        assert!(o.stderr.is_empty());
        serde_json::from_slice(&o.stdout).unwrap()
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}
#[test]
fn cli() {
    let p = Project::new("cli");
    assert_eq!(p.command(&["--version"], true).stdout, b"axioven 1.3.0\n");
    p.command(&["new", "bank"], false);
    assert_eq!(p.command(&["run"], true).stdout, b"Hello, Axioven!\n");
    p.command(&["verify", "--strict"], true);
    p.bank();
    assert_eq!(p.command(&["run"], true).stdout, b"80\n");
    assert_eq!(p.command(&["run", "--engine", "ir"], true).stdout, b"80\n");
    for args in [
        vec!["run", "--engine", "unknown"],
        vec!["run", "--engine", "ir", "--engine", "ir"],
        vec!["check", "--engine", "ir"],
    ] {
        p.command(&args, false);
    }
    assert_eq!(
        p.json(&["check", "--format", "json"], true)["status"],
        "StaticChecked"
    );
    let report = p.json(&["verify", "--format", "json"], true);
    assert_eq!(report["formalVerification"], "Unknown");
    assert_eq!(report["missingProofs"], 4);
    assert_eq!(
        report["requirements"][0]["evidence"][1]["result"],
        "RuntimeEnforced"
    );
    assert_eq!(
        p.json(&["verify", "--strict", "--format", "json"], false)["strictFailed"],
        true
    );
    p.command(&["check", "--strict"], false);
}
#[test]
fn bank_contracts() {
    let p = Project::new("contracts");
    for (file, data, code) in [
        (
            "src/account.axv",
            IMPL.replace("balance - amount", "balance + amount"),
            "R4102",
        ),
        ("src/main.axv", MAIN.replace("100, 20", "100, 200"), "R4101"),
    ] {
        p.bank();
        p.write(file, data);
        p.command(&["check"], true);
        let out = p.command(&["run"], false);
        assert!(out.stdout.is_empty());
        let msg = String::from_utf8(out.stderr).unwrap();
        assert!(
            msg.contains(code)
                && msg.contains("specs/account.spec.axv")
                && msg.contains("withdraw"),
            "{msg}"
        )
    }
}
#[test]
fn diagnostics() {
    let p = Project::new("diagnostics");
    p.bank();
    for (source, code, phase) in [
        (
            IMPL.replace("return", "print(balance); return"),
            "E3001",
            "effect-analysis",
        ),
        (
            IMPL.replace("balance: Int", "balance: String")
                .replace("balance - amount", "amount"),
            "E2104",
            "binding",
        ),
    ] {
        p.write("src/account.axv", source);
        let args = ["check", "--format", "json"];
        let e = p.json(&args, false);
        assert_eq!(e, p.json(&args, false));
        assert_eq!(e["schemaVersion"], 1);
        assert_eq!(e["code"], code);
        assert_eq!(e["phase"], phase);
        assert_eq!(e["location"]["file"], "src/account.axv");
        assert_eq!(e["related"][0]["file"], "specs/account.spec.axv");
        if code == "E3001" {
            assert_eq!(e["details"]["requiredEffect"], "Console.Write")
        }
        assert!(p.command(&["run"], false).stdout.is_empty());
    }
}
#[test]
fn malformed_sources() {
    let p = Project::new("invalid");
    for (data, code) in [
        (&[0xff][..], "E0001"),
        (b"@", "E1001"),
        (b"fn x(", "E1101"),
        (b"fn f()->Int{return 9223372036854775808;}", "E1102"),
    ] {
        p.write("src/main.axv", data);
        assert_eq!(p.json(&["verify", "--format", "json"], false)["code"], code);
    }
}
#[test]
fn nested_sources_and_call_span() {
    let p = Project::new("nested");
    fs::create_dir(p.0.join("bank/src/sub")).unwrap();
    let code = "fn f()->Unit{print(1)    ;}";
    p.write("src/sub/f.axv", code);
    let e = p.json(&["check", "--format", "json"], false);
    assert_eq!(e["location"]["file"], "src/sub/f.axv");
    assert_eq!(e["location"]["end"], code.find("    ").unwrap());
    fs::create_dir(p.0.join("bank/specs/sub")).unwrap();
    p.write(
        "specs/sub/f.spec.axv",
        "spec fn f()->Unit{effects [Console.Write];}",
    );
    p.write("src/sub/f.axv", "implement f()->Unit{print(1);}");
    p.command(&["check"], true);
}

#[test]
fn declarative_transfer_cli() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/transfer");
    let run = |args: &[&str]| {
        Command::new(BIN)
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap()
    };
    let out = run(&["run"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, b"800\n700\n300\n");
    let strict = run(&["verify", "--strict", "--format", "json"]);
    assert_eq!(strict.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&strict.stdout).unwrap();
    assert_eq!(report["strictFailed"], true);
    assert_eq!(report["missingProofs"], 27);
    assert!(
        report["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .any(
                |r| r["condition"] == "sender satisfies SufficientFunds(amount)"
                    && r["specification"]["line"] == 14
            )
    );
}

#[test]
fn command_test_isolated_and_machine_readable() {
    let p = Project::new("examples");
    let args = ["test", "--format", "json"];
    assert_eq!(p.json(&args, false)["total"], 0);
    p.write(
        "src/main.axv",
        "implement Double(x:Int)->Int{print(x);return x*2;} fn main()->Unit{1/0;}",
    );
    let spec = "spec Double
    input
        x: Int
    output
        doubled: Int
    effects
        allow Console.Write

examples Double
    case First
        given
            x = 5
        expect
            doubled = 10
    case Next
        given
            x = 1
        expect
            doubled = 2";
    p.write("specs/double.spec.axv", spec);
    let ok = p.json(&args, true);
    assert_eq!(ok["total"], 2);
    assert_eq!(ok["failed"], 0);
    assert_eq!(ok["cases"][1]["status"], "Tested");
    assert!(p.command(&["run"], false).stdout.is_empty());
    p.write(
        "specs/double.spec.axv",
        spec.replace("doubled = 10", "doubled = 9"),
    );
    p.command(&["check"], true);
    let bad = p.json(&args, false);
    assert_eq!(bad["failed"], 1);
    assert_eq!(bad["cases"][0]["diagnostic"]["code"], "T5002");
    assert_eq!(bad["cases"][1]["status"], "Tested");
    assert!(
        String::from_utf8(p.command(&["test"], false).stdout)
            .unwrap()
            .contains("Failed Double.First")
    );
}

#[test]
fn modular_bank_evidence() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/foundations");
    let invoke = |args: &[&str], code| {
        let out = Command::new(BIN)
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{out:?}");
        out.stdout
    };
    invoke(&["check"], 0);
    assert_eq!(invoke(&["run"], 0), b"1\nsettled\ninsufficient funds\n");
    let cases: Value = serde_json::from_slice(&invoke(&["test", "--format", "json"], 0)).unwrap();
    assert_eq!(cases["total"], 2);
    assert_eq!(cases["failed"], 0);
    assert_eq!(cases["cases"][1]["operation"], "bank.api.Transfer");
    let report: Value =
        serde_json::from_slice(&invoke(&["verify", "--strict", "--format", "json"], 1)).unwrap();
    assert_eq!(report["formalVerification"], "Unknown");
    assert_eq!(report["missingProofs"], 13);
    let req = &report["requirements"][0];
    assert_eq!(req["symbol"], "bank.api.Transfer");
    assert_eq!(req["specification"]["file"], "specs/transfer.spec.axv");
    assert_eq!(req["implementation"]["file"], "src/ledger.axv");
}

#[test]
fn solver_is_opt_in_and_fails_closed() {
    let p = Project::new("solver-options");
    p.bank();
    for args in [
        &["check", "--solver", "z3"][..],
        &["verify", "--solver", "other"],
        &["verify", "--solver"],
        &["verify", "--solver", "z3", "--solver", "z3"],
    ] {
        p.command(args, false);
    }
    let result = Command::new(BIN)
        .current_dir(p.0.join("bank"))
        .env("PATH", p.0.join("missing"))
        .args(["verify", "--solver", "z3", "--format", "json", "--strict"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["solverAvailable"], false);
    assert_eq!(report["missingProofs"], 4);
    assert_eq!(report["formalVerification"], "Unknown");
    assert_eq!(report["strictFailed"], true);
}

#[test]
#[ignore = "requires z3 on PATH, run in the solver CI step"]
fn z3_bank_and_mutations() {
    let p = Project::new("z3-bank");
    p.bank();
    let strict = ["verify", "--solver", "z3", "--strict", "--format", "json"];
    let normal = ["verify", "--solver", "z3", "--format", "json"];
    let r = p.json(&strict, true);
    assert_eq!(r["formalVerification"], "Proven");
    assert_eq!(r["missingProofs"], 0);
    assert_eq!(r["proven"], 4);
    assert_eq!(
        r["requirements"][3]["assumptions"],
        serde_json::json!(["amount > 0", "balance >= amount"])
    );
    assert_eq!(
        r["requirements"][2]["evidence"][1]["result"],
        "RuntimeEnforced"
    );
    p.write(
        "src/account.axv",
        IMPL.replace("balance - amount", "balance + amount"),
    );
    let bad = p.json(&normal, false);
    assert_eq!(bad["formalVerification"], "Violated");
    assert_eq!(bad["strictFailed"], false);
    let req = &bad["requirements"][3];
    assert_eq!(req["implementation"]["file"], "src/account.axv");
    assert_eq!(req["specification"]["file"], "specs/account.spec.axv");
    let w = &req["counterexample"];
    assert_eq!(w["code"], "R4102");
    assert_eq!(w["replayed"], true);
    let amount = w["inputs"]["amount"].as_i64().unwrap();
    let balance = w["inputs"]["balance"].as_i64().unwrap();
    assert!(amount > 0 && balance >= amount);
    assert_eq!(w["result"], balance + amount);
    assert_ne!(w["result"], balance - amount);
    let msg = String::from_utf8(p.command(&["verify", "--solver", "z3"], false).stdout).unwrap();
    assert!(msg.contains("Replayed counterexample") && msg.contains("result = "));
    p.bank();
    p.write("src/main.axv", MAIN.replace("100, 20", "100, 200"));
    let r = p.json(&strict, false);
    let w = &r["requirements"][1]["counterexample"];
    assert_eq!(w["inputs"]["amount"], 200);
    assert_eq!(w["call"]["file"], "src/main.axv");
    assert_eq!(w["code"], "R4101");
    assert_eq!(r["requirements"][3]["formalVerification"], "Proven");
    p.write("src/main.axv", "fn main()->Unit{let a=1; withdraw(10,a);}");
    let r = p.json(&strict, true);
    assert_eq!(r["formalVerification"], "Proven");
    assert_eq!(r["missingProofs"], 0);
    assert_eq!(r["proven"], 4);
    p.write(
        "src/main.axv",
        "fn main()->Unit{for a in [1]{withdraw(10,a);}}",
    );
    let r = p.json(&strict, false);
    assert_eq!(r["formalVerification"], "Unknown");
    assert_eq!(r["missingProofs"], 2);
    assert_eq!(r["proven"], 2);
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_verified_withdrawal_and_credit_overflow() {
    let run = |example: &str, args: &[&str], code: i32| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(example);
        let out = Command::new(BIN)
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{example} {out:?}");
        out.stdout
    };
    let args = ["verify", "--solver", "z3", "--strict", "--format", "json"];
    assert_eq!(
        run("verified", &["run"], 0),
        b"80.25\n80.25\n80.00\n5.25\n80.00\n9223372036854.77\n"
    );
    let r: Value = serde_json::from_slice(&run("verified", &args, 0)).unwrap();
    assert_eq!(r["formalVerification"], "Proven");
    assert_eq!(r["proven"], 19);
    assert_eq!(r["missingProofs"], 0);
    for kind in ["constraint", "invariant", "requires", "ensures"] {
        assert!(
            r["requirements"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["kind"] == kind && row["formalVerification"] == "Proven")
        );
    }
    for example in ["foundations", "payments"] {
        let r: Value = serde_json::from_slice(&run(example, &args, 1)).unwrap();
        assert_eq!(r["formalVerification"], "Violated");
        if example == "foundations" {
            let rows = r["requirements"].as_array().unwrap();
            let steps: Vec<_> = rows
                .iter()
                .filter(|row| row["kind"] == "transitionSite")
                .collect();
            assert_eq!(steps.len(), 2);
            assert!(
                steps
                    .iter()
                    .all(|row| row["formalVerification"] == "Proven"
                        && row["caller"] == "app.submit")
            );
            for edge in rows.iter().filter(|row| row["kind"] == "transition") {
                if edge["to"] == "Declined" {
                    assert_eq!(edge["formalVerification"], "Unknown");
                } else {
                    assert_eq!(edge["transitionWitness"]["caller"], "app.submit");
                }
            }
        }
        let row = r["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["condition"] == "receiver.balance increases by amount")
            .unwrap();
        let w = &row["counterexample"];
        assert_eq!(w["code"], "R4001", "{row}");
        assert_eq!(w["replayed"], true);
        assert!(w["inputs"]["receiver"]["balance"].is_string());
        assert_eq!(w["trap"]["message"], "Decimal overflow");
        assert_eq!(w["trap"]["location"]["file"], row["implementation"]["file"]);
        assert!(
            row["assumptions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s.as_str().unwrap().contains("sender.id = receiver.id"))
        );
    }
}

fn verified_project(name: &str) -> (Project, PathBuf) {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/verified");
    let p = Project::new(name);
    for folder in ["src", "specs"] {
        for entry in fs::read_dir(source.join(folder)).unwrap() {
            let file = entry.unwrap().path();
            p.write(
                file.strip_prefix(&source).unwrap().to_str().unwrap(),
                fs::read(&file).unwrap(),
            );
        }
    }
    (p, source)
}

#[test]
fn protected_values_are_checked_before_execution_and_omitted_from_evidence() {
    let p = Project::new("protected");
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/protected");
    for path in [
        "specs/architecture.spec.axv",
        "src/console.axv",
        "specs/request.spec.axv",
        "specs/cases.spec.axv",
        "src/request.axv",
        "src/main.axv",
    ] {
        p.write(path, fs::read(source.join(path)).unwrap());
    }
    let checked = p.json(&["check", "--format", "json"], true);
    let report = p.json(&["verify", "--strict", "--format", "json"], false);
    assert_eq!(report["protectedValues"], checked["protectedValues"]);
    let grant = &checked["architecture"]["grants"][0];
    assert_eq!(grant["type"], "ConsoleWriter");
    assert_eq!(
        grant["specification"]["file"],
        "specs/architecture.spec.axv"
    );
    assert_eq!(report["architecture"], checked["architecture"]);
    assert_eq!(report["protectedValues"]["status"], "StaticChecked");
    assert_eq!(report["formalVerification"], "Unknown");
    assert_eq!(report["missingProofs"], 1);
    let cases = p.json(&["test", "--format", "json"], true);
    assert_eq!(cases["total"], 1);
    assert_eq!(p.command(&["run"], true).stdout, b"42\n");
    let path = "src/main.axv";
    let main = fs::read_to_string(source.join(path)).unwrap();
    p.write(
        path,
        main.replace("RequestId(forward(request))", "forward(request)"),
    );
    let e = p.json(&["check", "--format", "json"], false);
    assert_eq!(e["code"], "E3101");
    assert_eq!(e["related"][0]["file"], "src/console.axv");
    let failed = p.command(&["run"], false);
    assert!(failed.stdout.is_empty());
    assert!(
        !String::from_utf8(failed.stderr)
            .unwrap()
            .contains("fixture-only")
    );
    for result in [&checked, &report, &cases, &e] {
        assert!(!result.to_string().contains("fixture-only"));
    }
    p.write(path, main);
    let console = "src/console.axv";
    p.write(
        console,
        fs::read_to_string(source.join(console))
            .unwrap()
            .replace("print(out, value)", "print(value)"),
    );
    let missing = p.json(&["check", "--format", "json"], false);
    assert_eq!(missing["code"], "E3201");
    assert_eq!(&missing["related"][0], &grant["specification"]);
}

#[test]
fn architecture_evidence_and_diagnostics_across_commands() {
    let (p, source) = verified_project("architecture");
    let check = p.json(&["check", "--format", "json"], true);
    let a = &check["architecture"];
    assert_eq!(a["name"], "Banking");
    assert_eq!(a["layers"].as_array().unwrap().len(), 5);
    assert_eq!(a["edges"].as_array().unwrap().len(), 8);
    assert_eq!(a["bindings"].as_array().unwrap().len(), 2);
    let report = p.json(&["verify", "--format", "json"], true);
    assert_eq!(&report["architecture"], a);
    assert_eq!(report["formalVerification"], "Unknown");
    assert_eq!(report["missingProofs"], 19);
    for cmd in ["check", "verify"] {
        assert!(
            String::from_utf8(p.command(&[cmd], true).stdout)
                .unwrap()
                .contains("Architecture Banking passed")
        );
    }
    let policy = "specs/architecture.spec.axv";
    let rules = fs::read_to_string(source.join(policy)).unwrap();
    p.write(
        policy,
        rules.replace("Contracts, Domain, Ledger", "Contracts, Domain"),
    );
    for cmd in ["check", "test", "verify"] {
        let e = p.json(&[cmd, "--format", "json"], false);
        assert_eq!(e["code"], "E2602");
        assert_eq!(e["location"]["file"], policy);
        assert_eq!(e["details"]["edgeKind"], "composition");
        assert_eq!(
            e["details"]["path"],
            serde_json::json!(["app", "bank.ledger"])
        );
    }
    let failed = p.command(&["run"], false);
    assert!(failed.stdout.is_empty());
    assert!(
        String::from_utf8(failed.stderr)
            .unwrap()
            .contains("app -> bank.ledger")
    );
    p.write(
        policy,
        rules.replace(
            "bank.api.Withdraw to bank.ledger",
            "bank.api.Withdraw to app",
        ),
    );
    let e = p.json(&["check", "--format", "json"], false);
    assert_eq!(e["code"], "E2604");
    assert_eq!(e["location"]["file"], "src/ledger.axv");
    assert_eq!(e["related"][0]["file"], policy);
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_transfer_capacity_and_conservation_mutations() {
    let (p, source) = verified_project("capacity-mutations");
    let test = p.json(&["test", "--format", "json"], true);
    assert_eq!(test["total"], 2);
    assert_eq!(test["failed"], 0);
    let args = ["verify", "--solver", "z3", "--strict", "--format", "json"];
    let good = p.json(&args, true);
    assert_eq!(good["architecture"]["status"], "StaticChecked");
    assert_eq!(good["proven"], 19);
    assert_eq!(good["missingProofs"], 0);
    let client = fs::read_to_string(source.join("src/client.axv")).unwrap();
    p.write(
        "src/client.axv",
        client.replace(" || amount > limit - receiver.balance", ""),
    );
    let bad = p.json(&args, false);
    let requirement = |r: &Value, condition: &str| {
        r["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["condition"] == condition)
            .unwrap()
            .clone()
    };
    let entry = requirement(
        &bad,
        "amount must not exceed receiverLimit - receiver.balance",
    );
    let w = &entry["counterexample"];
    assert_eq!(w["code"], "R4101", "{entry}");
    assert_eq!(w["caller"], "app.tryTransfer");
    assert_eq!(w["inputs"]["receiverLimit"], w["callerInputs"]["limit"]);
    assert_eq!(w["inputs"]["amount"], w["callerInputs"]["amount"]);
    assert_eq!(w["call"]["file"], "src/client.axv");
    assert_eq!(
        requirement(&bad, "receiver.balance increases by amount")["formalVerification"],
        "Proven"
    );
    p.write("src/client.axv", client);
    let implementation = fs::read_to_string(source.join("src/transfer.axv")).unwrap();
    p.write(
        "src/transfer.axv",
        implementation.replace("receiver.balance + amount", "receiver.balance"),
    );
    let bad = p.json(&args, false);
    for clause in [
        "receiver.balance increases by amount",
        "sender.balance - receipt.sender.balance = receipt.receiver.balance - receiver.balance",
    ] {
        let row = requirement(&bad, clause);
        let w = &row["counterexample"];
        assert_eq!(w["code"], "R4102", "{row}");
        assert_eq!(w["inputs"]["receiver"], w["result"]["receiver"]);
        assert_eq!(w["replayed"], true);
    }
    let test = p.json(&["test", "--format", "json"], false);
    assert_eq!(test["failed"], 1);
}

fn rejection_project(name: &str) -> Project {
    let p = Project::new(name);
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/rejections");
    for relative in [
        "specs/accounts.spec.axv",
        "specs/cases.spec.axv",
        "specs/transfer.spec.axv",
        "src/main.axv",
        "src/transfer.axv",
    ] {
        p.write(relative, fs::read(source.join(relative)).unwrap());
    }
    p
}

#[test]
fn rejection_fixtures_and_offline_evidence() {
    let p = rejection_project("rejections-offline");
    assert_eq!(
        p.command(&["run"], true).stdout,
        b"TransferError.CreditLimitExceeded\n"
    );
    let cases = p.json(&["test", "--format", "json"], true);
    assert_eq!(cases["total"], 6);
    assert_eq!(cases["failed"], 0);
    let offline = p.json(&["verify", "--strict", "--format", "json"], false);
    assert_eq!(offline["formalVerification"], "Unknown");
    assert_eq!(offline["missingProofs"], 15);
    assert_eq!(offline["solverAvailable"], false);
    assert!(
        offline["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["selectionWitness"].is_null())
    );
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_transfer_rejections_and_mutations() {
    let p = rejection_project("rejections-z3");
    let strict = ["verify", "--solver", "z3", "--strict", "--format", "json"];
    let normal = ["verify", "--solver", "z3", "--format", "json"];
    let report = p.json(&strict, true);
    assert_eq!(report["formalVerification"], "Proven");
    assert_eq!(report["proven"], 15);
    assert_eq!(report["missingProofs"], 0);
    let rows = report["requirements"].as_array().unwrap();
    let guards = rows
        .iter()
        .filter(|r| r["kind"] == "reject")
        .collect::<Vec<_>>();
    assert_eq!(guards.len(), 5);
    for (i, row) in guards.iter().enumerate() {
        assert_eq!(row["selectionWitness"]["guardIndex"], i + 1);
        assert_eq!(row["selectionWitness"]["reason"], row["reason"]);
        assert_eq!(row["selectionWitness"]["replayed"], true);
        assert_eq!(row["implementation"]["file"], "src/transfer.axv");
        assert_eq!(row["reasonLocation"]["file"], "specs/transfer.spec.axv");
        assert_eq!(row["formalVerification"], "Proven");
        assert_eq!(row["selectionWitness"]["guard"], row["specification"]);
    }
    assert_eq!(
        rows.iter()
            .filter(|r| r["kind"] == "unchanged" && r["evidence"][1]["result"] == "StaticChecked")
            .count(),
        2
    );
    let original = include_str!("../../../examples/rejections/specs/transfer.spec.axv");
    let path = "specs/transfer.spec.axv";
    let above = "        when receiver.balance > limit\n            AlreadyAboveLimit\n";
    let exceeds =
        "        when amount > limit - receiver.balance\n            CreditLimitExceeded\n";
    p.write(
        path,
        original.replace(&format!("{above}{exceeds}"), &format!("{exceeds}{above}")),
    );
    let broken = p.json(&normal, false);
    let row = broken["requirements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["reason"] == "CreditLimitExceeded")
        .unwrap();
    assert_eq!(row["counterexample"]["code"], "R4105");
    assert_eq!(row["counterexample"]["guardIndex"], 4);
    assert_eq!(
        row["counterexample"]["trap"]["location"]["file"],
        "specs/accounts.spec.axv"
    );
    assert_eq!(row["counterexample"]["guard"]["file"], path);
    assert_eq!(broken["strictFailed"], false);
    let failed = p.json(&["test", "--format", "json"], false);
    assert_eq!(failed["failed"], 1);

    // An overly broad rejection leaves a concrete counterexample to TransferBlocked.
    p.write(
        path,
        original.replace(
            "amount > limit - receiver.balance",
            "amount >= limit - receiver.balance",
        ),
    );
    let bad = p.json(&strict, false);
    let row = bad["requirements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "failure")
        .unwrap();
    assert_eq!(row["counterexample"]["code"], "R4104", "{row}");
    assert_eq!(row["counterexample"]["reason"], "CreditLimitExceeded");
    assert_eq!(
        row["counterexample"]["trap"]["related"][0],
        row["counterexample"]["guard"]
    );
    let msg = String::from_utf8(p.command(&["verify", "--solver", "z3"], false).stdout).unwrap();
    assert!(
        msg.contains("first match 5 — CreditLimitExceeded") && msg.contains("R4104"),
        "{msg}"
    );
    assert_eq!(p.json(&["test", "--format", "json"], false)["failed"], 1);

    p.write(
        path,
        original.replace("when amount is zero", "when amount is non-negative"),
    );
    let unknown = p.json(&strict, false);
    assert_eq!(unknown["strictFailed"], true);
    assert_eq!(
        unknown["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["reason"] == "SameAccount")
            .unwrap()["formalVerification"],
        "Unknown"
    );
}

fn lifecycle_project(name: &str) -> Project {
    let p = Project::new(name);
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/lifecycle");
    for relative in [
        "specs/payment.spec.axv",
        "specs/cases.spec.axv",
        "src/payment.axv",
        "src/main.axv",
    ] {
        p.write(relative, fs::read(source.join(relative)).unwrap());
    }
    p
}

#[test]
fn lifecycle_cases_and_offline_evidence() {
    let p = lifecycle_project("lifecycle-offline");
    assert_eq!(p.command(&["run"], true).stdout,
        b"bank.payments.Payment.Settled\nAccepted(bank.payments.Payment.Declined)\nRejected(bank.payments.SettleError.NotApproved)\n");
    let cases = p.json(&["test", "--format", "json"], true);
    assert_eq!(cases["total"], 8);
    assert_eq!(cases["failed"], 0);
    let r = p.json(&["verify", "--strict", "--format", "json"], false);
    assert_eq!(r["missingProofs"], 10);
    assert_eq!(r["formalVerification"], "Unknown");
    let out = Command::new(BIN)
        .current_dir(p.0.join("bank"))
        .env("PATH", p.0.join("empty"))
        .args(["verify", "--strict", "--solver", "z3", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let r: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(r["solverAvailable"], false);
    assert_eq!(r["missingProofs"], 13);
    assert_eq!(r["proven"], 0);
    assert!(
        r["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["transitionWitness"].is_null())
    );
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_lifecycle_strict_coverage_and_illegal_dispatch() {
    let p = lifecycle_project("lifecycle-z3");
    let strict = ["verify", "--solver", "z3", "--strict", "--format", "json"];
    let normal = ["verify", "--solver", "z3", "--format", "json"];
    let r = p.json(&strict, true);
    assert_eq!(r["proven"], 13);
    assert_eq!(r["missingProofs"], 0);
    assert_eq!(r["formalVerification"], "Proven");
    let rows = r["requirements"].as_array().unwrap();
    let edges: Vec<_> = rows
        .iter()
        .filter(|row| row["kind"] == "transition")
        .collect();
    assert_eq!(edges.len(), 3);
    for edge in edges {
        let w = &edge["transitionWitness"];
        assert_eq!(edge["from"], w["from"]);
        assert_eq!(edge["to"], w["to"]);
        assert_eq!(w["replayed"], true);
        assert_eq!(edge["specification"]["file"], "specs/payment.spec.axv");
        assert_eq!(edge["implementation"]["file"], "src/payment.axv");
        assert_eq!(w["callerInputs"]["payment"], w["inputs"]["state"]);
        assert!(edge["counterexample"].is_null());
    }
    assert_eq!(
        rows.iter()
            .filter(|row| row["kind"] == "transitionSite")
            .count(),
        3
    );
    let msg = String::from_utf8(
        p.command(&["verify", "--solver", "z3", "--strict"], true)
            .stdout,
    )
    .unwrap();
    assert!(
        msg.contains("replayed Approved -> Settled in bank.payments.Settle"),
        "{msg}"
    );

    let spec = include_str!("../../../examples/lifecycle/specs/payment.spec.axv");
    let path = "specs/payment.spec.axv";
    // Declining a submission follows the graph but breaks Approve's contract.
    let implementation = include_str!("../../../examples/lifecycle/src/payment.axv");
    p.write(
        "src/payment.axv",
        implementation.replace(
            "transition(payment, Approved)",
            "transition(payment, Declined)",
        ),
    );
    let wrong = p.json(&normal, false);
    let rows = wrong["requirements"].as_array().unwrap();
    assert!(
        rows.iter()
            .filter(|row| row["kind"] == "transitionSite")
            .all(|row| row["formalVerification"] == "Proven")
    );
    let clause = rows
        .iter()
        .find(|row| row["requirementId"] == "bank.payments.Approve.1")
        .unwrap();
    assert_eq!(clause["counterexample"]["code"], "R4102");
    assert_eq!(
        clause["counterexample"]["result"],
        "bank.payments.Payment.Declined"
    );
    p.write("src/payment.axv", implementation);
    p.write(
        path,
        spec.replace(
            "        Approved -> Settled",
            "        Approved -> Settled\n        Approved -> Declined",
        ),
    );
    let unused = p.json(&strict, false);
    assert_eq!(unused["formalVerification"], "Unknown");
    assert_eq!(unused["missingProofs"], 1);
    assert_eq!(unused["violated"], 0);
    assert_eq!(p.json(&normal, true)["strictFailed"], false);

    // All three declared edges still have witnesses, but some non-approved
    // inputs now reach the settlement transition.
    p.write(
        path,
        spec.replace(
            "when payment is not ReadyForSettlement",
            "when payment is in state Settled",
        ),
    );
    let broken = p.json(&normal, false);
    assert_eq!(broken["formalVerification"], "Violated");
    assert_eq!(broken["strictFailed"], false);
    assert_eq!(broken["violated"], 2);
    let rows = broken["requirements"].as_array().unwrap();
    assert!(
        rows.iter()
            .filter(|r| r["kind"] == "transition")
            .all(|r| r["formalVerification"] == "Proven")
    );
    for kind in ["ensures", "transitionSite"] {
        let row = rows
            .iter()
            .find(|r| r["kind"] == kind && r["formalVerification"] == "Violated")
            .unwrap();
        let w = &row["counterexample"];
        assert_eq!(w["code"], "R4201");
        assert_eq!(w["trap"]["details"]["to"], "Settled");
        assert_ne!(w["trap"]["details"]["from"], "Approved");
        assert_eq!(w["trap"]["location"]["file"], "src/payment.axv");
        assert_eq!(w["replayed"], true);
        assert_eq!(row["specification"]["file"], path);
    }
    let msg = String::from_utf8(p.command(&["verify", "--solver", "z3"], false).stdout).unwrap();
    assert!(
        msg.contains("Forbidden transition") && msg.contains("R4201"),
        "{msg}"
    );
    assert!(
        p.json(&["test", "--format", "json"], false)["failed"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert!(
        String::from_utf8(p.command(&["run"], false).stderr)
            .unwrap()
            .contains("R4201")
    );
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_batch_invariants_and_false_results() {
    let p = Project::new("batch-z3");
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/batch");
    for relative in [
        "specs/batch.spec.axv",
        "specs/cases.spec.axv",
        "src/batch.axv",
        "src/main.axv",
    ] {
        p.write(relative, fs::read(source.join(relative)).unwrap());
    }
    let strict = ["verify", "--solver", "z3", "--strict", "--format", "json"];
    assert_eq!(p.command(&["run"], true).stdout, b"2\n");
    let cases = p.json(&["test", "--format", "json"], true);
    assert_eq!(cases["total"], 5);
    assert_eq!(cases["failed"], 0);
    let r = p.json(&strict, true);
    assert_eq!(r["missingProofs"], 0);
    assert_eq!(r["proven"], 10);
    let rows = r["requirements"].as_array().unwrap();
    assert_eq!(
        rows.iter()
            .filter(|row| row["kind"] == "loopInvariant")
            .count(),
        3
    );
    assert_eq!(
        rows.iter()
            .filter(|row| row["kind"] == "loopProgress")
            .count(),
        1
    );
    let code = include_str!("../../../examples/batch/src/batch.axv");
    p.write(
        "src/batch.axv",
        code.replace("i <= len(amounts)", "i < len(amounts)"),
    );
    let r = p.json(&strict, false);
    let row = r["requirements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["condition"] == "i < len(amounts)")
        .unwrap();
    let w = &row["counterexample"];
    assert_eq!(w["code"], "R4301", "{r}");
    assert_eq!(w["replayed"], true);
    assert_eq!(w["index"], w["length"]);
    assert_eq!(w["trap"]["location"], row["specification"]);
    assert_eq!(w["trap"]["related"][0], row["implementation"]);
    let msg = String::from_utf8(p.command(&["verify", "--solver", "z3"], false).stdout).unwrap();
    assert!(
        msg.contains("R4301") && msg.contains("Loop position"),
        "{msg}"
    );
    assert!(
        p.json(&["test", "--format", "json"], false)["failed"]
            .as_u64()
            .unwrap()
            >= 2
    );
    p.write("src/batch.axv", code.replace("return i;", "return i - 1;"));
    let r = p.json(&strict, false);
    let w = &r["requirements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["condition"] == "count is non-negative")
        .unwrap()["counterexample"];
    assert_eq!(w["code"], "R4102", "{r}");
    assert_eq!(w["result"], -1);
    assert!(w["inputs"]["amounts"][0].is_string());

    for (mutation, exact_limit) in [
        (
            format!("{}{{return 0;}}", code.split_once('{').unwrap().0),
            false,
        ),
        (code.replace("amount > limit", "amount >= limit"), true),
    ] {
        p.write("src/batch.axv", mutation);
        let r = p.json(&strict, false);
        assert_eq!(r["violated"], 1, "{r}");
        let rows = r["requirements"].as_array().unwrap();
        let row = rows
            .iter()
            .find(|r| r["formalVerification"] == "Violated")
            .unwrap();
        assert_eq!(
            row["condition"],
            "count is the number of leading amounts satisfying Payable(limit)"
        );
        let w = &row["counterexample"];
        assert_eq!(w["code"], "R4102");
        assert_eq!(w["replayed"], true);
        let at = w["result"].as_u64().unwrap() as usize;
        let item = &w["inputs"]["amounts"][at];
        assert!(item.is_string() && item != "0.00");
        if exact_limit {
            assert_eq!(item, &w["inputs"]["limit"]);
        } else {
            assert_eq!(at, 0);
            assert_eq!(p.json(&["test", "--format", "json"], false)["failed"], 3);
        }
    }
}

#[test]
fn format_check_preflight_and_write() {
    let p = Project::new("fmt");
    p.bank();
    let main = "fn main()->Unit effects[Console.Write]{print(withdraw(100,20));}";
    let spec = SPEC.replace("balance: Int", "balance:Int");
    p.write("src/main.axv", main);
    p.write("specs/account.spec.axv", &spec);
    let read = |path: &str| fs::read_to_string(p.0.join("bank").join(path)).unwrap();
    let args = ["fmt", "--check", "--format", "json"];
    let result = p.json(&args, false);
    assert_eq!(result["status"], "WouldFormat");
    assert_eq!(
        result["files"],
        serde_json::json!(["specs/account.spec.axv", "src/main.axv"])
    );
    assert_eq!(read("src/main.axv"), main);
    p.write("src/main.axv", "@");
    assert_eq!(p.json(&["fmt", "--format", "json"], false)["code"], "E1001");
    assert_eq!(read("specs/account.spec.axv"), spec);
    p.write("src/main.axv", main);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = p.0.join("bank/src/main.axv");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
        p.command(&["fmt"], false);
        assert_eq!(read("specs/account.spec.axv"), spec);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        assert_eq!(
            p.json(&["fmt", "--format", "json"], true)["status"],
            "Formatted"
        );
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o640
        );
    }
    p.command(&["fmt"], true);
    assert_eq!(p.json(&args, true)["status"], "Clean");
    assert_eq!(read("specs/account.spec.axv"), SPEC);
    assert_eq!(p.command(&["run"], true).stdout, b"80\n");
    p.command(&["fmt", "--check", "--check"], false);
}

#[test]
fn public_reference_matches_offline_rules_and_skips_execution() {
    let p = Project::new("reference");
    p.bank();
    p.write(
        "src/main.axv",
        "fn hidden()->Int{return 11;} fn main()->Unit{1/0;}",
    );
    let doc = p.json(&["doc", "--format", "json"], true);
    assert_eq!(doc["declarations"].as_array().unwrap().len(), 1);
    let entry = &doc["declarations"][0];
    assert_eq!(
        entry["signature"],
        "withdraw(balance: Int, amount: Int) -> Int"
    );
    assert_eq!(entry["location"]["file"], "specs/account.spec.axv");
    let offline = p.json(&["verify", "--format", "json"], true);
    assert_eq!(entry["clauses"].as_array().unwrap().len(), 4);
    for (i, c) in entry["clauses"].as_array().unwrap().iter().enumerate() {
        let row = &offline["requirements"][i];
        assert_eq!(c["id"], row["requirementId"]);
        assert_eq!(c["text"], row["condition"]);
        assert_eq!(c["location"], row["specification"]);
    }
    let markdown = String::from_utf8(p.command(&["doc"], true).stdout).unwrap();
    assert!(markdown.contains("result == balance - amount"));
    assert!(!markdown.contains("hidden") && !markdown.contains("Proven"));
    p.write("src/main.axv", "@");
    assert_eq!(
        p.json(&["doc", "--format", "json"], false),
        p.json(&["check", "--format", "json"], false)
    );
}

#[test]
fn domain_reference_preserves_concepts_effects_and_private_data() {
    let reference = |name: &str| {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(name);
        let output = Command::new(BIN)
            .current_dir(base)
            .args(["doc", "--format", "json"])
            .output()
            .unwrap();
        assert!(output.status.success());
        let doc: Value = serde_json::from_slice(&output.stdout).unwrap();
        doc["declarations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| (e["name"].as_str().unwrap().to_owned(), e.clone()))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let project = reference("verified");
    assert_eq!(
        project["bank.domain.Money"]["signature"],
        "bank.domain.Money based on Decimal"
    );
    assert_eq!(
        project["bank.domain.CanWithdraw"]["clauses"][1]["text"],
        "amount must not exceed balance - reserve"
    );
    assert_eq!(
        project["bank.api.Transfer"]["examples"][0]["name"],
        "LastCentFits"
    );
    assert_eq!(
        reference("transfer")["Account"]["clauses"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        reference("packages")["bank.ledger.available"]["package"],
        "ledger"
    );
    let protected = reference("protected");
    assert_eq!(
        protected["ui.console.display"]["effects"][0],
        "Console.Write"
    );
    assert!(!protected.contains_key("app.forward"));
    assert!(
        !serde_json::to_string(&protected)
            .unwrap()
            .contains("fixture-only")
    );
    let payments = reference("payments");
    let rules = payments["Transfer"]["clauses"].as_array().unwrap();
    assert!(
        rules
            .iter()
            .any(|r| r["reason"] == "InsufficientFunds"
                && r["text"] == "when sender.balance < amount")
    );
    assert!(
        reference("lifecycle")["bank.payments.Payment"]["signature"]
            .as_str()
            .unwrap()
            .contains("starts at Submitted")
    );
}

#[path = "cli/translation.rs"]
mod translation;
