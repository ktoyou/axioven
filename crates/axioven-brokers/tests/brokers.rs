use axioven_app::{
    Reply,
    trace::{Trace, event_id},
};
use axioven_brokers::Broker;
use axioven_sqlite::{Confirmation, Consumption, Database};
use axiovenc::Data;
use rdkafka::mocking::MockCluster;

fn insert(db: &Database, topic: &str, n: i64, trace: &Trace) {
    let payload = Data::Record([("id".into(), Data::Int(n))].into());
    let outcome = db.transaction(|tx| {
        tx.enqueue(topic, "partition-1", &payload, trace).unwrap();
        Reply::Accepted(Data::Unit)
    });
    assert!(outcome.completed());
}

async fn roundtrip(broker: Broker, topic: &str) {
    let trace = Trace::start(None).unwrap();
    let source = Database::memory().unwrap();
    let dest = Database::memory().unwrap();
    let group = format!("accounting-{}", event_id().unwrap());
    insert(&source, topic, 1, &trace);
    // The relay disappears after confirmed publication and before recording the result.
    let first = source.claim(topic, 0).unwrap().unwrap();
    assert_eq!(broker.publish(first.event()).await, Confirmation::Confirmed);
    drop(first);
    let (observed, ran) = std::sync::mpsc::channel();
    let failed = broker
        .receive(&dest, &group, move |tx, _, event| {
            tx.insert("processed", event.payload())?;
            observed.send(()).unwrap();
            Err(Reply::Unavailable)
        })
        .await;
    assert_eq!(failed, Err(Reply::Unavailable));
    ran.try_recv().expect("consumer reached the transaction");
    assert_eq!(dest.get("processed", 1), Err(Reply::NotFound));
    let result = broker
        .receive(&dest, &group, |tx, _, event| {
            tx.insert("processed", event.payload())
        })
        .await
        .unwrap();
    assert_eq!(result, Some(Consumption::Applied));
    assert!(dest.get("processed", 1).is_ok());
    // Simulate recovery of the expired claim. The same bytes must reach the same inbox.
    assert_eq!(
        broker.relay(&source).await.unwrap(),
        Some(Confirmation::Confirmed)
    );
    assert_eq!(
        broker
            .receive(&dest, &group, |_, _, _| panic!("duplicate applied"))
            .await
            .unwrap(),
        Some(Consumption::Duplicate)
    );
    insert(&source, topic, 2, &trace);
    assert_eq!(
        broker.relay(&source).await.unwrap(),
        Some(Confirmation::Confirmed)
    );
    assert_eq!(broker.relay(&source).await.unwrap(), None);
    let result = broker
        .receive(&dest, &group, |tx, _, event| {
            tx.insert("processed", event.payload())
        })
        .await
        .unwrap();
    assert_eq!(result, Some(Consumption::Applied));
    assert!(dest.get("processed", 2).is_ok());
    let spans = dest.spans(trace.id()).unwrap();
    assert_eq!(spans.len(), 3);
    assert_eq!(spans[0]["outcome"], "applied");
    assert_eq!(spans[1]["outcome"], "duplicate");
    assert_eq!(spans[0]["parentId"], spans[1]["parentId"]);
    assert_ne!(spans[1]["parentId"], spans[2]["parentId"]);
    broker.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn kafka_protocol_retry_through_librdkafka_cluster() {
    let cluster = MockCluster::new(1).unwrap();
    let topic = "bank.test";
    cluster.create_topic(topic, 1, 1).unwrap();
    let broker = Broker::kafka(&cluster.bootstrap_servers(), topic).unwrap();
    roundtrip(broker, topic).await;
}

#[test]
fn rejects_empty_or_ambiguous_routes() {
    for topic in ["", ".", "..", "bank/*", "x/y", "spaces here"] {
        assert!(Broker::kafka("localhost:9092", topic).is_err());
    }
}

#[cfg(feature = "live-tests")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn live_kafka_commit_and_redelivery() {
    let topic = format!("transfer-{}", event_id().unwrap());
    let servers = std::env::var("AXIOVEN_KAFKA").expect("Set AXIOVEN_KAFKA");
    roundtrip(Broker::kafka(&servers, &topic).unwrap(), &topic).await;
}

#[cfg(feature = "live-tests")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn live_rabbitmq_confirm_and_requeue() {
    let queue = format!("transfer-{}", event_id().unwrap());
    let uri = std::env::var("AXIOVEN_AMQP").expect("Set AXIOVEN_AMQP");
    roundtrip(Broker::rabbitmq(&uri, &queue).await.unwrap(), &queue).await;
}
