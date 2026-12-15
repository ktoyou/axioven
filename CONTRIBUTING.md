# Contributions
Follow AGENTS.md. Link the requirement ID in each change, include a failing case and a successful case, and review diagnostic changes as API changes. Request owner review for specification edits. Branch protection and required owner checks remain deployment tasks.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
node --test tools/editor.test.mjs tools/debug.test.mjs
npm ci --prefix editors/vscode --ignore-scripts
node --check editors/vscode/extension.cjs
node --test tools/vscode.test.mjs
for marker in examples/*/axioven.toml; do
    (cd "$(dirname "$marker")" && ../../target/debug/axioven fmt --check) || exit 1
done
```

Unix integration tests compile and run independent C11 clients with cc and pthreads. The optional target and solver checks in CI require Node with WASI Preview 1 support and Z3 on PATH.

```sh
rustup target add wasm32-wasip1
cargo test --workspace wasm_ -- --ignored
cargo test --workspace z3_ -- --ignored
```

For editor changes run the [isolated VS Code integration test](editors/vscode/README.md#development). Its workspace contains only the copied bank manifest, contract and two implementation files. The temporary profile uses separate settings and extensions. Test the packaged artifact with the release CLI before distribution.
