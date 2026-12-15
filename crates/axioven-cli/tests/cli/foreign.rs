use super::{BIN, IMPL, Project};
use std::{fs, process::Command};

fn client(p: &Project, name: &str, dir: &str, code: &str) -> String {
    let report = p.json(
        &[
            "build", "--target", "c-lib", "--export", name, "--output", dir, "--format", "json",
        ],
        true,
    );
    assert_eq!(report["export"], name);
    assert_eq!(report["target"], "c-lib");
    let bank = p.0.join("bank");
    let bundle = bank.join(dir);
    assert!(bank.join(report["artifact"].as_str().unwrap()).is_file());
    assert_eq!(
        bank.join(report["header"].as_str().unwrap()),
        bundle.join("axioven.h")
    );
    let source = p.0.join("client.c");
    let bin = p.0.join(format!("client-{dir}"));
    fs::write(&source, code).unwrap();
    let cc = Command::new("cc")
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-pthread", "-I"])
        .arg(&bundle)
        .arg(&source)
        .arg("-L")
        .arg(&bundle)
        .arg("-laxioven")
        .arg(format!("-Wl,-rpath,{}", bundle.display()))
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(cc.status.success(), "{cc:?}");
    let out = Command::new(bin)
        .current_dir(&p.0)
        .env_clear()
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn incomplete_backend_output_cannot_publish_a_header_alone() {
    let p = Project::new("incomplete-c");
    p.bank();
    let bank = p.0.join("bank");
    std::os::unix::fs::symlink("/usr/bin/true", p.0.join("rustc")).unwrap();
    let failed = Command::new(BIN)
        .current_dir(&bank)
        .env("PATH", &p.0)
        .args([
            "build", "--target", "c-lib", "--export", "withdraw", "--output", "bundle", "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(failed.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&failed.stdout).unwrap();
    assert_eq!(report["code"], "E6002");
    assert!(
        report["message"]
            .as_str()
            .unwrap()
            .contains("nonempty artifact")
    );
    assert!(!bank.join("bundle").exists());
    assert!(!fs::read_dir(bank).unwrap().any(|e| {
        e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".axioven-build-")
    }));
}

#[test]
fn bank_c_client_reuses_library_after_faults() {
    let p = Project::new("bank-c");
    p.bank();
    let lines = client(
        &p,
        "withdraw",
        "bank library",
        include_str!("../../../../examples/bank/client.c"),
    );
    assert_eq!(lines, "80\nspecs/account.spec.axv:3:14 R4101\n75\n");
    let header = fs::read_to_string(p.0.join("bank/bank library/axioven.h")).unwrap();
    assert!(header.contains("int64_t p0 /* balance Int */, int64_t p1 /* amount Int */"));
    let repeat = p.json(
        &[
            "build",
            "--target",
            "c-lib",
            "--export",
            "withdraw",
            "--output",
            "bank library",
            "--format",
            "json",
        ],
        false,
    );
    assert_eq!(repeat["code"], "E6002");
    assert_eq!(
        fs::read_to_string(p.0.join("bank/bank library/axioven.h")).unwrap(),
        header
    );
}

#[test]
fn concurrent_calls_isolate_postconditions_overflow_and_success() {
    let p = Project::new("threads-c");
    p.bank();
    p.write(
        "src/account.axv",
        IMPL.replace(
            "return balance - amount;",
            "if amount==20{return balance+amount;}return balance-amount;",
        ),
    );
    client(
        &p,
        "withdraw",
        "threaded",
        r#"
#include "axioven.h"
#include <assert.h>
#include <pthread.h>
#include <string.h>
_Static_assert(sizeof(AxiovenResult) == 40, "native C layout");
static void *worker(void *data) {
    const int64_t n = *(const int64_t *)data;
    for (int i=0; i<500; ++i) {
        AxiovenResult r = axioven_v1_call(n, 20);
        assert(r.status == AXIOVEN_POSTCONDITION && r.value == 0);
        assert(r.line == 6 && r.column == 13 && r.related_line == 1);
        assert(strcmp(axioven_v1_source(r.file), "specs/account.spec.axv")==0);
        assert(strcmp(axioven_v1_source(r.related_file), "src/account.axv")==0);
        r = axioven_v1_call(INT64_MAX, 20);
        assert(r.status == AXIOVEN_OVERFLOW && r.value == 0 && !r.related_file);
        r = axioven_v1_call(n, n+1);
        assert(r.status == AXIOVEN_PRECONDITION && !r.value && r.line == 3);
        r = axioven_v1_call(n, 1);
        assert(!r.status && r.value == n-1 && !r.file && !r.line && !r.column && !r.related_file && !r.reserved);
    }
    return NULL;
}
int main(void) {
    pthread_t threads[4];
    int64_t args[4] = {51,100,202,303};
    for (int i=0; i<4; ++i) assert(!pthread_create(&threads[i], NULL, worker, &args[i]));
    for (int i=0; i<4; ++i) assert(!pthread_join(threads[i], NULL));
    return 0;
}
"#,
    );
}

#[test]
fn public_contract_without_main_validates_boolean_inputs() {
    let p = Project::new("bool-c");
    p.write("specs/ops.spec.axv","module api\npub spec fn invert(b:Bool)->Bool{ensures result!=b;}\npub spec fn empty()->Unit{}");
    p.write("src/main.axv","module impls\nimport api.invert\nimport api.empty\nimplement invert(b:Bool)->Bool{return !b;}\nimplement empty()->Unit{return;}");
    client(
        &p,
        "api.invert",
        "boolean",
        r#"
#include "axioven.h"
#include <assert.h>
int main(void) {
    assert(axioven_v1_call(1).value == 0);
    AxiovenResult bad = axioven_v1_call(-1);
    assert(bad.status == AXIOVEN_INVALID_BOOL && bad.value == 0 && bad.line > 0);
    assert(axioven_v1_call(2).status == AXIOVEN_INVALID_BOOL);
    assert(axioven_v1_call(INT64_MIN).status == AXIOVEN_INVALID_BOOL);
    AxiovenResult ok = axioven_v1_call(0);
    assert(ok.status == AXIOVEN_OK && ok.value == 1);
    return 0;
}
"#,
    );
    client(
        &p,
        "api.empty",
        "unit",
        r#"
#include "axioven.h"
#include <assert.h>
int main(void) {
    AxiovenResult r = axioven_v1_call();
    assert(r.status == AXIOVEN_OK && r.value == 0);
    return 0;
}
"#,
    );
}

#[test]
fn refuse_private_unchecked_effectful_or_non_scalar_exports() {
    let p = Project::new("visibility-c");
    p.write(
        "specs/ops.spec.axv",
        "module api
spec fn private(n:Int)->Int{}
pub spec fn emit(n:Int)->Unit{effects [Console.Write];}
pub spec fn text()->String{}
pub spec fn read(n:Secret<Int>)->Int{}
pub spec fn numeric(n:Decimal)->Decimal{}
pub spec fn gather(n:List<Int>)->Int{}
pub spec fn unused()->Int{}",
    );
    p.write(
        "src/main.axv",
        r#"module api
implement private(n:Int)->Int{return n;}
implement emit(n:Int)->Unit{print(n);}
implement text()->String{return "ok";}
implement read(n:Secret<Int>)->Int{return 1;}
implement numeric(n:Decimal)->Decimal{return n;}
implement gather(n:List<Int>)->Int{return 1;}
implement unused()->Int{let xs=[1];return 1;}
pub fn helper()->Int{return 2;}"#,
    );
    p.command(&["check"], true);
    for name in [
        "private", "helper", "emit", "text", "read", "numeric", "gather", "missing", "unused",
    ] {
        let report = p.json(
            &[
                "build",
                "--target",
                "c-lib",
                "--export",
                &format!("api.{name}"),
                "--output",
                "bundle",
                "--format",
                "json",
            ],
            false,
        );
        assert_eq!(
            report["code"],
            if name == "unused" { "E6001" } else { "E6003" },
            "{name} {report}"
        );
        assert!(!p.0.join("bank/bundle").exists());
    }
    for args in [
        vec!["build", "--target", "c-lib", "--export", "api.private"],
        vec!["build", "--target", "c-lib", "--output", "bundle"],
        vec!["build", "--export", "api.private", "--output", "bundle"],
        vec!["build", "--target", "wasm", "--export", "api.private"],
    ] {
        p.command(&args, false);
    }
}
