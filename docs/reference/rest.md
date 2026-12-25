# REST API

The 1.3 development profile adds a local backend to the source build. The published 1.2 CLI does not contain these commands. Run from the repository root with Rust and a C toolchain.

```sh
cargo build --locked -p axioven-cli
cd examples/rest
../../target/debug/axioven rest check
../../target/debug/axioven test
../../target/debug/axioven rest openapi
../../target/debug/axioven rest serve 127.0.0.1:8080
```

Open another terminal. Use a fresh server for these commands. The first accepted task gets id 1.

```sh
api=http://127.0.0.1:8080
curl -i "$api/tasks" -H 'Content-Type: application/json' -d '{"title":"Build","done":false}'
curl "$api/tasks/1"
curl -X PUT "$api/tasks/1" -H 'Content-Type: application/json' -d '{"title":"Test","done":false}'
curl -X PATCH "$api/tasks/1" -H 'Content-Type: application/json' -d '{"done":true}'
curl "$api/tasks?limit=10&after=0"
curl -i -X DELETE "$api/tasks/1"
curl "$api/estimate/2?rate=30"
curl -F label=example -F content=@Cargo.toml "$api/uploads"
curl "$api/openapi.json"
```

The upload command assumes the second terminal is at the repository root. Ctrl-C stops the listener and drains started work. Port 0 selects a free port. Read the actual address on stderr.

On Windows with a locally built CLI, run these commands in PowerShell from the repository root.

```powershell
Set-Location examples/rest
..\..\target\debug\axioven.exe rest check
..\..\target\debug\axioven.exe rest serve 127.0.0.1:8080 --database "$env:TEMP\axioven-demo.sqlite"
```

In another PowerShell terminal, create a task and list the collection.

```powershell
$api = 'http://127.0.0.1:8080'
Invoke-RestMethod "$api/tasks" -Method Post -ContentType 'application/json' -Body '{"title":"Build","done":false}'
(Invoke-RestMethod "$api/tasks").result
```

## Collections

The [route file](../../examples/rest/rest.axv) declares a collection in one line.

```text
resource "/tasks" handles SaveTask
```

[SaveTask](../../examples/rest/specs/tasks.spec.axv) accepts an Int id, String title and Bool done. Its output record must have exactly the input field names and wire types, including id. Each write runs the [implementation](../../examples/rest/src/main.axv) through the checked operation boundary. The host checks that the returned id is stable. A failed operation, invalid patch or database error rolls back the transaction. Concurrent patches merge against the latest committed record. A disconnected client may miss a committed result.

| Request | Successful response |
| --- | --- |
| POST /tasks | 201 with the saved record and Location pointing to its URL |
| GET /tasks | 200 with an array in ascending id order. Optional after excludes ids up to this value. Optional limit defaults to 20 and ranges from 1 to 100 |
| GET /tasks/{id} | 200 with the saved record |
| PUT /tasks/{id} | 200 with the full replacement. All writable fields are required |
| PATCH /tasks/{id} | 200 with the saved result after a nonempty shallow update. Supply complete nested fields |
| DELETE /tasks/{id} | 204 with no body |

For example, the first POST returns `{"status":"Accepted","result":{"id":1,"title":"Build","done":false}}`. Never send id in a resource body. Reads and deletes are host actions that bypass the write contract. Use a separate [storage adapter](application.md#persistent-transfers) for transitions that must compare old and new values.

SQLite runs in memory by default, with a 64 MiB page budget. Restarting clears that database. Supply `--database FILE` after the address to keep records and id counters. Use a dedicated private file outside the source tree. Collections are keyed by their literal path. Keep the same schema and trusted data across restarts. There is no migration or schema reconciliation. Back up the database before changing contracts.

## Custom operations

```text
route GET "/estimate/{hours}" handles Estimate
    query rate

route POST "/uploads" handles Upload
    file content
```

Declare GET, POST, PUT, PATCH or DELETE followed by an absolute quoted path and a public pure operation. Each operation ID must be unique. Ambiguous templates are rejected even across methods. Use whole segments for captures. Each capture and each indented query declaration requires an input of the same name. Both sources accept String, Bool (true or false), signed Int and exact Decimal. Use percent-encoded UTF-8. Query values use form-style plus for spaces. Encoded path separators, dot segments, unknown parameters and duplicate keys are refused.

Supply remaining inputs as one closed JSON object. No body is allowed when all inputs have sources. GET always requires every input to have a source. The optional indented `respond 201`, `respond 202` or `respond 204` selects a success status on custom mutations. A 204 discards the result. A custom operation has no automatic storage effects.

A file declaration switches the body to multipart/form-data. Each declared file must have a filename and a corresponding String input. The operation receives standard padded Base64. Other body parts are UTF-8 scalar fields. The example returns the encoded bytes for inspection. The host ignores file paths and writes no uploads to disk. The complete request body, including boundaries, and each stored JSON record must fit within 65,536 bytes.

## Middleware and access

To try a policy, put this line before all routes in rest.axv and restart.

```text
middleware Permit header "X-Client" as client
```

Add `-H 'X-Client: demo'` to each application request. Policies run in declaration order before custom handlers and collection access. Each takes one String from a distinct X- header and returns Bool. A missing header, false result or rejection denies access. A duplicate value line fails decoding. Up to 16 policies and 256 expanded endpoints are allowed. The file limit is 1 MiB and each line can contain up to 4096 bytes.

The demo header is caller-controlled. It provides no identity assurance. Only use trusted local clients and disposable data. This host listens on numeric loopback addresses, checks Host, rejects foreign Origin headers and does not provide TLS, browser sessions, CORS or authentication. Never publish this listener through a public proxy. The read-only OpenAPI 3.1 document at GET /openapi.json is public on the listener and matches `rest openapi`. It includes parameters, bodies and responses. Runtime predicates still apply.

## Errors

Malformed or duplicate data returns 400, denied access 403, missing resources 404, wrong methods 405 with Allow, timeouts 408, contract rejections 409 with reason, oversized requests 413, unsupported media 415 and invalid fields or preconditions 422. A runtime fault returns 500 and unavailable storage or exhausted capacity returns 503. Errors keep the [application JSON format](application.md). Requests have no replay guarantee. See the [integration tests](../../tools/rest.test.mjs).
