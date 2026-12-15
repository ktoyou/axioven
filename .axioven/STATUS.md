# Axioven 0.1 · Specification-First Core
Local development slice completed on 2026-12-15. Draft language choices and MIT license await owner review.

## Evidence by stage
0. Bootstrapped a two-package workspace with stable Rust 1.100.1 on Apple Silicon, eight language and tooling specifications, seven ADRs and a GitHub Actions workflow.
1. UTF-8 locations, tokens and malformed strings tested.
2. Precedence, missing terminators and excessive nesting tested.
3. Scope, arity, argument and return types, and path coverage tested.
4. Specification binding, duplicate declarations, parameter identity and predicate scope checked.
5. Call graph propagation tested through cycles. Console.Write is the only permission.
6. Typed execution tested with arithmetic traps, short circuit, bounded recursive predicates and early returns.
7. Project creation, nested discovery, deterministic JSON and all four bank mutations exercised through the binary.

## Latest local gates
All passed on the final source tree. Formatting check, Clippy across all workspace targets with warnings denied, workspace tests (9 unit and 5 CLI integration), workspace debug build. Remote CI has not run.
Bank printed 80. Strict verification returned 1 for four missing proofs. Changing subtraction to addition triggered R4102. Excess withdrawal triggered R4101. Unauthorized output and parameter mismatch failed statically with E3001 and E2104.

## Defects, limits and risk
No outstanding failures in the executed suite. Fixed trailing whitespace in call spans and missed nested files. Coverage is finite. No fuzzing or external security review yet.
The manifest is a marker, all symbols share one namespace and analysis stops at the first error. Expression and block budgets reject some valid large inputs. The interpreter clones branch environments and has depth limits but no CPU or memory quota. Use trusted code only.
No formal solver, native backend, module isolation or repository enforcement of spec ownership. Proof IDs depend on predicate order. A successful check alone cannot establish functional correctness.

## Next
Review Draft semantics and introduce 0.2 module identities and visibility rules. Specify lookup across files, cycles and cross-module spec binding before implementing imports. Preserve all bank tests and add tests for hidden names, ambiguous imports and transitive permissions across boundaries.
