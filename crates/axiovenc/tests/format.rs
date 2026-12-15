use axiovenc::{Sources, format_project};
fn formatted(spec: &str, body: &str) -> Vec<String> {
    let mut s = Sources::default();
    s.add("specs/test.spec.axv".into(), spec.into());
    s.add("src/test.axv".into(), body.into());
    let first = format_project(&s).unwrap();
    let second = format_project(&first).unwrap();
    assert!(first.documents().eq(second.documents()));
    first.documents().map(|(_, text)| text.into()).collect()
}
#[test]
fn comments_literals_braces_and_crlf() {
    let files = formatted(
        "spec fn f(x:Int)->Int{requires x>0;ensures result==x-1;}",
        " // 🐈\r\nimplement f(x:Int)->Int{return x-1;}// debit\r\nfn main()->Unit effects[Console.Write]{print(\"// \\\"{} λ\");print(-2*-3);}",
    );
    assert_eq!(
        files[0],
        "spec fn f(x: Int) -> Int {\n    requires x > 0;\n    ensures result == x - 1;\n}\n"
    );
    assert_eq!(
        files[1],
        "// 🐈\r\nimplement f(x: Int) -> Int {\r\n    return x - 1;\r\n} // debit\r\nfn main() -> Unit effects [Console.Write] {\r\n    print(\"// \\\"{} λ\");\r\n    print(-2 * -3);\r\n}\r\n"
    );
}
#[test]
fn significant_layout_and_generic_type_arguments() {
    let files = formatted(
        "value Price\n    based   on Decimal\n    constraints\n        minimum   is  0  // ₽\n        precision is 2\n",
        "fn id<T>(v:List<List<T>>)->List<List<T>>{return v;}",
    );
    assert_eq!(
        files[0],
        "value Price\n    based on Decimal\n    constraints\n        minimum is 0 // ₽\n        precision is 2\n"
    );
    assert_eq!(
        files[1],
        "fn id<T>(v: List<List<T>>) -> List<List<T>> {\n    return v;\n}\n"
    );
}
#[test]
fn invalid_source_returns_the_original_diagnostic() {
    let mut s = Sources::default();
    s.add("src/main.axv".into(), "fn main()->Unit{  @ }".into());
    let diag = format_project(&s).err().unwrap().json(&s);
    assert_eq!(diag["code"], "E1001");
    assert_eq!(diag["location"]["start"], 18);
}

#[test]
fn predicate_hyphens_and_match_arms_in_calls() {
    let spec = "entity Account\n    fields\n        balance: Int\n    invariants\n        balance is non-negative\n";
    let files = formatted(
        spec,
        "fn main()->Unit effects[Console.Write]{print(match true{true=>1,false=>2});}",
    );
    assert_eq!(files[0], spec);
    assert_eq!(
        files[1],
        "fn main() -> Unit effects [Console.Write] {\n    print(match true {\n        true => 1,\n        false => 2\n    });\n}\n"
    );
}
