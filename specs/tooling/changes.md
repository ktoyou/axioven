# TOOL-DIFF-012 · Semantic differences and change proposals · 0.9 · Draft

## Purpose and terms

Compare two independently checked snapshots. A semantic difference means a change to resolved program structure, including declared requirements, types, permissions or operations. This is a conservative structural comparison. It cannot establish logical equivalence or classify arbitrary changes as weakening or strengthening a rule.

## Inputs

* `axioven spec diff` and `axioven spec propose` compare the current project's local Git HEAD tree with its working files, including untracked project sources. Do not fetch, switch revisions or modify the index.
* With `--against DIR`, check DIR as the baseline and the working project as the candidate.
* With `--stdin`, use the working project as the baseline and read one bounded UTF-8 JSON object. The changes array contains distinct path and text pairs. A string replaces or adds an entire source document. Explicit null deletes an existing document. Only normalized relative .axv paths below root src or specs are permitted, with .spec.axv files confined to specs. Reject aliases, traversal, backslashes, wrong file roles, package edits, unknown fields and empty changes. A supplied baseDigest must equal the baseline digest.
* Accept an optional reason on the proposal and optional trailing `--format json`. Diff and proposal return JSON by default. Label a failed static check with the revision and the original diagnostic. Do not run main, fixtures or a solver.

## Results

Compare resolved signatures, ownership, visibility, declared effects, ordered predicates and reasons, concept meanings, types, lifecycle edges, loop checks, case definitions, function bodies, package dependencies, imports and architectural policy. Ignore whitespace, comments and source offsets. Compare names instead of type allocation indices. Changes to implementation and fixtures stay distinct from contract edits. Return affected ids and applicable locations, old and new public rule text where safe, and the union of possible impact across both sides. Suppress implementation bodies, protected expressions and fixture values. Distinguish a changed clause at an ordinal from proof of semantic equivalence. Prior proofs cannot be carried forward automatically.

A proposal requires a change to the specification, interface, policy or declared scenarios. Reject a no-op or pure implementation proposal. Include both content identities, review reason if supplied, a list of changed files and explicit pending owner review. Never write files, apply edits, approve requirements or publish externally. Sending a review report cannot substitute for authorization.

## Acceptance and limits

Test comment-only edits, a changed predicate, a body edit, order-sensitive changes, fixture and policy edits, additions and removals, a stale base, an invalid pair, escaped paths, source redaction and a nested Git project. Verify the worktree and index stay untouched. See the [CLI tests](../../crates/axioven-cli/tests/changes.rs). A rename appears as removal and addition. Domain-wide mathematical equivalence and changes outside the resolved project are out of scope.
