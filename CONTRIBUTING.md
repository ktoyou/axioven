# Contributions
Follow AGENTS.md. Link the requirement ID in each change, include a failing case and a successful case, and review diagnostic changes as API changes. Request owner review for specification edits. Branch protection and required owner checks remain deployment tasks.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
node --test tools/editor.test.mjs tools/debug.test.mjs
```

Unix integration tests compile and run independent C11 clients with cc and pthreads. The optional target and solver checks in CI require Node with WASI Preview 1 support and Z3 on PATH.

```sh
rustup target add wasm32-wasip1
cargo test --workspace wasm_ -- --ignored
cargo test --workspace z3_ -- --ignored
```
