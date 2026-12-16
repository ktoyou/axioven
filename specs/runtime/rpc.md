# RUNTIME-RPC-014 · Local gRPC and WebSocket · 0.8.x · Draft

Serve the same explicitly bound [application](application.md) on numeric loopback addresses. The CLI accepts `axioven grpc IP:PORT NAME...` and `axioven ws IP:PORT NAME...`. The ledger accepts `ledger grpc DATABASE IP:PORT` and `ledger ws DATABASE IP:PORT`. Resolve the full route set before binding. Port zero selects a free port. Report the bound address and drain admitted work on Ctrl-C. These plaintext endpoints require a trusted local environment.

## Unary calls

Publish a versioned protobuf service axioven.v1.Operations with unary Invoke over HTTP/2. Supply a literal path and the original JSON string. Preserve duplicate fields and integer precision until application decoding. Use gRPC metadata for idempotency-key and traceparent with the HTTP validation rules. Return the numeric application status, JSON reply and response traceparent. Application failures are normal Invoke replies. Protocol failures use gRPC or HTTP/2 errors. Limit decoded protobuf requests to 68 KiB, headers to 16 KiB and concurrent streams to eight per connection. Bound each connection lifetime so an incomplete request cannot hold it forever. Do not retry mutations automatically.

## WebSocket

Accept a WebSocket handshake at /invoke. Reject requests with Origin, including browser requests, and other paths. Each text message contains an object with a nonempty string id of at most 128 bytes, path, body record and optional string idempotencyKey and traceparent. Reject duplicate or unknown envelope fields. Keep the original JSON body for strict decoding. Return id, numeric status, body and traceparent in order. A malformed envelope or binary input returns Malformed with null id. Support ping, close and multiple requests per connection. Bound handshake, message reads, writes and both individual frames and assembled messages. Close the connection on timeout or framing violations.

## Lifecycle and evidence

Limit each server to 64 connections and eight blocking handlers by default. Keep running synchronous work separate from client futures. Stop accepting requests, release stalled connections and drain started work when the host shuts down. Return Unavailable on saturation. Preserve the 65536 byte application input bound and the existing [replay scope](idempotency.md) across transports. An invalid key must never silently become an unkeyed call. A lost response can follow a committed mutation.

Use real clients on loopback. Test unknown paths, malformed and oversized inputs, trace propagation, ordered replies, rejected origins, disconnects, blocked handlers, shutdown and cross-transport replay. Check the persisted balance and outbox after a retry. Remote access, authentication, browser sessions, streaming RPCs and protocol negotiation are outside this draft.
