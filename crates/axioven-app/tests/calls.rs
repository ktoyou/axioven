mod common;
use axioven_app::{BODY_LIMIT, Reply, decode, invoke};
use axiovenc::{Data, Shape, Sources};
use common::{program, transfer};
use serde_json::json;

#[test]
fn existing_bank_success_exact_limit_rejections_and_invalid_values() {
    let op = transfer();
    assert_eq!(op.name(), "Transfer");
    assert_eq!(op.rejections().len(), 5);
    let Shape::Record(fields) = op.input() else {
        panic!()
    };
    assert_eq!(fields["amount"], Shape::Decimal);
    let request = |id, amount: &str, balance: &str| {
        invoke(
            &op,
            json!({
                "sender":{"id":1,"balance":"100.50"},
                "receiver":{"id":id,"balance":balance},
                "amount":amount,"limit":"9223372036854.77"
            })
            .to_string()
            .as_bytes(),
        )
    };
    assert_eq!(
        request(2, "0.01", "9223372036854.76").json(),
        json!({
            "status":"Accepted","result":{"sender":{"id":1,"balance":"100.49"},
            "receiver":{"id":2,"balance":"9223372036854.77"}}
        })
    );
    for (id, amount, reason) in [
        (1, "0", "InvalidAmount"),
        (1, "101", "SameAccount"),
        (2, "101", "InsufficientFunds"),
        (2, "0.01", "CreditLimitExceeded"),
    ] {
        assert_eq!(
            request(id, amount, "9223372036854.77"),
            Reply::Rejected(format!("TransferError.{reason}"))
        );
    }
    for amount in [
        "0.001",
        "-1",
        "9223372036854.775808",
        "1e0",
        "--2",
        "01",
        "1.",
        "1.0.0",
        "+1",
        "-.1",
        " 2",
    ] {
        assert_eq!(request(2, amount, "1.00"), Reply::InvalidInput, "{amount}");
    }
    assert_eq!(request(0, "1", "0"), Reply::InvalidInput);
}

#[test]
fn strict_wire_format_no_duplicate_floating_or_extra_data() {
    for s in [
        r#"{"a":1,"\u0061":2}"#,
        r#"{"a":{"b":1,"b":2}}"#,
        "true",
        "[]",
        "{}{}",
        "null",
        r#"{"x":9223372036854775808}"#,
        r#"{"x":1.00}"#,
        r#"{"x":-1e90}"#,
        r#"{"x":null}"#,
    ] {
        assert_eq!(decode(s.as_bytes()), Err(Reply::Malformed), "{s}")
    }
    assert_eq!(decode(&[0xff]), Err(Reply::Malformed));
    let mut bytes = vec![b' '; BODY_LIMIT];
    bytes[..2].copy_from_slice(b"{}");
    assert!(decode(&bytes).is_ok());
    bytes.push(b' ');
    assert_eq!(decode(&bytes), Err(Reply::TooLarge));
    let op = program(
        "spec fn f(x:Int)->Int{}",
        "implement f(x:Int)->Int{return x;}",
    )
    .operation("f")
    .unwrap();
    for s in ["{}", r#"{"x":1,"z":1}"#, r#"{"y":0}"#, r#"{"x":"1"}"#] {
        assert_eq!(invoke(&op, s.as_bytes()), Reply::InvalidInput);
    }
    for i in [i64::MAX, i64::MIN] {
        assert_eq!(
            invoke(&op, json!({"x":i}).to_string().as_bytes()),
            Reply::Accepted(Data::Int(i))
        );
    }
}

#[test]
fn text_is_inert_and_millionths_are_exact() {
    let p = program(
        "spec fn echo(x:String,ok:Bool)->String{} spec fn amount(x:Decimal)->Decimal{} spec fn noop()->Unit{}",
        r#"
    implement echo(x:String,ok:Bool)->String{if ok{return x;} return "";}
    implement amount(x:Decimal)->Decimal{return x;}
    implement noop()->Unit{}
    "#,
    );
    let s = "\"}; print(0); // Привет\t🌲";
    assert_eq!(
        invoke(
            &p.operation("echo").unwrap(),
            json!({"x":s,"ok":true}).to_string().as_bytes()
        ),
        Reply::Accepted(Data::Text(s.into()))
    );
    assert_eq!(
        invoke(&p.operation("noop").unwrap(), b"{}").json(),
        json!({"status":"Accepted","result":null})
    );
    let op = p.operation("amount").unwrap();
    for x in ["-9223372036854.775808", "9223372036854.775807", "0.000001"] {
        assert_eq!(
            invoke(&op, json!({"x":x}).to_string().as_bytes()),
            Reply::Accepted(Data::Text(x.into()))
        );
    }
    for x in ["-9223372036854.775809", "9223372036854.775808", "0.0000001"] {
        assert_eq!(
            invoke(&op, json!({"x":x}).to_string().as_bytes()),
            Reply::InvalidInput
        );
    }
}

