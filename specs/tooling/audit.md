# TOOL-AUDIT-011 · Requirement audit · 0.9 · Draft

## Purpose and terms

Trace each compiler obligation to the declaration, implementation or enforcement site, evidence mechanisms, assumptions, limits and tests. A related case references the symbol directly or transitively. An observed check is a runtime predicate, guard, constraint or transition reached while executing the operation under test. A declaration, an observation, a successful case and a solver proof are distinct facts.

## Interface and rules

`axioven audit` prints schemaVersion 1 JSON. Default to the offline verification inventory. Use `--tests` only to run the declared cases, `--solver z3` only to invoke the existing solver backend and `--strict` to require its proof obligations. Allow a trailing `--format json`. Reject duplicate or unknown options. Never run main. Keep the existing verify and test interfaces stable.

Preserve each requirementId and evidence row, including solver-only sites and loop progress when requested. Include the owning symbol's declaration and bound implementation separately from the verifier's check location. Record actual observed case ids per requirement and the reverse mapping per case. Begin observation after fixture setup and stop before evaluating expectations. An evaluated false rejection guard counts as visited. A skipped guard, structural guarantee or solver-only progress proof has no runtime observation. Do not equate any test with formal proof. Keep gaps visible even on a successful command.

Return a nonzero exit for invalid input, any confirmed violation, any failed case or strict missing proofs. Explicitly requesting tests when none exist fails like the test command. Keep diagnostics located and omit fixture values. Example `axioven audit --solver z3 --tests --strict` checks the verified bank. An unproved or violated requirement cannot pass strict mode.

## Acceptance and limits

Compare full reports with verify, including a replayed counterexample. Exercise rejection short circuits, failed expectations, empty test suites, lifecycle edges, loop checks, no-solver strict mode and protected cases in the [agent tests](../../crates/axioven-cli/tests/agent.rs). Observations are per-case sets of source sites. They do not measure branch frequencies, path completeness, or host effects.
