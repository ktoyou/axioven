# COMP-NATIVE-001 · Ahead-of-time generation · 0.6 · Draft

## Goal
Compile the checked executable IR into a standalone host command. A build must never evaluate an application, a fixture or a solver query. The artifact must execute without application sources, the Axioven CLI, a compiler or Z3. Also support a WebAssembly command and a separately selected foreign library entry.

## Semantics
Generate direct function calls and branches with explicit scalar operations, depth checks and guarded exits. Preserve the memory model, exact evaluation order and first-fault locations. All symbols, literals and diagnostics crossing into a backend must be emitted as data or compiler-controlled identifiers. Pass arguments to the toolchain without a shell. Publish a successful artifact only after backend completion. On failure retain existing outputs. Never substitute interpreted execution for a missing toolchain or an unsupported node.

## Acceptance and limits
Run the bank command independently and compare both successful output and failures with the interpreter. Exercise bad input, faulty implementation, overflow, branches, recursive guards, guarded console output and a missing backend. Check actual native and WebAssembly artifacts and a foreign client. Only COMP-IR-001 operations are required for this stage. Backend choice and artifact conventions are recorded separately.
