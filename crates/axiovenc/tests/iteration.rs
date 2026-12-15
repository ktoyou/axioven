use axiovenc::{Sources, check};
use serde_json::Value;

fn source(code: &str) -> Sources {
    let mut s = Sources::default();
    s.add("batch.axv".into(), code.into());
    s
}
fn run(code: &str) -> Result<String, Value> {
    let s = source(code);
    let p = check(&s).map_err(|e| e.json(&s))?;
    let mut out = vec![];
    p.run(&mut out).map_err(|e| e.json(&s))?;
    Ok(String::from_utf8(out).unwrap())
}
#[test]
fn empty_final_and_early_heads() {
    let code = "fn scan(xs:List<Int>)->Int{
        for x at i in xs
            invariant i>=0
            invariant i<len(xs)
        { if x<0 {return i;} }
        return -1;
    }
    fn main()->Unit effects [Console.Write]{print(scan([1,-3,8]));}";
    assert_eq!(run(code).unwrap(), "1\n");
    for (list, index) in [("[]", 0), ("[1,3]", 2)] {
        let w = run(&code.replace("[1,-3,8]", list)).unwrap_err();
        assert_eq!(w["code"], "R4301", "{w}");
        assert_eq!(w["details"]["index"], index);
        assert_eq!(w["details"]["length"], index);
        assert_eq!(w["condition"], "i<len(xs)");
        assert_eq!(w["related"][0]["line"], 2);
    }
    let trap = run(&code.replace("i<len(xs)", "1/i>0")).unwrap_err();
    assert_eq!(trap["code"], "R4002");
    let s = source(code);
    let r = check(&s).unwrap().verification(&s);
    assert_eq!(r["missingProofs"], 2);
    assert_eq!(
        r["requirements"][1]["requirementId"],
        "scan.loop.1.invariant.2"
    );
    assert_eq!(
        r["requirements"][1]["evidence"][1]["result"],
        "RuntimeEnforced"
    );
}

#[test]
fn cursor_scope_and_nested_snapshots() {
    let code = "fn main()->Unit effects [Console.Write]{
        let at=9; let invariant=8; let i=7;
        for x at i in [3,4] invariant i<=2 {
            for y at i in [x] invariant i<=1 {print(i); print(y);}
            print(i);
        }
        print(i); print(at); print(invariant);
    }";
    assert_eq!(run(code).unwrap(), "0\n3\n0\n0\n4\n1\n7\n9\n8\n");
    for (body, code) in [
        ("for x at x in [0] {}", "E2002"),
        ("for x at i in [0] invariant i {}", "E2003"),
        ("for x at i in [0] invariant x>0 {}", "E2004"),
        ("for x at i in [0] {} i;", "E2004"),
        ("for x in [0] invariant {}", "E1101"),
        ("for x in [0] invariant dirty() {}", "E3001"),
        (
            "for x in [0] { if true {for y in [1] invariant dirty() {}}}",
            "E3001",
        ),
    ] {
        let src = format!(
            "fn dirty()->Bool effects [Console.Write]{{print(1);return true;}}
        fn main()->Unit effects [Console.Write]{{{body}}}"
        );
        let err = run(&src).unwrap_err();
        assert_eq!(err["code"], code, "{body} {err}");
        if code == "E3001" {
            assert_eq!(err["details"]["contract"], true);
        }
    }
}

fn verify(spec: &str, code: &str) -> Value {
    let mut s = source(code);
    s.add("api.spec.axv".into(), spec.into());
    let r = check(&s).unwrap().verification_with_z3(&s);
    assert_eq!(r["solverAvailable"], true);
    r
}
fn row<'a>(r: &'a Value, id: &str) -> &'a Value {
    r["requirements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["requirementId"] == id)
        .unwrap()
}

const SCAN: &str = "spec fn scan(xs:List<Int>)->Int{ensures result>=0; ensures result<=len(xs);}";
const PREFIX: &str = "concept Eligible
    applies to Int
    means
        1 / self > 0
spec scan
    input
        xs: List<Int>
    output
        count: Int
    guarantees
        count is the number of leading xs satisfying Eligible()";

fn prefix_project(spec: &str, items: &str) -> Sources {
    let mut s = source(&format!(
        "implement scan(xs:List<Int>)->Int{{return 1;}}
    fn main()->Unit effects [Console.Write]{{print(scan([{items}]));}}"
    ));
    s.add("scan.spec.axv".into(), spec.into());
    s
}

#[test]
fn prefix_count_observes_only_the_leading_run() {
    for (spec, items, expected) in [
        (PREFIX, "1,-1,0,1", None),
        (PREFIX, "1", None),
        (PREFIX, "", Some("R4102")),
        (PREFIX, "1,1", Some("R4102")),
        (PREFIX, "1,0", Some("R4002")),
        (&PREFIX.replace("is the", "is not the"), "1,1", None),
        (&PREFIX.replace("is the", "is not the"), "1", Some("R4102")),
    ] {
        let s = prefix_project(spec, items);
        let p = check(&s).unwrap();
        let mut out = vec![];
        let result = p.run(&mut out);
        if let Some(code) = expected {
            assert_eq!(result.unwrap_err().json(&s)["code"], code, "{items}");
            assert!(out.is_empty());
        } else {
            result.unwrap();
            assert_eq!(out, b"1\n");
        }
    }
}

