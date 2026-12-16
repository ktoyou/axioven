use crate::{Applied, IO};
use axioven_app::Reply;
use axioven_sqlite::{Event, Storage};
use lapin::{
    BasicProperties, Channel, Confirmation, Connection, ConnectionProperties,
    options::{
        BasicAckOptions, BasicGetOptions, BasicNackOptions, BasicPublishOptions,
        ConfirmSelectOptions, QueueDeclareOptions,
    },
    types::FieldTable,
};
use tokio::{task::spawn_blocking, time::timeout};

pub struct Rabbit {
    connection: Connection,
    channel: Channel,
}
impl Rabbit {
    pub async fn connect(uri: &str, queue: &str) -> Storage<Self> {
        let connection = Connection::connect(uri, ConnectionProperties::default())
            .await
            .map_err(|_| Reply::Unavailable)?;
        let channel = connection
            .create_channel()
            .await
            .map_err(|_| Reply::Unavailable)?;
        channel
            .queue_declare(
                queue.into(),
                QueueDeclareOptions::durable(),
                FieldTable::default(),
            )
            .await
            .map_err(|_| Reply::Unavailable)?;
        channel
            .confirm_select(ConfirmSelectOptions::default())
            .await
            .map_err(|_| Reply::Unavailable)?;
        Ok(Self {
            connection,
            channel,
        })
    }

    pub async fn publish(&self, event: &Event) -> bool {
        let properties = BasicProperties::default()
            .with_delivery_mode(2)
            .with_content_type("application/json".into())
            .with_message_id(event.id().into());
        let options = BasicPublishOptions {
            mandatory: true,
            ..Default::default()
        };
        let result = self
            .channel
            .basic_publish(
                "".into(),
                event.topic().into(),
                options,
                event.bytes(),
                properties,
            )
            .await;
        let Ok(confirm) = result else { return false };
        matches!(confirm.await, Ok(Confirmation::Ack(None)))
    }

    pub async fn receive(
        &self,
        queue: &str,
        apply: impl FnOnce(&[u8]) -> Applied + Send + 'static,
    ) -> Applied {
        let delivery = timeout(
            IO,
            self.channel
                .basic_get(queue.into(), BasicGetOptions::default()),
        )
        .await
        .map_err(|_| Reply::Unavailable)?
        .map_err(|_| Reply::Unavailable)?;
        let Some(delivery) = delivery else {
            return Ok(None);
        };
        let bytes = delivery.data.clone();
        let outcome = spawn_blocking(move || apply(&bytes))
            .await
            .unwrap_or(Err(Reply::Unavailable));
        timeout(IO, async {
            if outcome.is_ok() {
                delivery.ack(BasicAckOptions::default()).await
            } else {
                delivery
                    .nack(BasicNackOptions {
                        multiple: false,
                        requeue: true,
                    })
                    .await
            }
        })
        .await
        .map_err(|_| Reply::Unavailable)?
        .map_err(|_| Reply::Unavailable)?;
        outcome
    }

    pub async fn close(&self) -> Storage<()> {
        timeout(IO, self.connection.close(200, "complete".into()))
            .await
            .map_err(|_| Reply::Unavailable)?
            .map_err(|_| Reply::Unavailable)
    }
}
