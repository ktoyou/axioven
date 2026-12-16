use axioven_app::{Application, Handler, Middleware, Next, Reply, RequestCount, RouteInfo};
use axioven_http::{Limits, Server};
use axiovenc::{Data, Operation, Sources, check};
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
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::{Notify, oneshot},
    task::JoinHandle,
    time::timeout,
};

const WAIT: Duration = Duration::from_secs(5);

struct Running {
    addr: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<io::Result<()>>,
}
impl Running {
    async fn start(app: Application, limits: Limits) -> Self {
        let server = Server::bind("127.0.0.1:0".parse().unwrap(), app, limits)
            .await
            .unwrap();
        let addr = server.local_addr().unwrap();
        let (stop, rx) = oneshot::channel();
        let task = tokio::spawn(server.serve(async {
            let _ = rx.await;
        }));
        Self { addr, stop, task }
    }

    async fn shutdown(self) {
        self.stop.send(()).unwrap();
        timeout(WAIT, self.task).await.unwrap().unwrap().unwrap();
        assert!(TcpStream::connect(self.addr).await.is_err());
    }

    async fn send(&self, text: &str) -> TcpStream {
        let mut s = TcpStream::connect(self.addr).await.unwrap();
        s.write_all(text.as_bytes()).await.unwrap();
        s
    }
    async fn raw(&self, msg: &str, code: u16) -> (String, Value) {
        let mut s = self.send(msg).await;
        let mut out = String::new();
        timeout(WAIT, s.read_to_string(&mut out))
            .await
            .unwrap()
            .unwrap();
        let (headers, body) = out
            .split_once("\r\n\r\n")
            .unwrap_or_else(|| panic!("no response {out}"));
        assert!(headers.starts_with(&format!("HTTP/1.1 {code} ")), "{out}");
        assert!(
            headers
                .to_ascii_lowercase()
                .contains("content-type: application/json")
        );
        (headers.to_lowercase(), serde_json::from_str(body).unwrap())
    }
    async fn post(&self, path: &str, data: &str, code: u16) -> Value {
        self.raw(&post(path, data), code).await.1
    }
}
fn post(path: &str, data: &str) -> String {
    format!(
        "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n\r\n{data}",
        data.len()
    )
}
fn api() -> Operation {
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
fn application() -> Application {
    let mut app = Application::default();
    app.mount("/div", api()).unwrap();
    app
}
const DOC: &str = "GET /openapi.json HTTP/1.1\r\nHost: localhost\r\n\r\n";

#[tokio::test]
async fn actual_routes_middleware_and_error_bodies() {
    let mut app = application();
    let count = RequestCount::default();
    app.layer(count.clone());
    let expected = app.openapi();
    let server = Running::start(app, Limits::default()).await;
    assert_eq!(server.raw(DOC, 200).await.1, expected);
    assert_eq!(
        server.post("/openapi.json", "{}", 405).await["status"],
        "MethodNotAllowed"
    );
    let (headers, _) = server
        .raw("GET /div HTTP/1.1\r\nHost: localhost\r\n\r\n", 405)
        .await;
    assert!(headers.contains("allow: post"));
    assert_eq!(
        server.post("/missing", "{}", 404).await["status"],
        "NotFound"
    );
    for bad in [
        "text/plain",
        "application/json; charset=gbk",
        "application/json\r\nContent-Encoding: gzip",
        "application/json\r\nContent-Type: text/xml",
    ] {
        let req = post("/div", "{}").replace("application/json; charset=utf-8", bad);
        assert_eq!(
            server.raw(&req, 415).await.1,
            json!({"status":"UnsupportedMediaType"})
        );
    }
    assert_eq!(
        server.post("/div", r#"{"private":"hello",}"#, 400).await,
        json!({"status":"Malformed"})
    );
    assert_eq!(count.get(), 0);
    assert_eq!(
        server.post("/div", r#"{"x":-1}"#, 422).await,
        json!({"status":"InvalidInput"})
    );
    assert_eq!(
        server.post("/div", r#"{"x":0}"#, 500).await,
        json!({"status":"Fault","code":"R4002"})
    );
    assert_eq!(
        server.post("/div", r#"{"x":2}"#, 200).await,
        json!({"status":"Accepted","result":5})
    );
    assert_eq!(count.get(), 3);
    server.shutdown().await;
}

#[tokio::test]
async fn bounded_chunked_fixed_length_and_stalled_bodies() {
    let cfg = Limits {
        io_timeout: Duration::from_millis(350),
        ..Limits::default()
    };
    let server = Running::start(application(), cfg).await;
    let chunked = "POST /div HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n";
    assert_eq!(
        server
            .raw(
                &format!("{chunked}4\r\n{{\"x\"\r\n3\r\n:5}}\r\n0\r\n\r\n"),
                200
            )
            .await
            .1["result"],
        2
    );
    let oversize = format!(
        "{chunked}10000\r\n{}\r\n1\r\nx\r\n0\r\n\r\n",
        " ".repeat(65536)
    );
    assert_eq!(server.raw(&oversize, 413).await.1["status"], "TooLarge");
    let head = "POST /div HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length:";
    assert_eq!(
        server.raw(&format!("{head} 65537\r\n\r\n"), 413).await.1["status"],
        "TooLarge"
    );
    assert_eq!(
        server.raw(&format!("{head} 5\r\n\r\nx"), 408).await.1["status"],
        "Timeout"
    );
    let mut partial = server.send("POST /div HTTP/1.1\r\nHost:").await;
    let mut bytes = vec![];
    let _ = timeout(WAIT, partial.read_to_end(&mut bytes))
        .await
        .expect("header timeout");
    assert_eq!(server.raw(DOC, 200).await.1["openapi"], "3.1.0");
    server.shutdown().await;
}

struct Gate {
    op: Operation,
    started: Arc<Notify>,
    release: Mutex<mpsc::Receiver<()>>,
    completed: Arc<AtomicUsize>,
}
impl Handler for Gate {
    fn operation(&self) -> &Operation {
        &self.op
    }
    fn handle(&self, data: Data) -> Reply {
        self.started.notify_one();
        if self.release.lock().unwrap().recv_timeout(WAIT).is_err() {
            return Reply::Unavailable;
        }
        let reply = self.op.call(data).into();
        self.completed.fetch_add(1, Ordering::SeqCst);
        reply
    }
}

#[tokio::test]
async fn overload_and_shutdown_join_started_work_even_after_disconnect() {
    let mut app = Application::default();
    let (release, rx) = mpsc::channel();
    let started = Arc::new(Notify::new());
    let completed = Arc::new(AtomicUsize::new(0));
    app.mount(
        "/slow",
        Gate {
            op: api(),
            started: started.clone(),
            release: Mutex::new(rx),
            completed: completed.clone(),
        },
    )
    .unwrap();
    let server = Running::start(
        app,
        Limits {
            handlers: 1,
            connections: 3,
            ..Limits::default()
        },
    )
    .await;
    let slow = server.send(&post("/slow", r#"{"x":5}"#)).await;
    timeout(WAIT, started.notified()).await.unwrap();
    drop(slow);
    assert_eq!(server.raw(DOC, 200).await.1["openapi"], "3.1.0");
    assert_eq!(
        server.post("/slow", r#"{"x":3}"#, 503).await,
        json!({"status":"Unavailable"})
    );
    let mut idle = server
        .send("POST /slow HTTP/1.1\r\nHost: localhost\r\n")
        .await;
    // The following response establishes that the preceding connection was accepted.
    server.raw(DOC, 200).await;
    server.stop.send(()).unwrap();
    let mut bytes = vec![];
    let _ = timeout(Duration::from_secs(2), idle.read_to_end(&mut bytes))
        .await
        .expect("idle peer released");
    assert!(!server.task.is_finished());
    assert_eq!(completed.load(Ordering::SeqCst), 0);
    release.send(()).unwrap();
    timeout(WAIT, server.task).await.unwrap().unwrap().unwrap();
    assert_eq!(completed.load(Ordering::SeqCst), 1);
    assert!(TcpStream::connect(server.addr).await.is_err());
}

struct Deny;
impl Middleware for Deny {
    fn handle(&self, _: RouteInfo<'_>, _: Next<'_>) -> Reply {
        Reply::Forbidden
    }
}

#[tokio::test]
async fn invalid_limits_addresses_and_policy_refusal() {
    let mut cfg = Limits::default();
    assert!(
        Server::bind("0.0.0.0:0".parse().unwrap(), application(), cfg)
            .await
            .is_err()
    );
    cfg.connections = 0;
    assert!(
        Server::bind("127.0.0.1:0".parse().unwrap(), application(), cfg)
            .await
            .is_err()
    );
    let mut app = application();
    app.layer(Deny);
    let server = Running::start(app, Limits::default()).await;
    assert_eq!(
        server.post("/div", r#"{"x":0}"#, 403).await,
        json!({"status":"Forbidden"})
    );
    server.shutdown().await;
}

#[tokio::test]
async fn connection_cap_applies_backpressure_until_the_owner_finishes() {
    let (release, rx) = mpsc::channel();
    let started = Arc::new(Notify::new());
    let completed = Arc::new(AtomicUsize::new(0));
    let mut app = Application::default();
    app.mount(
        "/slow",
        Gate {
            op: api(),
            started: started.clone(),
            release: Mutex::new(rx),
            completed: completed.clone(),
        },
    )
    .unwrap();
    let server = Running::start(
        app,
        Limits {
            handlers: 1,
            connections: 1,
            ..Limits::default()
        },
    )
    .await;
    let mut first = server.send(&post("/slow", r#"{"x":5}"#)).await;
    timeout(WAIT, started.notified()).await.unwrap();
    let mut queued = server.send(DOC).await;
    let mut response = String::new();
    assert!(
        timeout(
            Duration::from_millis(100),
            queued.read_to_string(&mut response)
        )
        .await
        .is_err()
    );
    release.send(()).unwrap();
    let mut receipt = String::new();
    timeout(WAIT, first.read_to_string(&mut receipt))
        .await
        .unwrap()
        .unwrap();
    assert!(receipt.contains(r#""result":2"#));
    timeout(WAIT, queued.read_to_string(&mut response))
        .await
        .unwrap()
        .unwrap();
    assert!(response.starts_with("HTTP/1.1 200 "));
    assert_eq!(completed.load(Ordering::SeqCst), 1);
    server.shutdown().await;
}

#[tokio::test]
async fn reject_ambiguous_or_unsupported_replay_keys() {
    let server = Running::start(application(), Limits::default()).await;
    for (header, code) in [
        ("Idempotency-Key: a\r\nidempotency-key: b", 400),
        ("Idempotency-Key: a", 422),
    ] {
        let req = post("/div", r#"{"x":1}"#)
            .replace("Host: localhost", &format!("Host: localhost\r\n{header}"));
        server.raw(&req, code).await;
    }
    server.shutdown().await;
}
