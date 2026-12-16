#[path = "../examples/common/mod.rs"]
mod common;
use axioven_app::{Handler, Reply, decode, encode};
use axioven_sqlite::{Database, Stored};
use axiovenc::{Data, Sources, check};
use common::{bank, seed, transfer};
use rusqlite::Connection;
use serde_json::json;
use std::{
    path::PathBuf,
    sync::{Arc, Barrier},
    thread,
};

const MONEY: &[u8] = br#"{"sender":1,"receiver":2,"amount":"80.01"}"#;

struct File(PathBuf);
impl File {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("axioven-storage-{}-{name}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path.join("ledger.sqlite"))
    }
}
impl Drop for File {
    fn drop(&mut self) {
        std::fs::remove_dir_all(self.0.parent().unwrap()).unwrap();
    }
}

fn balances(db: &Database, a: &str, b: &str) {
    for (id, value) in [(1, a), (2, b)] {
        assert_eq!(
            encode(&db.get("accounts", id).unwrap()),
            json!({"id":id,"balance":value})
        );
    }
}

#[test]
fn projected_api_trusts_only_loaded_accounts_and_preserves_a_rejected_state() {
    let db = Database::memory().unwrap();
    assert!(seed(&db).completed());
    let app = bank(db.clone()).unwrap();
    let spec = app.openapi();
    let schema = &spec["paths"]["/transfers"]["post"]["requestBody"]["content"]["application/json"]
        ["schema"];
    assert_eq!(schema["required"], json!(["amount", "receiver", "sender"]));
    assert_eq!(schema["properties"]["sender"]["type"], "integer");
    assert!(schema["properties"].get("limit").is_none());
    assert_eq!(
        app.dispatch("/transfers", MONEY).json(),
        json!({"status":"Accepted","result":{
            "sender":{"id":1,"balance":"19.99"},"receiver":{"id":2,"balance":"90.01"}
        }})
    );
    assert_eq!(seed(&db), Reply::Unavailable);
    for input in [
        r#"{"sender":{"id":1,"balance":"999"},"receiver":2,"amount":"1"}"#,
        r#"{"sender":1,"receiver":2,"amount":"0.001"}"#,
        r#"{"sender":1,"receiver":2,"amount":"1","limit":"9000"}"#,
        r#"{"sender":1,"receiver":2}"#,
    ] {
        assert_eq!(
            app.dispatch("/transfers", input.as_bytes()),
            Reply::InvalidInput
        );
    }
    assert_eq!(
        app.dispatch("/transfers", br#"{"sender":1,"receiver":1,"amount":"0"}"#),
        Reply::Rejected("TransferError.InvalidAmount".into())
    );
    assert_eq!(
        app.dispatch("/transfers", br#"{"sender":1,"receiver":1,"amount":"1"}"#),
        Reply::Rejected("TransferError.SameAccount".into())
    );
    assert_eq!(
        app.dispatch("/transfers", br#"{"sender":1,"receiver":3,"amount":"1"}"#),
        Reply::NotFound
    );
    assert_eq!(
        app.dispatch("/transfers", MONEY),
        Reply::Rejected("TransferError.InsufficientFunds".into())
    );
    balances(&db, "19.99", "90.01");
    assert_eq!(
        Database::memory().unwrap().get("accounts", 1),
        Err(Reply::NotFound)
    );
}

#[test]
fn fail_the_second_write_after_the_first_and_reopen() {
    let file = File::new("rollback");
    let db = Database::open(&file.0).unwrap();
    assert!(seed(&db).completed());
    let admin = Connection::open(&file.0).unwrap();
    admin
        .execute_batch(
            "CREATE TRIGGER reject_credit BEFORE UPDATE ON axioven_records
        WHEN NEW.id=2 AND (SELECT body FROM axioven_records WHERE id=1) LIKE '%19.99%'
        BEGIN SELECT RAISE(ABORT,'private storage detail'); END;",
        )
        .unwrap();
    let app = bank(db.clone()).unwrap();
    assert_eq!(app.dispatch("/transfers", MONEY), Reply::Unavailable);
    balances(&db, "100.00", "10.00");
    admin.execute_batch("DROP TRIGGER reject_credit").unwrap();
    assert!(app.dispatch("/transfers", MONEY).completed());
    drop((admin, app, db));
    balances(&Database::open(&file.0).unwrap(), "19.99", "90.01");
}

#[test]
fn separate_connections_cannot_both_spend_the_same_snapshot() {
    let file = File::new("race");
    let db = Database::open(&file.0).unwrap();
    assert!(seed(&db).completed());
    let barrier = Arc::new(Barrier::new(2));
    let handles = [1, 2].map(|_| {
        let gate = barrier.clone();
        let app = bank(Database::open(&file.0).unwrap()).unwrap();
        thread::spawn(move || {
            gate.wait();
            app.dispatch("/transfers", MONEY)
        })
    });
    let mut codes = handles.map(|h| h.join().unwrap().status());
    codes.sort();
    assert_eq!(codes, [200, 409]);
    balances(&db, "19.99", "90.01");
}

#[test]
fn invalid_receipt_or_implementation_cannot_commit() {
    let db = Database::memory().unwrap();
    assert!(seed(&db).completed());
    for (pred, expression, expected) in [
        (
            "ensures result.sender.id==0;",
            "receiver",
            Reply::Fault("R4102"),
        ),
        ("", "sender", Reply::Unavailable),
    ] {
        let mut s = Sources::default();
        s.add(
            "test.spec.axv".into(),
            format!("spec fn change(sender:Account,receiver:Account)->Receipt{{{pred}}}"),
        );
        s.add("test.axv".into(),format!("struct Account{{id:Int,balance:Decimal}} struct Receipt{{sender:Account,receiver:Account}}
            implement change(sender:Account,receiver:Account)->Receipt{{return Receipt(Account(sender.id,0.00),{expression});}}"));
        let op = Arc::new(check(&s).unwrap()).operation("change").unwrap();
        let handler = Stored::new(
            op,
            db.clone(),
            &[("sender", "accounts"), ("receiver", "accounts")],
            &[],
        )
        .unwrap();
        assert_eq!(
            handler.handle(decode(br#"{"sender":1,"receiver":2}"#).unwrap()),
            expected
        );
        balances(&db, "100.00", "10.00");
    }
}

#[test]
fn bad_composition_or_corrupt_state_never_exposes_database_details() {
    let file = File::new("corrupt");
    let db = Database::open(&file.0).unwrap();
    assert!(seed(&db).completed());
    let op = transfer().unwrap();
    let build = |names: &[(&str, &str)], args: &[(&str, Data)]| {
        Stored::new(op.clone(), db.clone(), names, args)
    };
    assert!(build(&[], &[]).is_err());
    assert!(build(&[("sender", "a")], &[("limit", Data::Text("-5.00".into()))]).is_err());
    assert!(build(&[("amount", "accounts")], &[]).is_err());
    assert!(build(&[("sender", "a"), ("sender", "b")], &[]).is_err());
    assert!(build(&[("sender", "a")], &[("sender", Data::Int(1))]).is_err());
    assert!(build(&[("sender", "a")], &[("amount", Data::Int(2))]).is_err());
    let admin = Connection::open(&file.0).unwrap();
    admin
        .execute(
            "UPDATE axioven_records SET body=?1 WHERE id=2",
            [r#"{"id":1,"balance":"sensitive"}"#],
        )
        .unwrap();
    let reply = bank(db.clone()).unwrap().dispatch("/transfers", MONEY);
    assert_eq!(reply.json(), json!({"status":"Unavailable"}));
    assert_eq!(encode(&db.get("accounts", 1).unwrap())["balance"], "100.00");
}

#[test]
fn parameter_binding_and_explicit_abort_leave_no_row() {
    let db = Database::memory().unwrap();
    let name = "records' or 1=1 --";
    let obj = decode(br#"{"id":9,"value":"a'b"}"#).unwrap();
    assert_eq!(
        db.transaction(|tx| {
            tx.insert(name, &obj).unwrap();
            assert_eq!(tx.get(name, 9).unwrap(), obj);
            Reply::Forbidden
        }),
        Reply::Forbidden
    );
    assert_eq!(db.get(name, 9), Err(Reply::NotFound));
    assert!(
        db.transaction(|tx| {
            tx.insert(name, &obj).unwrap();
            Reply::Accepted(Data::Unit)
        })
        .completed()
    );
    assert_eq!(db.get(name, 9).unwrap(), obj);
    assert_eq!(db.get("records", 9), Err(Reply::NotFound));
}

#[test]
fn deferred_commit_failure_rolls_back_both_updates_and_no_receipt_escapes() {
    let file = File::new("deferred");
    let db = Database::open(&file.0).unwrap();
    assert!(seed(&db).completed());
    let admin = Connection::open(&file.0).unwrap();
    admin
        .execute_batch(
            "CREATE TABLE owners(id INTEGER PRIMARY KEY);
        CREATE TABLE pending(owner INTEGER REFERENCES owners(id) DEFERRABLE INITIALLY DEFERRED);
        CREATE TRIGGER reject_at_commit AFTER UPDATE ON axioven_records
        BEGIN INSERT INTO pending(owner) VALUES (10); END;",
        )
        .unwrap();
    let app = bank(db.clone()).unwrap();
    assert_eq!(app.dispatch("/transfers", MONEY), Reply::Unavailable);
    balances(&db, "100.00", "10.00");
    admin.execute("INSERT INTO owners VALUES(10)", []).unwrap();
    assert_eq!(app.dispatch("/transfers", MONEY).status(), 200);
    balances(&db, "19.99", "90.01");
}

#[test]
fn same_key_races_and_replays_even_after_restart_and_later_mutations() {
    let file = File::new("replay");
    let db = Database::open(&file.0).unwrap();
    assert!(seed(&db).completed());
    let gate = Arc::new(Barrier::new(2));
    let calls = [1, 2].map(|_| {
        let gate = gate.clone();
        let app = bank(Database::open(&file.0).unwrap()).unwrap();
        thread::spawn(move || {
            gate.wait();
            app.dispatch_with(
                "/transfers",
                MONEY,
                &axioven_app::Metadata::keyed("transfer_9").unwrap(),
            )
        })
    });
    let [first, replay] = calls.map(|t| t.join().unwrap());
    assert_eq!(first.status(), 200);
    assert_eq!(first, replay);
    balances(&db, "19.99", "90.01");
    drop(db);
    let db = Database::open(&file.0).unwrap();
    let app = bank(db.clone()).unwrap();
    let keyed = |key, body: &[u8]| {
        app.dispatch_with(
            "/transfers",
            body,
            &axioven_app::Metadata::keyed(key).unwrap(),
        )
    };
    let denied = keyed("denied", MONEY);
    assert_eq!(
        denied,
        Reply::Rejected("TransferError.InsufficientFunds".into())
    );
    assert_eq!(
        app.dispatch(
            "/transfers",
            br#"{"sender":2,"receiver":1,"amount":"80.01"}"#
        )
        .status(),
        200
    );
    assert_eq!(keyed("denied", MONEY), denied);
    assert_eq!(
        keyed(
            "transfer_9",
            br#"{ "amount":"80.01", "receiver":2,"sender":1}"#
        ),
        first
    );
    assert_eq!(
        keyed("transfer_9", br#"{"sender":1,"receiver":2,"amount":"1"}"#),
        Reply::KeyConflict
    );
    balances(&db, "100.00", "10.00");
}

#[test]
fn scope_is_injected_and_failed_decision_insert_rolls_back_both_writes() {
    let file = File::new("scopes");
    let db = Database::open(&file.0).unwrap();
    assert!(seed(&db).completed());
    let admin = Connection::open(&file.0).unwrap();
    let handler = || {
        Stored::new(
            transfer().unwrap(),
            db.clone(),
            &[("sender", "accounts"), ("receiver", "accounts")],
            &[("limit", Data::Text("1000".into()))],
        )
        .unwrap()
    };
    let call = |scope, caller, amount: &str| {
        let op = handler().with_replay(scope, caller).unwrap();
        let input = decode(
            json!({"sender":1,"receiver":2,"amount":amount})
                .to_string()
                .as_bytes(),
        )
        .unwrap();
        op.handle_with(input, &axioven_app::Metadata::keyed("re-used").unwrap())
    };
    assert!(handler().with_replay("", "alice").is_err());
    assert_eq!(call("v1", "alice", "-1"), Reply::InvalidInput);
    admin.execute_batch("CREATE TRIGGER broken BEFORE INSERT ON axioven_decisions BEGIN SELECT RAISE(ABORT,'internal'); END;").unwrap();
    assert_eq!(call("v1", "alice", "10"), Reply::Unavailable);
    balances(&db, "100.00", "10.00");
    admin.execute_batch("DROP TRIGGER broken").unwrap();
    for (service, caller) in [("v1", "alice"), ("v1", "bob"), ("v2", "alice")] {
        assert_eq!(call(service, caller, "1").status(), 200);
        assert_eq!(call(service, caller, "1.00"), Reply::KeyConflict);
    }
    balances(&db, "97.00", "13.00");
}

#[test]
fn outbox_failure_aborts_ledger_and_replay_decision() {
    let file = File::new("outbox");
    let db = Database::open(&file.0).unwrap();
    assert!(seed(&db).completed());
    let app = bank(db.clone()).unwrap();
    let admin = Connection::open(&file.0).unwrap();
    admin.execute_batch("CREATE TRIGGER broken_outbox BEFORE INSERT ON axioven_outbox BEGIN SELECT RAISE(ABORT,'internal'); END;").unwrap();
    let key = axioven_app::Metadata::keyed("failed-publication").unwrap();
    assert_eq!(
        app.dispatch_with("/transfers", MONEY, &key),
        Reply::Unavailable
    );
    balances(&db, "100.00", "10.00");
    admin.execute_batch("DROP TRIGGER broken_outbox").unwrap();
    assert_eq!(app.dispatch_with("/transfers", MONEY, &key).status(), 200);
    balances(&db, "19.99", "90.01");
    assert!(db.claim("bank.transferred", 0).unwrap().is_some());
}
