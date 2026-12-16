use axioven_app::{Application, Handler, Reply, RequestCount, trace::Trace};
use axioven_rpc::{
    Limits, Protocol, Server,
    wire::{InvokeRequest, operations_client::OperationsClient},
};
use axiovenc::{Data, Operation, Sources, check};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::{
    io,
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};
use tokio::{
    net::TcpStream,
    sync::{Notify, oneshot},
    task::JoinHandle,
    time::timeout,
};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Error, Message, client::IntoClientRequest},
};
use tonic::{Code, Request, transport::Channel};

const WAIT: Duration = Duration::from_secs(5);
const PARENT: &str = "00-0123456789abcdef0123456789abcdef-7777777777777777-01";
const INPUT: &str = r#"{"x":5}"#;
const WS_INPUT: &str = r#"{"id":"a","path":"/div","body":{"x":5}}"#;

struct Running {
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<io::Result<()>>,
}

impl Running {
    async fn start(protocol: Protocol, app: Application, limits: Limits) -> Self {
        let server = Server::bind("127.0.0.1:0".parse().unwrap(), protocol, app, limits)
            .await
            .unwrap();
        let address = server.local_addr().unwrap();
        let (stop, rx) = oneshot::channel();
        let task = tokio::spawn(server.serve(async {
            let _ = rx.await;
        }));
        Self {
            address,
            stop,
            task,
        }
    }
    async fn grpc(&self) -> OperationsClient<Channel> {
        OperationsClient::connect(format!("http://{}", self.address))
            .await
            .unwrap()
    }
    fn ws(&self) -> String {
        format!("ws://{}/invoke", self.address)
    }
    async fn close(self) {
        self.stop.send(()).unwrap();
        timeout(WAIT, self.task).await.unwrap().unwrap().unwrap();
        assert!(TcpStream::connect(self.address).await.is_err());
    }
}

fn operation() -> Operation {
    let mut sources = Sources::default();
    sources.add(
        "service.spec.axv".into(),
        "spec fn div(x:Int)->Int{requires x>=0;}".into(),
    );
    sources.add(
        "service.axv".into(),
        "implement div(x:Int)->Int{return 10/x;}".into(),
    );
    Arc::new(check(&sources).unwrap()).operation("div").unwrap()
}
fn routes(counter: &RequestCount) -> Application {
    let mut app = Application::default();
    app.mount("/div", operation()).unwrap();
    app.layer(counter.clone());
    app
}
fn invoke(json: &str) -> Request<InvokeRequest> {
    Request::new(InvokeRequest {
        path: "/div".into(),
        json: json.into(),
    })
}
fn body(msg: Message) -> Value {
    serde_json::from_str(msg.to_text().unwrap()).unwrap()
}

