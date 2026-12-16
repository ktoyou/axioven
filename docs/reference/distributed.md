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