#[test]
fn fail_closed_for_non_api_or_protected_shapes() {
    for (spec, body, name) in [
        (
            "spec fn f()->Unit{effects [Console.Write];}",
            "implement f()->Unit{}",
            "f",
        ),
        (
            "module local\nspec fn f()->Int{}",
            "module local\nimplement f()->Int{return 1;}",
            "local.f",
        ),
        ("", "fn helper()->Int{return 1;}", "helper"),
        (
            "spec fn f()->Secret<Int>{}",
            "implement f()->Secret<Int>{return protect(7);}",
            "f",
        ),
        (
            "spec fn f(x:Request)->Int{}",
            "struct Request { key: Secret<String> } implement f(x:Request)->Int{return 1;}",
            "f",
        ),
        (
            "spec fn f(x:List<Int>)->Int{}",
            "implement f(x:List<Int>)->Int{return len(x);}",
            "f",
        ),
        ("", "", "absent"),
    ] {
        let p = program(spec, body);
        let err = p.operation(name).unwrap_err().json(&Sources::default());
        assert_eq!(err["code"], "E6301", "{name}");
    }
}

#[test]
fn distinguish_caller_errors_from_broken_implementations() {
    let p = program(
        "spec fn positive(x:Int)->Int{requires x>0;} spec fn outer(x:Int)->Int{} spec fn bad(x:Int)->Int{ensures result==x;}",
        "implement positive(x:Int)->Int{return x;} implement outer(x:Int)->Int{return positive(x);} implement bad(x:Int)->Int{return x+1;}",
    );
    let call = |name, body: &[u8]| invoke(&p.operation(name).unwrap(), body);
    assert_eq!(call("positive", br#"{"x":0}"#), Reply::InvalidInput);
    assert_eq!(call("outer", br#"{"x":0}"#), Reply::Fault("R4101"));
    assert_eq!(call("bad", br#"{"x":0}"#), Reply::Fault("R4102"));
    assert_eq!(
        call("bad", br#"{"x":9223372036854775807}"#),
        Reply::Fault("R4001")
    );
}

#[test]
fn independent_calls_share_only_checked_code() {
    let op = program(
        "spec fn half(x:Int)->Int{}",
        "implement half(x:Int)->Int{return 100/x;}",
    )
    .operation("half")
    .unwrap();
    std::thread::scope(|s| {
        for x in 0..12 {
            let op = &op;
            s.spawn(move || {
                let got = invoke(op, json!({"x":x}).to_string().as_bytes());
                assert_eq!(
                    got,
                    if x == 0 {
                        Reply::Fault("R4002")
                    } else {
                        Reply::Accepted(Data::Int(100 / x))
                    }
                );
            });
        }
    });
}

#[test]
fn public_layout_expansion_is_bounded_even_for_shared_subrecords() {
    for (depth, branching, allowed) in [
        (32, false, true),
        (33, false, false),
        (8, true, true),
        (10, true, false),
    ] {
        let mut ty = String::from("Int");
        let mut body = String::new();
        for n in 0..depth {
            let other = if branching {
                format!(",other:{ty}")
            } else {
                String::new()
            };
            body.push_str(&format!("struct D{n} {{ item:{ty}{other} }}\n"));
            ty = format!("D{n}");
        }
        let spec = format!("spec fn checkLayout(x:{ty})->Int{{}}");
        body.push_str(&format!("implement checkLayout(x:{ty})->Int{{return 1;}}"));
        let p = program(&spec, &body);
        let got = p.operation("checkLayout");
        assert_eq!(got.is_ok(), allowed, "depth {depth} branching {branching}");
        if !allowed {
            assert_eq!(got.unwrap_err().json(&Sources::default())["code"], "E6301");
        }
    }
}
