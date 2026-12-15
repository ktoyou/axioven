# Axioven 0.1 architecture · Draft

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
A future verification backend consumes typed obligations and explicit assumptions. It must model both normal results and traps. Solver timeout, unsupported constructs or unknown termination leave an obligation unknown. Replay proposed counterexamples against runtime semantics. Derive native and WebAssembly lowering only after separate memory and ABI specifications. Keep networking, persistence and delivery semantics in libraries and checkable extensions.

## Review boundaries
The CLI compiles the files on disk. A successful check cannot establish that the owner approved those files. Enforce review policy through protected branches and required specification checks before delegating unattended changes.

## 0.3 additions
The module pass validates the file import graph and rewrites references to qualified symbol identities before binding. Imported implementations keep the original contract identity and both source locations. See [ADR 0010](../adr/0010.md).

Each compilation interns applied types and checks generic bodies symbolically. The compiler parses Option and Result from the embedded prelude. Match checking resolves constructors, binds local payloads and checks coverage before execution. The effect walk includes every arm and loop body. The interpreter checks dynamic lifecycle edges against the validated graph. See [ADR 0011](../adr/0011.md).
