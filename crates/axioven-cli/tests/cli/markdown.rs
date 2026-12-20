//! TOOL-MD-014. These fixtures never need an executable contract to be readable.
use super::{BIN, Project};
use std::{fs, process::Command};

const EN: &str = "# Transfer\n\n## Purpose\nPay a friend.\n## Behavior\nShow a receipt.\n## Logic\nOnly spend available funds.\n## Acceptance criteria\n- Leave the reserve untouched.\n";
const RU: &str = "# Перевод\n\n## Логика\nПереводим только доступные средства.\n## Назначение\nПомочь отправителю.\n## Поведение\nПоказываем **чек**.\n## Критерии приемки\n- [ ] Сумма сохранена.\n## Ошибки\nОтказ.\n";
const CHECK: &[&str] = &["spec", "check", "--format", "json"];

#[test]
fn markdown_drafts_are_optional_and_independent() {
    let p = Project::new("md-before-code");
    p.write("specs/notes.md", "# Incomplete notes");
    assert_eq!(p.json(CHECK, true)["documents"], serde_json::json!([]));
    let before = p.json(&["check", "--format", "json"], true);
    assert!(before.get("markdown").is_none());
    let created = p.json(
        &[
            "spec",
            "init",
            "платежи/transfer",
            "--lang",
            "ru",
            "--format",
            "json",
        ],
        true,
    );
    let path = "specs/платежи/transfer.spec.md";
    assert_eq!(created["file"], path);
    let file = p.0.join("bank").join(path);
    let template = fs::read_to_string(&file).unwrap();
    for title in ["Назначение", "Поведение", "Логика", "Критерии приёмки"]
    {
        assert!(template.contains(&format!("## {title}\n")));
    }
    let empty = p.json(CHECK, false);
    assert_eq!(empty["code"], "E6501");
    assert_eq!(empty["location"]["file"], path);
    assert_eq!(empty["details"]["section"], "purpose");
    assert_eq!(p.json(&["check", "--format", "json"], true), before);
    assert_eq!(
        p.json(&["check", "--with-markdown", "--format", "json"], false),
        empty
    );
    p.command(&["run"], true);
    p.command(&["fmt"], true);
    assert_eq!(fs::read_to_string(&file).unwrap(), template);
    p.write(path, RU.replace('\n', "\r\n"));
    p.command(&["spec", "init", "платежи/transfer"], false);
    assert_eq!(fs::read_to_string(&file).unwrap(), RU.replace('\n', "\r\n"));
    let report = p.json(CHECK, true);
    assert_eq!(report["documents"][0]["sections"]["logic"], 3);
    assert!(report["documents"][0]["companion"].is_null());
    assert!(!report.to_string().contains("Помочь"));
    assert_eq!(
        p.json(&["check", "--format", "json", "--with-markdown"], true)["markdown"],
        report
    );
    fs::remove_dir_all(p.0.join("bank/src")).unwrap();
    assert_eq!(p.json(CHECK, true), report);
    p.command(&["check", "--with-markdown"], false);
}

#[test]
fn markdown_checks_real_headings_and_nonempty_sections() {
    let p = Project::new("md-errors");
    let path = "specs/request.spec.md";
    for (doc, role) in [
        (EN.replacen("# Transfer", "", 1), "title"),
        (EN.replace("# Transfer", "# Transfer\n# Duplicate"), "title"),
        (EN.replace("## Logic", "### Logic"), "logic"),
        (EN.replace("## Logic", "~~~md\n## Logic\n~~~"), "logic"),
        (EN.replace("## Logic", "> ## Logic"), "logic"),
        (EN.replace("## Logic", "<!--\n## Logic\n-->"), "logic"),
        (
            EN.replace("## Behavior", "## Поведение\nSee receipt.\n## Behavior"),
            "behavior",
        ),
        (
            EN.replace("Pay a friend.", "<!-- instructions -->"),
            "purpose",
        ),
        (
            EN.replace(
                "Only spend available funds.",
                "### Notes\n\n```\nsample\n```",
            ),
            "logic",
        ),
        (
            EN.replace("- Leave the reserve untouched.", "- [ ] "),
            "acceptance",
        ),
    ] {
        p.write(path, &doc);
        let error = p.json(CHECK, false);
        assert_eq!(error["code"], "E6501", "{doc}");
        assert_eq!(error["phase"], "markdown");
        assert_eq!(error["details"]["section"], role, "{doc}");
        assert_eq!(error["location"]["file"], path);
        let message = p.command(&["spec", "check"], false);
        assert!(message.stdout.is_empty());
        assert!(String::from_utf8_lossy(&message.stderr).contains("request.spec.md:"));
    }
    let duplicate = format!("{RU}\n## Logic\nDuplicate.");
    p.write(path, &duplicate);
    let loc = &p.json(CHECK, false)["location"];
    assert_eq!(loc["start"], duplicate.find("## Logic").unwrap());
    assert_eq!(loc["column"], 1);
    p.write(
        path,
        format!("{EN}\n```md\n## Logic\n```\n\n> ## Purpose\n\n<!-- ## Behavior -->\n"),
    );
    p.command(&["spec", "check"], true);
}

