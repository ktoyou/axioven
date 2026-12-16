use crate::{Applied, IO};
use axioven_app::Reply;
use axioven_sqlite::{Event, Storage};
use rdkafka::{
    ClientConfig, Message,
    consumer::{BaseConsumer, CommitMode, Consumer},
    producer::{FutureProducer, FutureRecord},
};
use std::time::Duration;

pub struct Kafka {
    pub servers: String,
    producer: FutureProducer,
}

impl Kafka {
    pub fn new(servers: &str) -> Storage<Self> {
        if servers.is_empty() {
            return Err(Reply::InvalidInput);
        }
        let producer = ClientConfig::new()
            .set("bootstrap.servers", servers)
            .set("acks", "all")
            .set("enable.idempotence", "true")
            .set("message.timeout.ms", "10000")
            .create()
            .map_err(|_| Reply::Unavailable)?;
        Ok(Self {
            servers: servers.to_owned(),
            producer,
        })
    }
    pub async fn publish(&self, event: &Event) -> bool {
        self.producer
            .send(
                FutureRecord::to(event.topic())
                    .key(event.partition())
                    .payload(event.bytes()),
                Duration::from_secs(1),
            )
            .await
            .is_ok()
    }
}

pub fn receive(
    servers: &str,
    topic: &str,
    group: &str,
    apply: impl FnOnce(&[u8]) -> Applied,
) -> Applied {
    // One session per pull. A failed delivery never advances past a later offset.
    let consumer: BaseConsumer = ClientConfig::new()
        .set("bootstrap.servers", servers)
        .set("group.id", group)
        .set("enable.auto.commit", "false")
        .set("enable.auto.offset.store", "false")
        .set("auto.offset.reset", "earliest")
        .set("socket.timeout.ms", "10000")
        .set("session.timeout.ms", "10000")
        .create()
        .map_err(|_| Reply::Unavailable)?;
    consumer
        .subscribe(&[topic])
        .map_err(|_| Reply::Unavailable)?;
    // Poll also returns on group events, notably the initial partition assignment.
    let deadline = std::time::Instant::now() + IO;
    let message = loop {
        let Some(remaining) = deadline.checked_duration_since(std::time::Instant::now()) else {
            return Ok(None);
        };
        if let Some(record) = consumer.poll(remaining) {
            break record;
        }
    };
    let message = message.map_err(|_| Reply::Unavailable)?;
    if message.topic() != topic {
        return Err(Reply::Malformed);
    }
    let bytes = message.payload().ok_or(Reply::Malformed)?;
    let event = Event::from_bytes(bytes)?;
    if message.key() != Some(event.partition().as_bytes()) {
        return Err(Reply::Malformed);
    }
    let result = apply(bytes)?;
    consumer
        .commit_message(&message, CommitMode::Sync)
        .map_err(|_| Reply::Unavailable)?;
    Ok(result)
}
