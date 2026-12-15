use axiovenc::{Sources, check};
use serde_json::Value;

const ACCOUNTS: &str = include_str!("../../../examples/transfer/specs/accounts.spec.axv");
const CONCEPTS: &str = include_str!("../../../examples/transfer/specs/concepts.spec.axv");
const SPEC: &str = include_str!("../../../examples/transfer/specs/transfer.spec.axv");
const BODY: &str = include_str!("../../../examples/transfer/src/transfer.axv");
const MAIN: &str = include_str!("../../../examples/transfer/src/main.axv");

fn project(spec: &str, body: &str, main: &str) -> Sources {
    let mut files = Sources::default();
    for (name, src) in [
        ("transfer.spec.axv", spec),
        ("transfer.axv", body),
        ("main.axv", main),
        ("concepts.spec.axv", CONCEPTS),
        ("accounts.spec.axv", ACCOUNTS),
    ] {
        files.add(name.into(), src.into())
    }
    files
}
fn execute(files: &Sources) -> Result<String, Value> {
    let program = check(files).unwrap();
    let mut out = vec![];
    program.run(&mut out).map_err(|e| {
        assert!(out.is_empty());
        e.json(files)
    })?;
    Ok(String::from_utf8(out).unwrap())
}
fn rejected(files: &Sources, code: &str) {
    let e = check(files).unwrap_err().json(files);
    assert_eq!(e["code"], code, "{e}");
}
#[test]
fn transfer_and_evidence() {
    let files = project(SPEC, BODY, MAIN);
    assert_eq!(execute(&files).unwrap(), "800\n700\n300\n");
    let report = check(&files).unwrap().verification(&files);
    assert_eq!(report["missingProofs"], 27);
    assert_eq!(report["formalVerification"], "Unknown");
    assert!(
        report["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["kind"] == "invariant" && r["condition"] == "balance is non-negative")
    );
    let boundary = MAIN.replace("1000, 100, 500", "200, 300, 500");
    assert_eq!(
        execute(&project(SPEC, BODY, &boundary)).unwrap(),
        "0\n700\n500\n"
    );
}
#[test]
fn transfer_preconditions() {
    for (from, to, rule) in [
        ("receiver, 200", "receiver, 0", "amount is positive"),
        ("receiver, 200", "receiver, -1", "amount is positive"),
        ("Account(2", "Account(1", "sender.id != receiver.id"),
        ("true, 1000", "false, 1000", "sender is Available"),
        ("true, 500", "false, 500", "receiver is Available"),
        (
            "2, \"RUB\"",
            "2, \"USD\"",
            "sender satisfies SameCurrency(receiver)",
        ),
        (
            "1000, 100",
            "199, 100",
            "sender satisfies SufficientFunds(amount)",
        ),
        (
            "1000, 100",
            "1000, 301",
            "sender satisfies WithinDailyLimit(amount)",
        ),
    ] {
        let e = execute(&project(SPEC, BODY, &MAIN.replace(from, to))).unwrap_err();
        assert_eq!(e["code"], "R4101", "{e}");
        assert_eq!(e["condition"], rule);
        assert_eq!(e["location"]["file"], "transfer.spec.axv");
        assert_eq!(e["related"][0]["file"], "main.axv");
    }
}
#[test]
fn corrupted_receipts() {
    for (from, to, rule) in [
        (
            "balance - amount",
            "balance + amount",
            "sender.balance decreases by amount",
        ),
        (
            "balance + amount",
            "balance + 1",
            "receiver.balance increases by amount",
        ),
        (
            "dailySpent + amount",
            "dailySpent",
            "sender.dailySpent increases by amount",
        ),
        ("credited, amount", "credited, 1", "receipt.amount = amount"),
        ("receiver.id", "sender.id", "receiver.id remains unchanged"),
    ] {
        let e = execute(&project(SPEC, &BODY.replace(from, to), MAIN)).unwrap_err();
        assert_eq!(e["code"], "R4102", "{e}");
        assert_eq!(e["condition"], rule);
        assert_eq!(e["related"][0]["file"], "transfer.axv");
    }
    // Exercise conservation independently, before the exact delta clauses.
    let spec = SPEC.replace("        receiver.balance increases by amount\n", "");
    let e = execute(&project(
        &spec,
        &BODY.replace("balance + amount", "balance + 1"),
        MAIN,
    ))
    .unwrap_err();
    assert_eq!(
        e["condition"],
        "sender.balance + receiver.balance remains unchanged"
    );
}
#[test]
fn entity_invariants_and_arithmetic() {
    let e = execute(&project(SPEC, BODY, &MAIN.replace("1000, 100", "-1, 100"))).unwrap_err();
    assert_eq!(e["code"], "R4103");
    assert_eq!(e["location"]["file"], "accounts.spec.axv");
    assert_eq!(e["condition"], "balance is non-negative");
    let e = execute(&project(
        SPEC,
        BODY,
        &MAIN.replace("true, 500,", "true, 9223372036854775807,"),
    ))
    .unwrap_err();
    assert_eq!(e["code"], "R4001");
}
#[test]
fn invalid_declarations_fail_closed() {
    for (from, to, code) in [
        ("    rules", "  rules", "E1201"),
        ("    rules", "\trules", "E1201"),
        ("    rules", "    policy", "E1201"),
        ("    rules", "    rules\n        true\n    rules", "E1201"),
        ("    rules", "    rules\n    success", "E1201"),
        ("amount is positive", "amount is positive junk", "E1201"),
        ("amount is positive", "receipt.amount > 0", "E2004"),
        ("amount is positive", "amount decreases by amount", "E1201"),
        ("amount is positive", "sender.balance", "E2003"),
        ("amount is positive", "sender.missing > 0", "E2008"),
        ("amount is positive", "amount is Available", "E2003"),
        ("amount is positive", "amount is Unknown", "E2009"),
        ("amount is positive", "print(amount)", "E1201"),
        ("SufficientFunds(amount)", "SufficientFunds()", "E2006"),
        ("none", "allow Database.Write", "E3002"),
        ("receipt: Receipt", "sender: Receipt", "E1201"),
    ] {
        rejected(&project(&SPEC.replace(from, to), BODY, MAIN), code)
    }
    rejected(
        &project(
            SPEC,
            &BODY.replace("return Receipt", "print(1);return Receipt"),
            MAIN,
        ),
        "E3001",
    );
    rejected(
        &project(
            SPEC,
            &BODY.replace("sender: Account", "sender: Receipt"),
            MAIN,
        ),
        "E2104",
    );
}
#[test]
fn cyclic_definitions() {
    rejected(
        &project("entity Loop\n    fields\n        next: Loop", "", ""),
        "E2010",
    );
    rejected(
        &project(
            "concept A\n    applies to Int\n    means\n        self is B\nconcept B\n    applies to Int\n    means\n        self is A",
            "",
            "",
        ),
        "E2011",
    );
}
#[test]
fn reusable_scalar_concepts() {
    let spec = "concept NonZero
    applies to Int
    means
        self is not zero

concept Small
    applies to Int
    means
        self is NonZero
        self must not exceed 10

spec Twice
    input
        n: Int
    output
        doubled: Int
    rules
        n is Small
        n is not negative
    guarantees
        doubled = n * 2
    effects
        allow Console.Write";
    let body = "implement Twice(n:Int)->Int{print(n);return n+n;}";
    let main = "fn main()->Unit effects [Console.Write]{print(Twice(3));}";
    assert_eq!(
        execute(&project(&spec.replace('\n', "\r\n"), body, main)).unwrap(),
        "3\n6\n"
    );
    for n in ["0", "11", "-3"] {
        let e = execute(&project(spec, body, &main.replace('3', n))).unwrap_err();
        assert_eq!(e["code"], "R4101");
    }
}

#[test]
fn transition_checks_both_snapshots() {
    let spec = "entity Snapshot
    fields
        x: Int
spec Replace
    input
        x: Int
    output
        state: Snapshot
    guarantees
        x remains non-negative";
    for (before, after) in [(-1, 0), (0, -1)] {
        let body = format!("implement Replace(x:Int)->Snapshot{{return Snapshot({after});}}");
        let main = format!("fn main()->Unit{{Replace({before});}}");
        let e = execute(&project(spec, &body, &main)).unwrap_err();
        assert_eq!(e["code"], "R4102");
        assert_eq!(e["condition"], "x remains non-negative");
    }
}

#[test]
fn names_and_file_roles() {
    rejected(
        &project(
            "concept positive\n    applies to Int\n    means\n        false",
            "",
            "",
        ),
        "E1201",
    );
    rejected(&project("fn f()->Unit{}", "", ""), "E2101");
    rejected(
        &project(
            "entity Boxed\n    fields\n        value: Int\n        value: Int",
            "",
            "",
        ),
        "E2002",
    );
    rejected(
        &project(
            "concept Available\n    applies to Int\n    means\n        true",
            "",
            "",
        ),
        "E2102",
    );
    rejected(
        &project(
            SPEC,
            BODY,
            &MAIN.replace(
                "Transfer(sender, receiver, 200)",
                "Transfer(2, receiver, 200)",
            ),
        ),
        "E2003",
    );
}
