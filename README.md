# Axioven
**Specify. Implement. Verify.**

A general-purpose, specification-first programming language designed for human-governed, AI-assisted software engineering.

The owner defines the contract. Humans or agents supply implementations. The compiler checks signatures, types and effects. The interpreter checks predicates on executed calls. Formal proof remains unknown.

## Try the 0.1 development build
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
