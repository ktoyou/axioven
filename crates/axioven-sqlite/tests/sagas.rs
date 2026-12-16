use axioven_app::{
    Reply, decode,
    trace::{Trace, event_id},
};
use axioven_sqlite::{
    Confirmation, Consumption, Database, Event,
    saga::{Decision, State, Workflow},
};
use axiovenc::Data;

const PLAN: &[(&str, &str)] = &[
    ("inventory.reserve", "inventory.release"),
    ("payments.charge", "payments.refund"),
    ("orders.complete", "orders.cancel"),
];
const ID: &str = "order-12";
fn input() -> Data {
    decode(br#"{"id":12,"amount":"80.01"}"#).unwrap()
}
fn workflow() -> Workflow {
    Workflow::new("checkout-v1", PLAN).unwrap()
}
fn take(db: &Database, topic: &str) -> Event {
    let claim = db.claim(topic, 0).unwrap().unwrap();
    let event = claim.event().clone();
    db.finish(claim, Confirmation::Confirmed, 0).unwrap();
    event
}
fn process(coordinator: &Database, worker: &Database, topic: &str, outcome: Decision) -> Event {
    let run = workflow();
    let command = take(coordinator, topic);
    let execute = || {
        worker.consume("participant", &command, |tx, trace| {
            run.work(tx, trace, &command, |records, action| {
                assert_eq!(action.input, &input());
                assert_eq!(action.instance, ID);
                let pair = PLAN[action.step];
                assert_eq!(topic, if action.compensating { pair.1 } else { pair.0 });
                records.insert(topic, action.input)?;
                Ok(outcome)
            })
        })
    };
    assert_eq!(execute().unwrap(), Consumption::Applied);
    assert_eq!(execute().unwrap(), Consumption::Duplicate);
    if outcome == Decision::Refused {
        assert_eq!(worker.get(topic, 12), Err(Reply::NotFound));
    }
    let reply = take(worker, run.results());
    assert_eq!(&command.traceparent()[3..35], &reply.traceparent()[3..35]);
    assert!(worker.claim(run.results(), 100).unwrap().is_none());
    let advance = || {
        coordinator.consume("orchestrator", &reply, |tx, trace| {
            run.advance(tx, trace, &reply)
        })
    };
    assert_eq!(advance().unwrap(), Consumption::Applied);
    assert_eq!(advance().unwrap(), Consumption::Duplicate);
    reply
}

#[test]
fn successful_workflow_survives_restart_and_rejects_stale_results() {
    let dir = std::env::temp_dir().join(event_id().unwrap());
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("flow.sqlite");
    let db = Database::open(&path).unwrap();
    let worker = Database::memory().unwrap();
    let run = workflow();
    assert_eq!(run.start(&db, ID, &input()), Ok(State::Running(0)));
    let old = process(&db, &worker, PLAN[0].0, Decision::Succeeded);
    drop(db);
    let db = Database::open(&path).unwrap();
    assert_eq!(run.start(&db, ID, &input()), Ok(State::Running(1)));
    assert_eq!(
        run.start(&db, ID, &decode(b"{}").unwrap()),
        Err(Reply::KeyConflict)
    );
    let revised = Workflow::new("checkout-v1", &PLAN[..2]).unwrap();
    assert_eq!(revised.status(&db, ID), Err(Reply::KeyConflict));
    assert_eq!(
        db.consume("other", &old, |tx, t| run.advance(tx, t, &old)),
        Err(Reply::KeyConflict)
    );
    assert_eq!(run.status(&db, ID), Ok(State::Running(1)));
    process(&db, &worker, PLAN[1].0, Decision::Succeeded);
    process(&db, &worker, PLAN[2].0, Decision::Succeeded);
    assert_eq!(run.start(&db, ID, &input()), Ok(State::Completed));
    assert_eq!(run.retry_compensation(&db, ID), Err(Reply::KeyConflict));
    for (a, b) in PLAN {
        assert_eq!(worker.get(a, 12), Ok(input()));
        for topic in [a, b] {
            assert!(db.claim(topic, 100).unwrap().is_none());
        }
    }
    drop(db);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn refusal_compensates_only_successful_steps_in_reverse_and_resumes_after_repair() {
    for failed in 0..PLAN.len() {
        let db = Database::memory().unwrap();
        let worker = Database::memory().unwrap();
        let run = workflow();
        run.start(&db, ID, &input()).unwrap();
        for (command, _) in &PLAN[..failed] {
            process(&db, &worker, command, Decision::Succeeded);
        }
        process(&db, &worker, PLAN[failed].0, Decision::Refused);
        assert!(db.claim(PLAN[failed].1, 100).unwrap().is_none());
        for i in (0..failed).rev() {
            assert_eq!(run.status(&db, ID), Ok(State::Compensating(i)));
            if i == 1 {
                process(&db, &worker, PLAN[i].1, Decision::Refused);
                assert_eq!(run.status(&db, ID), Ok(State::Blocked(i)));
                assert!(db.claim(PLAN[0].1, 100).unwrap().is_none());
                run.retry_compensation(&db, ID).unwrap();
                assert_eq!(run.retry_compensation(&db, ID), Err(Reply::KeyConflict));
            }
            process(&db, &worker, PLAN[i].1, Decision::Succeeded);
            assert_eq!(worker.get(PLAN[i].1, 12), Ok(input()));
        }
        assert_eq!(run.status(&db, ID), Ok(State::Compensated));
    }
}

#[test]
fn worker_crash_and_wrong_direction_never_consume_the_command() {
    let db = Database::memory().unwrap();
    let worker = Database::memory().unwrap();
    let run = workflow();
    run.start(&db, ID, &input()).unwrap();
    let event = take(&db, PLAN[0].0);
    let wrong = Event::from_bytes(
        String::from_utf8_lossy(event.bytes())
            .replace(
                "\"topic\":\"inventory.reserve\"",
                "\"topic\":\"inventory.release\"",
            )
            .as_bytes(),
    )
    .unwrap();
    assert_eq!(
        worker.consume("worker", &wrong, |tx, t| run.work(
            tx,
            t,
            &wrong,
            |_, _| panic!()
        )),
        Err(Reply::KeyConflict)
    );
    let act = |tx: &axioven_sqlite::Records<'_>, trace: &Trace| {
        run.work(tx, trace, &event, |tx, action| {
            tx.insert("reservation", action.input)?;
            Err(Reply::Unavailable)
        })
    };
    assert_eq!(
        worker.consume("worker", &event, act),
        Err(Reply::Unavailable)
    );
    assert_eq!(worker.get("reservation", 12), Err(Reply::NotFound));
    assert!(worker.claim(run.results(), 0).unwrap().is_none());
    assert_eq!(
        worker.consume("worker", &event, |tx, t| run.work(
            tx,
            t,
            &event,
            |records, action| {
                records.insert("reservation", action.input)?;
                Ok(Decision::Succeeded)
            }
        )),
        Ok(Consumption::Applied)
    );
    assert_eq!(worker.get("reservation", 12), Ok(input()));
    assert!(worker.claim(run.results(), 0).unwrap().is_some());
}
