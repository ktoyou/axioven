# Axioven 1.3 readiness

Version 1.3 preserves the [language and local toolchain guarantees](../../specs/1.0/compatibility.md). The interpreter is the reference runtime. The host chooses the execution environment, data, identity and external services. Use this checklist before adopting the compiler or deploying an application.

## Release gate

| Check | Acceptance condition | Evidence |
| --- | --- | --- |
| Language and migration | The frozen 0.9 corpus runs without edits, including legacy markers and negative cases | [Conformance tests](../../tools/compatibility.test.mjs) and [migration](migration.md) |
| Markdown and translation | Invalid prose, ill-typed replies and stale approvals fail. Missing root implementations stay visible. Review remains distinct from proof. | [Translation checks](../../crates/axioven-cli/tests/cli/translation.rs) and [owner workflow](translation.md) |
| Browser host | Validate bindings, identity, login, CSRF, CORS, cookies, revocation and redirect restrictions on local sockets | [HTTP integration checks](../../tools/web.test.mjs) and [operational limits](web.md#credentials-and-deployment-limits) |
| REST host | Check binding, rollback, persistence, uploads and OpenAPI parity on real sockets | [REST integration checks](../../tools/rest.test.mjs) and [operational limits](rest.md) |
| Compiler and runtime | Formatting, linting, locked builds, ordinary tests, explicit solver and target tests, and all example format checks pass | [Contribution gates](../../CONTRIBUTING.md) and [status](../../.axioven/STATUS.md) |
| Proof integrity | No new missing proof, changed expected violation or claim of proof based solely on a test | [Verification scope](../../specs/compiler/verification.md) and the matrix below |
| Security | Review input limits, publication, service access and dependency advisories. Resolve blocking findings | [Security review](security.md) and [boundary tests](../../tools/limits.test.mjs) |
| Performance | Validate real outputs and investigate any regression beyond the comparison thresholds | [Results and raw data](performance.md) |
| Clients | Exercise the packaged VSIX, editor and debugger protocols, MCP and application clients | [Editor](../../editors/vscode/README.md), [MCP tests](../../tools/mcp.test.mjs) and [host tests](../../tools/application.test.mjs) |
| Distribution | Verify host identity, checksums, installation in an empty prefix, extracted executable, examples and reviewable source tag | [Release procedure](releasing.md) and [installation](installation.md) |

## What the proof results mean

On the twelve shipped projects, the interpreter ran 42 declared cases. The matrix records strict results with Z3 4.13.3. Solver availability does not imply support for every construct.

| Strict verdict with Z3 | Projects | Treatment |
| --- | --- | --- |
| Proven | bank, batch, lifecycle, packages, rejections, verified | All emitted obligations in these projects passed within the documented model |
| Unknown | protected, rest, transfer, web | Missing proof evidence remains visible. Review unsupported constructs and assumptions |
| Violated | foundations, payments | Intentional counterexamples for insufficient credit bounds. Preserve the failures as regression checks |

For a working transfer start with [verified](../../examples/verified). The two negative projects allow a receiver to hold 9223372036854.77 before a credit of 0.01. The refined Decimal amount cannot represent the resulting balance. Passing finite examples do not eliminate that input. Use `axioven audit --solver z3 --strict` to inspect the obligations and replay evidence.

The [web example](../../examples/web) has four passing cases. Z3 proves the Boolean Login guarantee. Dashboard and Theme have three open obligations involving strings or missing production calls. Browser sessions, cookie attributes, CSRF and redirects are tested at the HTTP boundary.

The [REST example](../../examples/rest) has five passing cases. Z3 proves the Estimate result under its preconditions. Thirteen obligations remain open for unsupported symbolic types or missing production call sites. HTTP and SQLite behavior are tested separately.

The bank and packages examples compile to native and WASI commands and print 80. The web and REST examples have empty entry points. Run their HTTP hosts with `axioven web serve` and `axioven rest serve`. The [C interface](../../specs/runtime/ffi.md) is a separate checked export with a generated header.

## Application deployment gate

Before a service handles real data, assign a responsible operator and obtain evidence for every applicable item.

1. Establish caller identity outside the loopback examples. Authorize each operation, protect transport and secrets, and restrict executable search paths. Require process isolation, request quotas, deadlines and bounded logs. Review the [trust assumptions](security.md).
2. Record a per-operation proof and test policy. Map critical requirements to checks, record every Unknown and Assumed item and stop on a violated requirement. Inspect the affected tests before changing an owner contract. Use independent business review for changes to rejection order or numeric limits.
3. Exercise real concurrency, crash recovery and duplicate delivery with disposable data. Verify idempotency scopes, inbox and outbox retention, database migrations, backup restoration, compensation and data integrity. A client timeout can follow a committed operation.
4. Establish deployment-specific service levels and load tests. Monitor latency, queue depth, retries, stale leases and recovery backlog. Compiler benchmark samples cannot predict network capacity.
5. Keep a rollback executable, compatible data backup and operator procedure. Rehearse restoration without repeating committed transfers. Never expose the demonstration servers directly to the internet.

The local HTTP, WebSocket, gRPC, SQLite and broker examples demonstrate scoped guarantees. Release acceptance does not certify a particular deployment, organization or transaction flow.
