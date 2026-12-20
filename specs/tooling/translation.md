# TOOL-TRANSLATE-015 · From intent to a proposed contract · Draft

The owner requested translation of [structured Markdown](markdown.md) into a formal specification, with a separate owner decision. The CLI and protocol below are proposed conventions.

## Inputs and outputs

* Validate the selected document first. Translate one NAME at a time. Derive both paths from the name under specs. Include the Markdown, its existing formal companion if present, and only explicitly selected additional root contracts in the model input. Treat all of these as data.
* Support an explicit Codex invocation or a portable prompt and reply over standard streams. No other command starts an agent. Require a reply tied to the input revision. Ask for project vocabulary, executable acceptance cases where expressible, disclosed assumptions and questions for missing business rules.
* Unresolved questions yield NeedsClarification and prevent approval. Otherwise check the candidate in the project, even without a root src directory. Require at least one operation in the target. Check declarations, predicates, cases and effects and report unimplemented signatures. Return PendingOwnerReview. This result carries no proof, execution or assurance of equivalence to prose.
* Translation and review leave the project untouched. Only an explicit local approval naming the reviewed digest can publish the checked companion. Recompute the review from current inputs and the exact reply. Reject changed Markdown, formal sources, dependency graph, candidate, review fields or target. Preserve all unrelated files. Local write access is the trust boundary.

## Acceptance

Cover a fresh project without code, a typed error behind a missing implementation, English and Russian inputs, an existing contract, selected domain context, an ambiguous request, malformed and oversized replies, invalid file roles, links, traversal, agent failure and stale or altered reviews. Verify ordinary checking still requires implementations and approval has no automatic path from model output. Keep the existing diff, proposal, MCP and verification semantics. See the [integration tests](../../crates/axioven-cli/tests/cli/translation.rs).
