use crate::{
    Dispatch, ENVELOPE_LIMIT,
    wire::{
        InvokeReply, InvokeRequest,
        operations_server::{Operations, OperationsServer},
    },
};
use axioven_app::Reply;
use hyper::{
    Method,
    body::Incoming,
    header,
    server::conn::http2,
    service::{Service, service_fn},
};
use hyper_util::{
    rt::{TokioExecutor, TokioIo},
    service::TowerToHyperService,
};
use std::time::Duration;
use tokio::{net::TcpStream, time::timeout};
use tonic::{Request, Response, Status};

fn output(reply: Reply, trace: Option<String>) -> Response<InvokeReply> {
    Response::new(InvokeReply {
        status: reply.status().into(),
        json: reply.json().to_string(),
        traceparent: trace.unwrap_or_default(),
    })
}

#[tonic::async_trait]
impl Operations for Dispatch {
    async fn invoke(&self, req: Request<InvokeRequest>) -> Result<Response<InvokeReply>, Status> {
        let (metadata, _, input) = req.into_parts();
        let mut keys = metadata.get_all("idempotency-key").iter();
        let key = match keys.next() {
            None => None,
            Some(value) => {
                let Ok(key) = value.to_str() else {
                    return Ok(output(Reply::Malformed, None));
                };
                if keys.next().is_some() {
                    return Ok(output(Reply::Malformed, None));
                }
                Some(key)
            }
        };
        let mut parents = metadata.get_all("traceparent").iter();
        let parent = parents
            .next()
            .and_then(|v| v.to_str().ok())
            .filter(|_| parents.next().is_none());
        let (reply, trace) = self.call(input.path, input.json, key, parent).await;
        Ok(output(reply, trace))
    }
}

pub(super) async fn serve(socket: TcpStream, dispatch: Dispatch, limit: Duration) {
    let service = TowerToHyperService::new(
        OperationsServer::new(dispatch).max_decoding_message_size(ENVELOPE_LIMIT),
    );
    let rpc = service_fn(move |request: hyper::Request<Incoming>| {
        let service = service.clone();
        async move {
            let media = request
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok());
            if request.method() != Method::POST
                || !matches!(media, Some("application/grpc" | "application/grpc+proto"))
            {
                return Ok(Status::invalid_argument("Expected a gRPC POST").into_http());
            }
            service.call(request).await
        }
    });
    let connection = http2::Builder::new(TokioExecutor::new())
        .max_concurrent_streams(8)
        .max_header_list_size(16 * 1024)
        .serve_connection(TokioIo::new(socket), rpc);
    let _ = timeout(limit, connection).await;
}
