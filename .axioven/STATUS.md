# Axioven 1.3.0 · 25 December 2026

## REL-DIST-004 · REST release qualification

The owner requested a stable 1.3.0 GitHub release. The CLI, seven packages, lock and editor report 1.3.0. Language and report versions remain at 1. See the [REST walkthrough](../docs/reference/rest.md), [migration notes](../docs/reference/migration.md) and [release procedure](../docs/reference/releasing.md).

On Linux x86_64 under WSL2 all 42 example cases passed. Z3 4.13.3 confirmed six Proven, four Unknown and two intentionally Violated projects. All nine optimized workloads passed comparison with the verified 1.2.0 Linux download. The [dependency review](../docs/reference/security.md) found no listed vulnerabilities. The packaging check rejected an inherited debug CLI path. With the optimized binary all three packaging tests passed, two assemblies matched byte for byte and 54 extracted CLI checks passed, including REST, browser sessions and compatibility. The final main workflow records platform qualification, broker and packaged editor evidence. Publication requires all jobs to succeed on the exact candidate.

Two independent optimized Linux builds produced the same SHA-256 `353ff5e1f1c2eca3dc187dacf7c0286f78dfb648c263cb5c067cee96fbd39e61` on this host. Use the published manifest for the separate GitHub runner builds.

