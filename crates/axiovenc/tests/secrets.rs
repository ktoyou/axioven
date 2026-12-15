use axiovenc::{Sources, check};
use serde_json::Value;

fn project(spec: &str, code: &str) -> Sources {
    let mut s = Sources::default();
    s.add("api.spec.axv".into(), spec.into());
    s.add("main.axv".into(), code.into());
    s
}
fn reject(s: &Sources, code: &str) -> Value {
    let e = check(s).unwrap_err().json(s);
    assert_eq!(e["code"], code, "{e}");
    assert!(!e.to_string().contains("hidden-payload"), "{e}");
    e
}
fn run(s: &Sources) -> String {
    let mut output = vec![];
    check(s).unwrap().run(&mut output).unwrap();
    String::from_utf8(output).unwrap()
}

#[test]
fn protected_payloads_survive_transport_and_public_projections() {
    let code = r#"
    struct Request<T> { id:Int, data:T }
    fn identity<T>(v:T)->T{return v;}
    fn report<A,B>(id:A,key:B)->Unit effects [Console.Write]{print(id);}
    fn main()->Unit effects [Console.Write]{
        let key=protect("hidden-payload");
        let batch=[Request(7,key),Request(8,identity(key))];
        print(len(batch));
        for request in batch {
            let sealed:Secret<String>=request.data;
            report(request.id, sealed);
        }
        let xs:Secret<List<Int>>=protect([]);
        let v:Option<Secret<List<Int>>>=Some(xs);
        print(match v { Some(item)=>true, None=>false });
    }"#;
    assert_eq!(run(&project("", code)), "2\n7\n8\ntrue\n");
    let e = reject(
        &project("", &code.replace("print(id)", "print(key)")),
        "E3101",
    );
    assert_eq!(e["details"]["indirect"], true);
}

#[test]
fn printing_and_equality_cover_nested_and_recursive_data() {
    for (body, observation) in [
        ("print(key);", "print"),
        ("if false {print(key);}", "print"),
        ("print([Some(key)]);", "print"),
        ("print(Packet(3,key));", "print"),
        ("print(Hidden(1,key));", "print"),
        ("print(State.Empty);", "print"),
        ("let tree:Chain=Chain.End;print(tree);", "print"),
        ("print(key!=key);", "equality"),
        ("print(Packet(1,key)==Packet(1,key));", "equality"),
        ("let x:Result<Int,Secret<String>>=Ok(1);x==x;", "equality"),
        ("let v:List<Secret<Int>>=[];print(v);", "print"),
    ] {
        let code = format!(
            r#"struct Packet<T> {{ id:Int, item:T }}
            struct Hidden<T> {{ id:T, key:Secret<String> }}
            enum State {{ Empty, Token(Secret<String>) }}
            enum Chain {{ End, Next(Chain), Private(State) }}
            fn main()->Unit effects [Console.Write] {{
                let key=protect("hidden-payload");
                {body}
            }}"#
        );
        let e = reject(&project("", &code), "E3101");
        assert_eq!(e["phase"], "information-flow");
        assert_eq!(e["details"]["observation"], observation, "{body} {e}");
        assert_eq!(e["details"]["indirect"], false);
    }
}

#[test]
fn generic_restrictions_propagate_between_modules_and_terminate_on_cycles() {
    let helper = "module util
pub fn show<T>(x:T)->Unit effects [Console.Write]{print(x);}
pub fn same<T>(x:T)->Bool{return x==x;}";
    for (entry, op, line) in [
        ("show([item]);", "print", 2),
        ("same(Some(item));", "equality", 3),
    ] {
        let code = format!(
            "module app
import util.show
import util.same
fn first<T>(value:T)->Unit effects [Console.Write]{{second(value);}}
fn second<U>(item:U)->Unit effects [Console.Write]{{
    if false {{first([item]);}}
    {entry}
}}
fn main()->Unit effects [Console.Write]{{first(protect(7));}}"
        );
        let mut s = project("", &code);
        s.add("util.axv".into(), helper.into());
        let e = reject(&s, "E3101");
        assert_eq!(e["details"]["indirect"], true);
        assert_eq!(e["details"]["observation"], op);
        assert_eq!(e["location"]["line"], 9);
        assert_eq!(e["related"][0]["file"], "util.axv");
        assert_eq!(e["related"][0]["line"], line);
        let mut s = project(
            "",
            &code.replace("first(protect(7))", "protect(1);first(7)"),
        );
        s.add("util.axv".into(), helper.into());
        assert_eq!(run(&s), if op == "print" { "[7]\n" } else { "" });
    }
}

