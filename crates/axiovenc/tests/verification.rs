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
            "spec fn f(x:Decimal)->Decimal{ensures result==x;}",
            "implement f(x:Decimal)->Decimal{return x;}",
        ),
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
            "spec fn f(x:String)->String{ensures result==x;}",
            "implement f(x:String)->String{return x;}",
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
    assert_eq!(r["formalVerification"], "Proven");
    assert_eq!(r["proven"], 2);
    let r = verify(
        spec,
        &body.replace("f(2,false);", "for flag in [true]{f(2,flag);}"),
    );
    assert_eq!(r["formalVerification"], "Unknown");
    assert_eq!(r["proven"], 1);
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_symbolic_call_paths_and_projected_arguments() {
    let spec = "spec fn positive(x:Int)->Bool{requires x>0;ensures result;}";
    let run = |stmt: &str| {
        verify(
            spec,
            &format!(
                "implement positive(x:Int)->Bool{{return true;}} fn caller(n:Int)->Bool{{{stmt}}}"
            ),
        )
    };
    for body in [
        "if n<=0{return false;} let y=n;return positive(y);",
        "return n>0 && positive(n);",
        "return n<=0 || positive(n);",
        "if n<0{let n=1;return positive(n);}return positive(n+1);",
        "if n>=0{if n!=0{return positive(n);}}return false;",
    ] {
        let r = run(body);
        assert_eq!(r["formalVerification"], "Proven", "{body} {r}");
    }
    let r = run("if n<0{return false;}return positive(n);");
    let w = &r["requirements"][0]["counterexample"];
    assert_eq!(w["code"], "R4101");
    assert_eq!(w["caller"], "caller");
    assert_eq!(w["callerInputs"]["n"], 0);
    assert_eq!(w["inputs"]["x"], 0);
    assert_eq!(w["call"]["file"], "work.axv");
    let r = run("if n==0{return positive(n);}return positive(1);");
    assert_eq!(r["formalVerification"], "Violated");
    let r = run("if n>0{return positive(n);}for i in [1]{positive(i);}return false;");
    assert_eq!(
        r["formalVerification"], "Unknown",
        "an unsupported site must block coverage"
    );
    let r = verify(
        "spec fn positive(x:Int)->Bool{requires x>0;} spec fn outer(n:Int)->Bool{requires n>0;ensures result;}",
        "implement positive(x:Int)->Bool{return true;} implement outer(n:Int)->Bool{return positive(n);} fn main()->Unit{outer(2);}",
    );
    assert_eq!(r["formalVerification"], "Proven", "{r}");
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_exact_decimal_arithmetic() {
    for (term, expected) in [
        ("0.10+0.20", "0.30"),
        ("2.50*0.40", "1.00"),
        ("1.0 / -4.0", "-0.25"),
        ("-7.5 % 2.0", "-1.5"),
        ("-9223372036854.775808 % -0.000001", "0.0"),
    ] {
        let r = verify(
            &format!("spec fn f()->Decimal{{ensures result=={expected};}}"),
            &format!("implement f()->Decimal{{return {term};}}"),
        );
        assert_eq!(r["formalVerification"], "Proven", "{term} {r}");
    }
    for (term, code) in [
        ("0.000001*0.1", "R4006"),
        ("1.0/3.0", "R4006"),
        ("1.0%0.0", "R4002"),
        ("9223372036854.775807+0.000001", "R4001"),
    ] {
        let r = verify(
            "spec fn f()->Decimal{ensures result==result;}",
            &format!("implement f()->Decimal{{return {term};}}"),
        );
        assert_eq!(
            r["requirements"][0]["counterexample"]["code"], code,
            "{term} {r}"
        );
    }
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_construction_before_assumption() {
    let money = "value Money
    based on Decimal
    constraints
        minimum is 0
        maximum is 100
        precision is 2";
    for (value, idx) in [("-0.01", 0), ("100.01", 1), ("0.001", 2)] {
        let r = verify(money, &format!("fn main()->Unit{{let x=Money({value});}}"));
        let w = &r["requirements"][idx]["counterexample"];
        assert_eq!(w["code"], "R4105", "{value} {r}");
        assert_eq!(w["inputs"]["value"], value);
        assert_eq!(w["replayed"], true);
    }
    let r = verify(money, "fn bump(m:Money)->Money{return m + Money(0.01);}");
    assert_eq!(
        r["requirements"][1]["counterexample"]["inputs"]["value"],
        "100.01"
    );
    let r = verify(money, "fn keep(m:Money)->Money{return m;}");
    assert_eq!(r["formalVerification"], "Unknown", "no construction site");
    let r = verify(
        "value Score\n    based on Int\n    constraints\n        minimum is 1",
        "fn change(n:Int)->Score{if n>0{return Score(n);}return Score(1);}",
    );
    assert_eq!(r["formalVerification"], "Proven");
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_nested_entity_replay_and_invariants() {
    let spec = "value Money
    based on Decimal
    constraints
        minimum is 0
        precision is 2
entity Account
    fields
        id: Int
        balance: Money
    invariants
        id is positive
entity Receipt
    fields
        account: Account
spec Pay
    input
        a: Account
    output
        r: Receipt
    guarantees
        r.account.id = a.id
        r.account.balance = a.balance";
    let body = "implement Pay(a:Account)->Receipt{return Receipt(Account(a.id,Money(0.00)));}";
    let r = verify(spec, body);
    let rows = r["requirements"].as_array().unwrap();
    let w = &rows
        .iter()
        .find(|row| row["condition"] == "r.account.balance = a.balance")
        .unwrap()["counterexample"];
    assert_eq!(w["code"], "R4102", "{r}");
    assert_ne!(w["inputs"]["a"]["balance"], "0.00");
    assert_eq!(w["result"]["account"]["balance"], "0.00");
    assert_eq!(rows[0]["formalVerification"], "Proven");
    let r = verify(spec, &body.replace("a.id,", "0,"));
    assert_eq!(r["requirements"][0]["counterexample"]["code"], "R4103");
    assert_eq!(r["requirements"][0]["counterexample"]["inputs"]["id"], 0);
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_undefined_values_cannot_pass_by_vacuity() {
    let money = "value Money\n    based on Decimal\n    constraints\n        minimum is 0\n        precision is 2";
    for body in [
        "fn main()->Unit{let m=Money(9223372036854.77);let bad=m+Money(0.01);}",
        "fn main()->Unit{let m=Money(0.00);let bad=Money(1.0/3.0);}",
    ] {
        let r = verify(money, body);
        assert_eq!(r["formalVerification"], "Unknown", "{r}");
        assert_eq!(r["proven"], 0);
        assert_eq!(r["missingProofs"], 2);
    }
}
