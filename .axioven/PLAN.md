# Specification-First Core
Each step reads the corresponding requirement, implements its boundary, runs positive and negative checks and records evidence before proceeding.
0. Bootstrap workspace, grammar, decisions and gates.
1. Map UTF-8 bytes to source ranges and tokenize.
2. Parse declarations and precedence into located trees.
3. Collect symbols, resolve lexical names and lower expressions with types.
4. Bind exact signatures and type predicates in isolated scopes.
5. Propagate effect requirements through cycles and reject impure predicates.
6. Evaluate checked trees with bounded calls and enforce predicates.
7. Exercise project discovery, reporting, strict mode and bank variants through the executable.

## 0.2 Specification Language
1. Keep the original syntax and validate declarative snapshots and concepts.
2. Collect nominal types before binding, distinguish rejected calls from traps and check exact arithmetic.
3. Compile case fixtures and expectations through the normal checker. Run examples through the interpreter and compare their outcomes.
4. Gate on the original bank, successful and rejected payments, corrupted implementations, all workspace checks and remote CI.

## 0.3 Language Foundations
1. Validate module paths, exports and dependency cycles before qualifying declarations.
2. Bind imported contracts and check transitive effects across implementations.
3. Check parametric structures and enums, prelude types, arm coverage and immutable iteration.
4. Validate lifecycle graphs and check each transition. Run all four example projects and inspect strict evidence.

## 0.4 First verification experiment
Specify checked integer semantics and translation of straight-line preconditions and postconditions. Start with bank.withdraw. Compare a correct debit with an intentionally wrong credit. Replay any counterexample in the interpreter and preserve Unknown for unsupported operations and solver failures.

1. Translate typed scalar expressions and guarded paths with explicit arithmetic safety.
2. Check assumption feasibility, caller obligations and independent postconditions through an optional solver backend.
3. Replay candidate models in the checked interpreter. Preserve Unknown on disagreement or incomplete support.
4. Gate on real Z3, bank mutations, checked arithmetic and compatibility without a solver.

## 0.4 Symbolic callers and domain data
1. Index typed production sites independently from their symbolic translation. Preserve Unknown for coverage gaps.
2. Encode branch reachability, exact quantities, refined input constraints, immutable constructors and field projection.
3. Prove each entry predicate, value bound and entity invariant before assuming it on the corresponding new value. Replay projected models.
4. Exercise a strict verified withdrawal and mutated accounts. Audit existing transfer examples for arithmetic traps and run all contribution gates.
5. Demonstrate a separate capacity-checked transfer. Compare debit and credit without summing potentially overflowing balances. Confirm the last cent fits and that a credit above the limit leaves the snapshots unchanged.

## 0.4 Ordered rejection and failure
1. Share the ordered path split between successful exits, rejection obligations and site coverage.
2. Check guard totality and first-match reachability. Replay witnesses against original inputs without running the implementation.
3. Prove each failure predicate independently on all rejected inputs. Report the responsible rule and any reproducible fault.
4. Exercise a strict bank example, invalid guard order, failure mutations, solver fallback, regression suites and contribution gates.

## 0.4 Lifecycle transitions
1. Bind declarative state predicates against the subject's graph. Preserve opaque construction.
2. Encode finite states, selected match arms and checked transitions. Inventory every production step independently.
3. Check safety per site and reachability per declared edge. Replay the projected step and report the graph and implementation locations.
4. Exercise a payment lifecycle, broken dispatch, dead sites, unused edges, solver fallback and all contribution gates.

## 0.4 Checked iteration
1. Add scoped cursors and pure invariant clauses. Check initial and final heads, early returns, nested loops, diagnostics and offline reports.
2. Model immutable lists and annotated loops, including earlier returns and guard failures. Verify every reached head and the decreasing number of remaining items. Replay concrete faults.
3. Check a banking batch, negative mutations, unknown cases, local gates and remote CI.
4. Require the exact number of consecutive payable amounts. Check a constant zero implementation, the wrong limit comparison and a trap behind a rejected item.

## 0.5 Module architecture
1. Reuse declarative layout and validate an optional, closed module policy before qualification.
2. Check imports, composition bindings and permissions in both specification and implementation modules. Report deterministic dependency paths.
3. Expose static evidence through check and verify. Apply the policy to the verified banking project and confirm that all 19 obligations remain independent.
4. Exercise invalid graphs, effects, providers, project discovery and unchanged projects. Run workspace gates, both solvers and remote CI.

