//! One-shot workers for a trusted development broker. Endpoints come from the host.
#![forbid(unsafe_code)]
use axioven_brokers::Broker;
use axioven_sqlite::{Confirmation, Database};
use axiovenc::Data;

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> Result<(), &'static str> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [transport, command, file, topic] = args.as_slice() else {
        return Err("Usage: relay kafka|rabbitmq publish|consume DATABASE TOPIC");
    };
    if !matches!(command.as_str(), "publish" | "consume") {
        return Err("Expected publish or consume");
    }
    let broker = match transport.as_str() {
        "kafka" => Broker::kafka(
            &std::env::var("AXIOVEN_KAFKA").map_err(|_| "Set AXIOVEN_KAFKA")?,
            topic,
        ),
        "rabbitmq" => {
            Broker::rabbitmq(
                &std::env::var("AXIOVEN_AMQP").map_err(|_| "Set AXIOVEN_AMQP")?,
                topic,
            )
            .await
        }
        _ => return Err("Unknown broker"),
    }
    .map_err(|_| "Broker unavailable")?;
    let db = Database::open(file).map_err(|_| "Database unavailable")?;
    let result = if command == "publish" {
        match broker.relay(&db).await {
            Ok(Some(Confirmation::Confirmed)) => Ok("Confirmed".to_owned()),
            Ok(None) => Ok("Idle".to_owned()),
            _ => Err("Unconfirmed publication"),
        }
    } else {
        broker
            .receive(&db, "ledger-audit", |tx, _, event| {
                let record = Data::Record(
                    [
                        ("id".into(), Data::Int(1)),
                        ("receipt".into(), event.payload().clone()),
                    ]
                    .into(),
                );
                tx.insert(&format!("receipt-{}", event.id()), &record)
            })
            .await
            .map(|status| status.map_or_else(|| "Idle".into(), |s| format!("{s:?}")))
            .map_err(|_| "Consumption unsuccessful")
    };
    broker.close().await.map_err(|_| "Broker close failed")?;
    println!("{}", result?);
    Ok(())
}
