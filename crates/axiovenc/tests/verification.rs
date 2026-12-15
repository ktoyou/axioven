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

fn obligation<'a>(r: &'a Value, id: &str) -> &'a Value {
    r["requirements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["requirementId"] == id)
        .unwrap()
}

const CHECK_DEBIT: &str = "spec Debit
    input
        n: Int
    output
        remaining: Int
    rules
        n >= 0
    reject
        when n is zero
            Empty
        when n < 2
            TooSmall
    failure
        n remains unchanged
        n < 2
    guarantees
        remaining = n - 2";
const DEBIT_IMPL: &str =
    "implement Debit(n:Int)->Int{return n-2;} fn main()->Unit{Debit(0); Debit(1); Debit(2);}";

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_ordered_reasons_and_independent_failure_guarantees() {
    let r = verify(CHECK_DEBIT, DEBIT_IMPL);
    assert_eq!(r["formalVerification"], "Proven", "{r}");
    assert_eq!(r["proven"], 5);
    assert_eq!(r["missingProofs"], 0);
    for (i, reason) in [(1, "Empty"), (2, "TooSmall")] {
        let row = obligation(&r, &format!("Debit.reject.{i}"));
        let w = &row["selectionWitness"];
        assert_eq!(w["reason"], reason);
        assert_eq!(w["guardIndex"], i);
        assert_eq!(w["inputs"]["n"], i - 1);
        assert_eq!(w["replayed"], true);
        assert!(row["counterexample"].is_null());
        assert_eq!(row["assumptions"].as_array().unwrap().len(), i as usize);
    }
    let unchanged = obligation(&r, "Debit.unchanged.n");
    assert_eq!(unchanged["evidence"][1]["result"], "StaticChecked");
    assert!(unchanged["formalVerification"].is_null());

    // Each failure predicate must hold for both reasons, regardless of earlier faults.
    let bad = CHECK_DEBIT.replace(
        "        n < 2\n    guarantees",
        "        n = 0\n        n = 1\n        1 / n > 0\n    guarantees",
    );
    let r = verify(&bad, DEBIT_IMPL);
    assert_eq!(r["violated"], 3, "{r}");
    for (i, reason, n, code) in [
        (1, "TooSmall", 1, "R4104"),
        (2, "Empty", 0, "R4104"),
        (3, "Empty", 0, "R4002"),
    ] {
        let row = obligation(&r, &format!("Debit.failure.{i}"));
        let w = &row["counterexample"];
        assert_eq!(w["reason"], reason);
        assert_eq!(w["inputs"]["n"], n);
        assert_eq!(w["code"], code);
        assert_eq!(w["guard"]["file"], "api.spec.axv");
        assert_eq!(w["guardIndex"], n + 1);
        assert_eq!(w["replayed"], true);
        assert_eq!(row["formalVerification"], "Violated");
    }
    assert_eq!(obligation(&r, "Debit.2")["formalVerification"], "Proven");
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_reordered_guard_traps_are_not_rejections() {
    let safe = CHECK_DEBIT
        .replace("when n < 2", "when 1 / n > 0")
        .replace("TooSmall", "Empty");
    let r = verify(&safe, DEBIT_IMPL);
    assert_eq!(r["formalVerification"], "Proven", "{r}");
    assert_eq!(
        obligation(&r, "Debit.reject.2")["selectionWitness"]["inputs"]["n"],
        1
    );
    let broken = safe.replace("when n is zero", "when 1 / n > 0").replacen(
        "when 1 / n > 0\n            Empty\n    failure",
        "when n is zero\n            Empty\n    failure",
        1,
    );
    let r = verify(&broken, DEBIT_IMPL);
    let guard = obligation(&r, "Debit.reject.1");
    assert_eq!(guard["formalVerification"], "Violated", "{r}");
    let w = &guard["counterexample"];
    assert_eq!(w["code"], "R4002");
    assert_eq!(w["inputs"]["n"], 0);
    assert!(w["reason"].is_null());
    assert_eq!(
        obligation(&r, "Debit.reject.2")["formalVerification"],
        "Unknown"
    );
    assert_eq!(
        obligation(&r, "Debit.failure.1")["formalVerification"],
        "Proven"
    );
    let lazy = CHECK_DEBIT.replace("when n is zero", "when n = 0 || 1 / n < 0");
    assert_eq!(verify(&lazy, DEBIT_IMPL)["formalVerification"], "Proven");
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_rejection_coverage_cannot_be_vacuous() {
    let shadowed = CHECK_DEBIT.replace("when n is zero", "when n < 2");
    let r = verify(&shadowed, DEBIT_IMPL);
    assert_eq!(r["formalVerification"], "Unknown");
    assert_eq!(r["missingProofs"], 1);
    assert_eq!(
        obligation(&r, "Debit.reject.2")["formalVerification"],
        "Unknown"
    );
    assert_eq!(
        obligation(&r, "Debit.failure.1")["formalVerification"],
        "Proven"
    );
    let empty = CHECK_DEBIT.replace("n >= 0", "n >= 2");
    let r = verify(
        &empty,
        "implement Debit(n:Int)->Int{return n-2;} fn main()->Unit{Debit(2);}",
    );
    for id in ["Debit.reject.1", "Debit.reject.2", "Debit.failure.1"] {
        assert_eq!(obligation(&r, id)["formalVerification"], "Unknown");
    }
    assert_eq!(obligation(&r, "Debit.2")["formalVerification"], "Proven");
    let unknown = "spec Check\n    input\n        s: String\n    output\n        ok: Bool\n    reject\n        when s = \"\"\n            Blank\n    failure\n        s = \"\"";
    let r = verify(unknown, "implement Check(s:String)->Bool{return true;}");
    assert_eq!(r["proven"], 0);
    assert_eq!(r["missingProofs"], 2);
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_failure_sites_use_original_inputs_and_skip_the_body() {
    let spec = "value Amount
    based on Int
    constraints
        minimum is 0
spec Check
    input
        a: Amount
        b: Amount
    output
        resultValue: Int
    reject
        when a >= b
            NotSmaller
    failure
        a - b >= 0
    effects
        allow Console.Write";
    let r = verify(
        spec,
        "implement Check(a:Amount,b:Amount)->Int{print(1);return 1/0;}",
    );
    assert_eq!(r["formalVerification"], "Proven", "{r}");
    assert_eq!(r["proven"], 3);
    let r = verify(
        &spec.replace("a - b", "b - a"),
        "implement Check(a:Amount,b:Amount)->Int{print(1);return 1/0;}",
    );
    assert_eq!(r["violated"], 2, "{r}");
    assert_eq!(
        obligation(&r, "Check.failure.1")["counterexample"]["code"],
        "R4105"
    );
    assert_eq!(
        obligation(&r, "Amount.constraint.1")["counterexample"]["code"],
        "R4105"
    );
}

const PAYMENT: &str = "lifecycle Payment
    initial
        Submitted
    transitions
        Submitted -> Approved
        Submitted -> Declined
        Approved -> Settled
    terminal
        Settled
        Declined";

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_lifecycle_match_paths_and_nested_steps() {
    let body = "fn advance(p:Payment,approve:Bool)->Payment{
        return match p {
            Submitted=>match approve {
                true=>transition(p,Approved),
                false=>transition(p,Declined)
            },
            Approved=>transition(p,Settled),
            Declined=>p, Settled=>p
        };
    }";
    let r = verify(PAYMENT, body);
    assert_eq!(r["formalVerification"], "Proven", "{r}");
    assert_eq!(r["proven"], 6);
    for (from, to, decision) in [
        ("Submitted", "Approved", Some(true)),
        ("Submitted", "Declined", Some(false)),
        ("Approved", "Settled", None),
    ] {
        let row = obligation(&r, &format!("Payment.edge.{from}.{to}"));
        let w = &row["transitionWitness"];
        assert_eq!(w["callerInputs"]["p"], format!("Payment.{from}"));
        assert_eq!(w["inputs"]["state"], w["callerInputs"]["p"]);
        assert_eq!(w["result"], format!("Payment.{to}"));
        if let Some(flag) = decision {
            assert_eq!(w["callerInputs"]["approve"], flag);
        }
        assert_eq!(w["replayed"], true);
        assert_eq!(row["implementation"], w["call"]);
        assert_eq!(row["specification"]["file"], "api.spec.axv");
        assert_eq!(w["call"]["file"], "work.axv");
    }

    let r = verify(
        PAYMENT,
        "fn handle(ok:Bool)->Payment {
        let request=initial(Payment);
        if !ok {return transition(request,Declined);}
        return transition(transition(request,Approved),Settled);
    }",
    );
    assert_eq!(r["proven"], 6, "{r}");
    assert_eq!(
        obligation(&r, "Payment.edge.Approved.Settled")["transitionWitness"]["callerInputs"]["ok"],
        true
    );
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_lifecycle_forbidden_sources_and_independent_coverage() {
    // All declared edges can be covered even though this site accepts terminal inputs.
    let r = verify(
        PAYMENT,
        "fn review(p:Payment)->Payment{
        if p==initial(Payment) {return transition(p,Declined);}
        return transition(p,Settled);
    }
    fn approve()->Payment{return transition(initial(Payment),Approved);}",
    );
    assert_eq!(r["formalVerification"], "Violated", "{r}");
    assert_eq!(r["violated"], 1);
    assert_eq!(r["proven"], 5);
    assert_eq!(
        obligation(&r, "Payment.edge.Approved.Settled")["formalVerification"],
        "Proven"
    );
    let w = &obligation(&r, "Payment.site.3")["counterexample"];
    assert_eq!(w["code"], "R4201");
    assert!(matches!(w["from"].as_str(), Some("Declined" | "Settled")));
    assert_eq!(w["to"], "Settled");
    assert_eq!(w["trap"]["details"]["from"], w["from"]);
    assert_eq!(w["callerInputs"]["p"], w["inputs"]["state"]);
    assert_eq!(w["trap"]["location"], w["call"]);
    assert_eq!(w["replayed"], true);

    // No declared edge targets Submitted. Looking only at graph rows misses this bug.
    let r = verify(
        PAYMENT,
        "fn bad()->Payment{
        let p=initial(Payment);
        return transition(p,Submitted);
    }",
    );
    let w = &obligation(&r, "Payment.site.1")["counterexample"];
    assert_eq!(w["code"], "R4201");
    assert_eq!(w["from"], "Submitted");
    assert_eq!(w["to"], "Submitted");
    assert_eq!(w["callerInputs"], serde_json::json!({}));
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_lifecycle_no_evidence_from_dead_unsupported_or_fixture_steps() {
    let r = verify(
        PAYMENT,
        "fn main()->Unit{
        let p=initial(Payment);
        if false {transition(p,Declined);}
        false && transition(p,Settled)==p;
        transition(p,Approved);
        for n in [1] {transition(p,Approved);}
    }",
    );
    assert_eq!(r["formalVerification"], "Unknown", "{r}");
    assert_eq!(r["proven"], 2);
    for id in [
        "Payment.site.1",
        "Payment.site.2",
        "Payment.site.4",
        "Payment.edge.Submitted.Declined",
        "Payment.edge.Approved.Settled",
    ] {
        assert_eq!(obligation(&r, id)["formalVerification"], "Unknown");
    }
    assert_eq!(
        obligation(&r, "Payment.site.3")["formalVerification"],
        "Proven"
    );
    let fixture = format!(
        "{PAYMENT}
spec Keep
    input
        p: Payment
    output
        kept: Payment
    guarantees
        kept = p
examples Keep
    case TestOnly
        given
            p = transition(initial(Payment), Approved)
        expect
            kept is in state Approved"
    );
    let r = verify(&fixture, "implement Keep(p:Payment)->Payment{return p;}");
    assert_eq!(r["proven"], 1);
    assert_eq!(r["missingProofs"], 3);
    assert!(obligation(&r, "Payment.edge.Submitted.Approved")["transitionWitness"].is_null());
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_lifecycle_shared_targets_are_distinct_and_cycles_preserve_the_snapshot() {
    let graph = PAYMENT.replace(
        "        Approved -> Settled",
        "        Approved -> Settled\n        Approved -> Submitted\n        Approved -> Declined",
    );
    let r = verify(
        &graph,
        "fn cancel(p:Payment)->Payment{
        return match p {
            Approved=>transition(p,Submitted),
            Submitted=>transition(p,Declined),
            Settled=>p, Declined=>p
        };
    }",
    );
    assert_eq!(
        obligation(&r, "Payment.edge.Approved.Submitted")["formalVerification"],
        "Proven"
    );
    assert_eq!(
        obligation(&r, "Payment.edge.Submitted.Declined")["formalVerification"],
        "Proven"
    );
    assert_eq!(
        obligation(&r, "Payment.edge.Approved.Declined")["formalVerification"],
        "Unknown"
    );
    let r = verify(
        &graph,
        "fn cancel(p:Payment)->Payment{
        let reviewed=match p {Approved=>true,Submitted=>true,Settled=>false,Declined=>false};
        if reviewed {return transition(p,Declined);}
        return p;
    }",
    );
    assert_eq!(
        obligation(&r, "Payment.site.1")["formalVerification"],
        "Proven"
    );
    for from in ["Approved", "Submitted"] {
        let row = obligation(&r, &format!("Payment.edge.{from}.Declined"));
        assert_eq!(row["transitionWitness"]["from"], from);
    }
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_lifecycle_dispatch_observes_normal_outcomes_and_payloads() {
    let spec = format!(
        "{PAYMENT}
spec Review
    input
        p: Payment
    output
        reviewed: Payment
    reject
        when p is in state Approved
            PreviouslyApproved
        when p is not in state Submitted
            Closed
    failure
        p is not in state Submitted
    guarantees
        reviewed = p"
    );
    let body = "implement Review(p:Payment)->Payment{return p;}
fn route(p:Payment)->Payment{
    let outcome=Review(p);
    return match outcome {
        Ok(value)=>transition(value,Approved),
        Err(reason)=>match reason {
            PreviouslyApproved=>transition(p,Settled),
            Closed=>p
        }
    };
}";
    let r = verify(&spec, body);
    assert_eq!(r["missingProofs"], 1, "{r}");
    for (from, to) in [("Submitted", "Approved"), ("Approved", "Settled")] {
        let w = &obligation(&r, &format!("Payment.edge.{from}.{to}"))["transitionWitness"];
        assert_eq!(w["callerInputs"]["p"], format!("Payment.{from}"));
    }
    let r = verify(
        &spec,
        &body
            .replace(
                "PreviouslyApproved=>transition(p,Settled)",
                "PreviouslyApproved=>p",
            )
            .replace("Closed=>p", "Closed=>transition(p,Settled)"),
    );
    let bad = &obligation(&r, "Payment.site.2")["counterexample"];
    assert_eq!(bad["code"], "R4201");
    assert!(matches!(bad["from"].as_str(), Some("Settled" | "Declined")));

    // A failed postcondition must not fall through to Ok. A false failure
    // guarantee must likewise prevent the Err arm from being selected.
    let broken = spec.replace("reviewed = p", "reviewed != p").replace(
        "        p is not in state Submitted\n    guarantees",
        "        p is not in state Approved\n    guarantees",
    );
    let r = verify(&broken, body);
    assert_eq!(r["violated"], 2, "{r}");
    for id in [
        "Payment.site.1",
        "Payment.site.2",
        "Payment.edge.Submitted.Approved",
        "Payment.edge.Approved.Settled",
    ] {
        assert_eq!(obligation(&r, id)["formalVerification"], "Unknown", "{r}");
    }

    // A caller cannot turn a trapping failure predicate into a normal Err.
    let wrapper = "
spec Route
    input
        p: Payment
    output
        after: Payment
    guarantees
        after = after";
    let route = body.replace("fn route", "implement Route");
    let r = verify(&format!("{spec}{wrapper}"), &route);
    assert_eq!(obligation(&r, "Route.1")["formalVerification"], "Proven");
    let r = verify(
        &format!(
            "{}{wrapper}",
            broken.replace("reviewed != p", "reviewed = p")
        ),
        &route,
    );
    let w = &obligation(&r, "Route.1")["counterexample"];
    assert_eq!(w["code"], "R4104", "{r}");
    assert_eq!(w["inputs"]["p"], "Payment.Approved");
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_lifecycle_record_snapshots_and_dynamic_caller_obligations() {
    let spec = format!(
        "{PAYMENT}
entity Request
    fields
        state: Payment
spec Settle
    input
        request: Request
    output
        payment: Payment
    rules
        request.state is in state Approved
    guarantees
        payment is in state Settled"
    );
    let body =
        "implement Settle(request:Request)->Payment{return transition(request.state,Settled);}
fn caller(p:Payment)->Payment{
    return match p {
        Approved=>Settle(Request(p)), Submitted=>p, Declined=>p, Settled=>p
    };
}";
    let r = verify(&spec, body);
    let w = &obligation(&r, "Payment.edge.Approved.Settled")["transitionWitness"];
    assert_eq!(w["callerInputs"]["request"]["state"], "Payment.Approved");
    for id in ["Settle.1", "Settle.2", "Payment.site.1"] {
        assert_eq!(obligation(&r, id)["formalVerification"], "Proven");
    }
    let r = verify(
        &spec,
        &body.replace(
            "Approved=>Settle(Request(p)), Submitted=>p",
            "Submitted=>Settle(Request(p)), Approved=>p",
        ),
    );
    let w = &obligation(&r, "Settle.1")["counterexample"];
    assert_eq!(w["code"], "R4101");
    assert_eq!(w["inputs"]["request"]["state"], "Payment.Submitted");
    assert_eq!(w["callerInputs"]["p"], "Payment.Submitted");
    assert_eq!(
        obligation(&r, "Payment.site.1")["formalVerification"],
        "Proven"
    );
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_lifecycle_in_contracts_respects_evaluation_order() {
    // Each exit obligation is independent. A production transition hidden
    // behind an earlier failed check is still unreachable during a call.
    let mut files = Sources::default();
    files.add("payment.spec.axv".into(), PAYMENT.into());
    files.add(
        "api.spec.axv".into(),
        "spec fn advance(p:Payment)->Payment{
        requires p==initial(Payment);
        ensures false;
        ensures transition(p,Approved)==result;
    }"
        .into(),
    );
    files.add(
        "work.axv".into(),
        "implement advance(p:Payment)->Payment{return transition(p,Approved);}
        fn main()->Unit{advance(initial(Payment));}"
            .into(),
    );
    let r = check(&files).unwrap().verification_with_z3(&files);
    assert_eq!(
        obligation(&r, "advance.2")["formalVerification"],
        "Violated"
    );
    assert_eq!(obligation(&r, "advance.3")["formalVerification"], "Proven");
    assert_eq!(
        obligation(&r, "Payment.site.1")["formalVerification"],
        "Proven"
    );
    assert_eq!(
        obligation(&r, "Payment.site.2")["formalVerification"],
        "Unknown"
    );
}