#[test]
fn markdown_associates_by_exact_relative_path_and_preserves_static_failures() {
    let p = Project::new("md-association");
    p.bank();
    p.command(&["spec", "init", "z/account"], true);
    let draft = fs::read_to_string(p.0.join("bank/specs/z/account.spec.md")).unwrap();
    assert!(draft.contains("## Acceptance criteria"));
    p.write("specs/z/account.spec.md", EN);
    p.write("specs/account.spec.md", EN);
    let report = p.json(CHECK, true);
    let documents = report["documents"].as_array().unwrap();
    assert_eq!(documents.len(), 2);
    assert_eq!(documents[0]["companion"], "specs/account.spec.axv");
    assert!(documents[1]["companion"].is_null());
    assert_eq!(report, p.json(CHECK, true));
    p.write("src/account.axv", "@");
    assert_eq!(p.json(CHECK, true), report);
    assert_eq!(
        p.json(&["check", "--with-markdown", "--format", "json"], false)["code"],
        "E1001"
    );
}

#[test]
fn markdown_rejects_bad_paths_flags_and_oversize_reads() {
    let p = Project::new("md-io");
    for name in [
        "",
        "../escape",
        "a//b",
        "/tmp/x",
        "x/..",
        r"a\b",
        "x.md",
        "--format",
    ] {
        p.command(&["spec", "init", name], false);
    }
    for args in [
        &["spec", "init", "a", "--lang", "xx"][..],
        &["spec", "check", "extra"],
        &["spec", "check", "--format", "xml"],
        &["verify", "--with-markdown"],
        &["check", "--with-markdown", "--with-markdown"],
    ] {
        p.command(args, false);
    }
    assert!(!p.0.join("bank/escape.spec.md").exists());
    p.write("specs/a.spec.md", vec![b' '; 1024 * 1024 + 1]);
    assert_eq!(p.json(CHECK, false)["code"], "E0001");
    p.write("specs/a.spec.md", [0xff]);
    assert_eq!(p.json(CHECK, false)["code"], "E0001");
}

#[cfg(unix)]
#[test]
fn markdown_never_follows_links() {
    use std::os::unix::fs::symlink;
    let p = Project::new("md-links");
    let root = p.0.join("bank");
    symlink(&p.0, root.join("specs/other")).unwrap();
    p.command(&["spec", "init", "other/new"], false);
    assert!(!p.0.join("new.spec.md").exists());
    p.command(&["spec", "check"], false);
    fs::remove_file(root.join("specs/other")).unwrap();
    symlink(root.join("src/main.axv"), root.join("specs/a.spec.md")).unwrap();
    p.command(&["spec", "init", "a"], false);
    p.command(&["spec", "check"], false);
}

#[test]
fn markdown_transfer_examples_pass_both_checks() {
    for example in ["verified", "rejections"] {
        let out = Command::new(BIN)
            .current_dir(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../examples")
                    .join(example),
            )
            .args(["check", "--with-markdown", "--format", "json"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(report["status"], "StaticChecked");
        assert_eq!(report["markdown"]["status"], "StructureChecked");
        let doc = &report["markdown"]["documents"][0];
        assert_eq!(doc["companion"], "specs/transfer.spec.axv");
        assert_eq!(doc["sections"].as_object().unwrap().len(), 4);
    }
}