## 0.5 Protected values
1. Define the boundary for opaque values and the observable parts of containing data.
2. Type the constructor, preserve the payload in the interpreter and redact display and model output.
3. Reject direct observations and propagate generic restrictions over the typed call graph.
4. Check nested data, recursive and cross-module calls, fixtures, offline evidence, solver fallback and all contribution gates.

## 0.5 Console capability
1. Define an optional host grant at the composition root and require the matching entry signature.
2. Enforce the writer argument throughout the project. Preserve layer, effect, purity and protected-value checks.
3. Exercise the protected banking request, forged and absent writers, existing applications and evidence. Run all gates and verify remote CI before closing this iteration.

## 0.6 Executable IR and artifact generation
1. Define the first executable IR subset for scalar operations, control flow, pure calls and checked contracts. Keep source locations, left-to-right evaluation, checked intermediates and short circuit explicit.
2. Before selecting a backend, specify ownership, stack and heap limits, runtime calls, trap reporting and the ABI boundary. Leave unsupported constructs explicit.
3. Use differential tests against the interpreter for the original withdrawal, bad credits, invalid inputs, overflow and unreachable traps. Require matching return values and first-fault locations.
4. Evaluate backend candidates against those tests, portability and maintenance costs. Record the choice in an ADR before adding dependencies.
   The host and WASI probes selected [rustc](../docs/adr/0022.md) for ahead-of-time generation.
5. Generate and run independent native and WebAssembly commands. Check diagnostics, output publication and rejection of unsupported code.
6. Publish an explicit scalar foreign entry and run a C client, including repeated calls after traps and concurrent callers. Check all gates on both solvers and GitHub.
   Publish a matched library and header together under [ADR-0023](../docs/adr/0023.md). Test visibility, exact boundary types, recovery and thread isolation.

## 0.7 Developer Experience
1. Define project discovery, in-memory document overlays and diagnostic ranges for editor clients. Establish UTF-8 byte and UTF-16 position tests with multiline and non-ASCII text.
2. Share project loading between the CLI and an initial language server. Compare open, change and close diagnostics against the CLI on the bank, transfer and protected projects.
3. Specify formatting for both declaration styles. Retain comments, string contents and significant indentation. Require idempotence, unchanged parsed behavior and a read-only check mode before enabling file writes.
4. Evaluate package manifests, documentation extraction, VS Code integration and source-level debugging after validating those boundaries.
5. Deliver local package resolution, checked documentation, a VS Code client and source-level debugging with independent tests. Run regression checks and review CI for each stage.

### Formatter acceptance
Run the read-only path on the nine examples. Compare candidate text and execution in memory, then enable staged writes and the document formatting request. Check the original examples in isolated copies.

### Local packages
Resolve and inspect local dependencies. Keep library modules isolated during binding and preserve their ownership across editor overlays and formatter candidates. Check graph edits and execution with a diamond dependency graph.

### Reference tools
Keep public signatures during qualification. Join declaration locations with the checked requirement inventory and test both Markdown and JSON on source and library projects. Validate editor document symbols against the same index.

### Source debugging
Expose live interpreter stops for executable statements and contract clauses. Verify breakpoints, stepping, stack positions, output, redaction and termination over the framed adapter before wiring up the editor.

### VS Code and final audit
Connect the language client and debug adapter in a trusted local editor. Exercise an isolated VS Code host and package a VSIX. Recheck all ten projects, both solvers, both standalone build targets, all protocol tests, local links and remote CI.

## 0.8 Application Framework
1. Define the boundary between pure request handling and host capabilities. Specify external failure, resource lifetime, cancellation, child-task completion and permitted effects before adding asynchronous runtime code.
2. Start with a library for checked serialization of immutable request and response data. Separate malformed input, rejected business operations and runtime faults. Exercise overflow, exact decimals and protected fields.
3. Build an in-memory bank handler against the existing contracts. Require deterministic tests with no network or database. Keep transport dependencies outside the domain package.
4. Evaluate a host HTTP adapter only after the pure handler and its capability rules pass. Record which properties rely on external systems and keep verification evidence scoped to the checked program.

### Checked application calls
Bind public pure specifications to the interpreter and derive bounded value layouts. Round-trip exact JSON using a separate library. Run the existing bank, verified and rejection contracts through the CLI and the library. Then add routes, typed dependencies, middleware and OpenAPI, transactional storage, and a bounded asynchronous HTTP host with controlled shutdown.

