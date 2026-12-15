# LANG-PARSE-001 · 0.1 · Draft
Goal and owner requirement — parse ordinary functions, specifications, implementations, statements and contracts with deterministic precedence. A block is a lexical scope. Braces in quotes denote tokens, braces outside quotes mean repetition, brackets mean optional.

```ebnf
file = { declaration } EOF
declaration = "fn" signature [effects] block
            | "implement" signature block
            | "spec" "fn" signature "{" { ("requires" | "ensures") expr ";" } [effects ";"] "}"
signature = id "(" [param {"," param}] ")" "->" id
param = id ":" id
effects = "effects" "[" [id "." id {"," id "." id}] "]"
block = "{" {stmt} "}"
stmt = "let" id "=" expr ";" | "return" [expr] ";" | expr ";"
     | "if" expr block ["else" block]
expr = primary { binary primary }
primary = "result" | int | string | "true" | "false" | id ["(" [expr {"," expr}] ")"]
        | "(" expr ")" | ("!" | "-") primary
```

Draft semantics — binary groups from weakest to strongest are `||`, `&&`, `== !=`, `< <= > >=`, `+ -`, `* / %`. Fold left within each group. Prefix binds strongest. Ordinary functions use inline effects only. Predicates live in spec files. No loops or assignment.
Acceptance and tests — parser tests must group `1+2*3` as seven and reject `return 1 }` without a semicolon.

## Draft implementation bounds
Each expression allows 96 entries into precedence parsing, counting the root, nested groups, arguments, unary operands and binary right operands. Blocks allow 32 levels including the function body. Exceeding either limit produces E1101. The reserved word result is also a primary expression, valid only within ensures. Literal magnitude 2^63 requires a directly preceding unary minus.

## 0.3 extension
[Language Foundations](foundations.md) extends the core productions with file headers, visibility, parametric types, patterns, collections and lifecycle declarations. Headerless files retain the shared root namespace.
