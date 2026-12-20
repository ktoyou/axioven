# Axioven
**Specify. Implement. Verify.**

A general-purpose, specification-first programming language designed for human-governed, AI-assisted software engineering.

The owner defines the contract. Humans or agents supply implementations. The compiler checks signatures, types and effects. The interpreter checks predicates on executed calls. An optional solver checks scalar contracts, numeric refinements, immutable records and calls on supported paths.

## Axioven 1.0.0

[Download 1.0.0](https://github.com/ktoyou/axioven/releases/tag/v1.0.0) · [Install](docs/reference/installation.md) · [Language](specs/1.0/language.md) · [CLI](docs/reference/cli.md) · [Upgrade from 0.9](docs/reference/migration.md)

The [1.x compatibility contract](specs/1.0/compatibility.md) preserves existing projects, source semantics, public commands, error identities and JSON v1. The release includes a CLI for macOS arm64 and Linux x86_64 and an optional VS Code extension. See the [release notes](CHANGELOG.md) for changes and input limits.

With the CLI on PATH, try a project in a new directory.

```sh
axioven --version
axioven new hello
cd hello
axioven check
axioven run
```

The program prints `Hello, Axioven!`. For a domain example, open the [verified bank](examples/verified). The project defines [Money, Account and CanWithdraw](examples/verified/specs/account.spec.axv), then uses those terms in a [transfer contract](examples/verified/specs/transfer.spec.axv). Run `axioven test` from its project directory. With Z3 installed, `axioven verify --solver z3 --strict` checks 19 obligations.

Before deploying, read the [readiness criteria and known proof gaps](docs/reference/readiness.md), [security review](docs/reference/security.md) and [performance data](docs/reference/performance.md). The local service examples have no external authentication.

## Optional Markdown specifications · unreleased

Describe the purpose, behavior, logic and acceptance criteria in a [human-readable specification](docs/reference/markdown.md). From a project directory, create a draft with `axioven spec init transfer` or `axioven spec init transfer --lang ru`. Fill in the four sections and run `axioven spec check`. Use `axioven check --with-markdown` to check the code and document structure together.

Compare the [Russian description](examples/rejections/specs/transfer.spec.md) with its [formal contract](examples/rejections/specs/transfer.spec.axv). Markdown is optional and contributes no proof obligations.

To [translate a draft](docs/reference/translation.md) with an authenticated Codex CLI, run `axioven spec translate transfer --agent codex > review.json`. This sends the document and its existing companion to the agent. Inspect the proposal with `axioven spec review transfer < review.json`. The project changes only on a separate owner approval. You can also exchange JSON with another agent using `--prompt` and `--stdin`.

## Agent tools

Use the [agent guide](docs/reference/agent.md) to inspect checked project data without running the application. In the verified bank example, `axioven agent context --symbol bank.api.Transfer` shows the contract and implementation sites, domain types, effects and linked tests. `axioven agent impact --symbol bank.api.Withdraw` explains why a withdrawal change can affect transfers.

Run these commands from the repository root to inspect a bank transfer and trace the checks reached by its test cases.

```sh
cargo build --locked -p axioven-cli
cd examples/verified
../../target/debug/axioven agent constraints --symbol bank.api.Transfer
../../target/debug/axioven audit --tests
../../target/debug/axioven spec diff
```

The [audit](docs/reference/agent.md#audit-a-requirement) separates observed checks from solver evidence. [Compare a candidate](docs/reference/agent.md#review-a-change) against the current project with `axioven spec propose --stdin`. The report leaves approval to the owner and keeps files unchanged. [Connect an MCP client](docs/reference/agent.md#connect-an-mcp-client) to `axioven mcp` for the same read-only queries and in-memory review. Tests and external proofs require explicit CLI commands.

## Distributed systems

The [distributed systems guide](docs/reference/distributed.md) walks through a transfer from request to receipt. Start the SQLite ledger on HTTP, gRPC or WebSocket. [Retry through another transport](docs/reference/distributed.md#retry-through-another-transport) after losing a reply. The original account changes, keyed decision and outgoing event share one local commit.

Relay that event through [Kafka or RabbitMQ](docs/reference/distributed.md#kafka-and-rabbitmq) and trace it into a second database. Consumers suppress duplicate effects within one inbox transaction. A lost acknowledgement can cause another delivery. The demo hosts are local and unauthenticated.

Try a [checkout that compensates a failed order](docs/reference/distributed.md#compensate-a-checkout) without starting a broker.

```sh
cargo run --locked -p axioven-sqlite --example checkout
```

The order fails after inventory reservation and payment. The coordinator requests a refund, then releases the reservation. The example verifies both records after compensation. The [fault tests](crates/axioven-sqlite/tests/delivery.rs) also exercise process death, duplicate events and lost confirmations.

## Application framework

Invoke a public pure contract with JSON. The interpreter checks the input, constructors, preconditions, rejection guards and result. See the [application guide](docs/reference/application.md) for a bank transfer with exact decimals.

```sh
cargo build --workspace
cd examples/bank
echo '{"balance":100,"amount":20}' | ../../target/debug/axioven invoke withdraw
```

From the bank directory, run `../../target/debug/axioven serve 127.0.0.1:8080 withdraw`. POST the same JSON to `/withdraw` or read `/openapi.json`. Ctrl-C drains started work. The CLI serves immutable requests. The [SQLite ledger](docs/reference/application.md#persistent-transfers) demonstrates atomic updates, host-supplied values and concurrent HTTP requests against persistent accounts. Both servers are local development tools without authentication.

## Editor tools

The [VS Code extension](editors/vscode/README.md) connects diagnostics, formatting, public symbols and debugging to a single local CLI. Install the matching CLI and use a trusted project folder. Open the bank example and set a breakpoint on the second postcondition of withdraw. The Locals view shows the checked inputs and result before the application prints 80.

Use `axioven lsp` as a stdio language server for .axv and .spec.axv files. It checks unsaved documents together with the rest of the project. Errors point to the original source and related declarations. See [editor setup](docs/reference/cli.md#editor-diagnostics).

Run `axioven fmt --check` to preview changed paths and `axioven fmt` to format a valid project. Editor formatting uses the same [source-preserving rules](specs/tooling/format.md).

Run `axioven doc` to generate a Markdown reference or `axioven doc --format json` for the public declaration index. The editor uses the same index for document symbols. In the [verified project](examples/verified/specs/account.spec.axv), look for Money, Account and CanWithdraw to see how values, entities and concepts are defined.

Use `axioven debug` as a [debug adapter](docs/reference/cli.md#debugging) to step from a caller into preconditions, inspect the implementation and stop on a postcondition before it checks the result.

## Local packages

The [wallet project](examples/packages) imports an operation from its [ledger package](examples/packages/packages/ledger/specs/available.spec.axv). From the repository root, inspect the graph and run the checked application.

```sh
cargo build --workspace
cd examples/packages
../../target/debug/axioven package list
../../target/debug/axioven run
```

The wallet prints `80`. Use `axioven package add DIR` and `axioven package remove NAME` to manage direct path dependencies. Read the [package rules](docs/reference/cli.md#local-packages) for isolation and path limits.

## Standalone commands

The [scalar instruction set](specs/compiler/executable-ir.md) makes evaluation order, runtime guards and early exits explicit. Compare the original bank withdrawal through the default interpreter and the lowered instructions.

```sh
cargo build --workspace
cd examples/bank
../../target/debug/axioven run
../../target/debug/axioven run --engine ir
```

Both print `80`. Replacing subtraction with addition violates the same postcondition in both engines. Lowering rejects unsupported reachable operations with E6001. The default interpreter still covers the full implemented language.

From the same bank directory, build a host executable and a WASI Preview 1 command.

```sh
../../target/debug/axioven build
./target/axioven/app
rustup target add wasm32-wasip1
../../target/debug/axioven build --target wasm
node --no-warnings ../../tools/run-wasm.mjs target/axioven/app.wasm
```

Both standalone commands print `80`. The [backend](docs/adr/0022.md) uses rustc at build time. The native command can run without the project, compiler or solver. The WebAssembly command needs a WASI host. The included launcher uses Node 22 or later. [Build options](docs/reference/cli.md#building-a-command) describe output paths and error handling. Runtime checks remain active regardless of solver results.

## Calling a contract from C

The [C client](examples/bank/client.c) calls the same withdrawal three times. From the bank directory on macOS or Linux, choose a fresh output directory and use a C11 compiler.

```sh
../../target/debug/axioven build --target c-lib --export withdraw --output bank-ffi
cc -std=c11 -I bank-ffi client.c -L bank-ffi -laxioven \
  -Wl,-rpath,"$PWD/bank-ffi" -o bank-ffi/client
./bank-ffi/client
```

The first call returns 80. The second returns status 4101 at `specs/account.spec.axv:3:14` because 200 exceeds the balance. The client continues and the third call returns 75. [ABI v1](specs/runtime/ffi.md) supports a single pure operation per library with Int and Bool inputs and an Int, Bool or Unit result.

## Checking project architecture

The [banking policy](examples/verified/specs/architecture.spec.axv) groups five modules into layers. Only the application can write to the console. It selects the ledger as the provider of both operations. The contracts depend on the domain alone.

```text
    layer Contracts
        modules bank.api
        dependencies Domain
        effects none

    composition root app
        bind bank.api.Withdraw to bank.ledger
        bind bank.api.Transfer to bank.ledger
```

Run the [verified transfer](#verifying-a-bank-transfer) and inspect `axioven check --format json`. The architecture object includes module assignments, direct edges, permissions and binding locations. The compiler checks every reachable module against the original layer's permissions. A forbidden dependency reports the full path and the rule that disallows it. See [architecture rules](specs/language/architecture.md). Projects can omit this policy.

## Protecting a request field

The [request specification](examples/protected/specs/request.spec.axv) marks the key as opaque. The [application](examples/protected/src/main.axv) passes the whole request through a generic helper and prints its public ID.

```text
pub entity Request
    fields
        id: Int
        key: Secret<String>
```

In the example, `protect("fixture-only")` seals a dummy value. Printing the request or comparing its key fails static checking with E3101. Printing `request.id` yields 42. A [protected value](specs/language/secrets.md) has no unwrap operation. Protection begins after argument evaluation and provides no storage encryption. Keep real credentials out of source files. The solver currently leaves obligations requiring a protected input Unknown.

## Delegating console output

The [request policy](examples/protected/specs/architecture.spec.axv) opts in to an explicit console writer. The composition root contains one grant.

```text
    composition root app
        grant Console.Write to main
```

The interpreter supplies the writer to main. The application passes it to a [display function](examples/protected/src/console.axv) in another module.

```text
fn main(out: ConsoleWriter) -> Unit effects [Console.Write] {
    let request = Request(42, protect("fixture-only"));
    display(out, RequestId(forward(request)));
}
```

With the grant, every print call must supply the writer. Both the layer and function must permit Console.Write. The ordinary `main()` and `print(value)` forms remain available in projects without a grant. See [console capabilities](specs/language/capabilities.md).

```sh
cargo build --workspace
cd examples/protected
../../target/debug/axioven check --format json
../../target/debug/axioven test
../../target/debug/axioven run
```

## Verifying batches

The [batch contract](examples/batch/specs/batch.spec.axv) defines which amounts are payable and requires the exact length of the initial run of payable amounts. Money and Payable are defined in this project.

```text
concept Payable
    applies to Money
    input
        limit: Money
    means
        self is positive
        self must not exceed limit

// In the guarantees of ReadyCount
count is the number of leading amounts satisfying Payable(limit)
```

For `[5.00, 10.00, 10.01, 1.00]` at a limit of `10.00`, the result is 2. The third amount blocks the rest of the batch. The [implementation](examples/batch/src/batch.axv) uses a loop to find this position.

```text
for amount at i in amounts
    invariant i >= 0
    invariant i <= len(amounts)
    invariant limit != 0 || i == 0
{
    if amount == 0 || amount > limit {
        return i;
    }
}
```

The interpreter checks each invariant on entry, after each completed iteration and at normal exhaustion. The [contract](examples/batch/specs/batch.spec.axv) bounds the result and requires zero when the limit is zero. The [cases](examples/batch/specs/cases.spec.axv) exercise an empty batch, exact limit, excess amount, zero amount and zero limit.

With Z3 on PATH, run from the repository root

```sh
cargo build --workspace
cd examples/batch
../../target/debug/axioven test
../../target/debug/axioven verify --solver z3 --strict
../../target/debug/axioven run
```

All ten obligations pass. The program prints `2`. Returning zero unconditionally meets the bounds but violates the exact count. Changing the second invariant to `i < len(amounts)` fails at exhaustion, including on an empty list. See [checked iteration](specs/language/iteration.md) and [the scope of the proof](docs/reference/cli.md).

## Verifying payment states

The [payment specification](examples/lifecycle/specs/payment.spec.axv) declares the states, legal moves and the business meaning of readiness for settlement.

```text
lifecycle Payment
    initial
        Submitted
    transitions
        Submitted -> Approved
        Submitted -> Declined
        Approved -> Settled
    terminal
        Settled
        Declined

concept ReadyForSettlement
    applies to Payment
    means
        self is in state Approved
```

The Settle operation rejects `when payment is not ReadyForSettlement`. Its success clause requires `updated is in state Settled`. The [implementation](examples/lifecycle/src/payment.axv) takes a single checked step. This keeps the original payment available for comparison.

With a trusted Z3 executable on PATH, run from the repository root

```sh
cargo build --workspace
cd examples/lifecycle
../../target/debug/axioven test
../../target/debug/axioven verify --solver z3 --strict
../../target/debug/axioven run
```

The [eight cases](examples/lifecycle/specs/cases.spec.axv) include duplicate settlement and an attempt to skip approval. Strict verification proves 13 obligations. Three establish safety at the transition expressions. Three more establish that each declared edge has a feasible use. The other seven cover operation outcomes. Each proof considers valid inputs to the operation, including states the sample caller never passes.

Changing the guard to reject only settled payments lets a submitted or declined payment reach settlement. Verification then reproduces R4201 even though every declared edge still has a witness. See [the proof scope](specs/compiler/verification.md) and [the CLI report](docs/reference/cli.md).

## Verifying rejections

The [rejection contract](examples/rejections/specs/transfer.spec.axv) checks the receiver's current balance before subtracting it from the limit. The second guard is safe only when the first is false.

```text
        when receiver.balance > limit
            AlreadyAboveLimit
        when amount > limit - receiver.balance
            CreditLimitExceeded
    failure
        sender remains unchanged
        receiver remains unchanged
        sender satisfies TransferBlocked(receiver, amount, limit)
```

The [domain definition](examples/rejections/specs/accounts.spec.axv) gives an independent condition for blocking a transfer. Changing the last comparison to `>=` would incorrectly reject a valid credit filling the last cent of capacity. The verifier reproduces that failure as R4104. Reversing the guards can violate the nonnegative Money constraint and trap with R4105.

With a trusted Z3 executable on PATH, run from the repository root

```sh
cargo build --workspace
cd examples/rejections
../../target/debug/axioven test
../../target/debug/axioven verify --solver z3 --strict
../../target/debug/axioven run
```

The [six cases](examples/rejections/specs/cases.spec.axv) cover five rejection reasons and one successful credit. Strict verification discharges 15 proof obligations. The two unchanged inputs have separate static evidence. Each guard has a replayed input that selects it first. A guard hidden by earlier conditions stays Unknown. The application prints `TransferError.CreditLimitExceeded`.

## Verifying a bank transfer

The [account specification](examples/verified/specs/account.spec.axv) defines Money, Account and CanWithdraw. The [transfer contract](examples/verified/specs/transfer.spec.axv) uses them to preserve a reserve and prevent overflow on credit.

```text
    rules
        sender.id != receiver.id
        sender satisfies CanWithdraw(amount)
        receiver.balance must not exceed receiverLimit
        amount must not exceed receiverLimit - receiver.balance
    success
        sender.balance decreases by amount
        receiver.balance increases by amount
```

The [caller](examples/verified/src/client.axv) checks the available capacity before calling Transfer. The [ledger](examples/verified/src/transfer.axv) delegates the debit to Withdraw. Conservation compares the debit and credit directly because adding the two balances can itself overflow.

With a trusted Z3 executable on PATH, run from the repository root

```sh
cargo build --workspace
cd examples/verified
../../target/debug/axioven check
../../target/debug/axioven test
../../target/debug/axioven verify --solver z3 --strict
../../target/debug/axioven run
```

The solver discharges 19 obligations, including caller preconditions, postconditions, entity invariants and numeric constraints. The two executable cases cover the exact reserve and the last cent of receiver capacity. The application also demonstrates a blocked credit at the maximum balance. These guarantees concern immutable snapshots. No external storage, transaction or concurrency assumption is proved.

The earlier payments and foundations examples intentionally remain regression fixtures. Their rules allow crediting 0.01 to a receiver holding 9223372036854.77. Solver verification now reports an interpreter-confirmed Decimal overflow even though the original test suites pass.

## Verifying the original withdrawal

With a trusted `z3` executable on PATH, run the [withdrawal contract](examples/bank/specs/account.spec.axv) through the solver. From the repository root run

```sh
cargo build --workspace
cd examples/bank
../../target/debug/axioven verify --solver z3 --strict
```

The two postconditions hold for every signed 64-bit input pair satisfying both preconditions. The two preconditions hold at the example's explicit call with literal arguments. These are separate proof scopes. The report retains runtime checks and lists assumptions for each exit predicate.

Changing the subtraction to addition in a scratch copy yields a replayed counterexample. For example, withdrawing 1 from 1 returns 2, violating the expected result of 0. The solver may choose other witnesses. The CLI fails on a reproduced violation. Unsupported obligations stay Unknown and fail strict mode. Plain `verify` does not use a solver.

Read [the verification scope](specs/compiler/verification.md), [backend decision](docs/adr/0012.md) and [CLI reference](docs/reference/cli.md). With Z3 installed, run the additional integration tests from the repository root using `cargo test --workspace z3_ -- --ignored`.

## 0.3 · Language Foundations

The [modular bank](examples/foundations) separates [domain concepts and payment states](examples/foundations/specs/domain.spec.axv), the [transfer contract](examples/foundations/specs/transfer.spec.axv), [cases](examples/foundations/specs/scenarios.spec.axv), ledger, queue and application. The contract imports a project-defined concept.

```text
    reject
        when amount is zero
            InvalidAmount
        when sender.id = receiver.id
            SameAccount
        when sender satisfies InsufficientBalance(amount)
            InsufficientFunds
```

Run from the repository root with stable Rust and Cargo.

```sh
cargo build --workspace
cd examples/foundations
../../target/debug/axioven check
../../target/debug/axioven test
../../target/debug/axioven run
../../target/debug/axioven verify --format json
```

Both cases pass. The program prints three lines, `1`, `settled` and `insufficient funds`. The [caller](examples/foundations/src/main.axv) matches both outcomes and checks state transitions. See [Language Foundations](specs/language/foundations.md) for visibility, generic data, exhaustive matching and lists.

## Executable transfer specification

Use stable Rust with Cargo, rustfmt and Clippy. From the repository root run the [payments example](examples/payments/specs/transfer.spec.axv).

```sh
cargo build --workspace
cd examples/payments
../../target/debug/axioven check
../../target/debug/axioven test
../../target/debug/axioven run
../../target/debug/axioven verify --format json
```

The [nine executable cases](examples/payments/specs/cases.spec.axv) cover exact cents, the entire balance and seven business rejections. The example prints 99.80, 0.30 and TransferError.InsufficientFunds. Each operation takes immutable snapshots. No external storage is involved.

```text
    reject
        when sender.balance < amount
            InsufficientFunds
    failure
        sender remains unchanged
        receiver remains unchanged
```

The first matching guard returns an operation-specific error before entering the implementation. A caller checks `paid.accepted` before using `paid.value` or `paid.error`. A violated contract still traps. See [exact amounts, outcomes and cases](specs/language/outcomes.md) and [the design trade-offs](docs/adr/0009.md).

## Try a declarative contract

The [transfer example](examples/transfer/specs/transfer.spec.axv) checks a pure operation over immutable account snapshots. Its [domain concepts](examples/transfer/specs/concepts.spec.axv) are defined by the project. The compiler parses them offline.

```text
concept SufficientFunds
    applies to Account
    input
        amount: Int
    means
        balance >= amount
```

The operation uses `sender satisfies SufficientFunds(amount)` before calling the implementation. On return, `sender.balance decreases by amount` checks the new sender in the receipt against the original input. See the [declarative grammar](specs/language/declarative.md) and [design decision](docs/adr/0008.md).

```sh
cargo build --workspace
cd examples/transfer
../../target/debug/axioven check
../../target/debug/axioven run
../../target/debug/axioven verify
```

The three lines show sender balance 800, receiver balance 700 and daily spending 300 in minor units. No database or real payments are involved. A failed rule stops execution. Strict mode reports missing proofs for rules, exit conditions and invariants.

## Run the original 0.1 syntax from the repository root
Use stable Rust with Cargo, rustfmt and Clippy.

```sh
cargo build --workspace
cd examples/bank
../../target/debug/axioven check
../../target/debug/axioven run
../../target/debug/axioven verify --format json
```

Expected stdout from run is `80`. Without a solver, strict verification rejects the bank because its predicates lack proofs.
See [grammar](specs/language/grammar.md), [status](.axioven/STATUS.md), [roadmap](ROADMAP.md) and [contribution guide](CONTRIBUTING.md).

## Start a project
From the repository root after building, add the debug binary to the current shell.

```sh
export PATH="$PWD/target/debug:$PATH"
axioven new hello
cd hello
axioven run
```

[CLI and diagnostics](docs/reference/cli.md) · [Compiler boundaries](docs/architecture/core.md) · [Requirement index](.axioven/REQUIREMENTS.md)

The core accepts trusted projects. It provides no sandbox or execution time limit. The current license is MIT pending owner confirmation.