#[test]
fn contextual_instantiations_and_nested_parameter_positions() {
    let code = "fn missing<T>()->Option<T> effects [Console.Write]{
        let v:Option<T>=None;
        print(v);return v;
    }
    fn main()->Unit effects [Console.Write]{
        let v:Option<Secret<Int>>=missing();
    }";
    let e = reject(&project("", code), "E3101");
    assert_eq!(e["related"][0]["line"], 3);
    let code = "fn show<T>(v:List<T>)->Unit effects [Console.Write]{print(get(v,0));}
    fn main()->Unit effects [Console.Write]{show([protect(2)]);}";
    reject(&project("", code), "E3101");
}

#[test]
fn no_unwrap_or_implicit_conversion() {
    for (body, code) in [
        ("let x:Int=protect(9);", "E2003"),
        ("let x:Secret<Int>=9;", "E2003"),
        ("let x:Secret<Bool>=protect(9);", "E2003"),
        ("let x:Secret=protect(9);", "E2401"),
        ("protect();", "E2006"),
        ("protect(1,2);", "E2006"),
        ("protect(1).value;", "E2008"),
        ("protect(1)+1;", "E2003"),
        ("match protect(1){Some(x)=>x,None=>0};", "E2401"),
        ("if protect(true) {}", "E2003"),
    ] {
        reject(&project("", &format!("fn main()->Unit{{{body}}}")), code);
    }
    reject(&project("", "fn protect(n:Int)->Int{return n;}"), "E2301");
    reject(&project("", "struct Secret<T>{value:T}"), "E2301");
}

#[test]
fn protected_contracts_cases_and_outcomes_are_checked() {
    let spec = "spec Fetch
    input
        x: Secret<Int>
        valid: Bool
    output
        response: Secret<Int>
    reject
        when valid = false
            Invalid
    guarantees
        valid = true";
    let body = "implement Fetch(x:Secret<Int>,valid:Bool)->Secret<Int>{return x;}";
    let main = format!(
        "{body}
    fn main()->Unit effects [Console.Write]{{print(Fetch(protect(7),true).accepted);}}"
    );
    assert_eq!(run(&project(spec, &main)), "true\n");
    reject(&project(spec, &main.replace(".accepted", "")), "E3101");
    for clause in ["response = x", "x != x"] {
        reject(
            &project(&spec.replace("valid = true", clause), body),
            "E3101",
        );
    }
    let example = format!(
        "{spec}
examples Fetch
    case Good
        given
            x = protect(1)
            valid = true
        expect
            response = x"
    );
    reject(&project(&example, body), "E3101");
    reject(
        &project(&example.replace("protect(1)", "protect(other())"), body),
        "E2201",
    );
}

#[test]
fn diagnostic_and_report_excerpts_suppress_inline_protection() {
    let spec = r#"spec fn f()->Int{ensures len([protect ("hidden-payload")])==0;}"#;
    let s = project(spec, "implement f()->Int{return 1;} fn main()->Unit{f();}");
    let p = check(&s).unwrap();
    let r = p.verification(&s);
    let e = p.run(&mut vec![]).unwrap_err().json(&s);
    assert_eq!(e["code"], "R4102");
    for v in [&e, &r["requirements"][0]] {
        assert_eq!(v["condition"], "[protected expression]");
        assert!(!v.to_string().contains("hidden-payload"));
    }
}

#[test]
#[ignore = "requires z3 on PATH"]
fn z3_protected_payloads_stay_out_of_solver_and_replay() {
    let spec = "spec fn getId(key:Secret<Int>)->Int{ensures result==1;}";
    let s = project(spec, "implement getId(key:Secret<Int>)->Int{return 0;}");
    let p = check(&s).unwrap();
    let r = p.verification_with_z3(&s);
    assert_eq!(r["solverAvailable"], true);
    assert_eq!(r["missingProofs"], 1);
    assert_eq!(r["formalVerification"], "Unknown", "{r}");
    assert!(r["requirements"][0]["counterexample"].is_null());
    assert!(
        r.to_string()
            .contains("Protected values are outside the solver model")
    );
    let s = project(
        "",
        r#"fn main()->Unit{
        for x at i in [protect("hidden-payload")] invariant i==0 {x;}
    }"#,
    );
    let r = check(&s).unwrap().verification_with_z3(&s);
    assert_eq!(r["formalVerification"], "Unknown", "{r}");
    assert!(!r.to_string().contains("hidden-payload"));
}
