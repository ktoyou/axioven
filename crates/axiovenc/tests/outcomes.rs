use axiovenc::{Sources, check};
use serde_json::Value;

const ACCOUNTS: &str = include_str!("../../../examples/payments/specs/accounts.spec.axv");
const SPEC: &str = include_str!("../../../examples/payments/specs/transfer.spec.axv");
const CASES: &str = include_str!("../../../examples/payments/specs/cases.spec.axv");
const BODY: &str = include_str!("../../../examples/payments/src/transfer.axv");
const MAIN: &str = include_str!("../../../examples/payments/src/main.axv");
fn project(spec: &str, src: &str) -> Sources {
    let mut files = Sources::default();
    files.add("domain.spec.axv".into(), spec.into());
    files.add("main.axv".into(), src.into());
    files
}
fn payments(cases: &str, body: &str) -> Sources {
    let mut files = project(ACCOUNTS, MAIN);
    files.add("examples.spec.axv".into(), cases.into());
    files.add("transfer.spec.axv".into(), SPEC.into());
    files.add("transfer.axv".into(), body.into());
    files
}
fn run(files: &Sources) -> Result<String, Value> {
    let program = check(files).unwrap();
    let mut output = vec![];
    program.run(&mut output).map_err(|e| e.json(files))?;
    Ok(String::from_utf8(output).unwrap())
}
fn static_error(files: &Sources, code: &str) {
    let e = check(files).unwrap_err().json(files);
    assert_eq!(e["code"], code, "{e}")
}

#[test]
fn payments_and_evidence() {
    let files = payments(CASES, BODY);
    let p = check(&files).unwrap();
    assert_eq!(
        run(&files).unwrap(),
        "99.80\n0.30\nTransferError.InsufficientFunds\n"
    );
    let r = p.test(&files).unwrap();
    assert_eq!(r["total"], 9);
    assert_eq!(r["failed"], 0, "{r}");
    let verification = p.verification(&files);
    assert_eq!(verification["formalVerification"], "Unknown");
    let reqs = verification["requirements"].as_array().unwrap();
    assert_eq!(reqs.iter().filter(|r| r["kind"] == "reject").count(), 7);
    assert_eq!(reqs.iter().filter(|r| r["kind"] == "constraint").count(), 2);
    assert_eq!(reqs.iter().filter(|r| r["kind"] == "unchanged").count(), 2);
    assert_eq!(verification["missingProofs"], reqs.len() - 2);
    assert!(!verification.to_string().contains("Tested"));
}
#[test]
fn examples_detect_corruption_and_continue() {
    for (cases, body, count, code) in [
        (CASES.replacen("99.80", "99.81", 1), BODY.into(), 1, "T5002"),
        (
            CASES.replace("rejection is InvalidAmount", "rejection is SameAccount"),
            BODY.into(),
            1,
            "T5001",
        ),
        (
            CASES.into(),
            BODY.replace("receiver.balance + amount", "receiver.balance"),
            2,
            "R4102",
        ),
    ] {
        let files = payments(&cases, &body);
        let r = check(&files).unwrap().test(&files).unwrap();
        assert_eq!(r["total"], 9);
        assert_eq!(r["failed"], count, "{r}");
        assert!(
            r["cases"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["diagnostic"]["code"] == code)
        );
    }
}
#[test]
fn malformed_cases_fail_before_execution() {
    for (from, to, code) in [
        ("sender = Account", "typo = Account", "E2201"),
        ("Money(0.20)", "0.20", "E2003"),
        ("case EntireBalance", "case ExactCents", "E2201"),
        (
            "rejection is InvalidAmount",
            "rejection is NotDefined",
            "E2201",
        ),
        ("Money(0.20)", "print(1)", "E2201"),
        ("AccountStatus.Active", "AccountStatus.Nonexistent", "E2012"),
        ("AccountStatus.Active", "Currency.RUB", "E2003"),
        ("receipt.sender.balance", "receipt.sender.typo", "E2008"),
    ] {
        static_error(&payments(&CASES.replacen(from, to, 1), BODY), code)
    }
}
const GUARD: &str = "spec Debit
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
        remaining = n - 2
    effects
        allow Console.Write";
