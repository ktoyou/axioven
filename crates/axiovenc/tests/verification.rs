//! COMP-VERIFY-001. The solver suite is explicitly enabled in CI.
use axiovenc::{Sources, check};
use serde_json::Value;

fn verify(spec: &str, body: &str) -> Value {
    let mut files = Sources::default();
    files.add("api.spec.axv".into(), spec.into());
    files.add("work.axv".into(), body.into());
    let report = check(&files).unwrap().verification_with_z3(&files);
    assert_eq!(report["solverAvailable"], true, "{report}");
    report
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_paths_and_checked_arithmetic() {
    for (spec, body) in [
        (
            "spec fn f(x:Int)->Int{ensures result>=0;}",
            "implement f(x:Int)->Int{if x==-9223372036854775808{return 0;} if x<0{return -x;} return x;}",
        ),
        (
            "spec fn f(b:Bool)->Int{ensures result==3;}",
            "implement f(b:Bool)->Int{let a=3;if b{let a=4;return a-1;}return a;}",
        ),
        (
            "spec fn f(x:Int)->Bool{ensures result;}",
            "implement f(x:Int)->Bool{return x==0 || 0/x==0;}",
        ),
        (
            "spec fn f()->Bool{ensures !result;}",
            "implement f()->Bool{return false && 1/0==0;}",
        ),
        (
            "spec fn f()->Bool{ensures result;}",
            "implement f()->Bool{return -7/2==-3 && 7/-2==-3 && -7/-2==3 && -7%2==-1 && 7%-2==1 && -7%-2==-1;}",
        ),
        (
            "spec fn f(x:Int)->Bool{ensures result;}",
            "implement f(x:Int)->Bool{if x<0{return true;}return x>=0;}",
        ),
    ] {
        let r = verify(spec, body);
        assert_eq!(r["formalVerification"], "Proven", "{body} {r}");
    }
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_trap_models_and_false_results() {
    for (body, code) in [
        ("return x;", "R4102"),
        ("return -x;", "R4001"),
        ("return (x+1)-1;", "R4001"),
        ("return x*2;", "R4001"),
        ("return x/-1;", "R4001"),
        ("return x%-1;", "R4001"),
        ("let ignored=1/x;return 0;", "R4002"),
        ("if x==0{return 1/x;}return 0;", "R4002"),
    ] {
        let condition = if code == "R4102" {
            "result>=0"
        } else {
            "result==result"
        };
        let r = verify(
            &format!("spec fn f(x:Int)->Int{{ensures {condition};}}"),
            &format!("implement f(x:Int)->Int{{{body}}}"),
        );
        let w = &r["requirements"][0]["counterexample"];
        assert_eq!(r["formalVerification"], "Violated", "{body} {r}");
        assert_eq!(w["replayed"], true);
        assert_eq!(w["code"], code, "{body} {w}");
        if code == "R4102" {
            assert!(w["result"].as_i64().unwrap() < 0)
        } else {
            assert_eq!(w["trap"]["location"]["file"], "work.axv")
        }
    }
    let r = verify(
        "spec fn f()->Int{ensures 1/result==1;}",
        "implement f()->Int{return 0;}",
    );
    assert_eq!(
        r["requirements"][0]["counterexample"]["trap"]["location"]["file"],
        "api.spec.axv"
    );
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_no_vacuous_or_unsupported_proofs() {
    for (spec, body) in [
        (
            "spec fn f(x:Int)->Int{requires x>0;requires x<0;ensures result==0;}",
            "implement f(x:Int)->Int{return 2;}",
        ),
        (
            "spec fn f(x:Int)->Int{ensures result==0;}",
            "implement f(x:Int)->Int{return f(x);}",
        ),
        (
            "spec fn f()->Int{ensures result==0;}",
            "implement f()->Int{for n in [0]{return n;}return 0;}",
        ),
        (
            "spec fn f()->Int{ensures result==0;effects [Console.Write];}",
            "implement f()->Int{print(1);return 0;}",
        ),
        (
            "spec fn f(x:Decimal)->Decimal{ensures result==x;}",
            "implement f(x:Decimal)->Decimal{return x;}",
        ),
    ] {
        let r = verify(spec, body);
        assert_eq!(r["formalVerification"], "Unknown", "{body} {r}");
        assert_eq!(r["proven"], 0);
        assert!(r["missingProofs"].as_u64().unwrap() > 0);
    }
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_caller_coverage_in_modules() {
    let spec = "module api\npub spec fn f(x:Int,enabled:Bool)->Int{requires enabled && x>0;ensures result==x;}";
    let body = "module app\nimport api.f\nimplement f(x:Int,enabled:Bool)->Int{return x;} fn main()->Unit{f(1,true);if false{f(2,false);}}";
    let r = verify(spec, body);
    assert_eq!(r["requirements"][0]["requirementId"], "api.f.1");
    assert_eq!(
        r["requirements"][0]["counterexample"]["inputs"],
        serde_json::json!({"x":2,"enabled":false})
    );
    assert_eq!(r["requirements"][1]["formalVerification"], "Proven");
    let r = verify(spec, &body.replace("f(2,false)", "f(2,true)"));
    assert_eq!(r["formalVerification"], "Proven");
    let r = verify(
        spec,
        &body.replace("f(2,false)", "let flag=true; f(2,flag)"),
    );
    assert_eq!(r["formalVerification"], "Unknown");
    assert_eq!(r["proven"], 1);
}
