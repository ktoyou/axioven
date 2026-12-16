# Distributed systems · 0.8.1-dev

## Retry a transfer

Use the [local ledger server](application.md#persistent-transfers) with disposable accounts. Choose one stable opaque key for each intended action and retain it across attempts.

```sh
curl -sS -H 'Content-Type: application/json' -H 'Idempotency-Key: demo-payment-1' \
    --data '{"sender":1,"receiver":2,"amount":"10.00"}' http://127.0.0.1:8081/transfers
```

A retry with the same key returns the original receipt or business refusal, including after a restart. Object order and JSON whitespace can change. Changing an input, including a decimal string's spelling, yields HTTP 409 KeyConflict. A business refusal uses 409 Rejected and includes the reason. No key means each attempt is a new operation. Supply a single key with 1 to 128 ASCII letters, digits, dot, underscore or hyphen. The immutable service rejects keys.

The [composition root](../../crates/axioven-sqlite/examples/common/mod.rs) uses a single demo caller and service version. Real hosts must derive the caller from trusted authentication and keep it stable. Never accept arbitrary caller names from request data. Use a new service scope for an incompatible contract. The database keeps canonical requests and decisions indefinitely. Protect it and its backups as sensitive data. Restoring an older snapshot loses subsequent decisions. The guarantee covers only the local transaction. See [request replay](../../specs/runtime/idempotency.md).

## Transactional delivery

The local ledger declares `publish("bank.transferred", "sender")`. A successful transfer appends its immutable receipt and a version 1 envelope inside the account transaction. Each event has a stable eventId, topic, partitionKey, traceparent and payload. The payload includes account information. Use trusted brokers and protect retained data. A refusal or replay creates no second event. Keep the same schema for version 1. Readers preserve additive fields in the supported JSON subset and reject incompatible versions.

1. Call `Database::claim(topic, now)` with a Unix timestamp in seconds. An outbox worker owns the returned claim for 30 seconds. Publish its event bytes outside the SQLite lock. The partition key identifies the sender.
2. Call `Database::finish` with Confirmed only after a broker acknowledgement. Use Uncertain on failure. An expired lease can be reclaimed. Stale confirmations cannot complete a newer claim. Unconfirmed attempts can deliver duplicates.
3. Retry after 1, 2, 4 and 8 seconds. Inspect `Database::parked` after the fifth failure and explicitly `redrive` a repaired event. A parked row holds subsequent rows for that partition. Other partitions may proceed.
4. Decode with `Event::from_bytes` and call `Database::consume` with a stable consumer group. Apply local changes and any follow-up enqueue using the borrowed transaction. Acknowledge Applied or Duplicate after commit. Leave failed or conflicting messages unacknowledged. Never make external calls in the callback.

The [failure tests](../../crates/axioven-sqlite/tests/delivery.rs) terminate a child process mid-transaction, lose a publication confirmation, redeliver and fence stale workers. TestLink accepts a fault per attempt for deterministic transport tests. Delivery requires a polling worker and a reachable broker. The broker and database never share a transaction.

## Trace a request

Pass a version 00 traceparent or inspect the response header. The second dash-separated field is the trace id. Read the local spans with `target/debug/examples/ledger trace target/demo.sqlite TRACE_ID`. Query each database involved in a flow and join by trace id and parent id. The operation, enqueue, publish attempts and consumer produce separate spans. Lost acknowledgements preserve the original trace and event identities. These are local transactional records. A rollback can remove its own evidence. The [trace format](../../specs/runtime/tracing.md) carries no account contents or replay keys.

## Kafka and RabbitMQ

Use a disposable broker on an isolated development network. Configure AXIOVEN_KAFKA with a bootstrap list such as `127.0.0.1:9092` or AXIOVEN_AMQP with the AMQP URI for a private test vhost. The bundled configurations assume plaintext transport. Do not send sensitive data. Create a Kafka topic named bank.transferred first or enable topic creation for the test. The RabbitMQ adapter declares a durable queue named bank.transferred.

After a successful [local transfer](application.md#persistent-transfers), run the one-shot relay from the repository root. Replace kafka with rabbitmq to use AMQP. Choose one delivery backend per outbox. Sending to two destinations needs independent intent for each destination.

```sh
cargo build --locked -p axioven-brokers --example relay
target/debug/examples/relay kafka publish target/demo.sqlite bank.transferred
target/debug/examples/relay kafka consume target/audit.sqlite bank.transferred
```

Each command handles one event. Repeat to drain a backlog. Idle means no eligible event arrived in the current pull. The consumer writes a local receipt under the event id. A second delivery produces Duplicate. Inspect trace spans in the source and audit files with the ledger trace command.

Kafka publishes using the partition key and waits for all in-sync replicas. The worker starts one group session per pull, disables automatic offset management and commits after the inbox transaction. Rebalancing and group startup can take several seconds. The bounded pull may need another attempt. RabbitMQ uses mandatory persistent publication, waits for a positive confirmation with no return, and explicitly acknowledges after commit. A failed handler requests requeue. A poisoned message may need operator intervention. Give each independent RabbitMQ subscriber its own queue and binding. A shared queue distributes work between its readers.

The [adapter tests](../../crates/axioven-brokers/tests/brokers.rs) exercise a failed consumer, recovery, duplicate publication and a subsequent different event. Applications must supply bounded local callbacks and await the worker before closing its broker. See [the adapter decision](../adr/0036.md).

## Compensate a checkout

Run `cargo run --locked -p axioven-sqlite --example checkout`. The [example](../../crates/axioven-sqlite/examples/checkout.rs) passes commands and results between two independent in-memory stores. The final step refuses the order. The coordinator asks for a refund and then releases the reservation. The example checks that both records are inactive.

```text
inventory.reserve -> Running(1)
payments.charge -> Running(2)
orders.complete -> Compensating(1)
payments.refund -> Compensating(0)
inventory.release -> Compensated
```

For recovery use file-backed databases. Configure a versioned workflow name and stable consumer groups. Call `start` with the same instance and input after a lost response. Call `work` in the participant's consume callback and `advance` in the coordinator's result callback. Return their errors to the inbox so failed work can be retried. A refused undo leaves the instance Blocked. Repair the underlying issue and call `retry_compensation` once. The [recovery tests](../../crates/axioven-sqlite/tests/sagas.rs) reopen the coordinator and exercise redelivery. A compensation commits a new business action. Earlier commits can be visible until then. Consult the [workflow contract](../../specs/runtime/sagas.md) before adding external side effects.

## gRPC and WebSocket

Build the CLI, ledger and example client from the repository root.

```sh
cargo build --locked -p axioven-cli
cargo build --locked -p axioven-sqlite --example ledger -p axioven-rpc --example rpc_call
(cd examples/bank && ../../target/debug/axioven grpc 127.0.0.1:8082 withdraw)
```

In another terminal at the root, run the client. The accepted result is 80.

```sh
echo '{"balance":100,"amount":20}' | target/debug/examples/rpc_call grpc 127.0.0.1:8082 /withdraw
```

For WebSocket use `ws` in both commands. The CLI serves only the operations selected at startup. See the [protobuf schema](../../crates/axioven-rpc/proto/application.proto) for the unary gRPC method `axioven.v1.Operations/Invoke`. Pass the literal path and an unmodified JSON string. Optional metadata fields are `idempotency-key` and `traceparent`. Read the application status, JSON reply and traceparent even when the gRPC call succeeded.

WebSocket clients connect to `ws://127.0.0.1:8082/invoke` and send one text object per request. Use a short string id to correlate responses. Set a separate idempotencyKey for durable replay on supported operations. The response includes id, status, body and traceparent. The listener rejects browser origin headers. It accepts multiple messages in order.

```json
{"id":"a","path":"/withdraw","body":{"balance":100,"amount":20}}
```

### Retry through another transport

Start with a fresh disposable file. In one terminal run the following commands.

```sh
target/debug/examples/ledger init target/rpc-demo.sqlite
target/debug/examples/ledger grpc target/rpc-demo.sqlite 127.0.0.1:8082
```

In another terminal, submit the transfer.

```sh
echo '{"sender":1,"receiver":2,"amount":"80.01"}' | target/debug/examples/rpc_call grpc 127.0.0.1:8082 /transfers order-12
```

Stop the server with Ctrl-C. Restart it with `target/debug/examples/ledger ws target/rpc-demo.sqlite 127.0.0.1:8082`. Send the same transfer over WebSocket.

```sh
echo '{"sender":1,"receiver":2,"amount":"80.01"}' | target/debug/examples/rpc_call ws 127.0.0.1:8082 /transfers order-12
```

Both receipts show 19.99 and 90.01. The durable decision and outbox row belong to the first commit. A different amount with the same key returns KeyConflict. A repeated WebSocket id alone does not provide replay.

The [local hosts](../../specs/runtime/rpc.md) use plaintext without authentication. Keep them on a trusted machine. The defaults allow 64 connections, eight blocking handlers, 64 KiB of application JSON and 68 KiB for the request envelope. A gRPC connection has a 30 second lifetime. Reconnect for longer sessions. Each WebSocket I/O operation has a 30 second timeout. A server shutdown stops accepting requests and waits for started handlers. Losing the connection leaves the result of a mutation uncertain until the caller retries by key.
