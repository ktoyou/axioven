# CLI reference
Run from the directory containing axioven.toml. The manifest declares a package name and optional local dependencies. An empty marker remains valid for a standalone project. Discovery sorts UTF-8 paths recursively within specs then src. Put .spec.axv declarations and optional .spec.md descriptions in specs and ordinary .axv sources in src. Symlinks within these trees are rejected. Directories do not introduce namespaces.

| Command | Behavior |
| --- | --- |
| axioven --version [--format json] | Print the package version or [language and report versions](../../specs/1.0/compatibility.md) without loading a project |
| axioven agent graph | Emit the [checked project graph](agent.md#consume-the-graph) as JSON |
| axioven agent context [--symbol NAME] | Inspect the project or a selected symbol and its references |
| axioven agent constraints --symbol NAME | Collect requirements, concepts, types, permissions and policy |
| axioven agent impact --symbol NAME | Find possible dependents, paths, requirements and tests |
| axioven agent diagnostics | Report the static check and structured recovery guidance |
| axioven mcp | Start a [read-only MCP server](agent.md#connect-an-mcp-client) over stdio in this project |
| axioven audit [--tests] [--solver z3] [--strict] | Link [requirements and evidence](agent.md#audit-a-requirement) to static dependencies and observed checks |
| axioven spec init NAME [--lang en or ru] | Create an optional [Markdown draft](markdown.md) without replacing an existing file |
| axioven spec check | Validate the structure of the root project's Markdown specifications without compiling |
| axioven spec translate NAME --agent codex [--include NAME]... | Request a [proposed contract](translation.md) from Codex. Use --prompt to export the task locally and --stdin to check a JSON reply |
| axioven spec review NAME | Recheck a translation from stdin and show the source, current contract, candidate, assumptions and unresolved questions |
| axioven spec approve NAME REVIEW_DIGEST | Recheck the proposal from stdin and write the reviewed companion on explicit owner approval |
| axioven spec diff [--against DIR or --stdin] | [Compare checked revisions](agent.md#review-a-change) against local HEAD, another project or an in-memory candidate |
| axioven spec propose [--against DIR or --stdin] [--reason TEXT] | Prepare a JSON report for the owner without applying changes |
| axioven invoke NAME | Call a selected pure specification with a single JSON request on stdin |
| axioven openapi NAME... | Generate OpenAPI 3.1.0 JSON for exactly the selected public operations |
| axioven rest check | Validate the root [rest.axv](rest.md) against public operations |
| axioven rest openapi | Emit the REST OpenAPI 3.1 document without starting a server |
| axioven rest serve IP:PORT [--database FILE] | Serve checked REST routes and SQLite resources on loopback |
| axioven web check | Validate the root [web.axv routes](web.md) against the checked project |
| axioven web user NAME ROLE [--blocked] | Read a password from piped stdin and output a private account record |
| axioven web serve IP:PORT [--users FILE] | Run the [local browser host](web.md) with an optional private user file |
| axioven serve IP:PORT NAME... | Serve selected POST routes and GET /openapi.json on a local socket until Ctrl-C |
| axioven grpc IP:PORT NAME... | Serve selected operations over the [unary gRPC service](distributed.md#grpc-and-websocket) on loopback |
| axioven ws IP:PORT NAME... | Serve ordered [WebSocket messages](distributed.md#grpc-and-websocket) at /invoke on loopback |
| axioven new NAME | Create a fresh directory, marker, specs and runnable main. Use ASCII letters, digits, hyphens and underscores |
| axioven check | Analyze a library or executable without running it. Add `--with-markdown` to validate human-readable specifications as well |
| axioven doc | Generate the checked public reference in Markdown or JSON |
| axioven debug | Serve a live Debug Adapter Protocol session on stdio |
| axioven lsp | Serve local editor projects over stdio with UTF-16 diagnostic ranges |
| axioven fmt --check | Check a valid project, list formatting changes and exit 1 for drift without writing |
| axioven fmt | Prepare the whole project, then replace changed files individually |
| axioven package list | Show resolved local packages and direct dependencies |
| axioven package add DIR | Record an existing library by its declared package name |
| axioven package remove NAME | Remove a direct manifest edge and keep files in place |
| axioven run | Check then invoke a Unit main, supplying a ConsoleWriter only when explicitly granted |
| axioven run --engine ir | Check the whole project, lower the entry graph and execute scalar instructions |
| axioven build | Check and compile the entry graph into a host command |
| axioven build --target wasm | Build a standalone WASI Preview 1 command |
| axioven build --target c-lib --export NAME --output DIR | Publish a shared library and C11 header for one pure specification |
| axioven test | Type check the whole project, then execute each declared case without invoking main. Exit 1 for an empty suite or any failure |
| axioven verify | Check then report available evidence without executing main |
| axioven verify --solver z3 | Check supported contracts, replay candidate counterexamples and fail on confirmed violations. Combine with --strict and --format json |
| axioven verify --strict | Fail when any runtime obligation, including value constraints, guards and failure conditions, lacks formal proof. Zero obligations pass vacuously |

Exit 0 means the command succeeded. Exit 1 covers diagnostics, verified violations and unsatisfied strict mode. Human diagnostics use stderr. Add `--format json` to build, check, test or verify for a single JSON object on stdout, including on failure. Static failure returns the first diagnostic. Strict proof failure returns the report with strictFailed set.

The new `spec init` and `spec check` subcommands print human-readable results by default. Append `--format json` for JSON v1. The existing `spec diff` and `spec propose` commands still default to JSON and compare formal sources only.

## Editor diagnostics

The [local VS Code extension](../../editors/vscode/README.md) uses the user-level axioven.executablePath setting or searches PATH. In a trusted local project it starts the language client on activation. Debugging requires an explicit launch. See [the editor integration requirements](../../specs/tooling/vscode.md).

Configure an LSP client to launch `axioven lsp` for .axv files under a workspace containing one or more projects. The server uses the nearest marker within a workspace folder. It checks all project files on each change and publishes the first error. Closing a document restores its disk version. Open documents may include new files. Save and watched-file notifications refresh disk state. The [editor protocol](../../specs/tooling/editor.md) describes limits, transport and coordinate conversion. No verification or application runs occur during editing.

## Public reference

Use `axioven doc` in a valid project. Redirect stdout to a Markdown file to save the reference. The optional JSON form includes package names, qualified declarations, signatures, source locations, effect names, contract clauses and declared examples. A clause ID corresponds to the same requirement in offline verification. Concept definitions use means clauses. Ordered rejection rules include their reasons.

Generating documentation performs static checks only. Run test for example outcomes and verify for evidence. Implementation bodies, private helpers and example payloads are omitted. See [TOOL-DOC-005](../../specs/tooling/documentation.md). The language server also handles textDocument/documentSymbol using the public index of the open file.

## Formatting

The CLI and editor share the [formatter](../../specs/tooling/format.md). Use `axioven fmt --check --format json` for a status of Clean or WouldFormat and an ordered files list. Omit --check to apply changes. Formatted means at least one file changed. An invalid project produces the original diagnostic. Formatting requires valid code. It preserves raw string literals, line comments, significant indentation and the source token sequence. Replacements retain file permissions. Each rename is atomic. An I/O failure during publication could leave earlier files formatted.

The language server handles textDocument/formatting for open documents. It returns a whole-document edit or an empty array when the current snapshot already matches. The client decides whether to apply an edit.

## Local packages

The [wallet manifest](../../examples/packages/axioven.toml) selects a ledger directory inside the application.

```toml
[package]
name = "wallet"

[dependencies]
ledger = "packages/ledger"
```

Paths are relative to the manifest declaring them. All resolved paths stay within the application root, outside src and specs. Library sources require named modules. A package can import public declarations from direct dependencies. Private symbols stay private. The root owns main and any project-wide architecture policy. The compiler checks the combined project. Root formatting leaves library files untouched.

Use the optional trailing `--format json` for the graph. Changes validate the candidate manifest graph before publication. Run check to validate imports after an edit. The editor uses an enclosing application snapshot for open library files included in its graph. The [package design](../../specs/tooling/packages.md) limits resolution to 256 packages and excludes registry access.

## Debugging

Configure a [Debug Adapter Protocol](https://microsoft.github.io/debug-adapter-protocol/specification) client to start `axioven debug`. Send a launch request with the project directory in project or cwd. Set stopOnEntry to true for an initial stop. The adapter checks saved sources and publishes executable breakpoint lines during configuration. Send configurationDone to begin execution. A stop precedes evaluation of the selected statement or predicate.

Use stepIn to enter a call, next to step within a frame, stepOut to return and continue to run to the next breakpoint. Set breakpoints on a specification to inspect inputs and the result while contracts are evaluated. Locals show numbers and Booleans. Secrets are redacted and strings and aggregate values are summarized. All application output travels through protocol events. The [debugger](../../specs/tooling/debug.md) is synchronous and interpreter-only. A stopped session supports disconnect. The adapter does not evaluate arbitrary expressions or modify values.

## Building a command

Use stable rustc and a host linker on PATH. The default target is native. WebAssembly also needs `rustup target add wasm32-wasip1`. Build checks the entire project, then compiles only functions reachable from main. It never runs the application, examples or solver. See the [supported instructions](../../specs/compiler/executable-ir.md).

The managed output paths are `target/axioven/app` and `target/axioven/app.wasm`. A successful rebuild replaces that target. Pass `--output FILE` for a new filename in an existing directory on a filesystem supporting hard links. Existing explicit paths, source files and project markers are reserved. Build failures leave previous outputs in place. JSON success includes schemaVersion 1, status Built, target and artifact.

Run the host file directly. Run a WASI module with the [Node launcher](../../tools/run-wasm.mjs) or another WASI Preview 1 host. Commands retain relative source locations and relevant predicates in their diagnostics. Normal completion exits 0. A fault preserves earlier output, writes the first diagnostic to stderr and exits 1. Building and running a command do not establish formal proof.

## Exporting a C entry

Select an operation by its qualified Axioven name, such as `bank.api.withdraw`. A named module must declare a public specification. A legacy root operation needs a specification and explicit selection. The project may omit main. Parameters must be Int or Bool. Results can also be Unit. Effects, generics, rejection outcomes and unsupported representations fail the build.

Use an existing parent and a fresh output directory. The directory appears after linking succeeds and the header is written. JSON includes target c-lib, export, artifact and header. Compile a host client against the matching `axioven.h` with native structure packing. Link only one library providing `axioven_v1_call` per symbol namespace.

Arguments use signed 64-bit slots. A Bool must be 0 or 1. The returned record contains value, status and source coordinates. Status 0 indicates success. A runtime trap returns its numeric code with zero value. Status 6004 identifies an invalid Bool. Use `axioven_v1_source(result.file)` for the file path. Independent calls can run on separate host threads. Keep the library loaded until all calls finish. See the [C example](../../examples/bank/client.c) and [boundary rules](../../specs/runtime/ffi.md).

## Diagnostic codes
| Code | Meaning |
| --- | --- |
| E0001 | Project, arguments or I/O |
| E1001–E1003 | Unexpected character, unterminated string, invalid escape |
| E1101–E1102 | Syntax or complexity limit, integer literal range |
| E1103 | Decimal literal range or precision |
| E1201 | Invalid declarative layout, section or clause |
| E2001–E2003 | Unknown type, duplicate binding, type mismatch |
| E2004–E2007 | Unknown binding, unknown function, arity, missing return |
| E2008–E2011 | Invalid field, unknown concept, recursive or oversized layout, concept cycle |
| E2012 | Unknown enum member or missing error type |
| E2101–E2105 | File role, duplicate or reserved declaration, missing implementation, signature mismatch, missing spec |
| E2201 | Invalid case, fixture or expected rejection |
| E2301–E2303 | Invalid or ambiguous module reference, private symbol, import cycle |
| E2401–E2403 | Invalid type application or inference, invalid arm, incomplete match |
| E2501 | Invalid lifecycle graph, state predicate or static transition |
| E2601 | Malformed architecture, unknown name, missing or duplicate layer assignment |
| E2602 | Forbidden dependency on a direct or transitive path |
| E2603 | Effect permission exceeds the layer ceiling |
| E2604 | Incorrect composition root, missing or stale provider binding |
| E3001–E3002 | Forbidden effect, unknown or duplicate permission |
| E3101 | Attempt to print or compare protected data, directly or through a generic call |
| E3201 | Missing console grant, invalid entry signature, missing or invalid writer |
| R4000–R4004 | Entry point, overflow, zero divisor, depth, I/O or worker startup |
| R4006–R4007 | Inexact Decimal operation, inactive outcome payload |
| R4099 | Internal typed instruction failure |
| R4101–R4102 | Failed precondition, failed postcondition |
| R4103 | Failed entity invariant during construction |
| R4104–R4105 | Failure predicate or value constraint violated |
| R4201 | Forbidden dynamic state transition |
| R4301 | False loop invariant at a reached cursor position |
| T5001–T5002 | Unexpected outcome or false expectation |
| E6001 | Unsupported executable entry, type, expression, call or frame size |
| E6002 | Toolchain, linking or artifact publication failure |
| E6003 | Unknown, inaccessible or incompatible C export |
| E6101 | Formatting failed to preserve source tokens, stable layout or static validity |
| E6201 | Invalid manifest, dependency graph or package edit |
| E6202 | Package import, module ownership or root-only declaration violation |
| E6501 | Markdown title or required section missing, empty or repeated |
| E6502 | Invalid agent reply, unavailable translator, missing proposed operation or stale review |

## Evidence
The check result StaticChecked covers binding, types and effects. RuntimeEnforced describes an installed guard. Tested records a passing example. Formal status defaults to Unknown. With Z3, Proven applies to the reported scope. Violated records a reproduced failure of the obligation, including arithmetic traps. Categories can coexist and have no numerical order. Predicate IDs use a symbol and one-based source ordinal. Reordering predicates changes these IDs.

The condition field preserves the original predicate text in verification requirements and contract violation diagnostics, except that excerpts containing a protection call are replaced by `[protected expression]`. Constructor invariants point to their entity declaration as the generated implementation.

## Architecture

Include one [project policy](../../specs/language/architecture.md) in a standalone specification file to enable architecture checks. All four project commands enforce the policy before execution. With `--format json`, check and verify return the same optional `architecture` object. It identifies the source, layers, modules, effect ceilings, direct module edges, root and provider bindings. Dependencies are checked at every distance. The report lists each direct module pair once. An explicit import takes precedence in the edge list when a root binding reaches the same provider. All bindings retain their own source locations.

An E2602 diagnostic includes `details.path` from the restricted module through the disallowed module, `sourceLayer`, `targetLayer`, `transitive` and the final `edgeKind`. The primary location identifies the final edge and the related location identifies the source layer rule. E2603 identifies the module, layer and whether the effect was inherited. Architecture evidence is StaticChecked and adds no solver obligations.


The test command suppresses application console output and reports every case, including any diagnostic and its source location. In JSON, total and failed count cases. The cases array includes status, operation, case and staticUnchangedInputs. These input names are checked structurally under the immutable argument model. Test execution never changes the proof status reported by verify.

## Console grant

With `grant Console.Write to main` under the composition root, `architecture.grants` identifies the effect, recipient, parameter type and source location. The interpreter supplies a ConsoleWriter to main on run. Use `print(writer, value)` throughout the project. A layer ceiling or an effect declaration cannot supply that argument. The grant applies to this program run only. No constructor, CLI argument, example or solver replay can create a writer. Without the grant, use `main()` and `print(value)`.

## Protected values

When a project uses Secret, check and verify expose a `protectedValues` object with the status StaticChecked and the observed operations. An E3101 diagnostic identifies the operation in `details.observation`. For an indirect observation the primary location points to a call supplying a protected type. The related location identifies the print or comparison in generic code. The solver skips protected inputs and calls to protect. Strict verification can fail even when the observation checks and all examples pass.

## Optional solver

Select a trusted z3 binary through PATH. The CLI never searches project files for a solver. A missing executable, timeout, malformed response or unsupported operation produces Unknown. Inspect solverAvailable, solverError and each requirement’s limitations. Without --strict, Unknown alone does not fail verification.

The JSON report includes proven, violated, missingProofs and formalVerification. Missing proofs include both Unknown and Violated obligations. A single violation determines the overall status. Proven requires at least one proof and no missing obligations. With no obligations strict mode succeeds vacuously and formal status stays Unknown.

Each supported requirement has a proofScope. Entry predicates cover explicit production calls. Direct Int and Bool literal tuples retain their unconditional check, even in dead branches. For symbolic arguments the verifier uses caller entry conditions, branch paths, early returns and short circuit. It quantifies over each caller independently. Fixture calls and external clients are excluded. The verifier assumes console output succeeds when tracking paths past print.

Exit predicates quantify over all valid typed inputs that satisfy the entry conditions and pass every ordered rejection guard. A proof covers normal execution of the body and that predicate. It does not prove that the guards themselves are total or that a particular caller reaches the operation. Entity invariants and numeric constraints have independent checks at production constructors and refined arithmetic sites. A missing site or an unsupported path prevents a complete proof. A possible trap before value validation leaves the affected constraint Unknown unless a distinct violation is reproduced.

A counterexample includes inputs, replayed, code and optionally result, trap, caller and call location. Decimal values use exact strings. Objects are nested by field name. For a symbolic call, callerInputs are the solver's proposed inputs to the caller. The interpreter checks the projected arguments in isolation. It never runs main to validate reachability.

Z3 gets 2 seconds per check and a 5 second process deadline. A model may require a second invocation. Limits include 128 parameters, 256 scalar model leaves, 256 sites per requirement, 8 nested inlined calls, 128 expression and block frames, 4096 intermediate symbols, 512 KiB per script and 64 KiB of output. There is no overall project time limit.

## Ordered rejections

With Z3 selected, a reject row contains guardIndex (one based), reason, reasonLocation and assumptions. Earlier guards must be normally false. Proven requires both total evaluation when reached and a replayed first match. The selectionWitness contains inputs, the guard location, its ordinal and selected reason. It establishes reachability separately from the solver's universal safety check. A hidden or impossible guard is Unknown and fails strict mode. A trapping guard has a counterexample with a trap diagnostic and no selected reason.

A failure row covers all inputs that select a first match. Each ordinary failure predicate is checked in isolation on the original arguments. Its counterexample identifies the first guard and reason. R4104 indicates a false predicate. Arithmetic or value traps keep their own codes. Structural unchanged rows remain StaticChecked and do not increment the solver proof count. The proof does not cover external storage or infer whether the owner chose the right business priority.

## Lifecycle verification

Plain verify lists the graph edges with static and runtime evidence. Selecting Z3 adds a safety row for every production transition expression. Strict mode then requires both kinds of proof.

| Row | Meaning of Proven | Evidence |
| --- | --- | --- |
| `Payment.edge.Approved.Settled` · transition | At least one feasible production step uses this exact directed edge | `transitionWitness` includes the caller, callerInputs, call location, projected source and replayed successor |
| `Payment.site.1` · transitionSite | The step is feasible and every normally evaluated operand reaching it permits the target | On violation, `counterexample` includes the forbidden source, target, caller inputs and R4201 at the expression |

Identifiers include the qualified lifecycle name. Site ordinals follow the compiler's typed expression traversal in function name order. Use the reported locations to navigate the current build. An unused edge or an unreachable site remains Unknown. The verifier limits each lifecycle to 256 production sites. Test fixtures never establish edge coverage.

The solver checks the projected state against the proposed caller inputs and path. The interpreter replays the projected step in isolation. Reachability is local to the function, assuming valid typed arguments. An edge witness does not imply the application will reach a terminal state. A malformed model, a missing solver or an unsupported path leaves the affected obligation Unknown.

## Loop evidence

Each explicit invariant has a loopInvariant row. The interpreter checks the predicate before looking up the current item, including at the final position. A false predicate raises R4301. The error reports index and length. The solver checks the predicate over every position reachable after earlier iterations and preceding predicates.

With a solver, an annotated loop also has a loopProgress row. It checks that remaining length is nonnegative and strictly decreases on a normal advance. It assumes each individual step completes. Normal return, including the absence of body traps, is a separate exit obligation.

The solver supports scalar lists, literals, len, immutable locals, early returns and supported calls in annotated loops. It reasons over all representable lengths. Concrete list replay stores at most 16 elements per list within the existing 256-leaf model budget. A longer counterexample stays Unknown. The input domain is never truncated to the replay limit. Nested symbolic loops, loops without annotations and unsupported elements can leave proofs Unknown.

An exact prefix guarantee appears as an ordinary ensures row. In the batch example, the implementation must count every leading amount satisfying Payable(limit). A lower bound, an upper bound and the zero-limit clause by themselves would accept a constant zero. The interpreter reports R4102 for the first incorrect count and preserves arithmetic diagnostics for an evaluated trap.

## What a successful check assumes

Proofs apply to the obligations emitted from the loaded project. Integer arithmetic uses checked signed 64-bit intermediates. Integer division truncates toward zero, including for negative operands. Decimal values use signed millionths and require exact results. The solver treats records and lists as immutable values. Two equal inputs may have identical contents without introducing an observable shared location. There is no model of mutable aliases, concurrent changes, external callers, database transactions or network failures. General recursive termination and resource exhaustion remain outside the proof. Runtime checks and example results remain separate evidence.

## Application calls
Use `axioven invoke NAME` with a single JSON request on stdin. The command always emits a JSON application response for a bound operation. See the [application guide](application.md) for field types, exit codes, rejection handling and setup failures.
