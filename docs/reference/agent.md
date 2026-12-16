# Agent tools · 0.9.0-dev

Run the following commands from the repository root with a built CLI. Agent commands print one schemaVersion 1 JSON object. No language model or network service is required.

```sh
cargo build --locked -p axioven-cli
cd examples/verified
../../target/debug/axioven agent context
../../target/debug/axioven agent context --symbol bank.api.Transfer
../../target/debug/axioven agent constraints --symbol bank.api.Transfer
../../target/debug/axioven agent impact --symbol bank.api.Withdraw
../../target/debug/axioven agent graph
../../target/debug/axioven agent diagnostics
```

## Inspect a transfer

The Transfer declaration belongs to bank.api. Its implementation belongs to bank.ledger. Context includes the signature, input and receipt types, referenced concepts, allowed effects, exact source sites, policy, requirement evidence, tests and immediate references. Constraints follows dependencies including Account, Money, CanWithdraw and Withdraw. Concept ids use a leading @. A unique short name works. Use a qualified id when a short name is ambiguous.

Impact walks from a changed dependency back to its consumers. The path `app.tryTransfer → bank.api.Transfer → bank.api.Withdraw` explains why a change to Withdraw can affect tryTransfer. LeaveExactReserve and LastCentFits are candidate regression tests. Paths include references in contracts and unexecuted branches. They describe possible dependencies and cannot establish actual test coverage.

## Consume the graph

Join edges to symbols by id. Each edge points from a dependent to a referenced declaration. The location is one representative site for a resolved reference of that kind. Signature links use the declaration site. Files retain imports including unused ones. Physical modules and package dependencies are distinct from call edges. The architecture object contains layer membership, ceilings, grants, the composition root and checked provider bindings when configured.

Join a symbol's requirements to the report by requirementId. Test ids combine the operation id and case name with `::`. Declared tests have not run. Offline verification keeps formal proofs unknown. Use `verify --solver z3 --strict` separately to require proofs. Ids follow the compiler's declaration names and clause ordinals and can change across revisions.

The [query contract](../../specs/tooling/agent.md) includes private names and signatures. Keep results within the project's trust boundary. A failed check exits with code 1 and a located diagnostic. The diagnostics command wraps it in an array. An invalid project never produces a partial graph. For selector error E6401 inspect details.candidates and retry with an exact id.

## Audit a requirement

Run `axioven audit` from a project. With no flags the command performs static checks only. Each row keeps the verifier's requirementId, source location, evidence, assumptions and limits. The declaration and boundImplementation fields identify the owner and its implementation even if an individual check occurs elsewhere. The gaps object lists unknown proofs, violations and requirements without related cases.

* `axioven audit --tests` runs declared cases without calling main. Follow observedBy from a requirement to its cases or observedRequirements from a case to visited checks. The interpreter starts recording after the given section and stops before evaluating expectations. An observation can occur in a failing case.
* `axioven audit --solver z3 --strict` requires the same proofs as strict verification and preserves the solver's scope, limitations and replayed counterexamples. A missing proof fails strict mode. A confirmed violation fails either mode.
* `axioven audit --tests --solver z3 --strict` requests both kinds of evidence. A failed test or an explicitly requested empty suite exits with code 1. Completed means the requested checks finished without a failing gate. Inspect formalVerification separately.

In the rejections project all six tests reference Transfer. The first rejection guard runs in all six. Five reach the second guard and two reach the fifth. Only LastCentFits reaches the success postconditions. A visited guard may evaluate to false. The [audit contract](../../specs/tooling/audit.md) explains structural checks and remaining gaps.
