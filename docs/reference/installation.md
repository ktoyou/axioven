# Install Axioven 1.3.0

Download the [GitHub release](https://github.com/ktoyou/axioven/releases/tag/v1.3.0) for your machine. The CLI, editor extension and source archive are separate. A local command can check, test and run the bundled examples without downloading packages or starting a server.

| Host | Download | Verify |
| --- | --- | --- |
| macOS on Apple silicon | [macOS arm64 archive](https://github.com/ktoyou/axioven/releases/download/v1.3.0/axioven-1.3.0-macos-arm64.tar.gz) | shasum -a 256 |
| Linux on x86_64 with glibc | [Linux x86_64 archive](https://github.com/ktoyou/axioven/releases/download/v1.3.0/axioven-1.3.0-linux-x86_64.tar.gz) | sha256sum |
| VS Code on either host | [Local VSIX](https://github.com/ktoyou/axioven/releases/download/v1.3.0/axioven-1.3.0.vsix) | Same hash tool as the CLI |

Download [SHA256SUMS](https://github.com/ktoyou/axioven/releases/download/v1.3.0/SHA256SUMS) into the same empty directory as the selected archive. Verify the release origin. A checksum detects corruption, while a trusted distribution channel establishes provenance. The macOS executable has a local ad hoc signature and no Apple notarization. If your device requires a trusted publisher, use the source build under your organization's policy.

## Verify and try the archive

In the download directory, run the block for your host. Continue only if the hash tool reports OK. These commands do not change global settings.

### macOS

```sh
archive=axioven-1.3.0-macos-arm64.tar.gz
awk -v file="$archive" '$2 == file' SHA256SUMS | shasum -a 256 -c -
```

### Linux

```sh
archive=axioven-1.3.0-linux-x86_64.tar.gz
awk -v file="$archive" '$2 == file' SHA256SUMS | sha256sum --check -
```

### Both hosts

```sh
tar -xzf "$archive"
cd "${archive%.tar.gz}"
export PATH="$PWD/bin:$PATH"
axioven --version
axioven --version --format json
cd examples/verified
axioven check
axioven test
axioven run
```

The version line is `axioven 1.3.0`. Both declared cases pass. The program prints these six lines.

```text
80.25
80.25
80.00
5.25
80.00
9223372036854.77
```

Keep the extracted directory and add its absolute bin directory to your user PATH if you want to use it in later shells. Run commands in the directory containing axioven.toml. Use `axioven new hello` from an empty parent to start a new project. Enter the new hello directory and run `axioven run`.

## Build from the tagged source

Use Git, a stable Rust toolchain supporting edition 2024 and the platform C toolchain and linker. From a fresh checkout of [v1.3.0](https://github.com/ktoyou/axioven/tree/v1.3.0) run the following to install only the CLI in a new prefix.

```sh
prefix="$(mktemp -d)"
cargo install --locked --path crates/axioven-cli --root "$prefix"
"$prefix/bin/axioven" --version
```

The install command needs the locked Cargo dependencies in its cache or registry access. For distribution builds with remapped source paths, follow the [release procedure](releasing.md).

## Optional capabilities

* Try the [local REST API](rest.md) in examples/rest. Run `../../bin/axioven rest check`, then `../../bin/axioven rest serve 127.0.0.1:8080`. The example starts with an empty in-memory SQLite database.

* Try [browser login and redirects](web.md) from the extracted examples/web directory with `../../bin/axioven web check`. The example includes four executable cases. Use a disposable account on a trusted local machine.
* Try `axioven spec check` inside examples/rejections. To inspect the [translation task](translation.md) locally, run `axioven spec translate transfer --prompt --include accounts --include cases`. The online adapter requires a separately installed, authenticated Codex CLI.
* Put Z3 on PATH for `axioven verify --solver z3 --strict`. The verified bank has 19 supported proof obligations. Without a solver, a strict check with missing proofs must fail.
* Native builds invoke rustc and a linker. WebAssembly commands additionally require `rustup target add wasm32-wasip1` and a compatible WASI Preview 1 host. Use the [target profiles](../../specs/1.0/compatibility.md) to check which programs can be lowered.
* In VS Code, use **Extensions → Install from VSIX**. Point the user setting `axioven.executablePath` at the absolute executable. Open a trusted copy of the bank directory. The [editor guide](../../editors/vscode/README.md) covers debugging and breakpoints.
* To use an agent, launch `axioven mcp` in the project directory. See the [tool allowlist and example request](agent.md#connect-an-mcp-client). The host does not need an API key to perform a local static check.

For an upgrade, keep the old executable and follow the [migration guide](migration.md). To roll back, restore the previous executable path and matching extension. Preserve your projects and data. A compiler rollback cannot undo a committed host transaction.
