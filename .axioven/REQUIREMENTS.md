# Requirements, specifications and tests

The [1.x compatibility boundary](../specs/1.0/compatibility.md) and [language reference](../specs/1.0/language.md) cover the owner's approved 1.0 scope. Earlier Draft documents below record the evolution of individual features.

- [LANG-PARSE-001](../specs/language/grammar.md) → parser
- [LANG-LEX-001](../specs/language/lex.md) → lexer — Tokenize UTF-8 input with spans and reject invalid characters
- [LANG-TYPE-001](../specs/language/types.md) → types — Check names, argument counts and types, duplicate declarations and all return paths
- [LANG-CONTRACT-001](../specs/language/contracts.md) → binding — Bind each spec to one matching implementation and check pure Bool predicates
- [LANG-EFFECT-001](../specs/language/effects.md) → effects — Reject undeclared direct and transitive Console.Write, including cycles
- [COMP-DIAG-001](../specs/compiler/diagnostics.md) → diagnostics — Emit deterministic located errors with stable codes, phase and related spans
- [RUNTIME-EXEC-001](../specs/runtime/execution.md) → execution — Evaluate typed functions, guard recursion and check preconditions on entry and postconditions before normal return
- [TOOL-CLI-001](../specs/tooling/cli.md) → cli — Create projects, check, run, report verification evidence and reject missing proofs in strict mode
- [LANG-SPEC-002](../specs/language/declarative.md) → declarative integration tests
- [LANG-OUTCOME-003](../specs/language/outcomes.md) → outcomes and CLI tests
- [LANG-FOUND-004](../specs/language/foundations.md) → foundations integration tests
- [COMP-VERIFY-001](../specs/compiler/verification.md) → solver and CLI verification tests
- [COMP-VERIFY-002](../specs/compiler/verification.md) → symbolic callers, refinements and entity verification
- [COMP-VERIFY-003](../specs/compiler/verification.md) → ordered guards, rejection witnesses and failure proofs
- [COMP-VERIFY-004](../specs/compiler/verification.md) → lifecycle site safety, edge witnesses and state predicates
- [LANG-ITER-005](../specs/language/iteration.md) → loop cursor, pure head predicates and runtime enforcement
- [COMP-VERIFY-005](../specs/compiler/verification.md) → list model, reached loop heads, decreasing rank and normal returns
- [LANG-PREFIX-006](../specs/language/declarative.md) and [COMP-VERIFY-006](../specs/compiler/verification.md) → exact prefix semantics and implementation mutations
- [LANG-ARCH-001](../specs/language/architecture.md) → closed layer membership, transitive imports, effect ceilings and root bindings
- [LANG-SECRET-002](../specs/language/secrets.md) → opaque values, guarded observations and generic calling contexts
- [LANG-CAP-003](../specs/language/capabilities.md) → console grant, entry signature, delegation and runtime enforcement
- [COMP-IR-001](../specs/compiler/executable-ir.md) and [RUNTIME-MEM-002](../specs/runtime/memory.md) → scalar lowering, frame limits and differential execution
- [COMP-NATIVE-001](../specs/compiler/native.md) and [RUNTIME-ABI-003](../specs/runtime/abi.md) → standalone commands, execution order and traps
- [TOOL-CLI-001](../specs/tooling/cli.md) and [ADR-0022](../docs/adr/0022.md) → command artifacts, publication, missing backend and cross-target diagnostics
- [RUNTIME-FFI-004](../specs/runtime/ffi.md) and [RUNTIME-CONC-005](../specs/runtime/concurrency.md) → foreign scalar exports, [C ABI](../docs/adr/0023.md), visibility and concurrent invocation isolation
- [TOOL-EDITOR-002](../specs/tooling/editor.md) → versioned project overlays, UTF-16 mapping, protocol lifecycle, CLI parity and recovery
- [TOOL-FMT-003](../specs/tooling/format.md) → lexical preservation, checked candidate project, idempotence, staged writes and LSP formatting
- [TOOL-PKG-004](../specs/tooling/packages.md) → local add, remove, graph resolution, direct import rules and library overlays
- [TOOL-DOC-005](../specs/tooling/documentation.md) → public declaration index, reference output, source navigation and redaction
- [TOOL-DEBUG-006](../specs/tooling/debug.md) → live interpreter stops, client stepping, redacted scopes, output and first faults
- [TOOL-CODE-007](../specs/tooling/vscode.md) → local extension activation, language features, debug launch and VSIX packaging

