# CLI 0.4 · Draft
Run from the directory containing axioven.toml. The file is a marker. Its values are currently ignored. Discovery sorts UTF-8 paths recursively within specs then src. Put only .spec.axv declarations in specs and ordinary .axv sources in src. Symlinks within these trees are rejected. Directories do not introduce namespaces.

| Command | Behavior |
| --- | --- |
| axioven --version | Print the package version |
| axioven new NAME | Create a fresh directory, marker, specs and runnable main. Use ASCII letters, digits, hyphens and underscores |
| axioven check | Analyze a library or executable without running it |
| axioven run | Check then invoke main with no parameters and Unit return |
| axioven test | Type check the whole project, then execute each declared case without invoking main. Exit 1 for an empty suite or any failure |
| axioven verify | Check then report available evidence without executing main |
| axioven verify --solver z3 | Check supported contracts, replay candidate counterexamples and fail on confirmed violations. Combine with --strict and --format json |
| axioven verify --strict | Fail when any runtime obligation, including value constraints, guards and failure conditions, lacks formal proof. Zero obligations pass vacuously |

Exit 0 means the command succeeded. Exit 1 covers diagnostics, verified violations and unsatisfied strict mode. Human diagnostics use stderr. Add `--format json` to check, test or verify for a single JSON object on stdout, including on failure. Static failure returns the first diagnostic. Strict proof failure returns the report with strictFailed set.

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
| E2501 | Invalid lifecycle graph or static transition |
| E3001–E3002 | Forbidden effect, unknown or duplicate permission |
| R4000–R4004 | Entry point, overflow, zero divisor, depth, I/O or worker startup |
| R4006–R4007 | Inexact Decimal operation, inactive outcome payload |
| R4099 | Internal typed instruction failure |
| R4101–R4102 | Failed precondition, failed postcondition |
| R4103 | Failed entity invariant during construction |
| R4104–R4105 | Failure predicate or value constraint violated |
| R4201 | Forbidden dynamic state transition |
| T5001–T5002 | Unexpected outcome or false expectation |

## Evidence
The check result StaticChecked covers binding, types and effects. RuntimeEnforced describes an installed guard. Tested records a passing example. Formal status defaults to Unknown. With Z3, Proven applies to the reported scope. Violated records a reproduced failure of the obligation, including arithmetic traps. Categories can coexist and have no numerical order. Predicate IDs use a symbol and one-based source ordinal. Reordering predicates changes these IDs.

The condition field preserves the original predicate text in verification requirements and contract violation diagnostics. Constructor invariants point to their entity declaration as the generated implementation.


The test command suppresses application console output and reports every case, including any diagnostic and its source location. In JSON, total and failed count cases. The cases array includes status, operation, case and staticUnchangedInputs. These input names are checked structurally under the immutable argument model. Test execution never changes the proof status reported by verify.

## Optional solver

Select a trusted z3 binary through PATH. The CLI never searches project files for a solver. A missing executable, timeout, malformed response or unsupported operation produces Unknown. Inspect solverAvailable, solverError and each requirement’s limitations. Without --strict, Unknown alone does not fail verification.

The JSON report includes proven, violated, missingProofs and formalVerification. Missing proofs include both Unknown and Violated obligations. A single violation determines the overall status. Proven requires at least one proof and no missing obligations. With no obligations strict mode succeeds vacuously and formal status stays Unknown.

Each supported requirement has a proofScope. Entry predicates cover explicit literal argument tuples in the loaded project. Exit predicates quantify over admitted inputs, regardless of which calls appear in the project. Conditions in assumptions restrict the proof domain. A counterexample includes inputs, replayed, code and an optional result, trap diagnostic or call location. Replay checks a single obligation in isolation. It makes no claim that main reaches a particular call.

Z3 gets 2 seconds per check and a 5 second process deadline. A model may require a second invocation. Limits include 128 parameters, 256 literal sites per operation, 4096 intermediate symbols per obligation, 512 KiB per script and 64 KiB of output. There is no overall project time limit.
