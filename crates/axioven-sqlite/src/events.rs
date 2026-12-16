use crate::{Database, Records, Storage};
use axioven_app::{
    Reply, decode, encode,
    trace::{Trace, event_id, valid_id},
};
use axiovenc::Data;
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

pub(crate) fn valid_topic(s: &str) -> bool {
    !matches!(s, "." | "..")
        && (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

/// Only validated envelopes enter an inbox. Retain the canonical bytes, including extensions.
#[derive(Clone)]
pub struct Event {
    id: String,
    topic: String,
    partition: String,
    traceparent: String,
    payload: Data,
    wire: String,
}

impl Event {
    pub fn from_bytes(bytes: &[u8]) -> Storage<Self> {
        let data = decode(bytes)?;
        let wire = encode(&data).to_string();
        let Data::Record(mut fields) = data else {
            return Err(Reply::Malformed);
        };
        let mut text = |name: &str| match fields.remove(name) {
            Some(Data::Text(s)) => Ok(s),
            _ => Err(Reply::Malformed),
        };
        let id = text("eventId")?;
        let topic = text("topic")?;
        let partition = text("partitionKey")?;
        let traceparent = text("traceparent")?;
        if !valid_id(&id)
            || !valid_topic(&topic)
            || !(1..=128).contains(&partition.len())
            || !Trace::valid(&traceparent)
            || fields.get("version") != Some(&Data::Int(1))
        {
            return Err(Reply::Malformed);
        }
        let Some(payload @ Data::Record(_)) = fields.remove("payload") else {
            return Err(Reply::Malformed);
        };
        Ok(Self {
            id,
            topic,
            partition,
            traceparent,
            payload,
            wire,
        })
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn topic(&self) -> &str {
        &self.topic
    }
    pub fn partition(&self) -> &str {
        &self.partition
    }
    pub fn traceparent(&self) -> &str {
        &self.traceparent
    }
    pub fn payload(&self) -> &Data {
        &self.payload
    }
    pub fn bytes(&self) -> &[u8] {
        self.wire.as_bytes()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Consumption {
    Applied,
    Duplicate,
}

impl Records<'_> {
    pub(crate) fn span(&self, trace: &Trace, name: &str, outcome: &str) -> Storage<()> {
        self.0
            .execute(
                "INSERT INTO axioven_spans VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![
                    trace.id(),
                    trace.span(),
                    trace.parent(),
                    name,
                    outcome,
                    trace.start_us(),
                    trace.elapsed_us()
                ],
            )
            .map_err(|_| Reply::Unavailable)?;
        Ok(())
    }

    pub fn enqueue(
        &self,
        topic: &str,
        partition: &str,
        payload: &Data,
        parent: &Trace,
    ) -> Storage<String> {
        let trace = Trace::start(Some(&parent.header()))?;
        let wire = json!({"eventId":event_id()?,"version":1,"topic":topic,"partitionKey":partition,
            "traceparent":trace.header(),"payload":encode(payload)})
        .to_string();
        let event = Event::from_bytes(wire.as_bytes())?;
        self.0.execute("INSERT INTO axioven_outbox(event_id,topic,partition_key,envelope) VALUES (?1,?2,?3,?4)",
            params![event.id,event.topic,event.partition,event.wire]).map_err(|_|Reply::Unavailable)?;
        self.span(&trace, "outbox.enqueue", "queued")?;
        Ok(event.id)
    }
}

impl Database {
    /// A broker consumer can acknowledge only after this returns Ok.
    pub fn consume(
        &self,
        group: &str,
        event: &Event,
        apply: impl FnOnce(&Records<'_>, &Trace) -> Storage<()>,
    ) -> Storage<Consumption> {
        if !valid_topic(group) {
            return Err(Reply::InvalidInput);
        }
        let trace = Trace::start(Some(event.traceparent()))?;
        self.immediate(|tx| {
            let previous: Option<String> =
                tx.0.query_row(
                    "SELECT envelope FROM axioven_inbox WHERE consumer=?1 AND event_id=?2",
                    params![group, event.id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|_| Reply::Unavailable)?;
            if let Some(previous) = previous {
                if previous != event.wire {
                    return Err(Reply::KeyConflict);
                }
                tx.span(&trace, "inbox.consume", "duplicate")?;
                return Ok(Consumption::Duplicate);
            }
            tx.0.execute(
                "INSERT INTO axioven_inbox VALUES (?1,?2,?3)",
                params![group, event.id, event.wire],
            )
            .map_err(|_| Reply::Unavailable)?;
            apply(tx, &trace)?;
            tx.span(&trace, "inbox.consume", "applied")?;
            Ok(Consumption::Applied)
        })
    }

    pub fn spans(&self, trace_id: &str) -> Storage<Vec<Value>> {
        if !valid_id(trace_id) {
            return Err(Reply::InvalidInput);
        }
        let db = self.0.lock().map_err(|_| Reply::Unavailable)?;
        let mut query = db
            .prepare(
                "SELECT span_id,parent_id,name,outcome,start_us,elapsed_us FROM axioven_spans
            WHERE trace_id=?1 ORDER BY start_us,rowid",
            )
            .map_err(|_| Reply::Unavailable)?;
        query.query_map([trace_id],|row|Ok(json!({
            "traceId":trace_id,"spanId":row.get::<_,String>(0)?,"parentId":row.get::<_,Option<String>>(1)?,
            "name":row.get::<_,String>(2)?,"outcome":row.get::<_,String>(3)?,
            "startMicros":row.get::<_,i64>(4)?,"elapsedMicros":row.get::<_,i64>(5)?
        }))).and_then(|rows|rows.collect()).map_err(|_|Reply::Unavailable)
    }
}
