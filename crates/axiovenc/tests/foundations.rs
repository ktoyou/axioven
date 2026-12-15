use axiovenc::{Sources, check};
fn files(items: &[(&str, &str)]) -> Sources {
    let mut files = Sources::default();
    for (name, src) in items {
        files.add((*name).into(), (*src).into())
    }
    files
}
fn run(items: &[(&str, &str)]) -> String {
    let sources = files(items);
    let p = check(&sources).unwrap();
    let mut out = vec![];
    p.run(&mut out).unwrap();
    String::from_utf8(out).unwrap()
}
fn reject(items: &[(&str, &str)], code: &str) {
    let sources = files(items);
    let e = check(&sources).unwrap_err().json(&sources);
    assert_eq!(e["code"], code, "{e}")
}
#[test]
fn import_rules() {
    let a = (
        "a.axv",
        "module a\npub fn f()->Int{return 1;}\nfn hidden()->Int{return 2;}",
    );
    let b = ("b.axv", "module b\npub fn f()->Int{return 3;}");
    reject(&[a, ("c.axv", "module c\nimport a.hidden")], "E2302");
    reject(&[a, ("c.axv", "module c\nimport a.missing")], "E2301");
    reject(
        &[a, b, ("c.axv", "module c\nimport a.f\nimport b.f")],
        "E2301",
    );
    reject(
        &[a, ("c.axv", "module c\nfn g()->Int{return hidden();}")],
        "E2005",
    );
    reject(
        &[
            (
                "a.axv",
                "module a\nimport b.g\npub fn f()->Int{return g();}",
            ),
            (
                "b.axv",
                "module b\nimport a.f\npub fn g()->Int{return f();}",
            ),
        ],
        "E2303",
    );
    assert_eq!(
        run(&[
            a,
            b,
            (
                "c.axv",
                "module c\nimport b.f\nfn main()->Unit effects [Console.Write]{print(f());}"
            )
        ]),
        "3\n"
    );
}
#[test]
fn imported_contract_and_effects() {
    let api = (
        "api.spec.axv",
        "module api.operations\npub spec Double\n    input\n        n: Int\n    output\n        y: Int\n    guarantees\n        y = n*2",
    );
    let implementation = (
        "impl.axv",
        "module work\nimport api.operations.Double\nimplement Double(n:Int)->Int{return n+n;}",
    );
    let client = (
        "main.axv",
        "module app\nimport api.operations.Double\nfn main()->Unit effects [Console.Write]{print(Double(4));}",
    );
    assert_eq!(run(&[client, implementation, api]), "8\n");
    let broken = files(&[
        api,
        client,
        ("broken.axv", &implementation.1.replace("n+n", "n")),
    ]);
    let e = check(&broken)
        .unwrap()
        .run(&mut vec![])
        .unwrap_err()
        .json(&broken);
    assert_eq!(e["code"], "R4102");
    assert_eq!(e["location"]["file"], "api.spec.axv");
    assert_eq!(e["related"][0]["file"], "broken.axv");
    reject(
        &[
            api,
            ("wrong.axv", &implementation.1.replace("n:Int", "n:Bool")),
        ],
        "E2104",
    );
    let leaf = (
        "out.axv",
        "module io\npub fn write()->Unit effects [Console.Write]{print(1);}",
    );
    let mid = (
        "mid.axv",
        "module layer\nimport io.write\npub fn log()->Unit effects [Console.Write]{write();}",
    );
    reject(
        &[
            leaf,
            mid,
            api,
            (
                "impl.axv",
                "module work\nimport api.operations.Double\nimport layer.log\nimplement Double(n:Int)->Int{log();return n+n;}",
            ),
        ],
        "E3001",
    );
}
#[test]
fn polymorphism_and_matching() {
    let src = r#"
struct Pair<A,B> { left: A, right: B }
enum Choice<T> { Pick(T), Skip }
fn first<A,B>(pair:Pair<A,B>)->A{return pair.left;}
fn identity<T>(v:T)->T{return v;}
fn fallback<T>(item:Option<T>, other:T)->T{
    return match item { Some(x)=>x, None=>other };
}
fn parse(x:Int)->Result<Int,String>{
    if x<0 {return Err("negative");}
    return Ok(x);
}
fn main()->Unit effects [Console.Write]{
    let data=Pair("text",1);
    print(first(data));
    print(identity(2));
    print(identity(true));
    let choice:Choice<Int>=Choice.Pick(4);
    print(match choice {Pick(x)=>x,Skip=>0});
    let skip:Choice<Int> = Choice.Skip;
    print(match skip {Pick(x)=>x,Skip=>7});
    let empty:Option<Int> = None;
    print(fallback(empty,42));
    print(fallback(Some("ok"),"fallback"));
    let nested:Option<Result<Int,String>> = Some(parse(-1));
    print(match nested {Some(item)=>match item {Ok(n)=>"ok",Err(msg)=>msg},None=>"empty"});
}"#;
    assert_eq!(
        run(&[("src.axv", src)]),
        "text\n2\ntrue\n4\n7\n42\nok\nnegative\n"
    );
}
#[test]
fn collections() {
    let src = r#"
fn head<T>(items:List<T>)->Option<T>{
    for v in items{return Some(v);}
    return None;
}
fn main()->Unit effects [Console.Write]{
    let empty:List<Int> = [];
    print(head(empty));
    let numbers=[5,6,7];
    print(head(numbers));
    for n in numbers{print(n);}
    print(len(numbers));
    print(get(numbers,-1));print(get(numbers,2));print(get(numbers,3));
    print(match true { true=>1, false=>0 });
}"#;
    assert_eq!(
        run(&[("x.axv", src)]),
        "None\nSome(5)\n5\n6\n7\n3\nNone\nSome(7)\nNone\n1\n"
    );
}
#[test]
fn invalid_generics_and_arms() {
    for (src, code) in [
        ("fn f()->Int{return match Some(1){Some(x)=>x};}", "E2403"),
        (
            "fn f()->Int{return match true{true=>1,true=>2,false=>0};}",
            "E2402",
        ),
        (
            "fn f()->Int{return match Some(1){Some=>1,None=>0};}",
            "E2402",
        ),
        (
            "fn f()->Int{return match Some(1){Some(x)=>x,None=>false};}",
            "E2003",
        ),
        (
            "fn f()->Int{return match Some(1){Some(x)=>x,None=>x};}",
            "E2004",
        ),
        ("fn f<T>(x:T)->T{return x+1;}", "E2003"),
        (
            "fn f<T>(x:T,y:T)->T{return x;} fn main()->Unit{f(1,false);}",
            "E2401",
        ),
        ("fn main()->Unit{let x=None;}", "E2401"),
        ("fn main()->Unit{let x=[1,false];}", "E2003"),
        ("fn main()->Unit{for x in [1]{print(x);}}", "E3001"),
        (
            "fn main()->Unit{match true{true=>print(1),false=>print(2)};}",
            "E3001",
        ),
        ("fn f()->Int{for x in [1]{return x;}}", "E2007"),
        ("fn f(x:Option<Int,String>)->Unit{}", "E2401"),
        ("fn f(x:Int)->Unit{let y:List<Int> = [false];}", "E2003"),
    ] {
        reject(&[("x.axv", src)], code)
    }
}

