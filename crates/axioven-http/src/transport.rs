use crate::{Host, State};
use axioven_app::{BODY_LIMIT, Metadata, Reply};
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::{
    Method, Request, Response,
    body::{Body, Bytes, Incoming},
    header,
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use std::{convert::Infallible, sync::Arc};
use tokio::{
    net::TcpStream,
    sync::{mpsc, oneshot, watch},
    time::timeout,
};

pub(super) type Output = Response<Full<Bytes>>;

pub(super) fn one<'a>(
    req: &'a hyper::http::request::Parts,
    name: &str,
) -> Result<Option<&'a str>, Reply> {
    let mut values = req.headers.get_all(name).iter();
    let first = values
        .next()
        .map(|v| v.to_str().map_err(|_| Reply::Malformed))
        .transpose()?;
    if values.next().is_some() {
        return Err(Reply::Malformed);
    }
    Ok(first)
}

pub(super) fn local_host(
    req: &hyper::http::request::Parts,
    addr: std::net::SocketAddr,
) -> Result<&str, Reply> {
    let host = one(req, "host")?.ok_or(Reply::Malformed)?;
    let port = if addr.port() == 80 {
        String::new()
    } else {
        format!(":{}", addr.port())
    };
    let ip = if addr.is_ipv6() {
        format!("[{}]", addr.ip())
    } else {
        addr.ip().to_string()
    };
    if host != format!("{ip}{port}") && host != format!("localhost{port}") {
        return Err(Reply::Forbidden);
    }
    Ok(host)
}

pub(super) fn json(status: u16, body: Bytes) -> Output {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Full::new(body))
        .expect("fixed headers")
}
pub(super) fn response(reply: Reply) -> Output {
    json(reply.status(), reply.json().to_string().into())
}
fn method(allow: &'static str) -> Output {
    let mut out = response(Reply::MethodNotAllowed);
    out.headers_mut()
        .insert(header::ALLOW, header::HeaderValue::from_static(allow));
    out
}

fn json_media(req: &Request<Incoming>) -> bool {
    let headers = req.headers();
    let mut types = headers.get_all(header::CONTENT_TYPE).iter();
    let Some(value) = types.next().and_then(|v| v.to_str().ok()) else {
        return false;
    };
    if types.next().is_some() || headers.contains_key(header::CONTENT_ENCODING) {
        return false;
    }
    let mut pieces = value.split(';').map(str::trim);
    if !pieces
        .next()
        .is_some_and(|s| s.eq_ignore_ascii_case("application/json"))
    {
        return false;
    }
    match pieces.next() {
        None => true,
        Some(param) => {
            pieces.next().is_none()
                && param.split_once('=').is_some_and(|(key, value)| {
                    key.trim().eq_ignore_ascii_case("charset")
                        && ["utf-8", "\"utf-8\""]
                            .iter()
                            .any(|s| value.trim().eq_ignore_ascii_case(s))
                })
        }
    }
}

struct Job {
    request: hyper::http::request::Parts,
    meta: Metadata,
    bytes: Bytes,
    answer: oneshot::Sender<Output>,
}