### Application composition
Expose explicit named mounts with constructor-injected resources. Test one-use middleware, short circuits and isolated dependency state. Generate OpenAPI from the same shapes and compare routes and response schemas with actual in-memory replies.

### Transactional storage
Implement a separate SQLite library and an adapter that projects record IDs, loads current state and persists accepted outputs. Exercise rollback during a two-record write, storage contention, exact balances and reopening the file.

### Asynchronous HTTP
Host the existing application on an explicit loopback socket. Bound connection admission, blocking jobs, bodies and timeouts. Exercise middleware, the same OpenAPI routes, faults and transactional storage on real sockets. Test cancellation before work and draining after dispatch, then rerun the workspace, examples and remote CI.

## 0.8.x Distributed Systems
1. Specify duplicate delivery, conflicting retries and the uncertain interval between commit and response. Scope an idempotency key to an operation and caller. Define retention and replay rules before adding transport integrations.
2. Model a transactional outbox with the existing local ledger. Exercise a crash before commit, a lost reply after commit and duplicate publication against an in-process test transport. State the storage and delivery assumptions.
3. Add broker adapters and workflow coordination only after replay and fault tests pass. Keep transport effects outside pure domain contracts.

### Durable request replay
Scope keys to a configured principal, service version and operation. Persist a decision with the mutation, surface conflict separately from rejection, and verify races, rollback and lost replies. Follow with transactional event delivery and fault injection, persisted compensation, real Kafka and RabbitMQ integrations, gRPC, WebSocket and cross-process trace correlation.

### Inbox, outbox, tracing and fault injection
Add atomic event intent, claim fencing, retry and redrive. Exercise process death, duplicate delivery, consumer rollback and cross-database correlation before adding brokers or sagas.

### Broker integrations
Bind the fault-tested outbox and inbox to Kafka and RabbitMQ. Exercise real broker containers on CI with rollback, redelivery, durable duplicate suppression and trace propagation.

### Persisted workflows
Bind command and result events to independent local transactions. Save the pending command id and plan. Exercise recovery, duplicate and out-of-order results, reverse-order compensation, blocked compensation and explicit retry after repair.

### Checked RPC hosts
Serve the existing application routes over unary gRPC and ordered WebSocket messages. Share one worker admission and shutdown policy. Publish a proto file and WebSocket examples. Exercise strict input, disconnects, saturation and retries against the same SQLite ledger through distinct transports.

### Distributed systems acceptance
Run the release ledger, a client, a relay and an independent audit store. Force a second delivery of the original event. Check the stored receipt, trace ancestry and duplicate outcome. Confirm the real broker jobs in CI. Repeat the compiler, solver, package, native, WASI and application suites.

## 0.9 AI-Native Tooling · implemented subset
1. Specify a read-only, versioned project graph. Reuse qualified declarations, source locations and requirement identities. Define how unresolved references and unavailable evidence appear.
2. Build symbol context, constraint and impact queries against the same snapshot. Check a contract change against an implementation-only edit and unrelated modules. Keep checks free of project execution.
3. Specify semantic differences and reviewable proposals before any write path. Preserve the owner's control of specifications. Map evidence and gaps to requirement ids in a machine-readable audit.
4. Expose the tested read-only operations through MCP after the CLI contract stabilizes. Test request isolation, path boundaries, redaction and protocol failures.

### Project graph and focused agent queries
Retain physical modules, imports, private signatures and type references at binding. Index resolved expressions and declared cases. Reuse offline verification ids and policy evidence. Provide graph, context, constraints, impact and diagnostic queries with tests for ambiguous names, cycles, package boundaries, redaction and unrelated code.

### Requirement audit
Join the existing verifier to the graph by requirement id. Add opt-in case execution with actual check-site observations. Separate related, observed, failed and unproved rows. Check solver parity, branch selection, no tests, invalid requests and a deliberately violated implementation.

### Checked revision comparison and proposals
Compare typed facts for a Git baseline, another project or an in-memory candidate. Separate contract, type, policy, fixture and implementation edits. Show both dependency closures, evidence gaps and reviewable changes. Validate snapshot identity, reject unsafe paths and keep all project files unchanged.

### MCP stdio service
Expose nine read-only tools for a single project, sharing the CLI snapshot and reports. Support stateless discovery and initialized clients. Exercise bounded frames, protocol and application errors, redaction, fresh project reads, filesystem boundaries and no persistent effects in a real subprocess.

