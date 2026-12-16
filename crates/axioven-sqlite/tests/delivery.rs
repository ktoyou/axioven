#[path = "../examples/common/mod.rs"]
mod common;
use axioven_app::{Metadata, Reply, decode, trace::Trace};
use axioven_sqlite::{Confirmation, Consumption, Database, Event, Fault, TestLink};
use axiovenc::Data;
use common::{bank, seed};
use serde_json::{Value, json};
use std::{
    process::Command,
    sync::{Arc, Barrier},
    thread,
};

const TOPIC: &str = "bank.transferred";
const PARENT: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
const TRANSFER: &[u8] = br#"{"sender":1,"receiver":2,"amount":"80.01"}"#;

fn payload() -> Data {
    decode(br#"{"id":7,"text":"fixture-private"}"#).unwrap()
}
fn queue(db: &Database, key: &str) -> String {
    let mut id = String::new();
    let reply = db.transaction(|tx| {
        id = tx
            .enqueue(TOPIC, key, &payload(), &Trace::start(None).unwrap())
            .unwrap();
        Reply::Accepted(Data::Unit)
    });
    assert!(reply.completed());
    id
}

#[test]
fn process_death_precedes_commit() {
    const CHILD: &str = "AXIOVEN_TEST_CRASH_DB";
    if let Some(path) = std::env::var_os(CHILD) {
        let db = Database::open(path).unwrap();
        db.transaction(|tx| {
            tx.insert("applied", &payload()).unwrap();
            tx.enqueue(TOPIC, "7", &payload(), &Trace::start(None).unwrap())
                .unwrap();
            std::process::exit(73)
        });
        panic!("child reached commit")
    }
    let dir = std::env::temp_dir().join(format!("axioven-crash-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("test.sqlite");
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "process_death_precedes_commit"])
        .env(CHILD, &path)
        .output()
        .unwrap();
    assert_eq!(child.status.code(), Some(73));
    let db = Database::open(&path).unwrap();
    assert_eq!(db.get("applied", 7), Err(Reply::NotFound));
    assert!(db.claim(TOPIC, 1).unwrap().is_none());
    drop(db);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn replay_refusal_duplicate_delivery_and_lost_ack_share_one_lineage() {
    let source = Database::memory().unwrap();
    assert!(seed(&source).completed());
    let app = bank(source.clone()).unwrap();
    let meta = Metadata::keyed("fixture-private")
        .unwrap()
        .traced(Some(PARENT))
        .unwrap();
    let dispatch = || app.dispatch_with("/transfers", TRANSFER, &meta);
    let reply = dispatch();
    assert_eq!(reply.status(), 200);
    assert_eq!(dispatch(), reply);
    assert_eq!(app.dispatch("/transfers", TRANSFER).status(), 409);
    let mut link = TestLink::default();
    let claim = source.claim(TOPIC, 100).unwrap().unwrap();
    assert_eq!(claim.event().partition(), "1");
    let id = claim.event().id().to_owned();
    let result = link.publish(claim.event(), Fault::LoseConfirmation);
    source.finish(claim, result, 100).unwrap();
    assert!(source.claim(TOPIC, 100).unwrap().is_none());
    let claim = source.claim(TOPIC, 101).unwrap().unwrap();
    assert_eq!(claim.attempt(), 2);
    let result = link.publish(claim.event(), Fault::Duplicate);
    source.finish(claim, result, 101).unwrap();
    assert!(source.claim(TOPIC, 500).unwrap().is_none());
    assert_eq!(link.delivered.len(), 3);
    let dest = Database::memory().unwrap();
    for (n, event) in link.delivered.iter().enumerate() {
        assert_eq!(id, event.id());
        let received = Event::from_bytes(event.bytes()).unwrap();
        let result = dest
            .consume("audit", &received, |tx, trace| {
                tx.insert("processed", &payload())?;
                tx.enqueue("audit.completed", "7", &payload(), trace)?;
                Ok(())
            })
            .unwrap();
        assert_eq!(
            result,
            if n == 0 {
                Consumption::Applied
            } else {
                Consumption::Duplicate
            }
        );
    }
    assert_eq!(dest.get("processed", 7), Ok(payload()));
    let next = dest.claim("audit.completed", 101).unwrap().unwrap();
    let trace_id = &PARENT[3..35];
    assert_eq!(&next.event().traceparent()[3..35], trace_id);
    dest.finish(next, Confirmation::Confirmed, 101).unwrap();
    assert!(dest.claim("audit.completed", 200).unwrap().is_none());
    let a = source.spans(trace_id).unwrap();
    let b = dest.spans(trace_id).unwrap();
    assert_eq!(a.len(), 4);
    let span = |name: &str| a.iter().find(|s| s["name"] == name).unwrap();
    assert_eq!(span("Transfer")["parentId"], &PARENT[36..52]);
    assert_eq!(
        span("outbox.enqueue")["parentId"],
        span("Transfer")["spanId"]
    );
    let consumers: Vec<_> = b.iter().filter(|s| s["name"] == "inbox.consume").collect();
    assert_eq!(consumers.len(), 3);
    assert_ne!(consumers[0]["spanId"], consumers[1]["spanId"]);
    assert!(
        consumers
            .iter()
            .all(|s| s["parentId"] == span("outbox.enqueue")["spanId"])
    );
    let printed = json!([a, b]).to_string();
    for secret in ["fixture-private", "80.01", "balance", "accounts"] {
        assert!(!printed.contains(secret))
    }
}

#[test]
fn crash_after_publish_stale_lease_and_partition_blocking() {
    let db = Database::memory().unwrap();
    let first = queue(&db, "7");
    let second = queue(&db, "7");
    let other = queue(&db, "8");
    let old = db.claim(TOPIC, 0).unwrap().unwrap();
    let mut link = TestLink::default();
    assert_eq!(
        link.publish(old.event(), Fault::None),
        Confirmation::Confirmed
    );
    let ahead = db.claim(TOPIC, 0).unwrap().unwrap();
    assert_eq!(ahead.event().id(), other);
    db.finish(ahead, Confirmation::Confirmed, 1).unwrap();
    assert!(db.claim(TOPIC, 29).unwrap().is_none());
    let newer = db.claim(TOPIC, 30).unwrap().unwrap();
    assert_eq!(newer.event().id(), first);
    assert_eq!(
        db.finish(old, Confirmation::Confirmed, 31),
        Err(Reply::KeyConflict)
    );
    let confirmed = link.publish(newer.event(), Fault::None);
    db.finish(newer, confirmed, 31).unwrap();
    assert_eq!(link.delivered[0].bytes(), link.delivered[1].bytes());
    assert_eq!(db.claim(TOPIC, 31).unwrap().unwrap().event().id(), second);
}

#[test]
fn bounded_backoff_parking_and_expired_last_attempt() {
    let db = Database::memory().unwrap();
    let id = queue(&db, "7");
    let mut link = TestLink::default();
    for (n, now) in [0, 1, 3, 7, 15].into_iter().enumerate() {
        let claim = db.claim(TOPIC, now).unwrap().unwrap();
        assert_eq!(claim.attempt(), n as u32 + 1);
        let result = link.publish(claim.event(), Fault::BeforePublish);
        db.finish(claim, result, now).unwrap();
        assert!(db.claim(TOPIC, now).unwrap().is_none());
    }
    assert!(link.delivered.is_empty());
    assert_eq!(db.parked(TOPIC).unwrap(), std::slice::from_ref(&id));
    db.redrive(&id).unwrap();
    assert_eq!(db.redrive(&id), Err(Reply::NotFound));
    for n in 0..5 {
        let lease = db.claim(TOPIC, 20 + n * 30).unwrap().unwrap();
        assert_eq!(lease.attempt(), n as u32 + 1);
        drop(lease);
    }
    assert!(db.claim(TOPIC, 170).unwrap().is_none());
    assert_eq!(db.parked(TOPIC).unwrap(), [id]);
}

#[test]
fn failed_inbox_rolls_back_effect_marker_and_followup_then_redelivery_commits() {
    let db = Database::memory().unwrap();
    queue(&db, "7");
    let claim = db.claim(TOPIC, 0).unwrap().unwrap();
    let event = claim.event();
    let failed = db.consume("consumer", event, |tx, trace| {
        tx.insert("processed", event.payload())?;
        tx.enqueue("follow", "7", event.payload(), trace)?;
        Err(Reply::Unavailable)
    });
    assert_eq!(failed, Err(Reply::Unavailable));
    assert_eq!(db.get("processed", 7), Err(Reply::NotFound));
    assert!(db.claim("follow", 100).unwrap().is_none());
    let gate = Arc::new(Barrier::new(2));
    let tasks = [1, 2].map(|_| {
        let (db, event, gate) = (db.clone(), event.clone(), gate.clone());
        thread::spawn(move || {
            gate.wait();
            db.consume("consumer", &event, |tx, _| {
                tx.insert("processed", event.payload())
            })
            .unwrap()
        })
    });
    let results = tasks.map(|h| h.join().unwrap());
    assert!(results.contains(&Consumption::Applied) && results.contains(&Consumption::Duplicate));
    let mut data: Value = serde_json::from_slice(event.bytes()).unwrap();
    data["payload"]["id"] = json!(9);
    let changed = Event::from_bytes(data.to_string().as_bytes()).unwrap();
    assert_eq!(
        db.consume("consumer", &changed, |_, _| panic!()),
        Err(Reply::KeyConflict)
    );
    assert_eq!(
        db.consume("independent", event, |_, _| Ok(())),
        Ok(Consumption::Applied)
    );
}

#[test]
fn versioning_and_trace_validation_fail_closed() {
    let db = Database::memory().unwrap();
    queue(&db, "7");
    let claim = db.claim(TOPIC, 0).unwrap().unwrap();
    let mut wire: Value = serde_json::from_slice(claim.event().bytes()).unwrap();
    wire["extension"] = json!("extra");
    let event = Event::from_bytes(wire.to_string().as_bytes()).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(event.bytes()).unwrap(),
        wire
    );
    for (key, value) in [
        ("version", json!(2)),
        ("traceparent", json!("bad")),
        ("eventId", json!("")),
        ("partitionKey", json!("")),
        ("topic", json!("../x")),
        ("payload", json!("x")),
    ] {
        let mut bad = wire.clone();
        bad[key] = value;
        assert!(Event::from_bytes(bad.to_string().as_bytes()).is_err());
    }
    for p in [
        PARENT.to_uppercase(),
        PARENT.replace(&PARENT[3..35], &"0".repeat(32)),
        PARENT.replace(&PARENT[36..52], &"0".repeat(16)),
        format!("{PARENT}-extra"),
        PARENT.replace("00-", "ff-"),
    ] {
        assert!(!Trace::valid(&p));
        assert!(Trace::start(Some(&p)).unwrap().parent().is_none());
    }
}
