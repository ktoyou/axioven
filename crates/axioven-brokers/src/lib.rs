//! Explicit, acknowledgement-aware event transports.
#![forbid(unsafe_code)]

mod kafka;
mod rabbit;

use axioven_app::{Reply, trace::Trace};
use axioven_sqlite::{Confirmation, Consumption, Database, Event, Records, Storage};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::{task::spawn_blocking, time::timeout};

const IO: Duration = Duration::from_secs(15);
type Applied = Storage<Option<Consumption>>;

pub struct Broker {
    topic: String,
    client: Client,
}
enum Client {
    Kafka(kafka::Kafka),
    Rabbit(Box<rabbit::Rabbit>),
}

fn topic_name(topic: &str) -> Storage<String> {
    if matches!(topic, "." | "..")
        || !(1..=128).contains(&topic.len())
        || !topic
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    {
        return Err(Reply::InvalidInput);
    }
    Ok(topic.to_owned())
}

fn now() -> Storage<i64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Reply::Unavailable)?
        .as_secs() as i64)
}

fn apply_event(
    db: &Database,
    group: &str,
    topic: &str,
    bytes: &[u8],
    work: impl FnOnce(&Records<'_>, &Trace, &Event) -> Storage<()>,
) -> Applied {
    let event = Event::from_bytes(bytes)?;
    if event.topic() != topic {
        return Err(Reply::Malformed);
    }
    db.consume(group, &event, |tx, trace| work(tx, trace, &event))
        .map(Some)
}

impl Broker {
    pub fn kafka(servers: &str, topic: &str) -> Storage<Self> {
        let topic = topic_name(topic)?;
        Ok(Self {
            topic,
            client: Client::Kafka(kafka::Kafka::new(servers)?),
        })
    }
    pub async fn rabbitmq(uri: &str, topic: &str) -> Storage<Self> {
        let topic = topic_name(topic)?;
        let client = timeout(IO, rabbit::Rabbit::connect(uri, &topic))
            .await
            .map_err(|_| Reply::Unavailable)??;
        Ok(Self {
            topic,
            client: Client::Rabbit(Box::new(client)),
        })
    }

    pub async fn publish(&self, event: &Event) -> Confirmation {
        if event.topic() != self.topic {
            return Confirmation::Uncertain;
        }
        let result = timeout(IO, async {
            match &self.client {
                Client::Kafka(k) => k.publish(event).await,
                Client::Rabbit(r) => r.publish(event).await,
            }
        })
        .await;
        if matches!(result, Ok(true)) {
            Confirmation::Confirmed
        } else {
            Confirmation::Uncertain
        }
    }

    /// No database lock is held during publication. Cancellation leaves a recoverable lease.
    pub async fn relay(&self, source: &Database) -> Storage<Option<Confirmation>> {
        let topic = self.topic.clone();
        let db = source.clone();
        let claim = spawn_blocking(move || db.claim(&topic, now()?))
            .await
            .map_err(|_| Reply::Unavailable)??;
        let Some(claim) = claim else { return Ok(None) };
        let outcome = self.publish(claim.event()).await;
        let db = source.clone();
        spawn_blocking(move || db.finish(claim, outcome, now()?))
            .await
            .map_err(|_| Reply::Unavailable)??;
        Ok(Some(outcome))
    }

    /// Run one delivery to completion. The handler may mutate only the borrowed local transaction.
    pub async fn receive(
        &self,
        db: &Database,
        group: &str,
        work: impl FnOnce(&Records<'_>, &Trace, &Event) -> Storage<()> + Send + 'static,
    ) -> Applied {
        let group = topic_name(group)?;
        let topic = self.topic.clone();
        let db = db.clone();
        match &self.client {
            Client::Kafka(k) => {
                let servers = k.servers.clone();
                spawn_blocking(move || {
                    kafka::receive(&servers, &topic, &group, |bytes| {
                        apply_event(&db, &group, &topic, bytes, work)
                    })
                })
                .await
                .map_err(|_| Reply::Unavailable)?
            }
            Client::Rabbit(r) => {
                r.receive(&self.topic, move |bytes| {
                    apply_event(&db, &group, &topic, bytes, work)
                })
                .await
            }
        }
    }

    pub async fn close(self) -> Storage<()> {
        match self.client {
            Client::Rabbit(r) => r.close().await,
            Client::Kafka(k) => spawn_blocking(move || drop(k))
                .await
                .map_err(|_| Reply::Unavailable),
        }
    }
}