- [RUNTIME-APP-006](../specs/runtime/application.md) and [TOOL-APP-008](../specs/tooling/application.md) → public pure operation binding, isolated execution, exact serialization and the host lifetime contract

- [TOOL-ROUTE-009](../specs/tooling/routes.md) → explicit mounts, constructor injection, middleware and OpenAPI generation

- [RUNTIME-STORE-007](../specs/runtime/storage.md) → injected record storage, immediate transactions, projections, rollback and competing writes

- [RUNTIME-HTTP-008](../specs/runtime/http.md) → bounded asynchronous serving, exact HTTP outcomes, lifecycle and persistent loopback transfers

- [RUNTIME-IDEM-009](../specs/runtime/idempotency.md) → atomic replay, caller scope, HTTP key handling and conflict detection

- [RUNTIME-MSG-010](../specs/runtime/delivery.md) and [RUNTIME-TRACE-011](../specs/runtime/tracing.md) → transactional messages, fault injection, retry limits, acknowledgement and trace lineage

- [RUNTIME-BROKER-012](../specs/runtime/brokers.md) → Kafka offsets, RabbitMQ confirmations, manual acknowledgement and live broker tests

- [RUNTIME-SAGA-013](../specs/runtime/sagas.md) → persistent workflow cursor, transactional workers, compensation and recovery

- [RUNTIME-RPC-014](../specs/runtime/rpc.md) → bounded local gRPC and WebSocket calls, trace context, transport-independent replay and draining workers

The [distributed systems guide](../docs/reference/distributed.md) connects RUNTIME-IDEM-009 through RUNTIME-RPC-014. The [process suite](../tools/application.test.mjs), [delivery tests](../crates/axioven-sqlite/tests/delivery.rs), [broker tests](../crates/axioven-brokers/tests/brokers.rs), [workflow tests](../crates/axioven-sqlite/tests/sagas.rs) and [RPC tests](../crates/axioven-rpc/tests/hosts.rs) exercise these host contracts. Solver evidence remains scoped to supported pure operations.

- [TOOL-AGENT-010](../specs/tooling/agent.md) → typed graph, scoped context, constraints, impact and structured diagnostics

- [TOOL-AUDIT-011](../specs/tooling/audit.md) → traceable requirements, observed checks, strict evidence and test failures

- [TOOL-DIFF-012](../specs/tooling/changes.md) → semantic comparison, impact across revisions, immutable candidate overlays and proposals for owner review

- [TOOL-MCP-013](../specs/tooling/mcp.md) → single-project MCP stdio service, CLI parity, request isolation and bounded, read-only candidate review

The [agent guide](../docs/reference/agent.md) connects TOOL-AGENT-010 through TOOL-MCP-013. The [agent and evidence suite](../crates/axioven-cli/tests/agent.rs), [revision comparisons](../crates/axioven-cli/tests/changes.rs) and [MCP process tests](../tools/mcp.test.mjs) cover the CLI and the local server. Formal status remains scoped to the verifier's obligations.

- [REL-COMPAT-001](../specs/1.0/compatibility.md) and [LANG-V1-001](../specs/1.0/language.md) → owner-approved 1.x boundary, 0.9 compatibility corpus and observable command and language behavior.

- [REL-SEC-002](../specs/1.0/security.md) → bounded snapshot and compiler inputs, defense in depth for publication, dependency review and explicit host obligations.

- [REL-PERF-003](../specs/1.0/performance.md) → validated command workloads, first and repeated measurements, peak resident memory, comparison and regression handling.

- [REL-DIST-004](../specs/1.0/distribution.md) → version-aligned compiler and VS Code client, reproducible archive assembly, checksums, installation, host qualification and operational release gates.

The [release guide](../docs/reference/releasing.md), [installation guide](../docs/reference/installation.md) and [operational acceptance criteria](../docs/reference/readiness.md) connect REL-COMPAT-001 through REL-DIST-004. Approval covers the 1.x language and tooling boundary. The owner separately authorized a v1.0.0 tag and GitHub Release after green CI.

- [TOOL-MD-014](../specs/tooling/markdown.md) → optional human-written Markdown with owner-approved purpose, behavior, logic and acceptance criteria. The [tooling conventions](../docs/adr/0047.md) remain Draft.

- [TOOL-TRANSLATE-015](../specs/tooling/translation.md) → owner-requested AI translation from Markdown to a proposed formal contract. The [agent and review protocol](../docs/adr/0048.md) remains Draft.

- [RUNTIME-REST-013](../specs/runtime/rest.md) → owner-requested REST API for 1.3. The [route and resource conventions](../docs/adr/0050.md) remain Draft.
