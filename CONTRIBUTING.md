# Contributions
Follow AGENTS.md. Link the requirement ID in each change, include a failing case and a successful case, and review diagnostic changes as API changes. Request owner review for specification edits. Branch protection and required owner checks remain deployment tasks.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
node --test tools/compatibility.test.mjs tools/limits.test.mjs tools/readme.test.mjs
cargo build --locked -p axioven-sqlite --example ledger -p axioven-rpc --example rpc_call
cargo run --locked -p axioven-sqlite --example checkout
node --test tools/application.test.mjs tools/web.test.mjs tools/rest.test.mjs
node --test tools/editor.test.mjs tools/debug.test.mjs tools/mcp.test.mjs
npm ci --prefix editors/vscode --ignore-scripts
node --check editors/vscode/extension.cjs
node --test tools/vscode.test.mjs
for marker in examples/*/axioven.toml; do
    (cd "$(dirname "$marker")" && ../../target/debug/axioven fmt --check) || exit 1
done
```

The [language and compatibility contract](specs/1.0/compatibility.md) has a [frozen 0.9 corpus](conformance/v1/baseline.json). Set AXIOVEN_BIN to an installed executable to run the same checks from this checkout. Keep earlier expected behavior under owner review. Never regenerate the baseline with the compiler under test.

Unix integration tests compile and run independent C11 clients with cc and pthreads. The optional target and solver checks in CI require Node with WASI Preview 1 support and Z3 on PATH.

Application tests need temporary loopback sockets. The Rust suite exercises framing, shutdown, timeouts, admission limits and storage rollback. The Node suite runs the CLI, ledger and RPC client as separate processes. It reopens a temporary SQLite file across gRPC, WebSocket and HTTP. For optimized builds, build the CLI and both host examples with `--release` and run `AXIOVEN_PROFILE=release node --test tools/application.test.mjs tools/web.test.mjs`. The workspace builds both sides of the [gRPC service](crates/axioven-rpc/proto/application.proto) from the schema using protox. No system protoc installation is needed.

```sh
rustup target add wasm32-wasip1
cargo test --workspace wasm_ -- --ignored
cargo test --workspace z3_ -- --ignored
python3 -B tools/test_benchmark.py
python3 -B tools/benchmark.py --smoke --binary target/debug/axioven
```

Use Python 3.9 or later on macOS or Linux for the [performance checks](docs/reference/performance.md). Only optimized runs on matching hosts qualify for release comparisons.

For editor changes run the [isolated VS Code integration test](editors/vscode/README.md#development). Its workspace contains only the copied bank manifest, contract and two implementation files. The temporary profile uses separate settings and extensions. Test the packaged artifact with the release CLI before distribution.

For distribution run the [release procedure](docs/reference/releasing.md). The distribution build remaps local source paths before archiving. Keep the ordinary workspace build for development and host examples.

## Message delivery

Workspace tests use librdkafka's local protocol cluster and require loopback access. Building the bundled native client needs a C toolchain and make. The separate brokers CI job starts disposable Apache Kafka and RabbitMQ containers. To reproduce it, configure AXIOVEN_KAFKA and AXIOVEN_AMQP for isolated test services with topic and queue creation enabled. The tests create uniquely named resources. Use the same command as CI.

```sh
cargo test --locked -p axioven-brokers --features live-tests --test brokers live_ -- --nocapture
```
