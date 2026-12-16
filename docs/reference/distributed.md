# Distributed systems · 0.8.1-dev

## Retry a transfer

Use the [local ledger server](application.md#persistent-transfers) with disposable accounts. Choose one stable opaque key for each intended action and retain it across attempts.

```sh
curl -sS -H 'Content-Type: application/json' -H 'Idempotency-Key: demo-payment-1' \
    --data '{"sender":1,"receiver":2,"amount":"10.00"}' http://127.0.0.1:8081/transfers
```

A retry with the same key returns the original receipt or business refusal, including after a restart. Object order and JSON whitespace can change. Changing an input, including a decimal string's spelling, yields HTTP 409 KeyConflict. A business refusal uses 409 Rejected and includes the reason. No key means each attempt is a new operation. Supply a single key with 1 to 128 ASCII letters, digits, dot, underscore or hyphen. The immutable service rejects keys.

The [composition root](../../crates/axioven-sqlite/examples/common/mod.rs) uses a single demo caller and service version. Real hosts must derive the caller from trusted authentication and keep it stable. Never accept arbitrary caller names from request data. Use a new service scope for an incompatible contract. The database keeps canonical requests and decisions indefinitely. Protect it and its backups as sensitive data. Restoring an older snapshot loses subsequent decisions. The guarantee covers only the local transaction. See [request replay](../../specs/runtime/idempotency.md).
