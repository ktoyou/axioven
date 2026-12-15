use super::{BIN, IMPL, MAIN, Project};
use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn compare(p: &Project, target: &str, expected: &str, fault: Option<&str>) {
    let reference = p.command(&["run"], fault.is_none());
    assert_eq!(reference.stdout, expected.as_bytes());
    if let Some(code) = fault {
        assert!(
            String::from_utf8_lossy(&reference.stderr).contains(code),
            "{reference:?}"
        );
    }
    let report = p.json(&["build", "--target", target, "--format", "json"], true);
    assert_eq!(report["status"], "Built");
    assert_eq!(report["target"], target);
    let path = p.0.join("bank").join(report["artifact"].as_str().unwrap());
    let dir = p.0.join("empty");
    fs::create_dir_all(&dir).unwrap();
    let mut command = if target == "wasm" {
        assert!(fs::read(&path).unwrap().starts_with(b"\0asm\x01\0\0\0"));
        let mut node = Command::new("node");
        node.arg("--no-warnings")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/run-wasm.mjs"))
            .arg(path);
        node
    } else {
        let mut native = Command::new(path);
        native.env_clear();
        native
    };
    let actual = command.current_dir(dir).output().unwrap();
    assert_eq!(actual.status.code(), reference.status.code(), "{actual:?}");
    assert_eq!(actual.stdout, reference.stdout);
    assert_eq!(
        String::from_utf8(actual.stderr).unwrap(),
        String::from_utf8(reference.stderr).unwrap()
    );
}

fn suite(target: &str) {
    let p = Project::new(target);
    p.bank();
    compare(&p, target, "80\n", None);
    p.write("src/main.axv", MAIN.replace("100, 20", "100, 200"));
    compare(&p, target, "", Some("R4101"));
    p.bank();
    p.write("src/account.axv", IMPL.replace(" - ", " + "));
    compare(&p, target, "", Some("R4102"));
    p.bank();
    p.write(
        "src/main.axv",
        r#"fn main()->Unit effects [Console.Write]{
        print("λ \"}; panic!(); // {}");
        print(1.0/8.0);
        print(match true { true=>-7%2, false=>1/0 });
        print(!false || 1/0==0);
        print(9223372036854775807+1-1);
    }"#,
    );
    compare(
        &p,
        target,
        "λ \"}; panic!(); // {}\n0.125\n-1\ntrue\n",
        Some("R4001"),
    );
    p.write(
        "src/main.axv",
        "fn recur(n:Int)->Int{if n>0{return recur(n-1);}return n;}
        fn main()->Unit{recur(900);}",
    );
    compare(&p, target, "", Some("R4003"));
    p.write("specs/account.spec.axv", "value Money\n    based on Decimal\n    constraints\n        minimum is 0\n        precision is 2");
    p.write("src/account.axv", "");
    p.write(
        "src/main.axv",
        "fn main()->Unit effects [Console.Write]{print(Money(1.25));print(Money(0.001));}",
    );
    compare(&p, target, "1.25\n", Some("R4105"));
    p.write(
        "specs/account.spec.axv",
        "architecture App
    layer Main
        modules app
        dependencies none
        effects Console.Write
    composition root app
        grant Console.Write to main",
    );
    p.write(
        "src/account.axv",
        "module app\nfn emit(w:ConsoleWriter,n:Int)->Unit effects [Console.Write]{print(w,n);}",
    );
    p.write(
        "src/main.axv",
        "module app\nfn main(out:ConsoleWriter)->Unit effects [Console.Write]{emit(out,8);}",
    );
    compare(&p, target, "8\n", None);
}

#[test]
fn native_standalone_commands() {
    suite("native");
}
#[test]
#[ignore = "requires wasm32-wasip1 and Node with WASI Preview 1"]
fn wasm_standalone_commands() {
    suite("wasm");
}

#[test]
fn publication_and_preflight() {
    let p = Project::new("publish");
    p.bank();
    let relative = "standalone app $(untouched)";
    let path = p.0.join("bank").join(relative);
    let args = ["build", "--output", relative, "--format", "json"];
    assert_eq!(p.json(&args, true)["artifact"], relative);
    let bytes = fs::read(&path).unwrap();
    assert_eq!(p.json(&args, false)["code"], "E6002");
    assert_eq!(fs::read(path).unwrap(), bytes);
    assert_eq!(
        p.json(
            &["build", "--output", "src/main.axv", "--format", "json"],
            false
        )["code"],
        "E6002"
    );
    assert_eq!(
        fs::read_to_string(p.0.join("bank/src/main.axv")).unwrap(),
        MAIN
    );
    for args in [
        vec!["build", "--output"],
        vec!["build", "--target", "unknown"],
        vec!["build", "--output", "--format", "json"],
        vec!["build", "--target", "wasm", "--target", "native"],
        vec!["build", "--format", "json", "--format", "json"],
        vec!["build", "--strict"],
    ] {
        p.command(&args, false);
    }
    p.write("src/main.axv", "fn main()->Unit{let data=[1,2];}");
    let report = p.json(
        &["build", "--output", "unsupported", "--format", "json"],
        false,
    );
    assert_eq!(report["code"], "E6001");
    assert_eq!(report["location"]["file"], "src/main.axv");
    assert!(!p.0.join("bank/unsupported").exists());
    p.write("src/main.axv", "fn main()->Unit{unknown();}");
    assert_ne!(
        p.json(&["build", "--format", "json"], false)["phase"],
        "codegen"
    );
}

#[test]
fn missing_toolchain_keeps_previous_build() {
    let p = Project::new("backend");
    p.bank();
    let report = p.json(&["build", "--format", "json"], true);
    let path = p.0.join("bank").join(report["artifact"].as_str().unwrap());
    let before = fs::read(&path).unwrap();
    let failure = Command::new(BIN)
        .current_dir(p.0.join("bank"))
        .env("PATH", p.0.join("absent"))
        .args(["build", "--format", "json"])
        .output()
        .unwrap();
    assert_eq!(failure.status.code(), Some(1));
    let err: Value = serde_json::from_slice(&failure.stdout).unwrap();
    assert_eq!(err["code"], "E6002");
    assert!(err["message"].as_str().unwrap().contains("rustc"));
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn managed_outputs_do_not_follow_redirected_directories() {
    let p = Project::new("redirect");
    p.bank();
    std::os::unix::fs::symlink(&p.0, p.0.join("bank/target")).unwrap();
    assert_eq!(
        p.json(&["build", "--format", "json"], false)["code"],
        "E6002"
    );
    assert!(!p.0.join("axioven").exists());
}
