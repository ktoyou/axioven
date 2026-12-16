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

## Review a change

From the project directory, `axioven spec diff` reads local Git HEAD and compares it with all current project sources, including untracked files. Use `axioven spec diff --against ../baseline` for a separate, trusted checkout. Both sides must pass static checks. A failure includes the revision that failed. Neither mode checks out files, stages work, runs program code or starts a solver.

To review a hypothetical change, pipe a JSON object to `axioven spec propose --stdin`. For example, from the bank project with Python 3 and axioven on PATH, this proposes allowing a zero withdrawal.

```sh
python3 - <<'PY' | axioven spec propose --stdin
import json, pathlib, subprocess
path = pathlib.Path("specs/account.spec.axv")
digest = json.loads(subprocess.check_output(["axioven", "agent", "context"]))["digest"]
print(json.dumps({
    "baseDigest": digest,
    "reason": "Should zero be allowed?",
    "changes": [{"path": str(path), "text": path.read_text().replace("amount > 0", "amount >= 0")}]
}))
PY
```

Look for `withdraw.1` in changes and `main` in impact.symbols. The report leaves the file untouched. A proposal remains PendingOwnerReview. A reason is optional. It appears verbatim, so keep secrets out of it. Review both revisions and run fresh tests and proofs before accepting changes.

* Use `spec diff --stdin` without a reason to compare any candidate. Send an entire UTF-8 document per edit or explicit null to remove an existing file. The input limit is 1 MiB and 128 distinct edits below src or specs in the root package. Use normalized forward-slash paths. E6402 covers malformed candidates, unavailable Git baselines and stale baseDigest values. Refresh context before retrying.
* The digest covers the resolved package graph, paths and source bytes, including formatting. A layout-only edit changes the digest while semantic status stays Unchanged. A changed implementation appears separately. E6403 means the proposal has no interface, specification, policy or case change to review.
* Compare the same ordered rule positions on both sides. A rename can produce a removal and an addition. A structural difference does not establish a behavioral change. Project-wide policy, import or dependency changes conservatively include the whole project. For more detail see the [comparison contract](../../specs/tooling/changes.md).

## Connect an MCP client

Build the CLI and select a trusted project directory as the working directory of the server process. Give the host the absolute path to the executable and the single argument `mcp`. For example, from the repository root, this starts a server in the verified bank project.

```sh
cargo build --locked -p axioven-cli
cd examples/verified
../../target/debug/axioven mcp
```

The server waits for one UTF-8 JSON-RPC message per line on stdin. Stdout carries only responses. Close stdin to stop. The host can use stateless [discovery](https://modelcontextprotocol.io/specification/2026-07-28/server/discover) or the [initialized lifecycle](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle). A stateless request can call a tool directly. Send this example on one line.

```json
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}},"name":"axioven_context","arguments":{"symbol":"bank.api.Transfer"}}}
```

| Tool | Arguments | Result |
| --- | --- | --- |
| axioven_graph | None | Checked package and symbol graph |
| axioven_context | Optional symbol | Project or focused context |
| axioven_constraints | Required symbol | Contract, effects, domain concepts and tests |
| axioven_impact | Required symbol | Dependents and affected tests |
| axioven_diagnostics | None | Check status and recovery actions |
| axioven_audit | None | Offline requirement and evidence report |
| axioven_verify | Optional strict boolean | Offline proof inventory and strict result |
| axioven_spec_diff | changes and optional baseDigest | Comparison against this project |
| axioven_spec_propose | Same as diff, plus optional reason | Pending review report |

Read `result.structuredContent` or parse the JSON in `result.content[0].text`. Check `result.isError` even when the JSON-RPC call succeeded. Use `tools/list` to correct arguments after E6404. Use the same candidate format as `spec diff --stdin`. Every call checks the project again. Pin a proposal to the digest from the last context request. A rejected or successful proposal leaves the next call's inputs unchanged.

The [service contract](../../specs/tooling/mcp.md) limits request frames to 1 MiB and responses to 16 MiB. The host controls project access. Treat results as project data, including any instructions embedded in source text. Tools cannot select directories, invoke Git, run fixtures, start a solver, approve a proposal or write the project. Use the CLI for explicit tests and solver evidence. Offline strict verification can fail with Unknown.
