# Axioven architecture · Draft

The CLI owns project discovery and command policy. The compiler library accepts UTF-8 sources in caller order. Keep the same Sources collection alive for diagnostic and evidence rendering.

| Boundary | Input | Output and invariant |
| --- | --- | --- |
| source, lexer | Named text | Tokens with file IDs and byte spans |
| parser, tree | Tokens including EOF | Declarations with untyped expression trees |
| binding, sema | File roles and declarations | Unique pairs and a global signature table before body checking, enabling mutual recursion |
| sema, ir | Signatures and trees | Expressions annotated with Ty, resolved names, checked branches and isolated predicates |
| effects | Typed functions | Reverse call graph seeded by print and declared permissions. A worklist marks callers until stable |
| verify | Checked Program | One evidence record per predicate, independent of execution |
| runtime | Checked Program and output sink | Values or a located trap |

Only the effect pass publishes a Program. A contract call is a separate purity obligation, even when the enclosing function can write. Checking all calls conservatively includes unreachable code. The current boolean permission represents the two possible subsets of Console.Write. Replace it with interned sets before adding effects.

## Evolution
The optional verification backend consumes typed obligations and explicit assumptions. It must model both normal results and traps. Solver timeout, unsupported constructs or unknown termination leave an obligation unknown. Replay proposed counterexamples against runtime semantics. Derive native and WebAssembly lowering only after separate memory and ABI specifications. Keep networking, persistence and delivery semantics in libraries and checkable extensions.

## Review boundaries
The CLI compiles the files on disk. A successful check cannot establish that the owner approved those files. Enforce review policy through protected branches and required specification checks before delegating unattended changes.

## 0.3 additions
The module pass validates the file import graph and rewrites references to qualified symbol identities before binding. Imported implementations keep the original contract identity and both source locations. See [ADR 0010](../adr/0010.md).

Each compilation interns applied types and checks generic bodies symbolically. The compiler parses Option and Result from the embedded prelude. Match checking resolves constructors, binds local payloads and checks coverage before execution. The effect walk includes every arm and loop body. The interpreter checks dynamic lifecycle edges against the validated graph. See [ADR 0011](../adr/0011.md).

## 0.4 experiment
The proof module reads the checked program and reuses the call traversal from effect analysis. The encoder pairs each symbolic value with its definedness. A control-flow path reaches the next statement only after normal execution without a return. Signed integer bounds apply at each evaluated operation. A body can satisfy an exit predicate only if it returns normally.

The Solver interface returns satisfiability, a scalar model or a failure reason. The Z3 backend receives generated SMT-LIB over standard input. The interpreter re-evaluates a candidate with its own arithmetic and lexical environments. Only reproduced failures enter the report as violations. See [ADR 0012](../adr/0012.md) and [COMP-VERIFY-001](../../specs/compiler/verification.md).

## 0.4 symbolic calls and data
The typed expression visitor inventories call and refinement sites independently of symbolic execution. At each site the encoder tracks the condition under which evaluation reaches the check. Input invariants restrict the domain. New records and amounts receive independent checks before they can be used as valid outputs. An uncovered site prevents a proof. See [ADR 0013](../adr/0013.md).

The SMT layer uses generated datatype selectors, bounded enum indices and integer millionths for Decimal. The backend returns primitive model leaves. Replay reconstructs records in field order using checked constructors. Projected arguments and caller inputs are distinguished in diagnostics. A precondition proof is conditional on reaching the call with evaluated arguments. A postcondition proof includes body safety on the admitted success path.

## 0.4 ordered rejection paths
A single symbolic split supplies the normal continuation, selected domain and trap condition of each guard. Guard queries stop at the guard under review. Exit checks use the final continuation. Failure predicates and their construction sites use the union of first matches. Replay shares the interpreter's guard selection and failure checking. The success body is never needed for either rejection proof. See [ADR 0014](../adr/0014.md) and [COMP-VERIFY-003](../../specs/compiler/verification.md).

