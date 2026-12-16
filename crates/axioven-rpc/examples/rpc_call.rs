//! One call to a local Axioven host. Read the original application JSON from stdin.
#![forbid(unsafe_code)]
use axioven_app::{BODY_LIMIT, Metadata};
use axioven_rpc::wire::{InvokeRequest, operations_client::OperationsClient};
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use serde_json::{Value, json, value::RawValue};
use std::{error::Error, io::Read, net::SocketAddr, time::Duration};
use tokio_tungstenite::{connect_async, tungstenite::Message};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Frame<'a> {
    id: &'a str,
    path: &'a str,
    body: &'a RawValue,
    #[serde(skip_serializing_if = "Option::is_none")]
    idempotency_key: Option<&'a str>,
}

async fn call(
    protocol: &str,
    address: SocketAddr,
    path: &str,
    json: String,
    key: Option<&str>,
) -> Result<Value> {
    match protocol {
        "grpc" => {
            let mut client = OperationsClient::connect(format!("http://{address}")).await?;
            let mut req = tonic::Request::new(InvokeRequest {
                path: path.into(),
                json,
            });
            if let Some(key) = key {
                req.metadata_mut().insert("idempotency-key", key.parse()?);
            }
            let reply = client.invoke(req).await?.into_inner();
            let body: Value = serde_json::from_str(&reply.json)?;
            Ok(json!({"status":reply.status, "body":body, "traceparent":reply.traceparent}))
        }
        "ws" => {
            let (mut client, _) = connect_async(format!("ws://{address}/invoke")).await?;
            let frame = Frame {
                id: "1",
                path,
                body: serde_json::from_str(&json)?,
                idempotency_key: key,
            };
            client
                .send(Message::text(serde_json::to_string(&frame)?))
                .await?;
            let msg = client.next().await.ok_or("Missing response")??;
            let response = serde_json::from_str(msg.to_text()?)?;
            client.close(None).await?;
            Ok(response)
        }
        _ => Err("Expected grpc or ws".into()),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [protocol, address, path, rest @ ..] = args.as_slice() else {
        return Err("Usage: rpc_call grpc|ws IP:PORT PATH [KEY]".into());
    };
    let address: SocketAddr = address.parse()?;
    if !address.ip().is_loopback() || rest.len() > 1 {
        return Err("Expected a loopback address and at most one key".into());
    }
    let key = rest.first().map(String::as_str);
    if key.is_some_and(|k| Metadata::keyed(k).is_err()) {
        return Err("Invalid key".into());
    }
    let mut json = String::new();
    std::io::stdin()
        .take(BODY_LIMIT as u64 + 1)
        .read_to_string(&mut json)?;
    if json.len() > BODY_LIMIT {
        return Err("Request too large".into());
    }
    let output = tokio::time::timeout(
        Duration::from_secs(10),
        call(protocol, address, path, json, key),
    )
    .await??;
    println!("{output}");
    Ok(())
}
