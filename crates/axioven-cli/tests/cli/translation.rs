use super::{BIN, Command, Project, SPEC, Value, fs};
use serde_json::json;
use std::{io::Write, process::Stdio};

const MARKDOWN: &str = "# Снятие\n## Назначение\nПолучить наличные.\n## Поведение\nВернуть остаток.\n## Логика\nСумма положительна и не больше остатка.\n## Критерии приёмки\nИз 100 снять 20, останется 80.\n";
const TRANS: &[&str] = &["spec", "translate", "account", "--stdin"];
const PROMPT: &[&str] = &["spec", "translate", "account", "--prompt"];

fn input(p: &Project, args: &[&str], data: &Value, ok: bool) -> Value {
    let mut child = Command::new(BIN)
        .current_dir(p.0.join("bank"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child
        .stdin
        .take()
        .unwrap()
        .write_all(data.to_string().as_bytes());
    let o = child.wait_with_output().unwrap();
    assert_eq!(o.status.success(), ok, "{args:?} {o:?}");
    assert!(o.stderr.is_empty(), "{o:?}");
    serde_json::from_slice(&o.stdout).unwrap()
}

fn reply(p: &Project, contract: &str) -> Value {
    let prompt = p.json(PROMPT, true);
    assert_eq!(prompt["markdown"], MARKDOWN);
    json!({"sourceDigest":prompt["sourceDigest"],"contract":contract,"assumptions":["Целые единицы"],"questions":[]})
}

#[test]
fn translation_before_code_checks_predicates_and_requires_review() {
    let p = Project::new("translation-first");
    p.write("specs/account.spec.md", MARKDOWN);
    fs::remove_dir_all(p.0.join("bank/src")).unwrap();
    let invalid = reply(&p, "spec fn bad()->Int{ensures 42;}");
    let error = input(&p, TRANS, &invalid, false);
    assert_eq!(error["code"], "E2003");
    assert_eq!(error["location"]["file"], "specs/account.spec.axv");
    assert_eq!(error["rejectedTranslation"], invalid);
    assert!(error.get("reviewDigest").is_none());
    input(&p, &["spec", "approve", "account", "null"], &error, false);
    for bad in [
        "// comment",
        "implement bad()->Int{return 1;}",
        "spec fn bad()->Int{effects [Unknown];}",
    ] {
        input(&p, TRANS, &reply(&p, bad), false);
    }
    let report = input(&p, TRANS, &reply(&p, SPEC), true);
    assert_eq!(report["status"], "PendingOwnerReview");
    assert_eq!(report["missingImplementations"], json!(["withdraw"]));
    assert_eq!(report["translation"]["contract"], SPEC);
    assert!(!p.0.join("bank/specs/account.spec.axv").exists());
    let digest = report["reviewDigest"].as_str().unwrap();
    let approve = ["spec", "approve", "account", digest];
    input(&p, &["spec", "approve", "account", "yes"], &report, false);
    let mut changed = report.clone();
    changed["translation"]["contract"] = json!(SPEC.replace(">= 0", "> 0"));
    input(&p, &approve, &changed, false);
    assert!(!p.0.join("bank/specs/account.spec.axv").exists());
    assert_eq!(input(&p, &approve, &report, true)["status"], "Applied");
    assert_eq!(
        fs::read_to_string(p.0.join("bank/specs/account.spec.axv")).unwrap(),
        SPEC
    );
    fs::create_dir(p.0.join("bank/src")).unwrap();
    assert_eq!(
        p.json(&["check", "--format", "json"], false)["code"],
        "E2103"
    );
    input(&p, &approve, &report, false);
}

#[test]
fn translation_preserves_existing_sources_and_rejects_stale_reviews() {
    let p = Project::new("translation-existing");
    p.bank();
    p.write("specs/account.spec.md", MARKDOWN);
    let prompt = p.json(PROMPT, true);
    assert_eq!(prompt["existingContract"], SPEC);
    assert!(!prompt.to_string().contains("implement withdraw"));
    let candidate = SPEC.replace("amount > 0", "amount >= 1");
    let response = reply(&p, &candidate);
    let report = input(&p, TRANS, &response, true);
    assert_eq!(report["missingImplementations"], json!([]));
    let approve = [
        "spec",
        "approve",
        "account",
        report["reviewDigest"].as_str().unwrap(),
    ];
    for field in ["target", "status", "missingImplementations", "reviewDigest"] {
        let mut bad = report.clone();
        bad[field] = json!("changed");
        input(&p, &approve, &bad, false);
    }
    p.write("specs/account.spec.md", format!("{MARKDOWN}\n"));
    input(&p, TRANS, &response, false);
    input(&p, &approve, &report, false);
    p.write("specs/account.spec.md", MARKDOWN);
    p.write("src/main.axv", "// new code");
    input(&p, &approve, &report, false);
    p.write("src/main.axv", super::MAIN);
    assert_eq!(
        fs::read_to_string(p.0.join("bank/specs/account.spec.axv")).unwrap(),
        SPEC
    );
    input(&p, &approve, &report, true);
    assert_eq!(
        fs::read_to_string(p.0.join("bank/specs/account.spec.axv")).unwrap(),
        candidate
    );
    p.command(&["check"], true);
}

#[test]
fn translation_questions_and_malformed_replies_never_apply() {
    let p = Project::new("translation-malformed");
    p.write("specs/account.spec.md", "# incomplete");
    assert_eq!(p.json(PROMPT, false)["code"], "E6501");
    p.write("specs/account.spec.md", MARKDOWN);
    let mut r = reply(&p, "");
    input(&p, TRANS, &r, false);
    r["questions"] = json!(["Как округлять сумму?"]);
    let report = input(&p, TRANS, &r, true);
    assert_eq!(report["status"], "NeedsClarification");
    assert!(report["reviewDigest"].is_null());
    input(&p, &["spec", "approve", "account", "null"], &report, false);
    r["target"] = json!("../src/main.axv");
    input(&p, TRANS, &r, false);
    input(&p, TRANS, &json!([123, "", [], []]), false);
    input(&p, TRANS, &json!("x".repeat(1024 * 1024 + 1)), false);
    p.json(&["spec", "translate", "../account", "--prompt"], false);
    p.json(&["spec", "translate", "account"], false);
    assert!(!p.0.join("bank/specs/account.spec.axv").exists());
}

const TRANSFER: &str = include_str!("../../../../docs/reference/translation/transfer.spec.axv");
const STORY: &str = include_str!("../../../../examples/rejections/specs/transfer.spec.md");

#[test]
fn translation_bank_acceptance_cases_from_a_single_document() {
    let p = Project::new("translation-bank");
    let bank = p.0.join("bank");
    fs::remove_dir_all(bank.join("src")).unwrap();
    fs::create_dir(bank.join("specs/billing")).unwrap();
    p.write("specs/billing/transfer.spec.md", STORY);
    let name = "billing/transfer";
    let prompt = p.json(&["spec", "translate", name, "--prompt"], true);
    assert_eq!(prompt["markdown"], STORY);
    assert!(prompt["existingContract"].is_null());
    let reply = json!({"sourceDigest":prompt["sourceDigest"],"contract":TRANSFER,"assumptions":["Одна валюта"],"questions":[]});
    let translate = ["spec", "translate", name, "--stdin"];
    let mut broken = reply.clone();
    broken["contract"] =
        json!(TRANSFER.replace("rejection is InvalidAmount", "rejection is UnknownReason"));
    input(&p, &translate, &broken, false);
    let report = input(&p, &translate, &reply, true);
    assert_eq!(report["missingImplementations"], json!(["Transfer"]));
    let review = ["spec", "review", name, "--format", "json"];
    assert_eq!(input(&p, &review, &report, true), report);
    let mut tampered = report.clone();
    tampered["translation"]["assumptions"] = json!([]);
    input(&p, &review, &tampered, false);
    assert!(!bank.join("specs/billing/transfer.spec.axv").exists());
    let approve = [
        "spec",
        "approve",
        name,
        report["reviewDigest"].as_str().unwrap(),
    ];
    input(&p, &approve, &report, true);
    fs::create_dir(bank.join("src")).unwrap();
    p.write(
        "src/transfer.axv",
        include_str!("../../../../examples/rejections/src/transfer.axv"),
    );
    p.command(&["check", "--with-markdown"], true);
    let result = p.command(&["test"], true);
    let text = String::from_utf8(result.stdout).unwrap();
    for case in ["ReachLimit", "OneCentOver", "ZeroBeforeSameAccount"] {
        assert!(text.contains(case), "{text}");
    }
}

#[test]
fn translation_context_is_opt_in_and_the_prompt_example_type_checks() {
    let p = Project::new("translation-context");
    let english = include_str!("../../../../examples/verified/specs/transfer.spec.md");
    let accounts = include_str!("../../../../examples/rejections/specs/accounts.spec.axv");
    p.write("specs/account.spec.md", english);
    let prompt = p.json(PROMPT, true);
    assert_eq!(prompt["markdown"], english);
    let example = prompt["instructions"]
        .as_str()
        .unwrap()
        .split_once("\nvalue Money\n")
        .unwrap()
        .1;
    let response = json!({"sourceDigest":prompt["sourceDigest"],"contract":format!("value Money\n{example}"),"questions":[],"assumptions":[]});
    let report = input(&p, TRANS, &response, true);
    assert_eq!(report["missingImplementations"], json!(["Debit"]));
    p.write("specs/accounts.spec.axv", accounts);
    p.write("specs/hidden.spec.axv", "// confidential");
    assert_eq!(p.json(PROMPT, true)["context"], json!({}));
    let args = [
        "spec",
        "translate",
        "account",
        "--prompt",
        "--include",
        "accounts",
    ];
    let with = p.json(&args, true);
    assert_eq!(with["context"], json!({"specs/accounts.spec.axv":accounts}));
    assert!(!with.to_string().contains("confidential"));
    for name in ["../accounts", "unknown", "/absolute"] {
        p.json(
            &[
                "spec",
                "translate",
                "account",
                "--prompt",
                "--include",
                name,
            ],
            false,
        );
    }
    let contract = include_str!("../../../../examples/rejections/specs/transfer.spec.axv");
    let response = json!({"sourceDigest":with["sourceDigest"],"contract":contract,"questions":[],"assumptions":[]});
    input(&p, TRANS, &response, true);
}

#[cfg(unix)]
#[test]
fn translation_refuses_linked_sources_and_redirected_targets() {
    use std::os::unix::fs::symlink;
    let p = Project::new("translation-links");
    let bank = p.0.join("bank");
    p.write("outside", MARKDOWN);
    let md = bank.join("specs/account.spec.md");
    symlink(bank.join("outside"), &md).unwrap();
    p.json(PROMPT, false);
    fs::remove_file(md).unwrap();
    p.write("specs/account.spec.md", MARKDOWN);
    let report = input(&p, TRANS, &reply(&p, SPEC), true);
    symlink(bank.join("outside"), bank.join("specs/account.spec.axv")).unwrap();
    let approve = [
        "spec",
        "approve",
        "account",
        report["reviewDigest"].as_str().unwrap(),
    ];
    input(&p, &approve, &report, false);
    assert_eq!(fs::read_to_string(bank.join("outside")).unwrap(), MARKDOWN);
}

#[cfg(unix)]
#[test]
fn translation_codex_adapter_passes_bounded_prompt_and_requires_success() {
    use std::os::unix::fs::PermissionsExt;
    let p = Project::new("translation-adapter");
    p.write("specs/account.spec.md", MARKDOWN);
    let prompt = p.json(PROMPT, true);
    let response = reply(&p, SPEC);
    let exe = p.0.join("codex");
    let run = |script: &str, ok: bool| {
        fs::write(&exe, format!("#!/bin/sh\nset -eu\n{script}\n")).unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
        let o = Command::new(BIN)
            .current_dir(p.0.join("bank"))
            .env("PATH", &p.0)
            .args(["spec", "translate", "account", "--agent", "codex"])
            .output()
            .unwrap();
        assert_eq!(o.status.success(), ok, "{o:?}");
        assert!(o.stderr.is_empty());
        serde_json::from_slice::<Value>(&o.stdout).unwrap()
    };
    // This stand-in exercises the process protocol without a network or account.
    let script = format!(
        r#"test "$1" = exec
test ! -f axioven.toml
for option in "--ephemeral" "--ignore-user-config" "--sandbox read-only" "--disable shell_tool" '--output-schema'; do
    case " $* " in
      *" $option "*) ;;
      *) exit 2 ;;
    esac
done
while test "$1" != --output-schema; do shift; done
test "$3" = -
/bin/cat "$2" > "$0.schema"
/bin/cat > "$0.prompt"
echo 'do not echo private progress' >&2
printf '%s' '{response}'"#
    );
    let report = run(&script, true);
    assert_eq!(report, input(&p, TRANS, &response, true));
    for (file, expected) in [
        ("codex.prompt", &prompt),
        ("codex.schema", &prompt["responseSchema"]),
    ] {
        let sent: Value = serde_json::from_slice(&fs::read(p.0.join(file)).unwrap()).unwrap();
        assert_eq!(&sent, expected);
    }
    assert_eq!(run("echo not-json", false)["code"], "E6502");
    let bad_reply = reply(&p, "spec fn bad()->Int{ensures 42;}");
    let rejected = run(&format!("printf '%s' '{bad_reply}'"), false);
    assert_eq!(rejected["code"], "E2003");
    assert_eq!(rejected["rejectedTranslation"], bad_reply);
    let error = run(
        &format!("printf '%s' '{response}'\necho 'secret' >&2\nexit 3"),
        false,
    );
    assert_eq!(error["code"], "E6502");
    assert!(!error.to_string().contains("secret"));
    let stale = format!("echo changed >> \"$0.main\"\n{script}");
    std::os::unix::fs::symlink(p.0.join("bank/src/main.axv"), p.0.join("codex.main")).unwrap();
    assert_eq!(run(&stale, false)["code"], "E6502");
    assert!(!p.0.join("bank/specs/account.spec.axv").exists());
}