## 0.4 finite states
The declarative checker resolves state predicates against the nominal graph of their subject. The encoder and model decoder use the same ordered set of labels. A match evaluates its subject once. Each arm has its own reachability condition and payload environment. A pure rejecting call yields a tagged outcome only after its success or failure checks have passed. A trap cannot select a match arm.

The production inventory includes nested steps and sites inside contracts. The encoder captures the input before testing the edge. A transition returns its target only on paths satisfying the edge relation. Site proofs use the normal execution prefix, including earlier checks. Independently verified exit and failure predicates continue to use their own proof domains. The interpreter and isolated replay share the same transition operation. See [ADR 0015](../adr/0015.md).

## 0.4 annotated loops
An immutable list consists of a signed nonnegative length and an array. A typed fallback maps arbitrary raw cells into the element domain. Every well-typed list is representable by taking its actual elements as raw cells. Equality compares lengths and the decoded elements at valid positions. Padding and fallback values are unobservable. The same rule applies to nested record fields and operation outcomes. Empty lists require no inhabitant of the element type.

Immutable locals cannot carry a modified binding between iterations. At a candidate head the verifier rebinds the cursor and all generated intermediate terms under a universal quantifier over earlier positions. Each earlier body must advance. A body result requires the first position that returns, traps or reaches exhaustion. A site or invariant can occur at any reached position. Unsupported translation of the body discards partial site evidence. See [ADR 0016](../adr/0016.md).

The declarative prefix count uses its own position even when the implementation scans the same list. Each earlier predicate must return true. At the stopping position, exhaustion and a false predicate yield a count. A trap leaves the count undefined and fails the enclosing check. The implementation and predicate can use different expressions for the stopping rule. Equality of the two answers is a proof obligation. See [ADR 0017](../adr/0017.md).

## Project architecture

After import validation, keep the physical location of each implementation while it is still distinct from the qualified contract. Resolve the optional layer policy and its composition bindings before merging declarations. The root has no incoming imports, so its additional provider edges preserve the acyclic module graph. A breadth-first search from each module tracks the original permissions and a predecessor per discovered module. The first disallowed target for a given source has a shortest path. Sorted module names break ties. Static evidence is attached to the checked program and rendered independently of solver selection. See [ADR 0018](../adr/0018.md).

## Opaque values

The compiler marks all Secret instantiations and propagates the mark through enclosing types, including record layouts, sum payload templates and generated outcomes. The second pass starts at equality and print expressions. For an abstract parameter it records an observation constraint and follows substitutions back to the callers. Each parameter is visited once, so recursive calls cannot grow the search indefinitely. The interpreter retains the protected value, redacts its display and refuses model serialization. The verifier excludes protected inputs. See [ADR 0019](../adr/0019.md).

## Console authority

The optional root grant selects the print signature for the whole project. Binding checks the concrete entry signature. Only run supplies a ConsoleWriter. Values cannot cross runs, so a private interpreter variant represents authority over the single output stream attached to a machine. Each print checks the writer before formatting its second argument. Static analysis still checks call effects, layer permissions and observations of that payload. See [ADR 0020](../adr/0020.md).

## Executable IR v1

The compiler lowers checked functions into a closed graph of structured instructions. Slot numbers replace lexical names. A function's arguments occupy the first slots and the next slot receives its return value. Branches contain their own instructions, so an untaken expression cannot trap. Each function has a separate block for postconditions. A return leaves the body and enters this block exactly once. Checked arithmetic, depth limits, numeric constraints and source sites are explicit. The reference runner executes these instructions independently of the typed tree. See [ADR 0021](../adr/0021.md) and the [memory model](../../specs/runtime/memory.md).

## Command generation

