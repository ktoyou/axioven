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
