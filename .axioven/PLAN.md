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
