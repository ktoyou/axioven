# Security and deployment review · 1.2

This maintainer review covers the compiler, CLI, project queries, application adapters and VS Code client. It combines the 18 December 2026 review with the translation, browser and dependency checks of 20 December 2026. There was no independent penetration test or certification. The supported deployment is a trusted local project or an isolated build worker. An untrusted, multi-tenant network service needs its own review.

## Findings and controls

| Boundary | Finding | Disposition and evidence |
| --- | --- | --- |
| Markdown and translation | A document can contain private text or misleading instructions. A model can omit a requirement or suggest an incorrect contract. | Inspect the [local task](translation.md) before sharing it. Only explicit agent execution sends inputs to a provider. Use a trusted CLI and account. Protect all review files. A separate local approval binds the reviewed revision. Enforce owner identity through repository permissions. |
| Source and package loading | A small editor or agent request could read an unbounded project. A size check on a path alone misses growing files. | Fixed in [shared project reads](../../crates/axioven-cli/src/project.rs). Budget each source, aggregate, directory traversal, manifest and overlay. Test the exact boundary, an extra byte and symlinks in [input checks](../../tools/limits.test.mjs). |
| Local Git comparison | Capturing a whole subprocess response before measuring it could exhaust memory. | Fixed with a bounded pipe, child termination and wait on overflow. Read only the fixed HEAD tree and regular blobs. Reject missing objects and large revisions. [Git reader](../../crates/axioven-cli/src/changes/git.rs). |
| Tokenization and parsing | A punctuation-heavy file can expand to many tokens before a parser limit applies. | Fixed with E1004 at the first excess token. Existing expression, type and block limits reject deep syntax. The interpreter retains its combined depth bound. |
| Formatting and package edits | A different file could appear between staging and replacement. | Bounded preflight and rereads reject changed contents, non-regular files and read-only input. Staging preserves permissions. Publication is per file. Require exclusive control of parent directories during writes. [Publication](../../crates/axioven-cli/src/publish.rs). |
| Build and foreign calls | The backend and linker execute with host permissions. Foreign callers supply raw ABI data. | Use trusted PATH entries, private staging and [generated C headers](../../specs/runtime/ffi.md). Build checks reject unsupported nodes and occupied explicit outputs. Keep host and artifact lifetimes separate. |
| Z3 | A missing executable, timeout or malformed answer could be mistaken for evidence. | The [solver adapter](../../crates/axiovenc/src/proof/backend.rs) bounds scripts, output and wait time. No proof on failure. Replay a candidate violation before reporting it. Trust the selected solver and its environment. |
| Protocols and secrets | Structured reports can disclose project metadata. An agent could try to select a different path or execute a command. | [MCP](../../specs/tooling/mcp.md) uses a fixed working directory and closed tool schemas. [Editor activation](../../editors/vscode/extension.cjs) requires a trusted workspace. The debugger executes code. Secret payloads remain opaque. Ordinary source, names, claims, reasons and proof witnesses can be sensitive. |
| Hosts and delivery | A local caller can reach a loopback port. A disconnected request can still commit. Delivery can repeat. | Use explicit route registration, admission and I/O limits, keyed retries, transactional inbox and outbox, broker acknowledgements and graceful draining. Use isolated accounts and durable storage. See [host boundaries](application.md) and [delivery assumptions](distributed.md). |

## Operational limits

* Each manifest has a 1 MiB budget. Each source has 16 MiB. A snapshot permits 4096 sources and 64 MiB total, including resolved libraries. Discovery visits at most 65536 entries across source directories. Git listings have a 32 MiB cap. One lexical pass permits 262144 tokens before EOF. Split large inputs before retrying. These are implementation limits under [REL-SEC-002](../../specs/1.0/security.md).
* Editor and debugger frames have an 8 KiB header and 16 MiB input budget. MCP accepts a 1 MiB frame and returns up to 16 MiB. The JSON application body limit is 64 KiB. Transport limits do not bound an application's heap, output or CPU time.
* Use a dedicated process, an unprivileged user, a private checkout and scratch directory. Restrict CPU time, resident memory, subprocess counts, output, network and credentials externally. Keep executable lookup paths outside project control. Do not mount writable host secrets inside a build worker.
* A service exposed beyond a trusted host needs authenticated identity, authorization per operation, encryption, quotas, controlled tracing, tested recovery and an explicit retention policy. The bundled listeners are loopback examples. Do not forward them to a public address. Never accept a client-supplied identity as authentication.

## Local browser host

The [web host](web.md) is a separate local profile. Keep the user file private and use disposable credentials. All processes serving the same hostname share a cookie namespace across ports. Only trust explicit CORS origins, which can read the CSRF endpoint. There is no public deployment review, TLS termination, distributed revocation or login throttling.

## Local REST host

The [REST host](rest.md) has no authenticated user context. Header policies consume caller-controlled fields. The entire multipart envelope must fit in 64 KiB. File bytes reach the contract as Base64 and the server never opens a supplied filename. Use a private SQLite file with an unchanged schema and disposable local data. The OpenAPI document is public on the listener.

## Dependency evidence

For 1.3.0, cargo-audit 0.23.0 scanned 280 locked dependencies against 1691 advisories at [RustSec revision bc59f0e](https://github.com/RustSec/advisory-db/commit/bc59f0e1a3b483937cc168f612e1fee83e0216ec). The scan and the VS Code package production npm audit reported no known vulnerabilities. These are point-in-time results for the locked dependencies.

The 1.2.0 workspace was checked with cargo-audit 0.23.0 against [RustSec revision 5dd5c7c](https://github.com/RustSec/advisory-db/commit/5dd5c7c68eb3d2c77c253ea1ca2abad9d00f4fe6). The scan examined 275 locked entries against 1663 advisories and reported zero vulnerabilities and zero warnings. npm reported zero known issues for nine production entries in the VS Code package. These results are point-in-time checks. They do not cover the host toolchain, broker images, new advisories or arbitrary external extensions.

```sh
cargo install cargo-audit --version 0.23.0 --locked
cargo audit
npm audit --prefix editors/vscode --omit=dev
node --test tools/limits.test.mjs tools/mcp.test.mjs
```

Recheck dependencies for each release. Investigate every advisory against the actual selected features and record remediation or an explicit risk disposition. Do not publish a release with unresolved critical findings.
