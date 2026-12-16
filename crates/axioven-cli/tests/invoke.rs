use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn call(example: &str, name: &str, body: Value, success: bool) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_axioven"))
        .current_dir(format!("../../examples/{example}"))
        .args(["invoke", name])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(body.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.success(), success, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn invoke_saved_contracts_without_entering_main() {
    assert_eq!(
        call("bank", "withdraw", json!({"amount":20,"balance":100}), true),
        json!({"status":"Accepted","result":80})
    );
    assert_eq!(
        call(
            "bank",
            "withdraw",
            json!({"amount":200,"balance":100}),
            false
        ),
        json!({"status":"InvalidInput"})
    );
    let mut request = json!({"sender":{"id":1,"balance":"100","reserve":"90"},"receiver":{"id":2,"balance":"0","reserve":"0"},"amount":"10","receiverLimit":"100"});
    let got = call("verified", "bank.api.Transfer", request.clone(), true);
    assert_eq!(
        got,
        json!({"status":"Accepted","result":{"sender":{"id":1,"balance":"90.00","reserve":"90.00"},"receiver":{"id":2,"balance":"10.00","reserve":"0.00"}}})
    );
    request["amount"] = json!("10.01");
    assert_eq!(
        call("verified", "bank.api.Transfer", request, false),
        json!({"status":"InvalidInput"})
    );
    let rejected = call(
        "rejections",
        "Transfer",
        json!({"sender":{"id":1,"balance":"0"},"receiver":{"id":2,"balance":"1"},"amount":"1","limit":"10"}),
        true,
    );
    assert_eq!(
        rejected,
        json!({"status":"Rejected","reason":"TransferError.InsufficientFunds"})
    );
}

#[test]
fn binding_rejects_protected_data_before_waiting_for_a_body() {
    for name in ["main", "bank.request.RequestId"] {
        let o = Command::new(env!("CARGO_BIN_EXE_axioven"))
            .current_dir("../../examples/protected")
            .args(["invoke", name])
            .output()
            .unwrap();
        assert!(!o.status.success() && o.stdout.is_empty());
        let err = String::from_utf8(o.stderr).unwrap();
        assert!(err.contains("E6301") && !err.contains("fixture-only"));
    }
}

#[test]
fn openapi_uses_only_selected_operations_and_never_partially_writes() {
    let run = |names: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_axioven"))
            .current_dir("../../examples/verified")
            .arg("openapi")
            .args(names)
            .output()
            .unwrap()
    };
    let output = run(&["bank.api.Transfer", "bank.api.Withdraw"]);
    assert!(output.status.success() && output.stderr.is_empty());
    assert_eq!(
        output.stdout,
        run(&["bank.api.Withdraw", "bank.api.Transfer"]).stdout
    );
    let doc: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(doc["openapi"], "3.1.0");
    assert_eq!(doc["paths"].as_object().unwrap().len(), 2);
    assert_eq!(
        doc["paths"]["/bank.api.Transfer"]["post"]["operationId"],
        "bank.api.Transfer"
    );
    for names in [
        &[][..],
        &["bank.api.Withdraw", "main"],
        &["bank.api.Transfer", "bank.api.Transfer"],
    ] {
        let o = run(names);
        assert!(!o.status.success() && o.stdout.is_empty() && !o.stderr.is_empty());
    }
}