#[tokio::test]
async fn unary_calls_preserve_json_metadata_and_protocol_limits() {
    let count = RequestCount::default();
    let host = Running::start(Protocol::Grpc, routes(&count), Limits::default()).await;
    let mut client = host.grpc().await;
    let mut request = invoke(INPUT);
    request
        .metadata_mut()
        .insert("traceparent", PARENT.parse().unwrap());
    let result = client.invoke(request).await.unwrap().into_inner();
    assert_eq!(result.status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&result.json).unwrap(),
        json!({"status":"Accepted","result":2})
    );
    assert!(Trace::valid(&result.traceparent));
    assert_eq!(result.traceparent[3..35], PARENT[3..35]);
    assert_ne!(result.traceparent, PARENT);
    for keys in [vec!["one", "two"], vec!["x y"], vec![""]] {
        let mut req = invoke(INPUT);
        for key in keys {
            req.metadata_mut()
                .append("idempotency-key", key.parse().unwrap());
        }
        assert_eq!(client.invoke(req).await.unwrap().into_inner().status, 400);
    }
    let mut req = invoke(INPUT);
    req.metadata_mut()
        .insert("idempotency-key", "valid".parse().unwrap());
    assert_eq!(client.invoke(req).await.unwrap().into_inner().status, 422);
    let mut missing = invoke(INPUT);
    missing.get_mut().path = "/private".into();
    assert_eq!(
        client.invoke(missing).await.unwrap().into_inner().status,
        404
    );
    for (text, code) in [
        (r#"{"x":1,"x":2}"#, 400),
        ("invalid", 400),
        (&"a".repeat(65537), 413),
    ] {
        let result = client.invoke(invoke(text)).await.unwrap().into_inner();
        assert_eq!(result.status, code);
        assert!(!result.json.contains(text));
    }
    let oversized = client.invoke(invoke(&"a".repeat(70000))).await.unwrap_err();
    assert_eq!(oversized.code(), Code::OutOfRange);
    assert_eq!(count.get(), 1);
    let result = client
        .invoke(invoke(r#"{"x":0}"#))
        .await
        .unwrap()
        .into_inner();
    assert_eq!(result.status, 500);
    assert_eq!(count.get(), 2);
    host.close().await;
}

#[tokio::test]
async fn websocket_orders_messages_and_rejects_ambiguous_envelopes() {
    let count = RequestCount::default();
    let host = Running::start(Protocol::WebSocket, routes(&count), Limits::default()).await;
    let (mut client, _) = connect_async(host.ws()).await.unwrap();
    for bad in [
        Message::binary(vec![1, 2]),
        Message::text("garbage"),
        Message::text(r#"["a","/div",{"x":5}]"#),
        Message::text(r#"{"path":"/div","body":{"x":5}}"#),
        Message::text(r#"{"id":"a","id":"b","path":"/div","body":{"x":5}}"#),
        Message::text(r#"{"id":"a","path":"/div","body":{"x":5},"key":"unrecognized"}"#),
        Message::text(r#"{"id":"a","path":"/div","body":{"x":5},"idempotencyKey":null}"#),
    ] {
        client.send(bad).await.unwrap();
        let response = body(client.next().await.unwrap().unwrap());
        assert_eq!(response["status"], 400);
        assert!(response["id"].is_null());
    }
    for (text, code) in [
        (r#"{"id":"b","path":"/div","body":{"x":1,"x":2}}"#, 400),
        (
            r#"{"id":"b","path":"/div","body":{"x":5},"idempotencyKey":""}"#,
            400,
        ),
        (
            r#"{"id":"b","path":"/div","body":{"x":5},"idempotencyKey":"valid"}"#,
            422,
        ),
        (r#"{"id":"b","path":"/other","body":{}}"#, 404),
    ] {
        client.send(Message::text(text)).await.unwrap();
        let response = body(client.next().await.unwrap().unwrap());
        assert_eq!(response["id"], "b");
        assert_eq!(response["status"], code);
    }
    assert_eq!(count.get(), 0);
    client.send(Message::Ping(vec![5].into())).await.unwrap();
    assert_eq!(
        client.next().await.unwrap().unwrap(),
        Message::Pong(vec![5].into())
    );
    client.send(Message::text(WS_INPUT)).await.unwrap();
    client
        .send(Message::text(
            json!({"id":"b","path":"/div","body":{"x":2},"traceparent":PARENT}).to_string(),
        ))
        .await
        .unwrap();
    let one = body(client.next().await.unwrap().unwrap());
    let two = body(client.next().await.unwrap().unwrap());
    assert_eq!(one["id"], "a");
    assert_eq!(two["id"], "b");
    assert_eq!(one["body"]["result"], 2);
    assert_eq!(two["body"]["result"], 5);
    assert_eq!(two["traceparent"].as_str().unwrap()[3..35], PARENT[3..35]);
    assert_eq!(count.get(), 2);
    client.send(Message::Close(None)).await.unwrap();
    assert!(client.next().await.unwrap().unwrap().is_close());
    host.close().await;
}

#[tokio::test]
async fn websocket_handshake_policy_frame_and_idle_limits() {
    let count = RequestCount::default();
    let limits = Limits {
        timeout: Duration::from_secs(1),
        ..Limits::default()
    };
    let host = Running::start(Protocol::WebSocket, routes(&count), limits).await;
    let mut origin = host.ws().into_client_request().unwrap();
    origin
        .headers_mut()
        .insert("origin", "https://example.org".parse().unwrap());
    let wrong = format!("ws://{}/wrong", host.address)
        .into_client_request()
        .unwrap();
    for request in [origin, wrong] {
        assert!(
            matches!(connect_async(request).await,Err(Error::Http(reply)) if reply.status()==403)
        );
    }
    for oversize in [true, false] {
        let (mut client, _) = connect_async(host.ws()).await.unwrap();
        if oversize {
            client.send(Message::text("a".repeat(70000))).await.unwrap();
        }
        assert!(!matches!(
            timeout(WAIT, client.next()).await.unwrap(),
            Some(Ok(Message::Text(_)))
        ));
    }
    assert_eq!(count.get(), 0);
    host.close().await;
}

struct Gate {
    op: Operation,
    started: Arc<Notify>,
    release: Mutex<mpsc::Receiver<()>>,
    finished: Arc<AtomicUsize>,
}
impl Handler for Gate {
    fn operation(&self) -> &Operation {
        &self.op
    }
    fn handle(&self, request: Data) -> Reply {
        self.started.notify_one();
        self.release.lock().unwrap().recv_timeout(WAIT).unwrap();
        self.finished.fetch_add(1, Ordering::SeqCst);
        self.op.call(request).into()
    }
}

#[tokio::test]
async fn saturation_and_shutdown_drain_disconnected_calls_on_both_hosts() {
    for protocol in [Protocol::Grpc, Protocol::WebSocket] {
        let (release, rx) = mpsc::channel();
        let started = Arc::new(Notify::new());
        let finished = Arc::new(AtomicUsize::new(0));
        let mut app = Application::default();
        app.mount(
            "/div",
            Gate {
                op: operation(),
                started: started.clone(),
                release: Mutex::new(rx),
                finished: finished.clone(),
            },
        )
        .unwrap();
        let host = Running::start(
            protocol,
            app,
            Limits {
                handlers: 1,
                ..Limits::default()
            },
        )
        .await;
        let mut stalled = TcpStream::connect(host.address).await.unwrap();
        match protocol {
            Protocol::Grpc => {
                let mut first = host.grpc().await;
                let call = tokio::spawn(async move { first.invoke(invoke(INPUT)).await });
                timeout(WAIT, started.notified()).await.unwrap();
                call.abort();
                assert!(call.await.unwrap_err().is_cancelled());
                assert_eq!(
                    host.grpc()
                        .await
                        .invoke(invoke(INPUT))
                        .await
                        .unwrap()
                        .into_inner()
                        .status,
                    503
                );
            }
            Protocol::WebSocket => {
                let (mut first, _) = connect_async(host.ws()).await.unwrap();
                first.send(Message::text(WS_INPUT)).await.unwrap();
                timeout(WAIT, started.notified()).await.unwrap();
                drop(first);
                let (mut other, _) = connect_async(host.ws()).await.unwrap();
                other.send(Message::text(WS_INPUT)).await.unwrap();
                assert_eq!(body(other.next().await.unwrap().unwrap())["status"], 503);
            }
        }
        host.stop.send(()).unwrap();
        use tokio::io::AsyncReadExt;
        let mut data = vec![];
        let _ = timeout(WAIT, stalled.read_to_end(&mut data)).await.unwrap();
        assert!(!host.task.is_finished());
        assert_eq!(finished.load(Ordering::SeqCst), 0);
        release.send(()).unwrap();
        timeout(WAIT, host.task).await.unwrap().unwrap().unwrap();
        assert_eq!(finished.load(Ordering::SeqCst), 1);
    }
}

#[tokio::test]
async fn reject_unsafe_bindings() {
    for protocol in [Protocol::Grpc, Protocol::WebSocket] {
        for (addr, limits) in [
            ("0.0.0.0:0", Limits::default()),
            (
                "127.0.0.1:0",
                Limits {
                    handlers: 0,
                    ..Limits::default()
                },
            ),
            (
                "127.0.0.1:0",
                Limits {
                    timeout: Duration::ZERO,
                    ..Limits::default()
                },
            ),
        ] {
            assert!(
                Server::bind(
                    addr.parse().unwrap(),
                    protocol,
                    Application::default(),
                    limits
                )
                .await
                .is_err()
            );
        }
    }
}