fn debit(spec: &str, body: &str) -> Sources {
    project(
        spec,
        &format!(
            "implement Debit(n:Int)->Int{{print(n); return n-2;}} fn main()->Unit effects [Console.Write]{{{body}}}"
        ),
    )
}
#[test]
fn outcomes_are_typed_and_skip_effects() {
    let files = debit(
        GUARD,
        "let a=Debit(0); print(a.error==DebitError.Empty); print(Debit(1).error);print(Debit(3).value);",
    );
    assert_eq!(run(&files).unwrap(), "true\nDebitError.TooSmall\n3\n1\n");
    for (body, code) in [
        ("Debit(0).value;", "R4007"),
        ("Debit(5).error;", "R4007"),
        ("Debit(-1);", "R4101"),
    ] {
        assert_eq!(run(&debit(GUARD, body)).unwrap_err()["code"], code);
    }
    assert_eq!(
        run(&debit(
            &GUARD.replace("        n < 2", "        n > 2"),
            "Debit(0);"
        ))
        .unwrap_err()["code"],
        "R4104"
    );
    static_error(&debit(GUARD, "let x=Debit(0)+1;"), "E2003");
    static_error(&debit(GUARD, "Debit(0).error == \"Empty\";"), "E2003");
    static_error(
        &debit(GUARD, "Debit(0).error == DebitError.Other;"),
        "E2012",
    );
    static_error(
        &debit(&GUARD.replace("n remains", "other remains"), ""),
        "E1201",
    );
    static_error(
        &debit(&GUARD.replace("when n is zero", "when n + 1"), ""),
        "E2003",
    );
}
fn calc(expr: &str) -> Result<String, Value> {
    run(&project(
        "",
        &format!("fn main()->Unit effects [Console.Write]{{print({expr});}}"),
    ))
}
#[test]
fn exact_decimal_limits() {
    for (expr, expected) in [
        ("0.10 + 0.20 == 0.30", "true"),
        ("0.000001 * 1000000.00", "1.00"),
        ("1.0 / 8.0", "0.125"),
        ("-1.10 % 1.00", "-0.10"),
        ("-9223372036854.775808", "-9223372036854.775808"),
        ("9223372036854.775807 * 1.0", "9223372036854.775807"),
    ] {
        assert_eq!(calc(expr).unwrap().trim(), expected)
    }
    for (expr, code) in [
        ("1.00 / 3.00", "R4006"),
        ("1.00 / 0.00", "R4002"),
        ("0.000001 * 0.000001", "R4006"),
        ("9223372036854.775807 + 0.000001", "R4001"),
        ("-(-9223372036854.775808)", "R4001"),
    ] {
        assert_eq!(calc(expr).unwrap_err()["code"], code)
    }
    static_error(&project("", "fn f()->Decimal{return 1.0000001;}"), "E1103");
    static_error(&project("", "fn f()->Decimal{return 1.00 + 1;}"), "E2003");
}
#[test]
fn refinements_enforced_after_arithmetic() {
    let spec = "value Label
    based on String
    constraints
        is not empty
        length must not exceed 2
value Count
    based on Int
    constraints
        minimum is 0
        maximum is 10";
    assert!(run(&project(spec, "fn main()->Unit{Label(\"ёя\");Count(10);}")).is_ok());
    for expr in [
        "Label(\"\")",
        "Label(\"abc\")",
        "Count(10)+Count(1)",
        "-Count(2)",
    ] {
        assert_eq!(
            run(&project(spec, &format!("fn main()->Unit{{{expr};}}"))).unwrap_err()["code"],
            "R4105"
        );
    }
    for expr in ["Money(0.001)", "Money(-0.10)", "Money(0.01)-Money(0.02)"] {
        assert_eq!(
            run(&project(ACCOUNTS, &format!("fn main()->Unit{{{expr};}}"))).unwrap_err()["code"],
            "R4105"
        );
    }
    static_error(
        &project(&spec.replace("maximum is 10", "maximum is -1"), ""),
        "E1201",
    );
    static_error(
        &project(&ACCOUNTS.replace("precision is 2", "precision is 7"), ""),
        "E1201",
    );
}

#[test]
fn field_fixtures_and_returned_snapshots() {
    let spec = "entity Point
    fields
        x: Int
        y: Int
entity Movement
    fields
        point: Point
spec Move
    input
        point: Point
    output
        movement: Movement

examples Move
    case Step
        given
            point.y = 2
            point.x = 1
        expect
            point.x = 2
            movement.point.y = 2";
    let body = "implement Move(point:Point)->Movement{return Movement(Point(point.x+1,point.y));}";
    let files = project(spec, body);
    assert_eq!(check(&files).unwrap().test(&files).unwrap()["failed"], 0);
    let bad = project(spec, &body.replace("point.x+1", "point.x"));
    assert_eq!(check(&bad).unwrap().test(&bad).unwrap()["failed"], 1);
    static_error(
        &project(
            &spec.replace("point.y = 2\n            point.x = 1", "point.x = 1"),
            body,
        ),
        "E2201",
    );
}

#[test]
fn entrypoint_cannot_swallow_rejections() {
    let files = project(
        "spec main
    output
        done: Unit
    reject
        when true
            Denied",
        "implement main()->Unit{}",
    );
    assert_eq!(run(&files).unwrap_err()["code"], "R4000");
    assert_eq!(calc("0 < 0.000001 && 0.00 == 0").unwrap(), "true\n");
}