#[test]
fn prefix_count_checks_grammar_types_and_concept_cycles() {
    for (part, replacement, code) in [
        ("satisfying Eligible()", "Eligible()", "E1201"),
        ("Eligible()", "Eligible", "E1201"),
        ("Eligible()", "Other()", "E2009"),
        ("Eligible()", "Eligible(1)", "E2006"),
        ("leading xs", "leading count", "E2401"),
        ("leading xs", "leading [true]", "E2003"),
        ("count is", "true is", "E2003"),
        (
            "1 / self > 0",
            "1 is the number of leading [self] satisfying Eligible()",
            "E2011",
        ),
    ] {
        let s = prefix_project(&PREFIX.replace(part, replacement), "1");
        let diagnostic = check(&s).unwrap_err().json(&s);
        assert_eq!(diagnostic["code"], code, "{replacement} {diagnostic}");
    }
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_prefix_count_stops_before_traps_and_preserves_negation() {
    let body = "implement scan(xs:List<Int>)->Int{return 1;}";
    for (list, neg, expected) in [
        ("1,-1,0", "", "Proven"),
        ("1,1", "not ", "Proven"),
        ("1", "not ", "Violated"),
        ("1,0", "", "Violated"),
    ] {
        let spec = PREFIX
            .replace("leading xs", &format!("leading [{list}]"))
            .replace("is the", &format!("is {neg}the"));
        let r = verify(&spec, body);
        let clause = row(&r, "scan.1");
        assert_eq!(clause["formalVerification"], expected, "{list} {r}");
        if expected == "Violated" {
            let w = &clause["counterexample"];
            assert_eq!(w["replayed"], true);
            assert_eq!(
                w["code"],
                if list == "1,0" { "R4002" } else { "R4102" },
                "{w}"
            );
        }
    }
}

const BODY: &str = "implement scan(xs:List<Int>)->Int{
    for x at i in xs invariant i<=len(xs) {
        if x<=0{return i;}
    }
    return len(xs);
}";

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_iteration_symbolic_prefix_and_faults() {
    let r = verify(SCAN, BODY);
    assert_eq!(r["formalVerification"], "Proven", "{r}");
    assert_eq!(r["proven"], 4);
    for (clause, idx, code) in [
        ("i<2", 2, "R4301"),
        ("1/(i-2)<=1", 2, "R4002"),
        ("i!=0", 0, "R4301"),
    ] {
        let r = verify(SCAN, &BODY.replace("i<=len(xs)", clause));
        let w = &row(&r, "scan.loop.1.invariant.1")["counterexample"];
        assert_eq!(w["code"], code, "{r}");
        assert_eq!(w["replayed"], true);
        assert_eq!(w["index"], idx);
        let xs = w["inputs"]["xs"].as_array().unwrap();
        assert_eq!(w["length"], xs.len());
        assert!(xs.len() >= idx && xs[..idx].iter().all(|n| n.as_i64().unwrap() > 0));
        assert_eq!(
            row(&r, "scan.loop.1.progress")["formalVerification"],
            "Proven"
        );
    }
    let r = verify(SCAN, &BODY.replace("return i;", "return i-1;"));
    let w = &row(&r, "scan.1")["counterexample"];
    assert_eq!(w["result"], -1);
    assert!(w["inputs"]["xs"][0].as_i64().unwrap() <= 0);
    assert_eq!(row(&r, "scan.2")["formalVerification"], "Proven");
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_iteration_early_return_and_late_heads() {
    let r = verify(
        SCAN,
        &BODY
            .replace("i<=len(xs)", "i==0")
            .replace("if x<=0{return i;}", "return i;"),
    );
    assert_eq!(r["formalVerification"], "Proven", "{r}");
    let r = verify(
        SCAN,
        &BODY
            .replace("i<=len(xs)", "i<=1")
            .replace("if x<=0{return i;}", "if i==1{return i;}"),
    );
    assert_eq!(r["formalVerification"], "Proven", "{r}");
    // The bad position cannot fit in a replay model. A replay bound used
    // accidentally as a proof bound would produce a false green verdict.
    let r = verify(
        "",
        "fn late(xs:List<Int>)->Int{for x at i in xs invariant i<17 {x;} return 0;}",
    );
    let check = row(&r, "late.loop.1.invariant.1");
    assert_eq!(check["formalVerification"], "Unknown", "{r}");
    assert!(check["counterexample"].is_null());
    // The same index in a production literal needs no list model.
    let r = verify(
        "",
        "fn late()->Int{for x at i in [1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17] invariant i<17 {x;} return 0;}",
    );
    assert_eq!(
        row(&r, "late.loop.1.invariant.1")["counterexample"]["index"],
        17,
        "{r}"
    );
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_iteration_checks_each_production_site_in_prior_path_context() {
    let spec = "spec fn debit(n:Int)->Int{requires n>0;ensures result>=0;}";
    let body = "implement debit(n:Int)->Int{return n-1;}
    fn batch()->Int{
        for n at i in [1,2,0] invariant i<=3 {
            if n==0 {return i;}
            debit(n);
        }
        return 3;
    }";
    assert_eq!(verify(spec, body)["formalVerification"], "Proven");
    let r = verify(spec, &body.replace("if n==0 {return i;}", ""));
    let w = &row(&r, "debit.1")["counterexample"];
    assert_eq!(w["inputs"]["n"], 0, "{r}");
    assert_eq!(w["code"], "R4101");
    let r = verify(spec, &body.replace("if n==0", "if i==1"));
    assert_eq!(r["formalVerification"], "Proven", "{r}");
    // An earlier iteration may use a different arm from the target.
    let r = verify(
        spec,
        &body
            .replace("if n==0 {return i;}", "")
            .replace("debit(n);", "match n==0 {true=>debit(n),false=>1};"),
    );
    assert_eq!(row(&r, "debit.1")["formalVerification"], "Violated", "{r}");
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_iteration_preserves_unknown_and_predicate_order() {
    let r = verify(
        "",
        "fn f()->Int{for x at i in [1] invariant i==0 invariant 1/(1-i)>0 {x;} return 0;}",
    );
    assert_eq!(
        row(&r, "f.loop.1.invariant.1")["formalVerification"],
        "Violated"
    );
    assert_eq!(
        row(&r, "f.loop.1.invariant.2")["formalVerification"],
        "Proven",
        "{r}"
    );
    for code in [
        "fn f(xs:List<String>)->Int{for x in xs invariant true {x;} return 0;}",
        "fn f()->Int{if false {for x in [0] invariant true {x;}}return 0;}",
        "fn f()->Int{for x in [1] invariant true {for y in [2] invariant true {x+y;}}return 1;}",
        "fn f()->Int{for x in [1] invariant true {f();}return 1;}",
    ] {
        let r = verify("", code);
        assert_eq!(r["formalVerification"], "Unknown", "{r}");
        assert_eq!(r["proven"], 0, "{r}");
    }
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_iteration_typed_list_caller_and_literal_equality() {
    let spec = "spec fn keep(xs:List<Bool>)->List<Bool>{requires len(xs)>0; ensures result==xs;}";
    let body="implement keep(xs:List<Bool>)->List<Bool>{for x at i in xs invariant i<=len(xs) {if x{return xs;}}return xs;}
    fn caller()->Unit{keep([true,false]);}";
    let r = verify(spec, body);
    assert_eq!(r["formalVerification"], "Proven", "{r}");
    let r = verify(spec, &body.replace("keep([true,false]);", "keep([]);"));
    assert_eq!(
        row(&r, "keep.1")["counterexample"]["inputs"]["xs"],
        serde_json::json!([]),
        "{r}"
    );
    let r = verify(
        spec,
        &body.replace("if x{return xs;}", "if x{return [false];}"),
    );
    assert_eq!(
        row(&r, "keep.2")["counterexample"]["result"],
        serde_json::json!([false]),
        "{r}"
    );
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_list_equality_checks_length_and_only_the_observable_elements() {
    for (left, right, op) in [
        ("[0]", "[0,0]", "!="),
        ("[1,2]", "[1,3]", "!="),
        ("[1,2]", "[1,2]", "=="),
    ] {
        let r = verify(
            "spec fn test()->Bool{ensures result;}",
            &format!("implement test()->Bool{{return {left}{op}{right};}}"),
        );
        assert_eq!(r["formalVerification"], "Proven", "{r}");
    }
    let r = verify(
        "spec fn equal(xs:List<Int>)->Bool{ensures result;}",
        "implement equal(xs:List<Int>)->Bool{return xs==xs;}",
    );
    assert_eq!(r["formalVerification"], "Proven", "{r}");
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_list_fields_compare_as_snapshots_including_empty_inputs() {
    let spec = "entity Queue
    fields
        data: List<Int>
spec Copy
    input
        q: Queue
    output
        copied: Queue
    rules
        len(q.data) = 0
    guarantees
        copied = q";
    let good = "implement Copy(q:Queue)->Queue{let xs:List<Int>=[];return Queue(xs);}
    fn main()->Unit{let data:List<Int>=[];Copy(Queue(data));}";
    let r = verify(spec, good);
    assert_eq!(r["formalVerification"], "Proven", "{r}");
    let r = verify(
        spec,
        &good.replace("return Queue(xs);", "return Queue([0]);"),
    );
    let w = &row(&r, "Copy.2")["counterexample"];
    assert_eq!(w["inputs"]["q"]["data"], serde_json::json!([]), "{r}");
    assert_eq!(w["result"]["data"], serde_json::json!([0]));
}
