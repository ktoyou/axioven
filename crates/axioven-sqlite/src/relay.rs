use crate::{Database, Event, Storage};
use axioven_app::{
    Reply,
    trace::{Trace, event_id},
};
use rusqlite::{OptionalExtension, params};

/// One fenced publication attempt. Dropping the handle simulates a lost worker.
pub struct Claim {
    event: Event,
    lease: String,
    attempt: u32,
    trace: Trace,
}

impl Claim {
    pub fn event(&self) -> &Event {
        &self.event
    }
    pub fn attempt(&self) -> u32 {
        self.attempt
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirmation {
    Confirmed,
    Uncertain,
}

impl Database {
    /// Times are Unix seconds from a shared host clock. A lease is valid for 30 seconds.
    pub fn claim(&self, topic: &str, now: i64) -> Storage<Option<Claim>> {
        if !crate::events::valid_topic(topic) || now < 0 {
            return Err(Reply::InvalidInput);
        }
        let expires = now.checked_add(30).ok_or(Reply::InvalidInput)?;
        self.immediate(|tx|{
            tx.0.execute("UPDATE axioven_outbox SET state='parked',lease=NULL
                WHERE topic=?1 AND state='leased' AND attempt=5 AND due<=?2",
                params![topic,now]).map_err(|_|Reply::Unavailable)?;
            let next=tx.0.query_row("SELECT seq,envelope,attempt FROM axioven_outbox o
                WHERE topic=?1 AND state IN ('pending','leased') AND due<=?2 AND attempt<5
                AND NOT EXISTS (SELECT 1 FROM axioven_outbox p
                    WHERE p.topic=o.topic AND p.partition_key=o.partition_key AND p.seq<o.seq AND p.state<>'sent')
                ORDER BY seq LIMIT 1", params![topic,now],
                |r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,u32>(2)?)))
                .optional().map_err(|_|Reply::Unavailable)?;
            let Some((seq,body,previous))=next else{return Ok(None)};
            let event=Event::from_bytes(body.as_bytes()).map_err(|_|Reply::Unavailable)?;
            let trace=Trace::start(Some(event.traceparent()))?;
            let lease=event_id()?;
            tx.0.execute("UPDATE axioven_outbox SET state='leased',attempt=attempt+1,due=?1,lease=?2 WHERE seq=?3",
                params![expires,lease,seq]).map_err(|_|Reply::Unavailable)?;
            Ok(Some(Claim{event,trace,attempt:previous+1,lease}))
        })
    }

    pub fn finish(&self, claim: Claim, outcome: Confirmation, now: i64) -> Storage<()> {
        let (state, due) = match outcome {
            Confirmation::Confirmed => ("sent", 0),
            Confirmation::Uncertain if claim.attempt == 5 => ("parked", 0),
            Confirmation::Uncertain => (
                "pending",
                now.checked_add(1 << (claim.attempt - 1))
                    .ok_or(Reply::InvalidInput)?,
            ),
        };
        self.immediate(|tx| {
            let n =
                tx.0.execute(
                    "UPDATE axioven_outbox SET state=?1,due=?2,lease=NULL
                WHERE event_id=?3 AND state='leased' AND lease=?4",
                    params![state, due, claim.event.id(), claim.lease],
                )
                .map_err(|_| Reply::Unavailable)?;
            if n != 1 {
                return Err(Reply::KeyConflict);
            }
            tx.span(&claim.trace, "outbox.publish", state)
        })
    }

    pub fn redrive(&self, id: &str) -> Storage<()> {
        self.immediate(|tx| {
            let n =
                tx.0.execute(
                    "UPDATE axioven_outbox SET state='pending',attempt=0,due=0
                WHERE event_id=?1 AND state='parked'",
                    [id],
                )
                .map_err(|_| Reply::Unavailable)?;
            if n != 1 {
                return Err(Reply::NotFound);
            }
            Ok(())
        })
    }

    pub fn parked(&self, topic: &str) -> Storage<Vec<String>> {
        let db = self.0.lock().map_err(|_| Reply::Unavailable)?;
        let mut q=db.prepare("SELECT event_id FROM axioven_outbox WHERE state='parked' AND topic=?1 ORDER BY seq").map_err(|_|Reply::Unavailable)?;
        q.query_map([topic], |r| r.get(0))
            .and_then(|rows| rows.collect())
            .map_err(|_| Reply::Unavailable)
    }
}

/// A deterministic test link. Every attempt exposes the same envelope as a broker.
#[derive(Clone, Copy)]
pub enum Fault {
    None,
    BeforePublish,
    LoseConfirmation,
    Duplicate,
}

#[derive(Default)]
pub struct TestLink {
    pub delivered: Vec<Event>,
}
impl TestLink {
    pub fn publish(&mut self, event: &Event, fault: Fault) -> Confirmation {
        if matches!(fault, Fault::BeforePublish) {
            return Confirmation::Uncertain;
        }
        self.delivered.push(event.clone());
        if matches!(fault, Fault::Duplicate) {
            self.delivered.push(event.clone());
        }
        if matches!(fault, Fault::LoseConfirmation) {
            Confirmation::Uncertain
        } else {
            Confirmation::Confirmed
        }
    }
}
