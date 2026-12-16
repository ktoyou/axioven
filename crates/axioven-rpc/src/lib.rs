//! Local RPC transports for explicitly selected application routes.
#![forbid(unsafe_code)]

/// Clients and service contract generated from the public schema.
pub mod wire {
    tonic::include_proto!("axioven.v1");
}

mod grpc;
mod ws;

use axioven_app::{Application, Metadata, Reply};
use std::{
    future::Future,
    io::{self, Write},
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::{mpsc, oneshot},
    task::JoinSet,
};

const ENVELOPE_LIMIT: usize = axioven_app::BODY_LIMIT + 4096;

/// Select one wire protocol for a local listener.
#[derive(Clone, Copy, Debug)]
pub enum Protocol {
    Grpc,
    WebSocket,
}

/// Connection and synchronous handler admission limits. The deadline covers
/// an entire gRPC connection or a single WebSocket I/O operation.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub connections: usize,
    pub handlers: usize,
    pub timeout: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            connections: 64,
            handlers: 8,
            timeout: Duration::from_secs(30),
        }
    }
}

struct Job {
    path: String,
    json: String,
    meta: Metadata,
    answer: oneshot::Sender<Reply>,
}

#[derive(Clone)]
struct Dispatch(mpsc::Sender<Job>);

impl Dispatch {
    async fn call(
        &self,
        path: String,
        json: String,
        key: Option<&str>,
        parent: Option<&str>,
    ) -> (Reply, Option<String>) {
        let meta = match key
            .map(Metadata::keyed)
            .transpose()
            .and_then(|m| m.unwrap_or_default().traced(parent))
        {
            Ok(meta) => meta,
            Err(error) => return (error, None),
        };
        let trace = meta.trace().map(|t| t.header());
        let (answer, response) = oneshot::channel();
        if self
            .0
            .try_send(Job {
                path,
                json,
                meta,
                answer,
            })
            .is_err()
        {
            return (Reply::Unavailable, trace);
        }
        (response.await.unwrap_or(Reply::Unavailable), trace)
    }
}

/// A bound local service. Signal shutdown and await serve to drain admitted work.
pub struct Server {
    listener: TcpListener,
    protocol: Protocol,
    app: Arc<Application>,
    limits: Limits,
}

impl Server {
    pub async fn bind(
        addr: SocketAddr,
        protocol: Protocol,
        app: Application,
        limits: Limits,
    ) -> io::Result<Self> {
        if !addr.ip().is_loopback()
            || !(1..=4096).contains(&limits.connections)
            || !(1..=4096).contains(&limits.handlers)
            || limits.timeout.is_zero()
            || limits.timeout > Duration::from_secs(300)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Expected loopback address and valid limits",
            ));
        }
        Ok(Self {
            listener: TcpListener::bind(addr).await?,
            protocol,
            app: Arc::new(app),
            limits,
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// The listener owns the jobs. Cancelling a client future cannot detach its mutation.
    pub async fn serve(self, shutdown: impl Future<Output = ()>) -> io::Result<()> {
        let mut connections = JoinSet::new();
        let mut workers = JoinSet::new();
        let (tx, mut jobs) = mpsc::channel::<Job>(self.limits.handlers);
        let stopping = Arc::new(AtomicBool::new(false));
        tokio::pin!(shutdown);
        let mut result = loop {
            tokio::select! {
                biased;
                _ = &mut shutdown => break Ok(()),
                Some(done) = workers.join_next() => {
                    if done.is_err() { break Err(io::Error::other("Handler task failed")); }
                }
                Some(done) = connections.join_next() => {
                    if done.is_err() { break Err(io::Error::other("Connection task failed")); }
                }
                Some(job) = jobs.recv() => {
                    if workers.len() >= self.limits.handlers {
                        let _ = job.answer.send(Reply::Unavailable);
                        continue;
                    }
                    let app = self.app.clone();
                    let stop = stopping.clone();
                    workers.spawn_blocking(move || {
                        if !stop.load(Ordering::Acquire) && !job.answer.is_closed() {
                            let reply = app.dispatch_with(&job.path, job.json.as_bytes(), &job.meta);
                            let _ = job.answer.send(reply);
                        }
                    });
                }
                accepted = self.listener.accept(), if connections.len() < self.limits.connections => {
                    let socket = match accepted {
                        Ok((socket, _)) => socket,
                        Err(e) => break Err(e),
                    };
                    let dispatch = Dispatch(tx.clone());
                    let timeout = self.limits.timeout;
                    let protocol = self.protocol;
                    connections.spawn(async move {
                        match protocol {
                            Protocol::Grpc => grpc::serve(socket, dispatch, timeout).await,
                            Protocol::WebSocket => ws::serve(socket, dispatch, timeout).await,
                        }
                    });
                }
            }
        };
        stopping.store(true, Ordering::Release);
        drop(jobs);
        drop(self.listener);
        connections.shutdown().await;
        while let Some(done) = workers.join_next().await {
            if done.is_err() {
                result = Err(io::Error::other("Handler task failed"));
            }
        }
        result
    }
}

/// CLI entry point. The embedding API accepts a custom shutdown future instead.
pub fn run_local(protocol: Protocol, address: &str, app: Application) -> io::Result<()> {
    let addr = address
        .parse::<SocketAddr>()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Expected IP:PORT"))?;
    let limits = Limits::default();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(limits.handlers)
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let server = Server::bind(addr, protocol, app, limits).await?;
        let scheme = match protocol {
            Protocol::Grpc => "grpc",
            Protocol::WebSocket => "ws",
        };
        writeln!(
            io::stderr(),
            "Listening on {scheme}://{}",
            server.local_addr()?
        )?;
        let mut signal = Ok(());
        server
            .serve(async {
                signal = tokio::signal::ctrl_c().await;
            })
            .await?;
        signal
    })
}
