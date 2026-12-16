//! Run a checkout across independent stores. Simulate a refusal at the final step.
#![forbid(unsafe_code)]
use axioven_app::{Reply, decode};
use axioven_sqlite::{
    Confirmation, Database, Storage,
    saga::{Decision, State, Workflow},
};
use axiovenc::Data;

const PLAN: &[(&str, &str)] = &[
    ("inventory.reserve", "inventory.release"),
    ("payments.charge", "payments.refund"),
    ("orders.complete", "orders.cancel"),
];

fn main() -> Storage<()> {
    let coordinator = Database::memory()?;
    let participant = Database::memory()?;
    let flow = Workflow::new("checkout-v1", PLAN)?;
    let order = decode(br#"{"id":12,"amount":"80.01"}"#)?;
    let id = "order-12";
    let mut state = flow.start(&coordinator, id, &order)?;
    loop {
        let topic = match state {
            State::Running(n) => PLAN[n].0,
            State::Compensating(n) => PLAN[n].1,
            _ => break,
        };
        let request = coordinator.claim(topic, 0)?.ok_or(Reply::Unavailable)?;
        let command = request.event();
        participant.consume("checkout-worker", command, |tx, trace| {
            flow.work(tx, trace, command, |tx, action| {
                let resource = match action.step {
                    0 => "reservation",
                    1 => "charge",
                    _ => return Ok(Decision::Refused),
                };
                let Data::Record(mut record) = action.input.clone() else {
                    return Err(Reply::Malformed);
                };
                let Some(Data::Int(key)) = record.get("id").cloned() else {
                    return Err(Reply::InvalidInput);
                };
                record.insert("active".into(), Data::Bool(!action.compensating));
                if action.compensating {
                    tx.replace(resource, key, &Data::Record(record))?;
                } else {
                    tx.insert(resource, &Data::Record(record))?;
                }
                Ok(Decision::Succeeded)
            })
        })?;
        coordinator.finish(request, Confirmation::Confirmed, 0)?;
        let response = participant
            .claim(flow.results(), 0)?
            .ok_or(Reply::Unavailable)?;
        coordinator.consume("checkout-coordinator", response.event(), |tx, trace| {
            flow.advance(tx, trace, response.event())
        })?;
        participant.finish(response, Confirmation::Confirmed, 0)?;
        state = flow.status(&coordinator, id)?;
        println!("{topic} -> {state:?}");
    }
    assert_eq!(state, State::Compensated);
    for resource in ["charge", "reservation"] {
        assert_eq!(
            participant.get(resource, 12)?,
            decode(br#"{"id":12,"amount":"80.01","active":false}"#)?
        );
    }
    Ok(())
}