async fn route(req: Request<Incoming>, state: &State, tx: mpsc::Sender<Job>) -> Output {
    let path = req.uri().path();
    if let Host::Api(app, document) = &state.host {
        if path == "/openapi.json" {
            return if req.method() == Method::GET {
                json(200, document.clone())
            } else {
                method("GET")
            };
        }
        if !app.contains(path) {
            return response(Reply::NotFound);
        }
        if req.method() != Method::POST {
            return method("POST");
        }
        if !json_media(&req) {
            return response(Reply::UnsupportedMediaType);
        }
    } else if req.headers().contains_key("idempotency-key") {
        return response(Reply::InvalidInput);
    }
    let mut keys = req.headers().get_all("idempotency-key").iter();
    let meta = match keys.next() {
        None => Metadata::default(),
        Some(header) => {
            let Some(meta) = header.to_str().ok().and_then(|s| Metadata::keyed(s).ok()) else {
                return response(Reply::Malformed);
            };
            if keys.next().is_some() {
                return response(Reply::Malformed);
            }
            meta
        }
    };
    let mut parents = req.headers().get_all("traceparent").iter();
    let parent = parents
        .next()
        .and_then(|h| h.to_str().ok())
        .filter(|_| parents.next().is_none());
    let Ok(meta) = meta.traced(parent) else {
        return response(Reply::Unavailable);
    };
    let trace = meta.trace().map(|span| span.header());
    if req.body().size_hint().lower() > BODY_LIMIT as u64 {
        // A multipart sender may still be writing when we reject its headers.
        // Briefly discard small overruns so closing the socket doesn't reset
        // the connection before the client can receive the 413.
        if matches!(state.host, Host::Rest(_))
            && !req.headers().contains_key(header::EXPECT)
            && req
                .body()
                .size_hint()
                .upper()
                .is_some_and(|n| n <= 2 * BODY_LIMIT as u64)
        {
            let mut body = req.into_body();
            let drain = async { while let Some(Ok(_)) = body.frame().await {} };
            let _ = timeout(
                state.timeout.min(std::time::Duration::from_millis(250)),
                drain,
            )
            .await;
        }
        return response(Reply::TooLarge);
    }
    let (request, body) = req.into_parts();
    let body = Limited::new(body, BODY_LIMIT);
    let bytes = match timeout(state.timeout, body.collect()).await {
        Err(_) => return response(Reply::Timeout),
        Ok(Err(e)) if e.is::<LengthLimitError>() => return response(Reply::TooLarge),
        Ok(Err(_)) => return response(Reply::Malformed),
        Ok(Ok(data)) => data.to_bytes(),
    };
    let (answer, rx) = oneshot::channel();
    if tx
        .send(Job {
            request,
            meta,
            bytes,
            answer,
        })
        .await
        .is_err()
    {
        return response(Reply::Unavailable);
    }
    let mut reply = rx.await.unwrap_or_else(|_| response(Reply::Unavailable));
    if let Some(value) = trace.and_then(|s| s.parse().ok()) {
        reply.headers_mut().insert("traceparent", value);
    }
    reply
}

pub(super) async fn connection(
    stream: TcpStream,
    state: Arc<State>,
    mut stop: watch::Receiver<bool>,
) {
    // One HTTP/1 request. Keep the worker outside the service future so a
    // disconnect, timeout or shutdown cannot drop the only join handle.
    let (tx, mut jobs) = mpsc::channel(1);
    let service = service_fn(|req| {
        let tx = tx.clone();
        let state = &state;
        async move { Ok::<_, Infallible>(route(req, state, tx).await) }
    });
    let mut builder = http1::Builder::new();
    builder
        .keep_alive(false)
        .half_close(true)
        .max_headers(64)
        .max_buf_size(16384)
        .timer(TokioTimer::new())
        .header_read_timeout(state.timeout);
    let conn = builder.serve_connection(TokioIo::new(stream), service);
    tokio::pin!(conn);
    let job = tokio::select! {
        biased;
        _ = stop.changed() => return,
        _ = timeout(state.timeout * 3, &mut conn) => return,
        Some(job) = jobs.recv() => job,
    };
    let Job {
        request,
        meta,
        bytes,
        answer,
    } = job;
    let output = if let Ok(permit) = state.workers.clone().try_acquire_owned() {
        let shared = state.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            if *stop.borrow() {
                return response(Reply::Unavailable);
            }
            match &shared.host {
                Host::Api(app, _) => response(app.dispatch_with(request.uri.path(), &bytes, &meta)),
                Host::Web(web) => web.dispatch(&request, &bytes, shared.address),
                Host::Rest(rest) => rest.dispatch(&request, bytes, shared.address),
            }
        })
        .await
        .unwrap_or_else(|_| response(Reply::Fault("R4099")))
    } else {
        response(Reply::Unavailable)
    };
    let _ = answer.send(output);
    let _ = timeout(state.timeout, conn).await;
}