The [first candidate](https://github.com/ktoyou/axioven/actions/runs/51796143961) passed the Linux checks, archive and broker jobs. The macOS 15 job was still waiting for a runner when the release build moved to macOS 26 arm64. The release tag requires a complete successful main run with both artifacts.

# Axioven 1.3 development · 24 December 2026

## RUNTIME-REST-013 · Local REST services

The [draft](../specs/runtime/rest.md), [ADR-0050](../docs/adr/0050.md) and [guide](../docs/reference/rest.md) describe the opt-in commands, routing, middleware, multipart data and SQLite resources. The version and published download links remain at 1.2.0 pending separate release qualification.

Windows x64 and Linux x64 under WSL built the CLI and passed all six [REST integration tests](../tools/rest.test.mjs) using real sockets. Both passed rest check and five contract cases in [examples/rest](../examples/rest). An oversized multipart upload initially reset the connection while the sender was writing. A bounded discard before returning 413 fixed the reproducer. Three consecutive Linux REST runs and a combined 19-test application, web, REST and README run passed after the transport change.

Local Linux checks passed for formatting, Clippy with warnings denied, the workspace build, 190 Rust tests, one WASI test, 37 Z3 tests, 58 existing Node tests, the ledger and RPC builds, checkout, editor dependencies and syntax, four benchmark tests and the smoke run with Z3 on PATH. All twelve example projects passed formatting and combined static checks. The Windows build has an existing unused_mut warning in the CLI build staging code.

Z3 4.13.3 found an overflowing Estimate multiplication with hours 3 and rate 3074457345618258603. The example now checks representability before multiplication. The HTTP regression returns 422 and the maximum representable product succeeds. Z3 proves the result guarantee. Thirteen obligations remain Unknown due to unsupported symbolic types or missing production call sites. HTTP, storage and middleware behavior are covered by tests. No external brokers, public deployment or release publication were exercised.

# Axioven 1.2.0 · 20 December 2026

## REL-DIST-004 · Web and authentication release qualification

The owner requested publication of 1.2.0. All seven workspace packages, the lock, CLI and VSIX report 1.2.0. Language and report versions remain at 1. The [web implementation run](https://github.com/ktoyou/axioven/actions/runs/50676644905) passed the Linux checks, distribution and Kafka/RabbitMQ jobs. The release workflow now also tests the extracted Linux web host. Confirm the release commit in CI before tagging and use the [release record](https://github.com/ktoyou/axioven/releases/tag/v1.2.0) for published assets.

Local macOS arm64 checks passed for formatting, Clippy, workspace and host builds, 190 Rust tests, one WASI test, 37 Z3 tests, 58 Node checks, eleven project format and combined checks, four benchmark tests and nine smoke workloads. An empty install prefix passed 20 conformance and input checks. The extracted command passed 48 compatibility, input, editor, debugging, MCP, README and web checks. A fresh Chrome profile exercised login, cookie attributes, CSRF logout and guest redirects against the packaged example. The VS Code launcher timed out after the extension reported success. Running the same isolated test with the application executable passed with exit code zero on VS Code 1.143.1, including diagnostic recovery, formatting, breakpoint 6 and output 80.

Two independent release builds produced the same CLI SHA-256 `24388b7f8bca08504a503d3e6b12e24ec4898b2fdbc43c1fe07727d117ae8dcc`. The two archives and normalized VSIX files matched byte for byte. All three packaging tests and the archive checksums passed. Z3 5.5.0 and 4.13.3 reproduced the [evidence matrix](../docs/reference/readiness.md) with 37 passing cases, six Proven projects, three Unknown and two intentionally Violated. All eleven projects were checked for native and WASI support. All [nine optimized workloads](../benchmarks/v1/macos-arm64-1.2.json) stayed within the 1.1.0 thresholds. The [dependency review](../docs/reference/security.md) found no listed vulnerabilities. The web profile remains restricted to trusted loopback use.


## RUNTIME-WEB-012 · Browser routes and authentication

The owner requested web and authentication support. The [draft boundary](../specs/runtime/web.md) and [ADR-0049](../docs/adr/0049.md) describe the opt-in route file, session policy and deployment limits. The existing JSON, gRPC and WebSocket commands retain their behavior. The [browser example](../examples/web/web.axv) and [guide](../docs/reference/web.md) describe the opt-in commands. The following results refer to the development snapshot before the version bump.

The previous command rejected web check with E0001. The new command checks routes and operation signatures before binding. In a fresh Chrome profile a guest returned to the login form, signed in, reached the expected dashboard and signed out via the CSRF form. Chrome stored the Secure, HttpOnly, SameSite=Lax cookie, hid it from document.cookie and removed it on logout. The HTTP tests also exercised role and policy denials, invalid credentials, blocked accounts, session rotation, cookie replay, duplicate fields, header and query bindings, cookie changes, local redirects and CORS. Rust checks covered expiry, capacity and isolation. The four example cases passed. Z3 proved Login. Three obligations for Dashboard and Theme remain Unknown due to string values and missing production calls in the solver model.

Local macOS arm64 gates passed for formatting, Clippy, workspace and host builds, 190 Rust tests, one WASI test, 37 Z3 tests and 58 Node checks. The checkout reached Compensated. All eleven projects passed formatting and combined static checks. Four benchmark checks and nine smoke workloads passed. Three packaging checks passed after fixing a shadowed archive name in the new assertion. The remapped optimized archive passed its checksum. Its extracted CLI checked the packaged example, passed all four cases and passed the three web integration tests. No external brokers, TLS deployment or independent security review were exercised.

# Axioven 1.1.0 · 20 December 2026

## REL-DIST-004 · English and Russian project guides

The [English](../README.md) and [Russian](../README.ru.md) introductions share a transfer example, a local SVG banner and the same release downloads. The [walkthroughs](../docs/reference/walkthroughs.md) retain all 30 detailed code blocks from the previous guide. No language, compiler or release artifacts changed.

The three [README checks](../tools/readme.test.mjs) failed before the rewrite and passed with both the workspace CLI and the extracted 1.1.0 CLI. Both Markdown files rendered with the same 43 destinations after the language switch. The release CLI accepted 0.50, rejected 0.51 with CreditLimitExceeded and printed Hello, Axioven! in a fresh project. The six rejections cases passed and Z3 reported 15 proofs with none missing. All nine payments cases passed and strict verification reproduced the expected Violated verdict.

Local macOS arm64 checks passed for formatting, Clippy, workspace and host builds, 188 Rust tests, one WASI test, 37 Z3 tests and 55 Node checks including the new three. The checkout reached Compensated. All ten projects passed formatting and combined static checks. Four benchmark tests and nine smoke workloads passed. No live broker services were started locally.

## Release qualification

The owner requested 1.1.0 for optional Markdown and translation. The CLI, seven workspace packages, Cargo lock and VSIX report 1.1.0. Language and report versions remain at 1. The [preceding main run](https://github.com/ktoyou/axioven/actions/runs/50665209972) passed checks, Linux distribution and live broker jobs. Check the exact release revision in CI before tagging and use the [release record](https://github.com/ktoyou/axioven/releases/tag/v1.1.0) for published assets.

Local macOS arm64 gates passed with formatting, Clippy, workspace and host builds, 188 Rust tests, one WASI test, 37 Z3 tests, 52 Node checks and ten project format and combined checks. A clean prefix passed 20 compatibility and input checks. The extracted command passed 42 compatibility, input, editor, debug and MCP checks and exported the Russian transfer task with two selected context files. The packaged VSIX passed the isolated VS Code 1.143.1 test with diagnostic recovery, formatting, symbol navigation, a contract breakpoint and output 80.

Two optimized builds matched byte for byte with executable SHA-256 `da04cfd8a615dfb029d4b50ccb6d62ecd402f303613d9a33098d1c1f9eb12117`. Repeated archive and VSIX assembly matched and checksums passed. Three packaging tests, four benchmark tests and nine smoke workloads passed. [Nine release workloads](../benchmarks/v1/macos-arm64-1.1.json) stayed within the 1.0.0 thresholds. Both solver versions reproduced the [evidence matrix](../docs/reference/readiness.md) on the extracted examples with 33 passing cases, six Proven projects, two Unknown and two intentionally Violated. The [dependency review](../docs/reference/security.md) found no listed vulnerabilities.

## TOOL-TRANSLATE-015 · From Markdown to a reviewed contract

The owner requested translation of structured prose into proposed formal specifications. The [translation workflow](../docs/reference/translation.md) supports explicit Codex execution and the same prompt/reply protocol over standard streams. Draft checking works without root implementations. An unresolved question blocks approval. Only a separate owner command targeting an exact, rechecked review writes the companion. This action relies on local permissions. No identity service or equivalence proof is provided.

The initial three translation tests failed before implementation. Seven CLI integration tests and an agent timeout test now pass. The local adapter tests use a process fixture to check isolation, schema, input, rejected replies, nonzero exits and stale results. The installed Codex CLI flags were inspected. No hosted model call was made. A translation of the Russian banking document was supplied through the chat/JSON path. The fresh project reported Transfer as missing and kept its contract pending. In a separate fixture with the existing implementation all three acceptance cases passed. Strict verification returned Proven with zero missing proofs. Z3 proved 13 requirements and the compiler checked two unchanged-input claims statically.

Formatting, Clippy with warnings denied, workspace and host builds passed on macOS arm64. The workspace passed 188 tests, plus one explicit WASI and 37 Z3 checks. All 52 Node checks passed. The checkout reached Compensated. All ten projects passed formatting and combined static checks. All four benchmark tests and nine smoke workloads passed. Packaging correctly rejected a debug binary with local paths. The remapped distribution build passed all three packaging tests and the archive checksum. The extracted executable reproduced the prompt and pending review byte for byte, ran the eight existing transfer cases and passed all 20 compatibility and input checks. These are local results with no live broker, hosted CI or release run for this change.

## TOOL-MD-014 · Optional Markdown specifications

The owner approved purpose, behavior, logic and acceptance criteria. The [format and commands](../specs/tooling/markdown.md) support English and Russian drafts, additional sections, independent validation and an optional combined static check. Prose does not enter the compiler, test runner or proof model. The [Russian transfer](../examples/rejections/specs/transfer.spec.md) and [English transfer](../examples/verified/specs/transfer.spec.md) each have a formal companion.

Four of the six new CLI tests failed before implementation. All six now pass, including pre-code authoring, no overwrite, malformed headings, input limits, nested paths and links. Formatting, Clippy with warnings denied, workspace and host builds passed on macOS arm64. The workspace passed 180 tests plus one explicit WASI test and 37 Z3 tests. All 52 Node checks passed across compatibility, input limits, application, editor, debugger, MCP and VS Code. The checkout example reached Compensated. All ten projects passed formatting and combined static checks. Both transfer projects returned Proven with zero missing proofs under strict Z3 verification.

All four benchmark tests and nine smoke workloads passed. A packaging test caught an absolute-path filter that omitted the two Markdown files. After switching to relative archive paths, all three packaging tests passed. The locally built archive passed its checksum. Its extracted CLI checked both pairs, ran eight cases successfully and passed the 20 compatibility and input tests. These are local results. No live broker, remote CI or publication run was performed for this change.

## Axioven 1.0.0 · Release qualification

The owner approved the [1.x compatibility boundary](../specs/1.0/compatibility.md), a v1.0.0 tag and a GitHub Release with archives after CI. The [distribution candidate run](https://github.com/ktoyou/axioven/actions/runs/50377032849) passed all three jobs. Its Linux x86_64 archive passed installed checks, and its GitHub digest, manifest, executable digest and ELF architecture were verified. Both platform archives contained 65 files with identical example inputs, license and Cargo lock digest.

The macOS arm64 command passed all 52 Node tests with release host examples, the packaged VS Code test, an independent MCP client and 201 symbol queries. Repeated proof and audit checks covered the ten examples and 33 passing cases with two solver versions. The [evidence matrix](../docs/reference/readiness.md) preserves six Proven projects, two Unknown and two intentionally Violated. The two supported native and WASI examples matched the interpreter. Unsupported examples reported E6001. All six OpenAPI checks passed. The [performance comparison](../docs/reference/performance.md) found no threshold breaches.

The [install guide](../docs/reference/installation.md), [release notes](../CHANGELOG.md), [security review](../docs/reference/security.md) and [maintenance plan](PLAN.md#10x-maintenance--next) define handoff and limitations. The Linux workflow now also exercises editor, debugger and MCP tests from the archive. Local contribution gates passed after the changes. Verify final CI and public checksums against the exact release commit. Keep the repository's [release record](https://github.com/ktoyou/axioven/releases/tag/v1.0.0) as the source for published assets.

## Historical 1.0.0 distribution candidate

[Performance CI](https://github.com/ktoyou/axioven/actions/runs/50375201134) passed the workload checks and both live brokers. The CLI, locked workspace and extension now report 1.0.0. A fresh Cargo install passed all 20 conformance and input checks. A default rebuild embedded absolute Cargo and generated source paths. The [distribution build](../tools/build_release.py) remaps them. Two independent optimized builds on macOS arm64 then matched byte for byte. Their SHA-256 is e22d937da72209478c17ec744f1c64ca79648d740a596ee876b4a2f2350e9337.

Two archive assemblies matched. The extracted command passed all 20 checks and both bank cases. The normalized VSIX with the extracted command passed an isolated VS Code 1.143.1 session, including E1001 recovery, formatting, symbol navigation, a contract breakpoint at line 6 and output 80. The [measured distribution](../benchmarks/v1/macos-arm64-1.0.json) passed all nine comparison thresholds against 0.9.

Local checks passed formatting, Clippy, workspace and example builds, 174 ordinary Rust tests, 212 Rust tests with each of Z3 5.5.0 and 4.13.3, 52 Node tests, four benchmark policy tests, three package tests and all ten project format checks. Next, inspect the Linux workflow archive, complete public installation guidance and verify the release commit before tagging.

## Historical Performance qualification

The [input limits run](https://github.com/ktoyou/axioven/actions/runs/50374370524) passed both jobs. The [driver](../tools/benchmark.py) ran the saved optimized 0.9 binary and optimized 1.0.0-rc.1 on an Apple M4 with 16 GiB RAM. Each of nine workloads validated one first launch and nine repeats. No time or resident-memory threshold was exceeded against the [0.9 reference](../benchmarks/v1/macos-arm64-0.9.json). The candidate median was 11.86 ms for checking 1000 functions and 3382.34 ms for strict proof of the verified bank's 19 obligations with Z3 5.5.0. These measurements describe this host.

Four policy tests, real smoke workloads, formatting, Clippy, locked builds, 174 ordinary Rust tests, 51 Node tests and all ten project format checks passed locally. Next, package and verify the 1.0.0 CLI and editor, repeat performance checks on the final executable and record release evidence.

## Historical Input limits and deployment review

[Compatibility CI](https://github.com/ktoyou/axioven/actions/runs/50373310344) passed both jobs. The [security review](../docs/reference/security.md) documents findings and deployment obligations. Bounded source and manifest readers, aggregate snapshot budgets, limited Git subprocess reads, editor preflight and E1004 now reject excessive inputs. A large MCP response and an oversized request both produced protocol errors, followed by a successful ping in the same process.

Formatting, Clippy, locked builds, 174 ordinary Rust tests, 51 Node tests and all ten project format checks passed locally. The optimized CLI passed all 20 conformance and input checks. RustSec found no listed vulnerabilities or warnings among 275 locked entries. npm reported zero known issues for the extension's production dependency tree. This was an internal review with point-in-time advisory checks. External isolation remains essential for untrusted code.

Next, measure release workloads and define a repeatable comparison policy.

## Historical Compatibility and migration

The owner approved the 0.9 language, project, public command, diagnostic and JSON v1 compatibility boundary on 18 December 2026. The [language reference](../specs/1.0/language.md) and [migration guide](../docs/reference/migration.md) identify the supported profiles and limitations. The workspace is at 1.0.0-rc.1 during release qualification.

The saved 0.9.0-dev executable from bc27e08 passed all 13 legacy checks, including old markers, ten projects, diagnostic locations and arithmetic faults. The new CLI and an installation in a separate empty prefix each passed all 14 conformance checks, including machine-readable version discovery. Formatting, Clippy, locked builds, 173 ordinary Rust tests, 45 Node tests and all ten project format checks passed locally. CI now runs the same corpus against an installed executable. CODEOWNERS identifies the repository owner for review. Enforcing required reviews remains a hosting setting.

Next, review input handling, compiler and service resource boundaries, external dependencies and file publication.

## Historical AI-Native Tooling acceptance

The [MCP implementation run](https://github.com/ktoyou/axioven/actions/runs/49783396812) passed both jobs, including RabbitMQ requeue and Kafka redelivery against real services. The [agent guide](../docs/reference/agent.md) covers the nine CLI-backed tools and how to review a proposed withdrawal rule without editing an approved contract.

* Optimized builds checked and ran ten projects with expected output. Across 50 files the graph contained 67 symbols, 186 reference edges, 136 offline requirement rows and 33 declared cases. All cases passed. The [MCP process suite](../tools/mcp.test.mjs) now checks context, constraints and impact for each symbol against the CLI graph, independently computing shortest paths and affected tests. The 201 focused queries also passed with the optimized binary.
* Both Z3 5.5.0 and 4.13.3 produced matching audit and verification evidence, including missing counts and replayed violations. Bank, batch, lifecycle, packages, rejections and verified passed strict proofs. Protected and transfer remain Unknown. Foundations and payments retain known Violated results. All ten projects failed strict verification without a solver. A successful test run cannot discharge those obligations.
* Local formatting, Clippy, locked builds, 173 ordinary Rust tests and 31 Node tests passed. Each full run with a solver passed all 211 Rust tests. All ten source format checks and Git baseline comparisons passed. Generated documentation retained 50 public declarations and 133 linked clauses. The example commands, independent MCP SDK client, six OpenAPI request and response checks and 16 optimized application and MCP tests passed.
* Native and WASI commands for bank and packages printed 80, matching the interpreter. The other eight projects returned located E6001 diagnostics for both unsupported targets. Target support remains unchanged.

This is a development milestone. The proposed contracts remain Draft. Structural comparisons cannot prove equivalence, local MCP exposes project metadata, and the host must choose a trusted directory. No review operation applies a change. The [next plan](PLAN.md#10-stable-release--owner-approved-scope) starts with compatibility policy and owner decisions before a stable release.

## Historical Read-only MCP server

[Revision comparison CI](https://github.com/ktoyou/axioven/actions/runs/49782288384) passed both jobs. The [stdio server](../docs/reference/agent.md#connect-an-mcp-client) exposes nine tools for the current project. Eight subprocess tests cover discovery, initialization, offline CLI parity, malformed and oversized frames, path limits, protected data, candidate isolation and live reload after errors. Both examples in the guide ran successfully. An independent TypeScript MCP SDK 1.32.2 client connected, listed all nine tools, read 19 requirements for bank.api.Transfer, recovered from E6401 and observed strict Unknown.

Formatting, Clippy, workspace and example builds, 173 ordinary Rust tests, 30 Node tests and all ten project format checks passed locally. The server cannot run applications, tests or a solver. Only legacy connection state persists. Next, perform optimized cross-project acceptance and rerun both solver versions.

## Historical Checked revision comparison

The [audit run](https://github.com/ktoyou/axioven/actions/runs/49780379985) passed both jobs. Local HEAD and the working trees of all ten examples produced the same digest and no semantic changes. Seven [comparison tests](../crates/axioven-cli/tests/changes.rs) cover proposals, guard order, protected literals, policy and fixture changes, both impact sets, malformed candidates and a nested Git working tree with staged, unstaged and untracked files. Index entries and working contents were preserved.

Formatting, Clippy, workspace and example builds, 173 ordinary Rust tests, 22 Node tests and all ten project format checks passed locally. A proposal is a pending report. Comparisons do not certify behavioral equivalence or reuse proofs. Next, expose the read-only subset over MCP stdio.

## Historical Requirement audit

[Agent query CI](https://github.com/ktoyou/axioven/actions/runs/49779437723) passed both jobs. The [audit command](../docs/reference/agent.md#audit-a-requirement) joins verifier rows to the checked graph. With explicit test execution, the interpreter recorded six visits by distinct cases to the first transfer rejection guard, five to the second and two to the fifth. One case reached the success checks. Input setup and expectations contributed no observations. A failed expectation returned a located diagnostic without its fixture expression.

Formatting, Clippy, workspace build, 166 ordinary Rust tests, 22 Node tests and all ten project format checks passed locally. The focused Z3 audit test matched verification reports for five projects, including a replayed violation. Observations establish reachability only. Next, compare checked revisions and generate proposals for owner review without writing specifications.

## Historical Project graph and agent queries

The [0.8.1 run](https://github.com/ktoyou/axioven/actions/runs/49777162557) passed both jobs. The [agent commands](../docs/reference/agent.md) now expose the checked package, module, symbol and requirement graph. The Transfer query identifies bank.api and its bank.ledger implementation. A reverse traversal from Withdraw finds Transfer, both regression cases and indirect callers. Ambiguous names, recursion and invalid projects have explicit tests.

The graph matched the reference, package and offline verification reports on all ten projects. Private helpers remain absent from public documentation. Formatting, Clippy, workspace build, 163 ordinary Rust tests, 22 Node tests and all ten project format checks passed locally. This evidence covers static references. A declared case has no execution result. Next, connect requirements to actual verification and optional test evidence.

## Historical Distributed systems

All five implementation pushes passed CI. The [RPC run](https://github.com/ktoyou/axioven/actions/runs/49776402608) passed the core suite and live Kafka and RabbitMQ checks. The [distributed guide](../docs/reference/distributed.md) covers keyed retries, transactional inbox and outbox delivery, fault injection, trace correlation, broker relays, workflow compensation, gRPC and WebSocket.

The optimized ledger accepted a gRPC transfer. Separate relay processes sent its receipt through a local librdkafka protocol cluster and applied it in another SQLite file. Republishing the same event from a copy of the pre-publication database produced Duplicate. The audit file contained one receipt. The original trace linked the transfer, enqueue, publish and both consume attempts. Independent grpc-js and ws clients reproduced the single debit and key conflict on the optimized hosts.

Formatting, Clippy, workspace and release builds passed locally. The ordinary suite passed 158 Rust tests. All 195 passed with Z3 5.5.0 and again with 4.13.3. All 22 Node tests passed. The seven host process tests also passed against optimized binaries. All ten projects passed static checks, expected runs and formatting. All 33 declared cases passed. Documentation queries matched 133 requirement references across 50 declarations. Native and WASI runs printed 80 for bank and packages. Both targets reported E6001 for the other eight projects.

Strict solver results remain six proven projects, two unknowns (protected and transfer) and two with known violations (payments and foundations). Transport tests provide runtime evidence. Hosts are local and unauthenticated. Delivery can repeat. Recovery requires durable local storage and stable identities. No distributed atomicity or exactly-once delivery is claimed. The [next plan](PLAN.md) starts 0.9 with a read-only project graph.

## Historical gRPC and WebSocket

[Saga CI](https://github.com/ktoyou/axioven/actions/runs/49774871257) passed both jobs. The CLI and ledger now accept unary gRPC and ordered WebSocket requests. Real socket tests exercised oversized and duplicate fields, origin rejection, trace headers, idle clients, overload and interrupted handlers. The CLI process suite retried one transfer through gRPC, WebSocket and HTTP after separate restarts and transferred the remaining 19.99.

An independent grpc-js client debited 80.01. A ws client retrieved the same decision and received KeyConflict on a changed amount. An independent SQLite connection read balances of 19.99 and 90.01, one decision and one outbox row. Formatting, Clippy, workspace and release builds, 158 ordinary Rust tests, 22 Node tests and all ten project format checks passed locally. Limits and examples are in the [distributed guide](../docs/reference/distributed.md). Next, check both solver versions and release artifacts and review the remote runs.

## Historical Saga coordination

[Broker CI](https://github.com/ktoyou/axioven/actions/runs/49773584660) passed all core checks and both live service tests. The workflow tests recovered a coordinator from disk, rejected a stale result and changed plan, rolled back provisional writes, replayed transient failures and compensated successful actions in reverse order. A refused refund blocked further compensation until explicit retry. The [checkout example](../crates/axioven-sqlite/examples/checkout.rs) ran to Compensated with both charge and reservation inactive.

Formatting, Clippy, workspace build, 153 ordinary Rust tests, 20 Node tests and all ten project format checks passed locally. Each action owns a local commit. The protocol relies on durable delivery, stable groups and trusted participants. Next, expose the same checked operations and replay decisions over gRPC and WebSocket.

## Historical Broker integrations

[Inbox and outbox](https://github.com/ktoyou/axioven/actions/runs/49772327651) passed Core CI. The Kafka protocol test initially exposed a premature empty pull during assignment. The client now continues polling within its deadline. With a local librdkafka cluster the handler rolled back, received the same record again, committed once, suppressed a second publication and processed the next id. RabbitMQ uses a durable queue, confirmations and manual acknowledgements. The [live suite](../crates/axioven-brokers/tests/brokers.rs) runs on dedicated CI containers.

The local Docker daemon was unavailable. The live test targets compiled with warnings denied. Formatting, Clippy, workspace build, 150 ordinary Rust tests, 20 Node tests and all ten project format checks passed locally. Next, inspect the broker job and exercise persisted workflow compensation.

## Historical Inbox, outbox and trace lineage

[Replay](https://github.com/ktoyou/axioven/actions/runs/49771150959) passed Core CI. Accepted transfers now enqueue a versioned event in the same commit. A failed enqueue left both balances unchanged. A child process exited before commit and reopening the file showed no row or event. An in-process transport lost a confirmation and delivered three copies. A separate consumer database applied one mutation and produced one follow-up. Tests exercised stale workers, a parked fifth failure, redrive, concurrent consumers, changed content, consumer rollback and trace links.

Formatting, Clippy, workspace build, 148 ordinary Rust tests, 20 Node tests and all ten project format checks passed. An HTTP trace was inspected from a separate ledger process without recording the body. Broker acknowledgement remains external. Next, connect real brokers and persist workflow progress and compensation.

## Historical Durable request replay

The [0.8 host](https://github.com/ktoyou/axioven/actions/runs/49769696000) passed Core CI. The ledger records a checked receipt or rejection under a service, caller, operation and key in the account transaction. Concurrent requests through two SQLite connections received the same receipt. Reopening the file and changing both balances preserved the original decisions. A failed decision insert rolled back both account updates. The HTTP process suite discarded a response, restarted the server and recovered it by key. Unkeyed calls retain their original semantics.

Formatting, Clippy, workspace build, 141 ordinary Rust tests, 19 Node tests and all ten project format checks passed. Scope and retention rely on trusted host configuration and storage. Next, bind accepted receipts to transactional events and inject faults at delivery boundaries.

## Historical Application framework

[Transactional storage](https://github.com/ktoyou/axioven/actions/runs/49767779775) passed Core CI. The asynchronous host serves explicitly selected operations and OpenAPI on loopback. Five real socket tests cover routing and middleware, fixed and chunked limits, stalled reads, separate connection and handler caps, and shutdown. An admitted worker completed exactly once after disconnect. An incomplete request was closed. Both the debug and optimized process suites observed one 200 and one 409 for competing transfers, restarted the HTTP server and transferred the remaining 19.99.

Formatting, Clippy, workspace and release builds passed. Local suites passed 138 ordinary Rust tests and all 175 tests on each of Z3 5.5.0 and 4.13.3, plus 18 Node tests. All ten projects passed static checking, expected execution and formatting. All 33 declared cases passed. The release CLI retained six proven projects, two unknowns and two existing credit overflow violations. Native and WASI execution still prints 80 for bank and packages. Both targets still reject the other eight with E6001.

See the [application guide](../docs/reference/application.md) for running both hosts. Concurrency lives in the Rust host. No public listener, authentication or delivery guarantee is provided. The solver checks supported obligations inside the domain program. Storage, transport and host configuration remain trusted boundaries. Next, specify duplicate handling and the commit-to-response failure window before introducing message transport.

## Historical Transactional storage

[Route composition](https://github.com/ktoyou/axioven/actions/runs/49766650988) passed Core CI. A separately injected SQLite database now loads immutable records by id and saves a checked receipt in one immediate transaction. The example uses Transfer from rejections. A trigger failed the second write after the debit. A deferred constraint failed at commit. Both experiments preserved both initial balances. A competing pair of 80.01 transfers through separate connections produced one accepted receipt and one refusal. A separate process reopened the demo database between transfers and a final SQLite integrity check passed.

Formatting, Clippy, build, 132 ordinary Rust tests and all 169 with both solver versions passed. All 15 Node tests and all ten project format checks passed. The checked operation has no database authority. Persistence depends on trusted host code, SQLite and the filesystem. Next, exercise the application over bounded asynchronous HTTP and verify shutdown behavior.

## Historical Application composition

[Checked calls](https://github.com/ktoyou/axioven/actions/runs/49765957146) passed Core CI. Explicit routes bind checked operations or injected adapters. Middleware can forward once or refuse the request. Tests cover two independent sets of dependencies, nested order, denied calls, duplicate registration and a compile-fail attempt to forward twice.

Formatting, Clippy, build, 125 ordinary Rust tests and all 162 on each solver passed, as did 15 Node tests and all ten project format checks. An independent OpenAPI validator accepted the generated documents for four operations across bank, rejections and verified. Ajv validated six request and response pairs, including 409 and 422 outcomes, and rejected extra fields and altered statuses. The schema describes wire shapes. Runtime predicates stay authoritative. Next, exercise persistent state through a transactional adapter.

## Historical Checked application calls

The [editor integration](https://github.com/ktoyou/axioven/actions/runs/49667772818) passed Core CI. The new application library calls checked public operations in memory. The CLI invoked withdraw in bank, bank.api.Transfer in verified and Transfer in rejections. An accepted transfer moved 0.25 between immutable account values. Ordered refusals, malformed JSON, input invariants, nested preconditions, protected fields, postcondition failures, overflow and concurrent invocation isolation have regression tests.

Formatting, Clippy, build, 120 ordinary Rust tests and all 157 tests with each of Z3 5.5.0 and 4.13.3 passed. All 15 Node tests and all ten project formatting checks passed. There is no external state in this call path. The [host model](../specs/runtime/application.md) constrains the following route, storage and async work.

## Historical Developer Experience

The [source debugger](https://github.com/ktoyou/axioven/actions/runs/49646194058) passed Core CI. The VS Code extension now connects both protocols to one user-selected CLI in a trusted local workspace. In isolated VS Code 1.143.1 profiles, both the development extension and the packaged VSIX with the release CLI found withdraw, reported and cleared E1001 in an unsaved document, applied formatting and stopped at line 6 of the specification. Locals showed result 80 before continuing printed 80. The VSIX contains the client and its dependencies. The CLI is installed separately.

Local checks passed for formatting, Clippy, workspace and release builds, 112 ordinary Rust tests, all 149 Rust tests with each of Z3 5.5.0 and 4.13.3, and 15 Node tests. All ten projects passed the formatting gate. The release CLI generated repeatable public references for 50 declarations. All 133 listed requirement IDs matched the conditions and source locations in the offline reports. The native and WASI commands printed 80 for bank and packages. Both targets rejected the other eight projects with E6001 and left no executable.

The two solver versions agreed on six proven projects, two unknowns (protected and transfer) and two violations (credit overflow in foundations and payments). The editor leaves those results unchanged. Package resolution is local and debugging uses the interpreter. Next, specify the boundary between pure request handling and host effects for 0.8, then exercise a bank handler in memory.

## Historical Source debugging

The [public reference](https://github.com/ktoyou/axioven/actions/runs/49645169611) passed Core CI. The live interpreter now exposes selected statement and predicate locations to a stdio debug adapter. Four interactive tests stepped into withdraw, checked both frames, inspected result 80 at a postcondition and returned to main before any output. A faulty credit matched the original interpreter diagnostic. A protected request was summarized without its payload. Disconnecting prevented the pending print. Invalid source failed launch.

Local formatting, Clippy, build, 112 ordinary Rust tests and all 149 with each of Z3 5.5.0 and 4.13.3 passed. Nine editor protocol tests and four debug conversations passed. All ten projects passed the formatting gate. Debug control is synchronous at visible sites. Native debugging and arbitrary expression evaluation remain outside this version. Next, exercise both protocols through an actual VS Code extension.

## Historical Public reference

The [package change](https://github.com/ktoyou/axioven/actions/runs/49644457753) passed Core CI. All ten projects generated checked reference JSON. The verified transfer identifies Money as a Decimal value with two constraints, Account as an entity with two invariants and CanWithdraw as a concept with two conditions. The editor navigation test moved these symbols by one unsaved line and checked the exact UTF-16 name range. Tests matched bank requirement IDs against offline verification and excluded private helpers and protected fixtures.

Formatting, Clippy, build, 112 ordinary Rust tests, nine Node protocol tests and the example formatting gate passed. Reference generation never executes the application or solver. Next, add source-level debugging and a VS Code client.

## Historical Local packages

The [formatter](https://github.com/ktoyou/axioven/actions/runs/49643527009) passed Core CI. The new [wallet example](../examples/packages) resolves ledger by path. The interpreter, native command and WASI command printed 80. Z3 proved its four stated requirements. The graph tests cover a shared dependency, cycles, attempted escapes, name mismatches, private symbols, direct dependency rules, root ownership and manifest preservation. Editing an unsaved ledger file updated the consuming application in the language server.

All ten projects passed fmt --check. Local formatting, Clippy, build, 110 ordinary Rust tests and eight Node protocol tests passed. The CLI uses toml_edit for manifest edits. Sources remain local and mutable. No dependency downloads or registry resolution are implemented. Next, generate reference documentation from checked public declarations.

## Historical Formatting

The [editor service](https://github.com/ktoyou/axioven/actions/runs/49642528377) passed Core CI. Formatting now uses the same checked transformation in the CLI and editor. The first read-only check left all 47 files unchanged. Reviewing the candidate diff exposed spacing inside non-negative. A regression test now covers that phrase and nested match indentation. After correction only two implementation files in foundations needed formatting. All nine projects now pass fmt --check.

On isolated copies, formatted code matched original stdout, case reports and strict Z3 verdicts for each requirement across all nine projects. Local formatting, Clippy, build, 107 ordinary Rust tests and seven Node protocol tests passed. A read-only second file blocked the entire write preflight. Existing project errors block all edits. File replacement is atomic per file. Next, resolve local package manifests and preserve module boundaries.

## Historical Editor diagnostics

The [0.6 C boundary](https://github.com/ktoyou/axioven/actions/runs/49638025487) passed Core CI. The CLI and stdio language server now check the same sorted project snapshot. Six Node protocol tests passed against the built binary, including diagnostic parity with CLI checks for bank, transfer and protected. Unsaved multi-file edits, close recovery, stale versions, UTF-16 ranges, malformed JSON and shutdown were exercised. Three Rust tests cover byte framing, local URIs and Unicode positions.

Local formatting, Clippy, build and all 101 ordinary Rust tests passed. The server checks the whole project and publishes its first diagnostic. It supports local file workspaces and never runs a solver or application. Next, check source-preserving formatting before enabling writes.

## Historical Scalar compilation and C exports

The [native and WASI backend](https://github.com/ktoyou/axioven/commit/3e158559f7bd016d580605fef48a5099c3f3c9eb) passed [Core CI](https://github.com/ktoyou/axioven/actions/runs/49636869566). A pure specified operation can now be exported to C. The [bank client](../examples/bank/client.c) returned 80, identified R4101 at specs/account.spec.axv line 3 column 14, then returned 75. A separate four-thread test made 8,000 calls across postcondition failures, overflow, invalid withdrawals and successes. Other tests checked Bool input validation, Unit results, private contracts, unsupported signatures and incomplete backend output. The host library exported only axioven_v1_call in the local macOS symbol inspection.

Local formatting, Clippy with warnings denied, build and 98 ordinary tests passed. All 135 tests passed on each of Z3 5.5.0 and 4.13.3 including real WASI and C clients. All nine projects passed static checking, interpreter output checks and all 33 declared cases. Offline strict verification reported Unknown for every project. Both solver versions produced the same outcomes.

| Strict result | Projects |
| --- | --- |
| Proven | bank, batch, lifecycle, rejections, verified |
| Unknown | protected, transfer |
| Violated | foundations, payments |

The two older projects still expose unchecked credit overflow. Verification covers [specific obligations](../docs/reference/cli.md#what-a-successful-check-assumes). Both build targets produced 80 for bank. Each of the other eight example applications reported E6001 at an unsupported operation on both targets and published no file. The [scalar subset](../specs/compiler/executable-ir.md) excludes aggregate layouts, generic calls, loops, rejection outcomes and secret operations. The C boundary supports one fixed symbol per namespace and requires the matching header. Native compilation needs a trusted Rust toolchain. Windows has not been tested.

Next, define editor positions and in-memory project overlays, then share project discovery with a language server. See the [0.7 plan](PLAN.md).

## Historical native and WebAssembly commands

The [scalar IR](https://github.com/ktoyou/axioven/commit/9508df1f09bb08e4c74b24967da5c5fa75af0e29) passed [Core CI](https://github.com/ktoyou/axioven/actions/runs/49635556415). The original bank now builds to a Mach-O arm64 executable on this host and a WASI Preview 1 module. Both printed 80. Seven scenarios per target matched interpreter stdout, stderr and exit status in an empty working directory. They covered two bank failures, short circuit and overflow, recursion, refined Decimal constraints and an explicit writer. Separate tests exercised publication, invalid options, a redirected target directory, unsupported source and a missing backend.

Local formatting, Clippy, build and 93 ordinary tests passed. All 130 tests passed with Z3 5.5.0 and 4.13.3, the wasm32-wasip1 target and Node 24.14.1. The [backend](../docs/adr/0022.md) depends on rustc at build time. The next step is a checked C entry and an independent concurrent client.

## Historical executable scalar IR

The [console capability](https://github.com/ktoyou/axioven/commit/7968f8df3e6ed44d8d5932b057b0eb4761a2b90c) passed [Core CI](https://github.com/ktoyou/axioven/actions/runs/49628627214). Both engines print 80 for the original bank. Eight new differential tests check output and complete diagnostics, including nested contracts, invalid credits, bad inputs, early returns, shadowing, arithmetic faults, short circuit, refined values, recursion and explicit console authority. The batch project fails lowering with E6001 at its list expression.

Local formatting, Clippy, build and 89 ordinary tests passed. All 125 tests passed on Z3 5.5.0 and 4.13.3. The typed-tree interpreter remains the default. The [IR limits](../specs/compiler/executable-ir.md) include aggregate data and rejection outcomes. No standalone Axioven artifact is claimed at this stage.

Local target probes built and ran a host command and a WASI command with rustc. Apple Clang compiled a native LLVM IR probe and reported no target for wasm32-wasip1. Next, record the backend decision and test generated artifacts independently of the source tree.

## Historical explicit console authority

The [protected-value change](https://github.com/ktoyou/axioven/commit/334ea55b53b3e565fb36ffd857fe6503c4e9c536) passed [Core CI](https://github.com/ktoyou/axioven/actions/runs/49627596304). With the optional [grant](../examples/protected/specs/architecture.spec.axv), the interpreter supplies one writer to main. The protected request forwards it to a generic display function in another module. The program still prints 42. A missing or forged writer fails before output. Console grants leave layer ceilings, purity, declared effects and E3101 in force. Existing projects keep their implicit stream.

Local formatting, Clippy with warnings denied, build and 81 ordinary tests passed. All 117 tests passed with Z3 5.5.0 and 4.13.3. All nine projects passed check, produced their expected output and passed all 33 declared cases. Offline strict mode reported Unknown for all nine. Solver results are unchanged.

| Project | Cases | Strict with Z3 | Proven | Violated | Missing including violations |
| --- | ---: | --- | ---: | ---: | ---: |
| bank | 0 | Proven | 4 | 0 | 0 |
| batch | 5 | Proven | 10 | 0 | 0 |
| foundations | 2 | Violated | 7 | 5 | 8 |
| lifecycle | 8 | Proven | 13 | 0 | 0 |
| payments | 9 | Violated | 9 | 14 | 16 |
| protected | 1 | Unknown | 0 | 0 | 1 |
| rejections | 6 | Proven | 15 | 0 | 0 |
| transfer | 0 | Unknown | 0 | 0 | 27 |
| verified | 2 | Proven | 19 | 0 | 0 |

This iteration covers the loaded module graph, restricted observations of protected types and one shared console capability. General information flow, revocation, package boundaries and native execution remain open. Protected inputs and writers are outside the solver model. The two older payment fixtures still expose a credit overflow. Next, specify the executable IR and compare it with the interpreter before selecting a native backend.

## Historical protected values

The [architecture changes](https://github.com/ktoyou/axioven/commit/e7465252112cd738cecd6644697c6c1d0597b689) passed [Core CI](https://github.com/ktoyou/axioven/actions/runs/49626030155). The [protected request](../examples/protected) checks and runs, prints 42 and passes its declared case. Printing the request or comparing its key fails with E3101. Tests cover aggregates, recursive sums, outcome payloads, contextual generic calls, recursive callers across modules, fixtures and redaction. The CLI reports StaticChecked for these observations. The request contract stays Unknown with Z3 because its input includes a secret.

Local formatting, Clippy, build and all 75 ordinary tests passed. All 110 tests passed on Z3 5.5.0 and 4.13.3. All nine projects passed check, produced their expected output and passed all 33 declared cases. Five projects pass strict solver verification. Transfer and protected stay Unknown. The historical credit overflow in payments and foundations still produces violations. Offline strict mode remains Unknown for all nine projects.

Protection starts after the constructor argument has been evaluated. No release mechanism, encryption, erasure or side-channel protection is provided. Type arguments are treated conservatively. Next, specify explicit authority for console output at the composition root.

## Historical project architecture

The [prefix count change](https://github.com/ktoyou/axioven/commit/b1fc67a033ab1452f69487e118ab40bdbb1f3b70) passed [Core CI](https://github.com/ktoyou/axioven/actions/runs/49624636483). The optional [module policy](../specs/language/architecture.md) checks layer membership, direct and transitive paths, effect ceilings and cross-module bindings. The [verified bank](../examples/verified/specs/architecture.spec.axv) checks five modules, eight distinct dependency edges and two provider bindings. Its two cases and 19 solver obligations still pass. Removing the Ledger dependency yields E2602 on app → bank.ledger. A mismatched provider yields E2604 before execution.

Local formatting, Clippy, build and all 66 ordinary tests passed. All 100 tests passed on Z3 5.5.0 and 4.13.3. All eight projects passed check, produced their expected output and passed all 32 declared cases. The solver verdicts and proof counts from the previous stage are unchanged. Strict mode without a solver still reports Unknown on all eight projects.

The graph covers the current project and its explicit imports. Package policies and dynamic providers are outside this model. Checking a layer permission does not establish confidentiality. Next, specify how protected values can be carried through generic data and keep them out of console output and evidence reports.

## Historical exact prefix counts

The [list comparison fix](https://github.com/ktoyou/axioven/commit/ba63c9a62df2a2371d090a43e6c6ab47d8ac9776) passed [Core CI](https://github.com/ktoyou/axioven/actions/runs/49623409868). The [batch contract](../examples/batch/specs/batch.spec.axv) now defines Payable and checks the exact prefix independently of the loop. It retains all earlier bounds. All ten obligations passed locally. A constant zero result previously passed strict mode while failing three cases. Both local Z3 versions now reproduce R4102 on amounts [0.01, 0.00] and limit 0.01. An exclusive upper limit also fails on a payment equal to the limit. Tests distinguish a reached arithmetic trap from one beyond the first rejected item.

Formatting, Clippy, build and 57 ordinary tests passed locally. All 91 tests passed with Z3 5.5.0 and 4.13.3. All eight projects passed check, produced their expected output and passed all 32 declared cases. Strict mode with Z3 passed for bank, batch, lifecycle, rejections and verified. Transfer remains Unknown. The existing credit overflow still produces violations in payments and foundations. Offline strict mode remains Unknown for all eight.

The [verification limits](../docs/reference/cli.md#what-a-successful-check-assumes) include recursive termination, unsupported list shapes, mutable shared state and external effects. Next, define opt-in layer rules for named modules and test the distinction between declared imports and cross-module implementation bindings.

## Historical symbolic iteration

The [first solver CI run for iteration](https://github.com/ktoyou/axioven/actions/runs/49615477468) returned Unknown for a wrong list result on Z3 4.13.3. Reproduced locally on that version. The corrected encoding uses a typed read function and compares observable cells, including inside records. Length mismatches and empty inputs have regression tests. All 88 tests now pass locally on both 4.13.3 and 5.5.0. Formatting, Clippy, build and the default suite passed.

[Runtime loop checks](https://github.com/ktoyou/axioven/commit/2ce7756eb886bd0b3c38414318aa602df55dcd1d) passed [Core CI](https://github.com/ktoyou/axioven/actions/runs/49614089493). Local fmt, Clippy, build, 55 default tests and the full 86-test suite with Z3 5.5.0 passed. All eight projects passed check and produced the expected output. All 32 declared cases passed. Earlier strict results are unchanged.

The [batch example](../examples/batch) passes strict verification with nine proofs covering three invariants, one progress obligation, three exit predicates and two Money constraints. The interpreter reproduced a failed final head (R4301), division by zero at a later head (R4002) and a negative count (R4102). Proofs range over all signed nonnegative lengths. A symbolic counterexample requiring 17 elements stays Unknown under the 16-element replay budget. The same fault in a literal list replays at index 17.

The proof of decreasing rank assumes each step completes. Unannotated and nested loops, recursion, and unsupported element types remain conservative. The batch exit clauses currently establish bounds and the zero-limit rule. Next, specify exactly which prefix is ready and verify it independently of the algorithm.

## Historical checked iteration

The [lifecycle changes](https://github.com/ktoyou/axioven/commit/6a8b43ad3e6d8bc7d75eb274293224caaf5485f4) passed [Core CI](https://github.com/ktoyou/axioven/actions/runs/49613323800). The [iteration extension](../specs/language/iteration.md) adds an optional zero-based cursor and pure invariant clauses. The interpreter checks the empty, initial and final heads. R4301 reports the snapshot length, position and both source locations. Nested shadowing, early return, arithmetic traps and forbidden effects have regression tests.

Local formatting, Clippy, build and the 55 default tests passed. All 80 tests passed with Z3 5.5.0. Invariants currently have runtime evidence only. Next, encode arbitrary loop heads, previous iterations and the decreasing rank. See [ADR 0016](../docs/adr/0016.md).

## Historical lifecycle transitions

## Local evidence
Formatting, workspace Clippy with warnings denied, tests and build passed. The ordinary suite ran 53 tests. All 78 passed with Z3 5.5.0, including 25 solver tests. All seven projects passed check and produced the expected output. All 27 declared cases passed. Without solver selection each strict report stayed Unknown with exit 1. No remote CI result is claimed for 0.4.

| Project | Cases executed | Strict with Z3 | Proven | Violated | Missing including violations | Covered edges | Safe sites |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| bank | 0 | Proven | 4 | 0 | 0 | — | — |
| transfer | 0 | Unknown | 0 | 0 | 27 | — | — |
| payments | 9 | Violated | 9 | 14 | 16 | — | — |
| foundations | 2 | Violated | 7 | 5 | 8 | 2/3 | 2/2 |
| verified | 2 | Proven | 19 | 0 | 0 | — | — |
| rejections | 6 | Proven | 15 | 0 | 0 | — | — |
| lifecycle | 8 | Proven | 13 | 0 | 0 | 3/3 | 3/3 |

The [payment example](../examples/lifecycle/specs/payment.spec.axv) proves three transition sites, three edge witnesses, three successful exits, three rejection guards and one failure predicate. Three unchanged inputs have structural evidence. A weakened settlement guard reproduced R4201 in verification and execution. Returning Declined from Approve kept all three sites safe but reproduced R4102 for the wrong result. An extra unused edge failed only strict verification. Tests also cover typed state predicates, terminal states, shared targets, cycles, nested steps, match payloads, wrong solver projections and sites hidden behind failed checks.

## Limits and next step
[COMP-VERIFY-004](../specs/compiler/verification.md) and [ADR 0015](../docs/adr/0015.md) describe the proposed semantics. Edge coverage is local to each function. The interpreter replays the projected transition. No proof of eventual settlement, persistent state or concurrency follows. In foundations the error path returns an error without taking Submitted -> Declined. That edge remains Unknown. The prior Decimal credit overflow still violates exit obligations in payments and foundations. Both examples are unchanged.

Next, specify loop invariants and termination for immutable collection iteration. General recursion and mutable shared state remain open.

## Historical ordered rejection and failure

### Local evidence
Formatting, workspace Clippy with warnings denied, tests and build passed. The ordinary suite ran 50 tests. The full local run with Z3 5.5.0 passed 67 tests, including 17 solver tests. All six projects passed check and produced the expected output. All 19 declared cases passed. Without solver selection every strict report stayed Unknown with exit 1. No remote CI result is claimed for 0.4.

| Project | Cases executed | Strict with Z3 | Proven | Violated | Missing including violations | Selectable guards |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| bank | 0 | Proven | 4 | 0 | 0 | 0 |
| transfer | 0 | Unknown | 0 | 0 | 27 | 0 |
| payments | 9 | Violated | 9 | 14 | 16 | 7 |
| foundations | 2 | Violated | 3 | 5 | 10 | 3 |
| verified | 2 | Proven | 19 | 0 | 0 | 0 |
| rejections | 6 | Proven | 15 | 0 | 0 | 5 |

The [new transfer](../examples/rejections/specs/transfer.spec.axv) proves five ordered guard obligations, one failure predicate, six exit clauses, two numeric constraints and one entity invariant. Two immutable input guarantees are static. Mutation tests reproduced a negative capacity computation (R4105) and a wrongful rejection at exact capacity (R4104). Repeated reason labels, shadowing, division by zero, empty domains, unsupported types and a mismatched model have regression coverage.

## Limits and next step
[COMP-VERIFY-003](../specs/compiler/verification.md) and [ADR 0014](../docs/adr/0014.md) describe the proposed semantics. A selection witness confirms a possible first match. The solver checks guard safety over the reachable prefix. Business priority remains an owner decision. No rollback or external side effect guarantee follows. The existing credit overflow in payments and foundations still invalidates their exit proofs. Next, define formal lifecycle transition obligations. Loop invariants and termination remain open.

## Historical symbolic callers and immutable data


## Current evidence
All four contribution gates passed locally. The standard run passed 48 tests. With Z3 5.5.0 on PATH the full run passed all 60, including 12 solver tests. No 0.4 remote CI result is claimed.

The [verified example](../examples/verified) proves 19 production obligations across withdrawal and transfer. They comprise 5 entry clauses, 10 exit clauses, 2 Account invariants and 2 Money constraints. The last-cent credit and exact-reserve withdrawal cases passed separately. The client also left both balances unchanged on an attempted credit to a full account. Removing the capacity check reproduced R4101. Omitting the credit reproduced R4102 for both the credit and conservation clauses.

| Project | Cases executed | Strict with Z3 | Proven | Violated | Missing including violations |
| --- | ---: | --- | ---: | ---: | ---: |
| bank | 0 | Proven | 4 | 0 | 0 |
| transfer | 0 | Unknown | 0 | 0 | 27 |
| payments | 9 | Violated | 2 | 14 | 23 |
| foundations | 2 | Violated | 0 | 5 | 13 |
| verified | 2 | Proven | 19 | 0 | 0 |

All five projects passed check and produced the expected run output. All 13 executed cases passed. Without solver selection strict verification returned Unknown and exit 1 for every project.

## Finding and boundaries
Payments and foundations allow a credit of 0.01 to a receiver at 9223372036854.77. This exceeds the signed millionths representation and reproduces R4001. Multiple exit obligations fail because each requires successful execution. These counts do not represent distinct defects. The original owner specifications are unchanged. The new example checks receiver capacity before credit and compares deltas without summing balances.

[COMP-VERIFY-002](../specs/compiler/verification.md) and [ADR 0013](../docs/adr/0013.md) describe the proposed proof scope. A caller witness replays the projected predicate in isolation. External callers and test fixtures are excluded. Explicit Int and Bool literal calls remain conservative even in dead code. Strings, unsupported calls, loops, lifecycle edges and rejection obligations can remain Unknown. The input invariants and normal false rejection guards restrict successful postconditions. Next, specify totality and ordering of rejection guards and failure conditions before loop proofs.

## Historical first verification experiment


## Publication and local validation
The remote main branch received [0.3 at 2b8345f](https://github.com/ktoyou/axioven/commit/2b8345f710b51155594cba52306bc3160d738721). [Core CI](https://github.com/ktoyou/axioven/actions/runs/49601576981) passed all steps on Linux. The following 0.4 results are local.

Formatting, Clippy with warnings denied, workspace tests and build passed. The ordinary suite ran 48 tests. The full run with Z3 5.5.0 on PATH passed all 53 tests, including the five solver integration tests. CI now specifies an additional solver step. No 0.4 remote run yet.

## Evidence
The original bank passed verify --solver z3 --strict with four proofs. Two cover the exit predicates for every admitted input. Two cover preconditions at the explicit call with literal arguments. Without solver selection all four proofs remain missing.

A scratch credit mutation returned 2 for balance 1 and amount 1. Independent CLI execution with that pair reproduced R4102. The solver also found overflow at the maximum balance plus 1. Invalid call arguments reproduced R4101. Tests include negative division, intermediate overflow, remainder overflow, short circuit, branch-local shadowing, empty input domains, malformed models and solver failure.

## Boundaries and next work
[COMP-VERIFY-001](../specs/compiler/verification.md) is a draft for owner review. Only the pure scalar fragment is translated. The result relies on the encoder and trusted solver. The three richer examples retain Unknown with 27, 25 and 13 missing proofs for transfer, payments and foundations respectively. Next, propagate symbolic caller arguments and path conditions. Refined values, loops, recursion, external state and general termination remain outside this experiment.

## Historical 0.3 baseline


## Local validation
All four contribution gates passed. The 45 Rust tests comprise 9 unit, 8 CLI, 9 declarative, 8 outcome and 11 foundations tests. The original bank printed 80. Transfer printed 800, 700 and 300. Payments passed nine cases and retained its previous output. The six-module foundations example passed both cases and printed 1, settled and insufficient funds on separate lines.

The modular example imports a domain concept and binds a public spec to a separate ledger implementation. Tests cover private type exposure, invalid imports, transitive effects, generic contracts, nested fields, incomplete matches, immutable lists, invalid transitions and source locations on contract violations.

## Limits and next step
Strict verification exited 1 as expected on all four examples. Missing proofs were 4/4 for bank, 27/27 for transfer, 25/27 for payments and 13/15 for foundations. Two structural checks in each rejection suite establish immutable inputs. No solver is installed. A valid state graph does not establish progress or persistent transaction safety. Types use first-order inference. Modules have no import cycles or re-exports. See [the next experiment](PLAN.md) for the 0.4 integer verification scope.

## Historical 0.2 baseline


### Work at 0.2
The first declarative compiler slice passed GitHub Actions on 597021f. LANG-OUTCOME-003 adds exact fixed-point arithmetic, constrained nominal values, enums, typed rejection, failure predicates and executable cases. Draft decisions are documented in ADR-0008 and ADR-0009. The original bank and the immutable transfer example remain supported.

## Local validation
All four contribution gates passed, including 33 Rust tests (9 unit, 7 CLI, 9 declarative and 8 outcome tests). The payments suite adds nine language-level examples. Its two successful transfers and seven rejection cases passed. Run prints 99.80, 0.30 and TransferError.InsufficientFunds. Strict verification reports 25 missing proofs out of 27 requirements. The other two are static checks of immutable inputs on rejection. No solver is installed in the pipeline.

## Audit and next work
Resolved enum names inside concepts after collecting type names. Prevented a rejecting main from hiding its result. Tested a wrong credit, incorrect example expectations, inactive payload access, a rejected operation with an effectful body, malformed fixtures, quantity constraints and arithmetic boundaries. Test results are separate from verification evidence.

No known failures in the local suite. Decimal stores signed i64 millionths. Excess precision traps, including in intermediate calculations. Money in the example permits two fractional places. Inactive outcome fields trap at runtime. Immutable values provide no persistence, rollback or concurrency guarantee. Cases require complete data. No lifecycle declarations or policy enforcement yet.
Next, design module identity, visibility and exhaustive outcome handling. Keep existing examples as compatibility fixtures.

## 0.1 baseline
### Evidence by stage
0. Bootstrapped a two-package workspace with stable Rust 1.100.1 on Apple Silicon, eight language and tooling specifications, seven ADRs and a GitHub Actions workflow.
1. UTF-8 locations, tokens and malformed strings tested.
2. Precedence, missing terminators and excessive nesting tested.
3. Scope, arity, argument and return types, and path coverage tested.
4. Specification binding, duplicate declarations, parameter identity and predicate scope checked.
5. Call graph propagation tested through cycles. Console.Write is the only permission.
6. Typed execution tested with arithmetic traps, short circuit, bounded recursive predicates and early returns.
7. Project creation, nested discovery, deterministic JSON and all four bank mutations exercised through the binary.

### Historical local gates
All passed on the final source tree. Formatting check, Clippy across all workspace targets with warnings denied, workspace tests (9 unit and 5 CLI integration), workspace debug build. The initial GitHub Actions run passed for 199e13d.
Bank printed 80. Strict verification returned 1 for four missing proofs. Changing subtraction to addition triggered R4102. Excess withdrawal triggered R4101. Unauthorized output and parameter mismatch failed statically with E3001 and E2104.

### Limits and risk
No outstanding failures in the executed suite. Fixed trailing whitespace in call spans and missed nested files. Coverage is finite. No fuzzing or external security review yet.
The manifest is a marker, all symbols share one namespace and analysis stops at the first error. Expression and block budgets reject some valid large inputs. The interpreter clones branch environments and has depth limits but no CPU or memory quota. Use trusted code only.
No formal solver, native backend, module isolation or repository enforcement of spec ownership. Proof IDs depend on predicate order. A successful check alone cannot establish functional correctness.

### Module follow-up
Review Draft semantics and introduce 0.3 module identities and visibility rules. Specify lookup across files, cycles and cross-module spec binding before implementing imports. Preserve all bank tests and add tests for hidden names, ambiguous imports and transitive permissions across boundaries.

## Remote validation
[Core on f2ea6a9](https://github.com/ktoyou/axioven/actions/runs/49597288229) passed all checks on Linux, including the original bank and the nine payments cases. The workflow now uses checkout v6 to address the runner deprecation warning.
