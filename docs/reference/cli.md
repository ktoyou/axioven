# CLI 0.1 · Draft
Run from the directory containing axioven.toml. The file is a marker. Its values are currently ignored. Discovery sorts UTF-8 paths recursively within specs then src. Put only .spec.axv declarations in specs and ordinary .axv sources in src. Symlinks within these trees are rejected. Directories do not introduce namespaces.

| Command | Behavior |
| --- | --- |
| axioven --version | Print the package version |
| axioven new NAME | Create a fresh directory, marker, specs and runnable main. Use ASCII letters, digits, hyphens and underscores |
| axioven check | Analyze a library or executable without running it |
| axioven run | Check then invoke main with no parameters and Unit return |
| axioven verify | Check then report available evidence without executing main |
| axioven verify --strict | Fail when any entry condition, exit condition or entity invariant lacks formal proof. Zero obligations pass vacuously |

Exit 0 means the command succeeded. Exit 1 covers diagnostics and unsatisfied strict mode. Human diagnostics use stderr. Add `--format json` to check or verify for a single JSON object on stdout, including on failure. Static failure returns the first diagnostic. Strict proof failure returns the report with strictFailed set.

## Diagnostic codes
| Code | Meaning |
| --- | --- |
| E0001 | Project, arguments or I/O |
| E1001–E1003 | Unexpected character, unterminated string, invalid escape |
| E1101–E1102 | Syntax or complexity limit, integer literal range |
| E1201 | Invalid declarative layout, section or clause |
| E2001–E2003 | Unknown type, duplicate binding, type mismatch |
| E2004–E2007 | Unknown binding, unknown function, arity, missing return |
| E2008–E2011 | Invalid field, unknown concept, recursive or oversized layout, concept cycle |
| E2101–E2105 | File role, duplicate or reserved declaration, missing implementation, signature mismatch, missing spec |
| E3001–E3002 | Forbidden effect, unknown or duplicate permission |
| R4000–R4004 | Entry point, overflow, zero divisor, depth, I/O or worker startup |
| R4099 | Internal typed instruction failure |
| R4101–R4102 | Failed precondition, failed postcondition |
| R4103 | Failed entity invariant during construction |

## Evidence
The check result StaticChecked covers binding, types and effects. RuntimeEnforced describes an installed guard. Violated identifies a failed predicate at runtime. Formal status remains Unknown. Proven, Tested and Assumed are reserved for future explicit evidence. Categories can coexist and have no numerical order. Predicate IDs use a symbol and one-based source ordinal. Reordering predicates changes these IDs.

The condition field preserves the original predicate text in verification requirements and contract violation diagnostics. Constructor invariants point to their entity declaration as the generated implementation.
