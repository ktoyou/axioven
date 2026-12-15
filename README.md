# Axioven
**Specify. Implement. Verify.**

A general-purpose, specification-first programming language designed for human-governed, AI-assisted software engineering.

The owner defines the contract. Humans or agents supply implementations. The compiler checks signatures, types and effects. The interpreter checks predicates on executed calls. Formal proof remains unknown.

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

Expected stdout from run is `80`. Strict verification rejects the bank because its predicates lack proofs.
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
