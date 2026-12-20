# Application framework · 1.0

For browser routes, cookie sessions and redirects, use the separate [web host](web.md) in Axioven 1.2 or later. The commands below retain their original JSON and RPC behavior.

## Call a contract

Build with `cargo build --workspace`. Run these commands from the repository root.

```sh
(cd examples/bank && echo '{"balance":100,"amount":20}' | ../../target/debug/axioven invoke withdraw)
(cd examples/rejections && echo '{"sender":{"id":1,"balance":"100.50"},"receiver":{"id":2,"balance":"10.00"},"amount":"0.25","limit":"1000"}' | ../../target/debug/axioven invoke Transfer)
```

The first response contains result 80. The second returns an immutable receipt with balances 100.25 and 10.25. Nothing is persisted. The command checks the project and selects a public, pure specification. Named modules use a qualified name such as `bank.api.Transfer` in the verified example. The main function never runs.

Use one JSON object with the exact parameter names and a maximum of 65536 bytes. Supply integers as signed 64-bit JSON integers and decimals as quoted base-ten strings. Values remain exact to six fractional digits. Money in these examples has two digits of precision and a minimum of zero. Records require every field and reject extra fields or duplicate names. Bool and String keep their ordinary JSON representation. A Unit result becomes null. Generic, protected, writer and enumeration signatures are unsupported. See [checked calls](../../specs/tooling/application.md).

| Response status | Meaning | CLI exit |
| --- | --- | --- |
| Accepted | The operation completed its runtime checks. The result field holds the return value. | 0 |
| Rejected | The first matching rejection and its failure checks completed. The reason field identifies the business decision. | 0 |
| Malformed | Invalid JSON or wire representation, including duplicate keys and floating-point numbers. | 1 |
| TooLarge | The request exceeded the byte limit. | 1 |
| InvalidInput | A field, input refinement, constructor invariant or entry precondition failed. | 1 |
| Fault | The program or runtime failed. The code field identifies the failure. | 1 |

A binding failure such as E6301 is a project diagnostic on stderr. Application responses on stdout contain no source diagnostics. External callers cannot infer a proof from a successful call. Run `axioven verify --solver z3 --strict` separately to inspect the contract evidence.

## Embed a checked operation

Use the `axiovenc` library to check a Sources collection. Wrap the resulting Program in a Rust Arc and call `program.operation("Transfer")`. Pass the handle and a request byte slice to `axioven_app::invoke`. The library also exposes typed input, output and rejection descriptions. The [in-memory tests](../../crates/axioven-app/tests/calls.rs) load the same Axioven sources as the rejection example. They need no filesystem at runtime, database or network.

## Routes and OpenAPI

Run `axioven openapi bank.api.Withdraw bank.api.Transfer` in the verified example. The output is a deterministic OpenAPI 3.1.0 JSON document. The CLI mounts each explicitly selected name at a matching POST path such as `/bank.api.Withdraw`. The selection is all-or-nothing. The declaration supplies the input, result and possible rejection names. The schema describes wire types. Runtime checks still enforce precision, representability, domain constraints and predicates.

For a custom composition root use the host library.

```rust
use axioven_app::{Application, RequestCount};
let mut app = Application::default();
let calls = RequestCount::default();
app.mount("/v1/transfers", program.operation("Transfer")?)?;
app.layer(calls.clone());
let schema = app.openapi();
let reply = app.dispatch("/v1/transfers", bytes);
```

Pass resources into a Handler constructor, then mount that value in the application. Each instance owns its dependencies. Use Middleware for policy checks and observation. Layers receive only path and operation metadata. Calling `next.run()` consumes the continuation. A layer may instead return Forbidden. The counter measures decoded requests that reached it. See [registration and ordering tests](../../crates/axioven-app/tests/routes.rs).

## Persistent transfers

The [ledger example](../../crates/axioven-sqlite/examples/ledger.rs) binds the existing [Transfer specification](../../examples/rejections/specs/transfer.spec.axv) to a local SQLite database. Use a new demo file. From the repository root run the following commands.

```sh
cargo build -p axioven-sqlite --example ledger
target/debug/examples/ledger init target/demo.sqlite
echo '{"sender":1,"receiver":2,"amount":"80.01"}' | target/debug/examples/ledger transfer target/demo.sqlite
```

