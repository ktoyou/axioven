# TOOL-CLI-001 · 0.1 · Draft

## Goal and normative owner requirement
Create projects, check, run, report verification evidence and reject missing proofs in strict mode.

## Draft terminology, semantics and limits
A project has an axioven.toml marker, src and optional specs directories. One global namespace. run requires a parameterless Unit main. verify never runs code. Each predicate requires proof for strict success. No solver.

## Acceptance and related tests
The cli tests must accept the positive case and detect the negative case at the specified phase. Fragments assume appropriate enclosing declarations and file roles.

- Positive — `axioven new bank`
- Negative — `axioven verify --strict on bank fails`

The [command reference](../../docs/reference/cli.md) defines Draft discovery, stream, strict mode and evidence semantics. The nested_sources_and_call_span test covers recursive discovery.

## 0.3 extension
Explicit module headers determine symbol identity independently of file discovery. Evidence and case reports identify operations by qualified name. Strict verification includes lifecycle edges. See [Language Foundations](../language/foundations.md).

## 0.4 proposed extension
Plain verify retains the original no-execution behavior. The optional --solver z3 mode may evaluate one translated pure obligation to replay a candidate. It never invokes the application entry point or examples. See [COMP-VERIFY-001](../compiler/verification.md) for proof scope, failures and strict mode.

Under [COMP-VERIFY-004](../compiler/verification.md), the solver report adds transitionSite obligations to the existing transition rows. A transitionWitness describes an exact feasible edge. A counterexample on a site describes an illegal step. A reproduced violation fails the command even without strict mode.

## 0.5 proposed extension
Check and verify expose optional [architecture](../language/architecture.md) and [protected value](../language/secrets.md) evidence. The [console grant](../language/capabilities.md) extends the entry point with one host-provided ConsoleWriter. Projects without that grant retain the parameterless entry. The additional static evidence leaves solver counts unchanged.

## 0.6 proposed extension
The build command accepts --target native or --target wasm, a single --output file and --format json. The default is native. Managed outputs under target/axioven are replaceable on success. Explicit output paths must be new files. Successful JSON reports the target, artifact and Built status. Reject duplicate flags and unsupported combinations. Run supports --engine ir for comparison with the default interpreter. See [COMP-NATIVE-001](../compiler/native.md).

The c-lib target requires --export NAME and --output DIR. Publish the shared library and header together in a fresh directory. Return artifact, header and export in JSON. Reject --export for commands. See [RUNTIME-FFI-004](../runtime/ffi.md).

## 0.7 proposed extension
The lsp command hosts the [editor protocol](editor.md) on standard input and output. It does not interpret application code. The originating project remains the owner of all file paths and diagnostics.

Use fmt with optional --check and --format json. Check mode reports drift and performs no writes. Default mode publishes checked replacements. See [formatting](format.md).

The [local package manager](packages.md) reads package names and dependency paths. Other manifest data is preserved. Use package list, package add DIR and package remove NAME.

The doc command emits [checked reference documentation](documentation.md). Use --format json for machine-readable declarations.

The debug command hosts the [debug adapter](debug.md) over stdio. Launch requests select a saved project. Output and faults use adapter events.

## 0.8 and 0.8.x proposed extensions

Use invoke with one checked operation and a JSON request on stdin. The openapi command derives the document for a list of explicitly selected operations. Serve the same operation list with serve, grpc or ws followed by a numeric loopback address and the operation names. Resolve all names before opening a listener. The CLI exposes immutable calls. The ledger example supplies persistent state. See [application calls](application.md), [route binding](routes.md), [HTTP](../runtime/http.md) and [RPC hosts](../runtime/rpc.md).

## 0.9 proposed extensions

Use [agent graph, context, constraints, impact and diagnostics](agent.md) for static project queries. These commands, [audit](audit.md), [spec diff and spec propose](changes.md) emit JSON by default. Exit 1 for invalid requests, failed checks or missing required proofs. Successfully reporting a change or an unapplied proposal exits 0. Keep the existing verify --strict behavior. The [mcp command](mcp.md) uses stdio JSON-RPC, with results and failures per request. Never emit ordinary CLI output on the protocol stream.