const LIFE: &str = "module sales
pub lifecycle Order
    initial
        Created
    transitions
        Created -> Paid
        Paid -> Shipped
        Created -> Cancelled
    terminal
        Shipped
        Cancelled";
#[test]
fn lifecycle_edges() {
    let graph = ("life.spec.axv", LIFE);
    let code = "module app
import sales.Order
fn ship(order:Order)->Order{return transition(order,Shipped);}
fn main()->Unit effects [Console.Write]{
    let start=initial(Order);
    let paid=transition(start,Paid);
    let end=ship(paid);
    print(match end{Created=>0,Paid=>1,Shipped=>2,Cancelled=>3});
    print(start);
}";
    assert_eq!(
        run(&[graph, ("main.axv", code)]),
        "2\nsales.Order.Created\n"
    );
    let bad = files(&[
        graph,
        ("main.axv", &code.replace("ship(paid)", "ship(start)")),
    ]);
    let program = check(&bad).unwrap();
    let err = program.run(&mut vec![]).unwrap_err().json(&bad);
    assert_eq!(err["code"], "R4201");
    assert_eq!(err["details"]["from"], "Created");
    assert_eq!(program.verification(&bad)["missingProofs"], 3);
    reject(
        &[
            graph,
            (
                "main.axv",
                &code.replace("ship(paid)", "transition(initial(Order),Shipped)"),
            ),
        ],
        "E2501",
    );
    reject(
        &[
            graph,
            ("main.axv", &code.replace("ship(paid)", "Order.Shipped")),
        ],
        "E2004",
    );
    for extra in [
        "        Shipped -> Paid",
        "        Paid -> Shipped",
        "        Detached -> Cancelled",
        "        Created -> Lost",
    ] {
        reject(
            &[(
                "life.spec.axv",
                &LIFE.replace("    terminal", &format!("{extra}\n    terminal")),
            )],
            "E2501",
        );
    }
}
#[test]
fn module_privacy_cannot_be_bypassed() {
    let lib = ("lib.axv", "module secrets\nfn internal()->Int{return 1;}");
    reject(
        &[lib, ("main.axv", "fn main()->Unit{secrets.internal();}")],
        "E2005",
    );
    reject(
        &[
            lib,
            (
                "main.axv",
                "module app\nimport secrets.internal\nfn main()->Unit{internal();}",
            ),
        ],
        "E2302",
    );
}
#[test]
fn match_generated_rejections() {
    let spec = "module api
pub spec Sign
    input
        n: Int
    output
        value: Int
    reject
        when n is negative
            Negative";
    let implementation = "module impls\nimport api.Sign\nimplement Sign(n:Int)->Int{return n;}";
    let main = "module app\nimport api.Sign\nfn main()->Unit effects [Console.Write]{for n in [2,-1]{print(match Sign(n){Ok(x)=>x,Err(reason)=>match reason{Negative=>0}});}}";
    assert_eq!(
        run(&[
            ("api.spec.axv", spec),
            ("sign.axv", implementation),
            ("main.axv", main)
        ]),
        "2\n0\n"
    );
}

