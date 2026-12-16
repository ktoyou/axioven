use crate::{Dispatch, ENVELOPE_LIMIT};
use axioven_app::Reply;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Deserializer};
use serde_json::{json, value::RawValue};
use std::time::Duration;
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{
    accept_hdr_async_with_config,
    tungstenite::{
        Message,
        handshake::server::{Callback, ErrorResponse, Request, Response},
        protocol::WebSocketConfig,
    },
};

struct LocalClient;
impl Callback for LocalClient {
    fn on_request(self, req: &Request, response: Response) -> Result<Response, ErrorResponse> {
        if req.uri().path_and_query().map(|p| p.as_str()) != Some("/invoke")
            || req.headers().contains_key("origin")
        {
            let mut denied = ErrorResponse::new(None);
            *denied.status_mut() = hyper::StatusCode::FORBIDDEN;
            return Err(denied);
        }
        Ok(response)
    }
}

// Absence is allowed. An explicit null must never disable replay.
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    String::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Input<'a> {
    id: String,
    path: String,
    #[serde(borrow)]
    body: &'a RawValue,
    #[serde(default, deserialize_with = "present")]
    idempotency_key: Option<String>,
    #[serde(default, deserialize_with = "present")]
    traceparent: Option<String>,
}

fn output(id: Option<&str>, reply: Reply, trace: Option<String>) -> Message {
    Message::text(
        json!({
            "id": id, "status": reply.status(), "body": reply.json(), "traceparent": trace
        })
        .to_string(),
    )
}

async fn invoke(dispatch: &Dispatch, text: &str) -> Message {
    // Serde also accepts positional arrays for structs. The wire format requires named fields.
    if !text.trim_start().starts_with('{') {
        return output(None, Reply::Malformed, None);
    }
    let Ok(input) = serde_json::from_str::<Input<'_>>(text) else {
        return output(None, Reply::Malformed, None);
    };
    if input.id.is_empty() || input.id.len() > 128 {
        return output(None, Reply::Malformed, None);
    }
    let (reply, trace) = dispatch
        .call(
            input.path,
            input.body.get().to_owned(),
            input.idempotency_key.as_deref(),
            input.traceparent.as_deref(),
        )
        .await;
    output(Some(&input.id), reply, trace)
}

pub(super) async fn serve(socket: TcpStream, dispatch: Dispatch, limit: Duration) {
    let config = WebSocketConfig::default()
        .read_buffer_size(8192)
        .write_buffer_size(8192)
        .max_frame_size(Some(ENVELOPE_LIMIT))
        .max_message_size(Some(ENVELOPE_LIMIT));
    let opening = accept_hdr_async_with_config(socket, LocalClient, Some(config));
    let Ok(Ok(mut ws)) = timeout(limit, opening).await else {
        return;
    };
    while let Ok(Some(Ok(message))) = timeout(limit, ws.next()).await {
        let response = match message {
            Message::Text(text) => invoke(&dispatch, &text).await,
            Message::Binary(_) => output(None, Reply::Malformed, None),
            Message::Ping(_) | Message::Close(_) => {
                // Tungstenite queues the protocol response while reading.
                if !matches!(timeout(limit, ws.flush()).await, Ok(Ok(()))) || message.is_close() {
                    return;
                }
                continue;
            }
            _ => continue,
        };
        if !matches!(timeout(limit, ws.send(response)).await, Ok(Ok(()))) {
            return;
        }
    }
}
