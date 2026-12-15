# Axioven · Declarative specifications preview

## Current work
LANG-SPEC-002 is implemented locally as a draft extension to the 0.1.0 workspace. No version bump or remote release. The original spec fn grammar remains available in separate files. See [the transfer contract](../examples/transfer/specs/transfer.spec.axv) and [ADR-0008](../docs/adr/0008.md).

The new parser checks indentation and sections. Nominal immutable entities support positional construction, field access and invariants. Concepts are typed, acyclic, pure predicates. Rules guard entry, success and guarantees guard normal return, and state changes compare explicit returned fields with input snapshots. Diagnostics and verification reports include predicate text.

## Latest local gates
Formatting check, Clippy with warnings denied, workspace tests and debug build passed. 24 tests passed across 9 unit, 9 declarative integration and 6 CLI tests. No remote CI run for these changes.
Transfer printed 800, 700 and 300. Strict mode exited 1 with 27 missing proofs including four entity invariants. The original bank still printed 80. Negative tests cover invalid accounts, limits, currency, amount, altered receipts, concept cycles, layout errors, arithmetic overflow and unauthorized effects.

## Remaining work and risks
No known failures in these gates. Only Int minor units are modeled. Checked arithmetic in a guarantee can trap even when the individual balances fit. The interpreter checks only executed paths. Immutable values do not model persistent transactions, atomicity or concurrency. A failed rule traps. Typed business rejections, failure branches, policy declarations, executable specification examples and a solver remain future work.

Next, define recoverable rejections and the meaning of unchanged state on refusal before adding reject and failure syntax. Keep infrastructure assumptions separate. The module and visibility work below is still pending.

## 0.1 baseline
### Evidence by stage
0. Bootstrapped a two-package workspace with stable Rust 1.100.1 on Apple Silicon, eight language and tooling specifications, seven ADRs and a GitHub Actions workflow.
1. UTF-8 locations, tokens and malformed strings tested.
2. Precedence, missing terminators and excessive nesting tested.
3. Scope, arity, argument and return types, and path coverage tested.
4. Specification binding, duplicate declarations, parameter identity and predicate scope checked.
5. Call graph propagation tested through cycles. Console.Write is the only permission.
6. Typed execution tested with arithmetic traps, short circuit, bounded recursive predicates and early returns.
7. Project creation, nested discovery, deterministic JSON and all four bank mutations exercised through the binary.

### Historical local gates
All passed on the final source tree. Formatting check, Clippy across all workspace targets with warnings denied, workspace tests (9 unit and 5 CLI integration), workspace debug build. The initial GitHub Actions run passed for 199e13d.
Bank printed 80. Strict verification returned 1 for four missing proofs. Changing subtraction to addition triggered R4102. Excess withdrawal triggered R4101. Unauthorized output and parameter mismatch failed statically with E3001 and E2104.

### Limits and risk
No outstanding failures in the executed suite. Fixed trailing whitespace in call spans and missed nested files. Coverage is finite. No fuzzing or external security review yet.
The manifest is a marker, all symbols share one namespace and analysis stops at the first error. Expression and block budgets reject some valid large inputs. The interpreter clones branch environments and has depth limits but no CPU or memory quota. Use trusted code only.
No formal solver, native backend, module isolation or repository enforcement of spec ownership. Proof IDs depend on predicate order. A successful check alone cannot establish functional correctness.

### Module follow-up
Review Draft semantics and introduce 0.2 module identities and visibility rules. Specify lookup across files, cycles and cross-module spec binding before implementing imports. Preserve all bank tests and add tests for hidden names, ambiguous imports and transitive permissions across boundaries.