#[test]
fn public_interfaces_and_generic_contracts() {
    reject(
        &[(
            "a.axv",
            "module a\nstruct Hidden { v:Int }\npub fn leak()->Option<Hidden>{return None;}",
        )],
        "E2302",
    );
    reject(
        &[
            (
                "a.axv",
                "module a\npub fn Foo()->Int{return 1;}\nstruct FooError { v:Int }",
            ),
            (
                "b.axv",
                "module b\nimport a.Foo\nfn f()->Int{return FooError(1).v;}",
            ),
        ],
        "E2005",
    );
    assert_eq!(
        run(&[
            (
                "api.spec.axv",
                "module api\npub spec fn echo<T>(x:T)->T { ensures result == x; effects []; }"
            ),
            (
                "main.axv",
                "module app\nimport api.echo\nimplement echo<T>(x:T)->T{return x;} fn main()->Unit effects [Console.Write]{print(echo(9));print(echo(true));}"
            )
        ]),
        "9\ntrue\n"
    );
}

#[test]
fn collection_contracts() {
    let spec = "spec First
    input
        items: List<Int>
    output
        first: Option<Int>
    guarantees
        first = get(items, 0)
        len(items) >= 0";
    let main = "implement First(items:List<Int>)->Option<Int>{return get(items,0);}
fn main()->Unit effects [Console.Write]{print(First([1,2]));print(First([]));}";
    assert_eq!(
        run(&[("first.spec.axv", spec), ("main.axv", main)]),
        "Some(1)\nNone\n"
    );
}

#[test]
fn nested_concept_fields_in_modules() {
    check(&files(&[(
        "domain.spec.axv",
        "module bank
entity Account
    fields
        id: Int
entity Receipt
    fields
        sender: Account
concept Identified
    applies to Receipt
    means
        sender.id > 0",
    )]))
    .unwrap();
}

#[test]
fn state_predicates_are_nominal_and_preserve_opaque_construction() {
    let contract = "module sales
entity Shipment
    fields
        order: Order
    invariants
        order is not in state Cancelled
spec Dispatch
    input
        shipment: Shipment
    output
        updated: Order
    rules
        shipment.order is in state Paid
    success
        updated is in state Shipped";
    let body = "module sales
implement Dispatch(shipment:Shipment)->Order{return transition(shipment.order,Shipped);}
fn main()->Unit effects [Console.Write]{
    let start=initial(Order);
    let paid=transition(start,Paid);
    print(Dispatch(Shipment(paid)));
    print(paid);
}";
    let graph = ("order.spec.axv", LIFE);
    let api = ("api.spec.axv", contract);
    let work = ("order.axv", body);
    assert_eq!(
        run(&[graph, api, work]),
        "sales.Order.Shipped\nsales.Order.Paid\n"
    );
    for invalid in [
        contract.replace("in state Paid", "in state Missing"),
        contract.replace("shipment.order is", "shipment is"),
        contract.replace("updated is", "true is"),
    ] {
        reject(&[graph, ("api.spec.axv", &invalid), work], "E2501");
    }
    for (before, after, code) in [
        ("Shipment(paid)", "Shipment(start)", "R4101"),
        (
            "Shipment(paid)",
            "Shipment(transition(start,Cancelled))",
            "R4103",
        ),
        (
            "transition(shipment.order,Shipped)",
            "shipment.order",
            "R4102",
        ),
    ] {
        let changed = body.replace(before, after);
        let sources = files(&[graph, api, ("order.axv", &changed)]);
        let err = check(&sources).unwrap().run(&mut vec![]).unwrap_err();
        assert_eq!(err.json(&sources)["code"], code);
    }
}
