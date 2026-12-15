use axiovenc::{Sources, check};
use serde_json::Value;

const POLICY: &str = "architecture Report
    layer App
        modules app
        dependencies none
        effects Console.Write
    composition root app
        grant Console.Write to main";
const MAIN: &str = "fn main(out:ConsoleWriter)->Unit effects [Console.Write]{print(out,42);}";

fn project(rules: &str, body: &str) -> Sources {
    let mut s = Sources::default();
    s.add("policy.spec.axv".into(), rules.into());
    s.add("main.axv".into(), format!("module app\n{body}"));
    s
}
fn reject(s: &Sources, code: &str) -> Value {
    let e = check(s).unwrap_err().json(s);
    assert_eq!(e["code"], code, "{e}");
    e
}
fn run(s: &Sources) -> String {
    let mut out = vec![];
    check(s).unwrap().run(&mut out).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn writer_injection_is_opt_in_and_the_token_can_be_delegated() {
    let code = "struct Sink { writer:ConsoleWriter }
    fn pass<T>(x:T)->T{return x;}
    fn emit(s:Sink,n:Int)->Unit effects [Console.Write]{print(s.writer,n);}
    fn main(out:ConsoleWriter)->Unit effects [Console.Write]{
        let s=Sink(pass(out));
        emit(s,42);
        print(out,43);
    }";
    let s = project(POLICY, code);
    assert_eq!(run(&s), "42\n43\n");
    let report = check(&s).unwrap().verification(&s);
    let grant = &report["architecture"]["grants"][0];
    assert_eq!(grant["effect"], "Console.Write");
    assert_eq!(grant["recipient"], "main");
    assert_eq!(grant["specification"]["line"], 7);
    assert_eq!(report["missingProofs"], 0);
    assert_eq!(report["formalVerification"], "Unknown");
    for rules in ["", POLICY.split("        grant").next().unwrap()] {
        assert_eq!(
            run(&project(
                rules,
                "fn main()->Unit effects [Console.Write]{print(42);}"
            )),
            "42\n"
        );
        reject(&project(rules, MAIN), "E3201");
        reject(
            &project(
                rules,
                "fn main()->Unit effects [Console.Write]{print(1,2);}",
            ),
            "E2006",
        );
    }
}

#[test]
fn console_grants_are_unique_and_require_a_matching_entry() {
    for line in [
        "grant Console.Write to other",
        "grant Console.Read to main",
        "grant Console.Write",
        "grant Console.Write to main\n        grant Console.Write to main",
        "grant \"Console\".Write to main",
    ] {
        let policy = POLICY.replace("grant Console.Write to main", line);
        reject(&project(&policy, MAIN), "E2601");
    }
    for code in [
        "fn foo()->Unit{}",
        "fn main()->Unit effects [Console.Write]{}",
        "fn main(x:Int)->Unit effects [Console.Write]{}",
        "fn main(out:ConsoleWriter)->Unit{}",
        "fn main(out:ConsoleWriter,x:Int)->Unit effects [Console.Write]{}",
        "fn main(out:ConsoleWriter)->Int effects [Console.Write]{return 1;}",
    ] {
        reject(&project(POLICY, code), "E3201");
    }
}

#[test]
fn granted_projects_never_fall_back_to_ambient_output() {
    for expression in [
        "print(42)",
        "print()",
        "print(true,42)",
        "print(protect(out),42)",
        "print(out,42,1)",
    ] {
        let e = reject(
            &project(POLICY, &MAIN.replace("print(out,42)", expression)),
            "E3201",
        );
        assert_eq!(e["phase"], "capabilities");
        assert_eq!(e["related"][0]["line"], 7);
        assert_eq!(e["location"]["file"], "main.axv");
    }
    for (extra, code) in [
        (
            "fn other()->Unit effects [Console.Write]{if false {print(1);}}",
            "E3201",
        ),
        ("fn fake()->ConsoleWriter{return ConsoleWriter();}", "E2005"),
        ("fn fake()->ConsoleWriter{return 1;}", "E2003"),
        ("struct ConsoleWriter { id:Int }", "E2301"),
        (
            "fn caller()->Unit effects [Console.Write]{main();}",
            "E2006",
        ),
        (
            "fn leak<T>(w:T)->Unit effects [Console.Write]{print(w,1);}",
            "E3201",
        ),
    ] {
        reject(&project(POLICY, &format!("{MAIN}\n{extra}")), code);
    }
}

#[test]
fn grants_do_not_bypass_other_authorization_checks() {
    reject(
        &project(
            &POLICY.replace("effects Console.Write", "effects none"),
            MAIN,
        ),
        "E2603",
    );
    reject(
        &project(
            POLICY,
            &MAIN.replace("print(out,42)", "print(out,protect(42))"),
        ),
        "E3101",
    );
    let code = format!("{MAIN}\nfn relay(w:ConsoleWriter)->Unit{{main(w);}}");
    reject(&project(POLICY, &code), "E3001");
    let mut s = project(
        POLICY,
        &format!(
            "{MAIN}\nimplement emit(w:ConsoleWriter)->Bool{{print(w,1);return true;}}
    implement audit(w:ConsoleWriter)->Bool{{return true;}}"
        ),
    );
    s.add(
        "api.spec.axv".into(),
        "module app
spec fn emit(w:ConsoleWriter)->Bool{effects [Console.Write];}
spec fn audit(w:ConsoleWriter)->Bool{requires emit(w);}"
            .into(),
    );
    let e = reject(&s, "E3001");
    assert_eq!(e["details"]["contract"], true);
}

#[test]
fn a_contract_can_delegate_a_writer_to_an_imported_provider() {
    let policy = "architecture Receipt
    layer Entry
        modules app
        dependencies Api, Output
        effects Console.Write
    layer Api
        modules api
        dependencies none
        effects Console.Write
    layer Output
        modules console
        dependencies Api
        effects Console.Write
    composition root app
        bind api.emit to console
        grant Console.Write to main";
    let mut s = project(
        policy,
        &format!("import api.emit\n{}", MAIN.replace("print(", "emit(")),
    );
    s.add(
        "api.spec.axv".into(),
        "module api
pub spec fn emit(w:ConsoleWriter,n:Int)->Unit{effects [Console.Write];}"
            .into(),
    );
    s.add(
        "console.axv".into(),
        "module console
import api.emit
implement emit(w:ConsoleWriter,n:Int)->Unit{print(w,n);}"
            .into(),
    );
    assert_eq!(run(&s), "42\n");
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_writer_is_never_fabricated_for_solver_replay() {
    let mut s = project(
        POLICY,
        &format!("{MAIN}\nimplement f(out:ConsoleWriter)->Int{{return 0;}}"),
    );
    s.add(
        "api.spec.axv".into(),
        "module app\nspec fn f(out:ConsoleWriter)->Int{ensures result>0;}".into(),
    );
    let r = check(&s).unwrap().verification_with_z3(&s);
    assert_eq!(r["solverAvailable"], true);
    assert_eq!(r["formalVerification"], "Unknown", "{r}");
    assert!(r["requirements"][0]["counterexample"].is_null());
}
