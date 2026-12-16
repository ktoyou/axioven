//! Bounded HTTP transport for explicitly registered application routes.
#![forbid(unsafe_code)]

mod transport;

use axioven_app::Application;
use hyper::body::Bytes;
use std::{
    future::Future,
    io::{self, Write},
    net::SocketAddr,
    sync::Arc,
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::{Semaphore, watch},
    task::JoinSet,
};

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub connections: usize,
    pub handlers: usize,
    pub io_timeout: Duration,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            connections: 64,
            handlers: 8,
            io_timeout: Duration::from_secs(5),
        }
    }
}
struct State {
    app: Application,
    document: Bytes,
    workers: Arc<Semaphore>,
    timeout: Duration,
}

/// The listener owns the connection set. Await serve to completion after signaling shutdown.
pub struct Server {
    listener: TcpListener,
    state: Arc<State>,
    max_connections: usize,
}

impl Server {
    pub async fn bind(addr: SocketAddr, app: Application, limits: Limits) -> io::Result<Self> {
        if !addr.ip().is_loopback() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Expected a loopback address",
            ));
        }
        if !(1..=4096).contains(&limits.connections)
            || !(1..=limits.connections).contains(&limits.handlers)
            || limits.io_timeout.is_zero()
            || limits.io_timeout > Duration::from_secs(300)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid server limits",
            ));
        }
        let document = app.openapi().to_string().into();
        let listener = TcpListener::bind(addr).await?;
        Ok(Self {
            listener,
            state: Arc::new(State {
                app,
                document,
                workers: Arc::new(Semaphore::new(limits.handlers)),
                timeout: limits.io_timeout,
            }),
            max_connections: limits.connections,
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    pub async fn serve(self, shutdown: impl Future<Output = ()>) -> io::Result<()> {
        let (stop, _) = watch::channel(false);
        let mut tasks = JoinSet::new();
        tokio::pin!(shutdown);
        let mut result = loop {
            tokio::select! {
                biased;
                _ = &mut shutdown => break Ok(()),
                Some(done) = tasks.join_next(), if !tasks.is_empty() => {
                    if done.is_err() {
                        break Err(io::Error::other("Connection task failed"));
                    }
                }
                accepted = self.listener.accept(), if tasks.len() < self.max_connections => {
                    match accepted {
                        Ok((socket, _)) => {
                            tasks.spawn(transport::connection(socket, self.state.clone(), stop.subscribe()));
                        }
                        Err(e) => break Err(e),
                    }
                }
            }
        };
        drop(self.listener);
        stop.send_replace(true);
        while let Some(done) = tasks.join_next().await {
            if done.is_err() {
                result = Err(io::Error::other("Connection task failed"));
            }
        }
        result
    }
}

/// CLI entry point. Library owners can drive Server with their own shutdown future.
pub fn run_local(address: &str, app: Application) -> io::Result<()> {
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
        let server = Server::bind(addr, app, limits).await?;
        writeln!(io::stderr(), "Listening on http://{}", server.local_addr()?)?;
        let mut signal = Ok(());
        server
            .serve(async {
                signal = tokio::signal::ctrl_c().await;
            })
            .await?;
        signal
    })
}