Initialization inserts accounts 1 and 2 with 100.00 and 10.00 in one transaction. Repeating initialization fails without overwriting existing records. The transfer returns balances 19.99 and 90.01. Sending the same request again now fails with TransferError.InsufficientFunds. Each successful command commits exactly its own transaction. The HTTP host also supports [keyed replay](distributed.md#retry-a-transfer).

The [composition root](../../crates/axioven-sqlite/examples/common/mod.rs) selects the accounts collection, binds both input records by integer id and supplies a fixed receiver limit of 1000.00. The caller cannot supply balances or the limit. The store loads both records under a write reservation, checks their constructors and invokes the original operation. A matching receipt authorizes updates to the original keys. Rejection, failed validation, changed identity or a database error prevents a success response. Missing rows produce NotFound. A storage failure produces Unavailable.

Use `Database::memory()` for an isolated SQLite store or `Database::open(path)` for a file. Inside `Database::transaction`, use the callback's borrowed Records view for get, insert and replace. Propagate every error and return Accepted only on success. Never re-enter the same connection in the callback. Calls on one connection serialize. Independent connections wait for a write reservation for up to two seconds. Keep handlers short. See the [failure and concurrency tests](../../crates/axioven-sqlite/tests/storage.rs).

The host trusts the database, schema, filesystem and injected resources. This educational ledger has no authentication or account ownership checks. Use disposable data only.

## HTTP and async execution

Start the immutable service in the verified project.

```sh
cd examples/verified
../../target/debug/axioven serve 127.0.0.1:8080 bank.api.Withdraw bank.api.Transfer
```

In a second terminal, inspect the document and call a contract.

```sh
curl -sS http://127.0.0.1:8080/openapi.json
curl -sS -H 'Content-Type: application/json' --data '{"account":{"id":1,"balance":"10.50","reserve":"0.50"},"amount":"10.00"}' http://127.0.0.1:8080/bank.api.Withdraw
```

The account returned has a balance and reserve of 0.50. To serve the persistent example, first initialize the file as described in [Persistent transfers](#persistent-transfers). Run this command from the repository root.

```sh
target/debug/examples/ledger serve target/demo.sqlite 127.0.0.1:8081
```

In a second terminal, send just the two account IDs and the amount.

```sh
curl -sS -H 'Content-Type: application/json' --data '{"sender":1,"receiver":2,"amount":"0.01"}' http://127.0.0.1:8081/transfers
```

Both commands accept a numeric loopback address. Port 0 selects a free port and the server prints the actual address to stderr. Anyone with local access can call these unauthenticated endpoints. Use trusted demo data. Do not expose them through a public proxy.

| HTTP status | Outcome |
| --- | --- |
| 200 | Accepted, or the document on GET /openapi.json |
| 400, 413, 415 | Malformed request, body above 65536 bytes, or unsupported media type |
| 403, 404, 405 | Middleware refusal, missing path or record, or wrong method |
| 408 | Body read timed out |
| 409 | Rejected with the selected business reason |
| 422 | InvalidInput |
| 500 | Fault with a runtime code |
| 503 | Handler capacity exhausted or storage unavailable |

The host uses Tokio for asynchronous I/O. It serves one HTTP/1 request per connection. The defaults are 64 connections, eight blocking handlers, 64 headers, a 16 KiB HTTP parser buffer and five seconds per header, body or response I/O phase. The connection cap delays further accepts. Invalid framing and expired headers may close a connection before a JSON response is possible.

Ctrl-C closes the listener and incomplete reads. Started operations can still commit. Their connection owners wait for them before returning. A client disconnect cannot cancel or undo a started transfer. Retry a keyed transfer with its original inputs and key. For unkeyed transfers, check the persisted state before retrying. Shutdown assumes terminating handlers. Embedded hosts pass a shutdown future to `Server::serve` and await the server task. See the [socket tests](../../crates/axioven-http/tests/server.rs) and [process tests](../../tools/application.test.mjs).

Concurrency lives in the Rust host. Axioven operations execute synchronously with independent frames. The solver covers only its supported domain obligations. Network delivery, SQLite durability and correct host configuration remain external assumptions.