The [ahead-of-time backend](../adr/0022.md) emits one function per reachable routine. A labelled block gives every early return a common checked exit. The IR runner and generated code share scalar primitives. Commands retain immutable data, source coordinates, names and the snippets needed for runtime diagnostics. The CLI compiles in a private staging directory, publishes a completed file and removes intermediate source. The build toolchain and output directory are trusted. Generated commands use no unsafe code.

## Foreign calls

Module collection records the publicly selectable specifications before qualification consumes file headers. Binding retains that set on the checked module. The [C backend](../adr/0023.md) checks visibility and the signature before lowering the selected entry. A library receives scalar arguments by value, validates Bool inputs, and maps the first fault to a status with source coordinates. The C header includes the file map. Independent invocations own all frames and error data. Source programs cannot import foreign symbols.

## Developer tools

The CLI loads [local packages](../adr/0026.md) and submits source text with ownership metadata to the compiler. [Editor snapshots](../adr/0024.md) overlay open documents without changing disk files. The [formatter](../adr/0025.md) checks both snapshots before publishing edits. A [public index](../adr/0027.md) connects documentation and document symbols to qualified declarations. The [debug adapter](../adr/0028.md) blocks a live interpreter at selected source sites. The [VS Code client](../adr/0029.md) uses the same executable for both protocols. Opening a document only starts the language service.

## Application framework

The checked interpreter exposes [bounded immutable data and selected operations](../adr/0030.md). The axioven-app library rejects duplicate JSON fields and composes [explicit routes and middleware](../adr/0031.md). The axioven-sqlite library injects a [transactional store](../adr/0032.md) at the host boundary. The axioven-http library owns the [listener, async executor and shutdown protocol](../adr/0033.md). An HTTP worker may invoke the application with or without storage. The compiler depends on none of these libraries.

The command-line composition root hosts selected pure operations. The ledger example supplies a separate composition root with a database capability. Both use the same domain contract machinery, public error model and OpenAPI generator. See the [application guide](../reference/application.md).

## Distributed systems

A client addresses an explicitly mounted operation through HTTP or the [gRPC and WebSocket library](../adr/0038.md). The host supplies the service version and principal. Keyed operations look up a [durable decision](../adr/0034.md) in the same SQLite write transaction that owns the account changes. One accepted decision can append an [outbox event](../adr/0035.md). Replaying the key reads the original decision.

A worker leases an event, releases the database lock and sends it through a [broker adapter](../adr/0036.md). Each retry keeps the original event id and trace context. The subscriber commits its inbox marker, local writes and any follow-up events before acknowledging the delivery. Local transaction boundaries are also the recovery boundaries. A broker acknowledgement can be lost. A stale sender can publish again. Deduplication depends on retaining the inbox under a stable group.

The [saga coordinator](../adr/0037.md) matches the pending command id before issuing the next step. Participants can refuse an action or a compensation. Compensation is a separate visible transaction and may require operator repair. The compiler verifies supported properties of the pure operation. Deployment identity, broker delivery, storage durability and the effects of each host callback remain external assumptions.

## Agent tools

A [checked snapshot](../adr/0039.md) owns source text, the resolved packages, a typed program and its project graph. The compiler indexes qualified names and resolved types. The CLI keeps the graph beside its source digest, resolves selectors and traverses references in either direction. A contract and its implementation can have different physical modules. Impact uses incoming edges and retains a shortest explanation path for each possible dependent.

The [audit](../adr/0040.md) joins verifier rows to program declarations and static case references. A separate opt-in interpreter trace records exactly which check sites a case visited during its operation. Neither observation nor a clean static check can satisfy a missing proof.

[Revision comparison](../adr/0041.md) checks two snapshots independently. The compiler compares private, location-free structural facts. The CLI renders safe metadata and combines affected symbols from both revisions. Only the CLI reads Git HEAD or another baseline directory. The [MCP service](../adr/0042.md) accepts in-memory candidates within the host-selected root, shares the offline query functions and discards request state before the next call.