### 0.9 acceptance
Rebuild the optimized workspace and application hosts. Compare graph and context selectors, impact, audit and verifier output for every example. Recheck both solver versions and all declared cases. Exercise independent clients, documentation commands, supported native and WASI targets, rejection diagnostics and GitHub jobs. Keep unknown and violated evidence visible.

## 1.0 Stable Release · owner-approved scope

1. Inventory the supported syntax, numeric semantics, proof scope, target profiles, diagnostics, package format and CLI and MCP schemas. Identify proposals requiring owner review. Define compatibility and migration tests before freezing any draft.
2. Build a versioned conformance suite for supported and rejected programs, old manifests, public interfaces, report schemas, editor clients and generated artifacts. Exercise clean installs on a declared platform matrix.
3. Review the compiler and all trust boundaries. Test hostile inputs and resource limits for parsers, transports, solvers, host adapters and file publication. Document deployment requirements and resolve release blockers.
4. Benchmark compile, check, query, proof and execution costs on fixed workloads. Record hardware, binaries, solver versions, cold and warm runs, memory and regression thresholds.
5. Publish the approved language and tooling reference, migration notes, verification limitations, operational guidance and release checklist. Require reproducible artifacts, security findings with dispositions and owner sign-off before declaring stability.

### 1.0 compatibility contract and conformance
Preserve the accepted 0.9 source language, project layout, public commands, diagnostic identities and JSON v1. Capture the old executable's behavior before rebuilding. Introduce a version query suitable for clients and a frozen, versioned corpus. Exercise positive, negative and migration fixtures with the development binary and a clean install. Record profile boundaries for hosts, generated programs, optional solvers and tooling.

### Security review and resource limits
Trace project inputs through CLI, editor, Git and MCP snapshots. Limit reads before parsing and bound aggregate source work. Recheck regular-file and size assumptions at publication. Exercise oversized and malformed inputs, symlink rejection, solver failure and protocol recovery. Audit locked production dependencies, review host trust assumptions and record dispositions.

### Repeatable performance qualification
Measure elapsed time and resident memory on fixed workloads with the optimized CLI. Record the first process separately from repeated processes, validate every result and preserve raw samples with tool and input identities. Refuse mismatched comparisons. Test threshold breaches and exercise workloads on CI without enforcing platform-dependent times there.

### Release assembly and clean installation
Set the workspace, CLI and VS Code client to 1.0.0. Build an optimized distribution from a locked workspace and install the CLI in an empty prefix. Verify repeatable archive assembly, versions, extracted examples, checksums and the actual packaged editor. Ship a Linux x86_64 archive through GitHub Actions and check macOS arm64 locally. Keep registry publication separate.

### Final acceptance and publication
Check the extracted distribution with the editor, agent and application clients, both Z3 versions and the supported target matrix. Inspect the Linux artifact from the exact push. Publish installation and rollback instructions, risk dispositions and the 1.0 compatibility index. After all checks on the final main commit pass, tag that commit v1.0.0, publish both CLI archives, the VSIX and combined SHA-256 checksums in GitHub Releases, then verify the published files.

## 1.0.x maintenance · next

1. Preserve the 1.0.0 corpus and checksums. Reproduce each reported regression with a minimal accepted or rejected program and compare it with the original 1.0 binary.
2. Repeat dependency review and both platform qualification runs for patches. Track host toolchain changes separately from source compatibility. Recheck solver assumptions and retain replayed negative examples.
3. Prioritize security corrections and compatibility regressions. Consider additional target and solver coverage as separate reviewed changes. Keep network identity, data migration and recovery as deployment gates.

## Optional human-readable specifications · TOOL-MD-014

1. Preserve the four owner-selected roles and English/Russian authoring. Keep Markdown out of executable sources and proof claims.
2. Create new drafts without overwrites. Validate project-local Markdown independently and optionally alongside static checks.
3. Exercise the transfer example, incorrect documents, file boundaries and compatibility. Record the gates and document the proposed CLI.

## Optional translation · TOOL-TRANSLATE-015

1. Validate the selected Markdown and prepare a bounded agent task with explicit input scope.
2. Check formal replies in memory before implementations exist. Keep unresolved business questions open.
3. Revalidate each review against local inputs before a separate owner write. Exercise both entry paths and the compatibility gates.
