use axiovenc::{Sources, check};
use serde_json::Value;

const SPEC: &str = include_str!("../../../examples/bank/specs/account.spec.axv");
const IMPL: &str = include_str!("../../../examples/bank/src/account.axv");
const MAIN: &str = include_str!("../../../examples/bank/src/main.axv");

fn project(spec: &str, body: &str, main: &str) -> Sources {
    let mut s = Sources::default();
    s.add("specs/contract.spec.axv".into(), spec.into());
    s.add("src/impl.axv".into(), body.into());
    s.add("src/main.axv".into(), main.into());
    s
}
fn compare(s: &Sources) -> (String, Value) {
    let p = check(s).unwrap();
    let code = p.executable().unwrap();
    let (mut original, mut lowered) = (vec![], vec![]);
    let expected = p.run(&mut original).err().map(|e| e.json(s));
    let actual = code.run(&mut lowered).err().map(|e| e.json(s));
    assert_eq!(lowered, original);
    assert_eq!(actual, expected);
    (
        String::from_utf8(lowered).unwrap(),
        actual.unwrap_or_default(),
    )
}
fn sample(body: &str) -> (String, Value) {
    compare(&project(
        "",
        "",
        &format!("fn main()->Unit effects [Console.Write]{{{body}}}"),
    ))
}
#[test]
fn withdrawal_success_and_fault_sites() {
    assert_eq!(
        compare(&project(SPEC, IMPL, MAIN)),
        ("80\n".into(), Value::Null)
    );
    for (body, main, code, related) in [
        (
            IMPL.replace(" - ", " + "),
            MAIN.into(),
            "R4102",
            "src/impl.axv",
        ),
        (
            IMPL.into(),
            MAIN.replace("100, 20", "100, 200"),
            "R4101",
            "src/main.axv",
        ),
    ] {
        let (output, e) = compare(&project(SPEC, &body, &main));
        assert!(output.is_empty());
        assert_eq!(e["code"], code);
        assert_eq!(e["location"]["file"], "specs/contract.spec.axv");
        assert_eq!(e["related"][0]["file"], related);
        assert_eq!(e["symbol"], "withdraw");
    }
}
#[test]
fn early_returns_shadowing_and_exit_order() {
    let spec =
        "spec fn f(n:Int)->Int{requires allowed(n);ensures result==n;ensures 1/(result-5)>0;}";
    let body = "fn allowed(n:Int)->Bool{return n>0;}
    implement f(n:Int)->Int{
        if n>2 {let n=n+1; if n>3{return n;} }
        return n;
    }";
    let main = "fn main()->Unit effects [Console.Write]{print(9);print(f(4));}";
    let (out, e) = compare(&project(spec, body, main));
    assert_eq!(out, "9\n");
    assert_eq!(e["code"], "R4102");
    assert_eq!(e["condition"], "result==n");
    let (out, e) = compare(&project(
        spec,
        &body.replace("n=n+1", "n=n"),
        &main.replace("f(4)", "f(6)"),
    ));
    assert_eq!((out, e), ("9\n6\n".into(), Value::Null));
}
#[test]
fn evaluated_arms_and_left_to_right_calls() {
    let body = "fn mark(n:Int)->Int effects [Console.Write]{print(n); return n;}
    fn pair(a:Int,b:Int)->Int{return a-b;}
    fn empty()->Unit{return;}";
    let main = "fn main()->Unit effects [Console.Write]{
        print(false && mark(2)>0);
        print(true || 1/0==0);
        print(match true {false=>mark(3),true=>mark(4)});
        print(empty());
        print(pair(mark(9),mark(5)));
        print(pair(mark(8)/0,mark(6)));
    }";
    let (out, e) = compare(&project("", body, main));
    assert_eq!(out, "false\ntrue\n4\n4\n()\n9\n5\n4\n8\n");
    assert_eq!(e["code"], "R4002");
}
#[test]
fn checked_intermediates_and_scalar_boundaries() {
    let (out, e) = sample(
        r#"print(-7/2);print(-7%2);print(-7/-2);
    print(-9223372036854.775808);print(-2.01*2.00);print(1.0/8.0);
    print("λ"=="λ");print("🙂"!="λ");print(!false);print(0.1+0.2);"#,
    );
    assert_eq!(e, Value::Null);
    assert_eq!(
        out,
        "-3\n-1\n3\n-9223372036854.775808\n-4.02\n0.125\ntrue\ntrue\ntrue\n0.30\n"
    );
    for (expr, code) in [
        ("9223372036854775807+1-1", "R4001"),
        ("-9223372036854775808/-1", "R4001"),
        ("-9223372036854775808%-1", "R4001"),
        ("-(-9223372036854775808)", "R4001"),
        ("9223372036854775807*2", "R4001"),
        ("1%0", "R4002"),
        ("0.10/0.0", "R4002"),
        ("1.0/3.0", "R4006"),
        ("0.000001*0.1", "R4006"),
        ("9223372036854.775807+0.000001", "R4001"),
    ] {
        let (_, e) = sample(&format!("print({expr});"));
        assert_eq!(e["code"], code, "{expr}");
    }
}
#[test]
fn concepts_refined_numbers_and_text() {
    let spec = "value Money
    based on Decimal
    constraints
        minimum is 0
        precision is 2
value Code
    based on String
    constraints
        is not empty
        length must not exceed 2
concept Available
    applies to Money
    means
        self is positive
spec Pay
    input
        amount: Money
    output
        paid: Money
    rules
        amount is Available
    guarantees
        paid = amount";
    let body = "implement Pay(amount:Money)->Money{return amount;}";
    let main =
        r#"fn main()->Unit effects [Console.Write]{print(Code("ёж"));print(Pay(Money(1.20)));}"#;
    assert_eq!(
        compare(&project(spec, body, main)),
        ("ёж\n1.20\n".into(), Value::Null)
    );
    for (from, to, code) in [
        ("ёж", "ёжx", "R4105"),
        ("ёж", "", "R4105"),
        ("1.20", "0.001", "R4105"),
        ("1.20", "-0.01", "R4105"),
        ("1.20", "0.00", "R4101"),
        ("Money(1.20)", "Money(1.20)-Money(1.21)", "R4105"),
    ] {
        let (_, e) = compare(&project(spec, body, &main.replace(from, to)));
        assert_eq!(e["code"], code);
    }
}
#[test]
fn recursive_contract_and_body_depth_match() {
    let (_, e) = compare(&project(
        "spec fn f()->Bool{requires f();}",
        "implement f()->Bool{return true;}",
        "fn main()->Unit{f();}",
    ));
    assert_eq!(e["code"], "R4003");
    let (_, e) = compare(&project(
        "",
        "fn f(x:Int)->Int{if x>0{return 1+f(x-1);}return 0;}",
        "fn main()->Unit{f(999);}",
    ));
    assert_eq!(e["code"], "R4003");
}
#[test]
fn reachable_unsupported_nodes_and_limits_are_explicit() {
    let large = format!("fn main()->Unit{{{}}}", "0;".repeat(4096));
    for code in [
        "fn main()->Unit{if false {let xs=[1];}}",
        "fn main()->Unit{return;protect(1);}",
        "fn id<T>(v:T)->T{return v;} fn main()->Unit{id(1);}",
        "fn main()->Unit{for n in [1,2]{n;}}",
        "fn main(x:Int)->Unit{}",
        "fn helper()->Int{return 2;}",
        &large,
    ] {
        let s = project("", "", code);
        let e = check(&s).unwrap().executable().unwrap_err().json(&s);
        assert_eq!(e["code"], "E6001", "{e}");
        assert_eq!(e["phase"], "lowering");
    }
    let s = project(
        "",
        "fn unused()->List<Int>{return [1,2];}",
        MAIN.replace("withdraw(100, 20)", "80").as_str(),
    );
    assert_eq!(compare(&s).0, "80\n");
}
#[test]
fn explicit_authority_survives_scalar_calls() {
    let s = project(
        "architecture App
    layer Main
        modules app
        dependencies none
        effects Console.Write
    composition root app
        grant Console.Write to main",
        "module app\nfn emit(w:ConsoleWriter,n:Int)->Unit effects [Console.Write]{print(w,n);}",
        "module app\nfn main(out:ConsoleWriter)->Unit effects [Console.Write]{emit(out,8);}",
    );
    assert_eq!(compare(&s), ("8\n".into(), Value::Null));
}
