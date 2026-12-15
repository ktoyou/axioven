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
