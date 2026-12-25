<p align="center">
  <strong>English</strong> · <a href="README.ru.md">Русский</a>
</p>

<h1 align="center">
  <img src="docs/assets/axioven.svg" width="100%" alt="Axioven"/>
</h1>

<p align="center">
  <a href="https://github.com/ktoyou/axioven/releases/tag/v1.2.0"><strong>Download v1.2.0</strong></a> &nbsp;·&nbsp;
  <a href="docs/reference/installation.md">Install</a> &nbsp;·&nbsp;
  <a href="docs/reference/walkthroughs.md">Walkthroughs</a> &nbsp;·&nbsp;
  <a href="examples">Examples</a> &nbsp;·&nbsp;
  <a href="docs/reference/cli.md">CLI</a> &nbsp;·&nbsp;
  <a href="LICENSE">MIT</a>
</p>

**Axioven is a specification-first programming language.** Write a contract describing what an operation must do, then implement it yourself or ask an AI agent. Axioven checks the types and permissions before execution and the actual results at runtime. An optional solver can prove supported properties.

## When one cent matters

The sender has **100.00**. The recipient has **9.50** and a balance limit of **10.00**. A transfer may reach the limit exactly. If it would exceed the limit, both balances must stay unchanged.

| Transfer | Decision | Sender | Recipient |
| ---: | :--- | ---: | ---: |
| 0.50 | Accepted | 99.50 | 10.00 |
| 0.51 | Rejected · `CreditLimitExceeded` | 100.00 | 9.50 |

Here is what the [transfer contract](examples/rejections/specs/transfer.spec.axv) requires on success. Its last line says that every unit leaving one account must arrive in the other.

```text
    success
        sender.balance decreases by amount
        receiver.balance increases by amount
    guarantees
        sender.id remains unchanged
        receiver.id remains unchanged
        receipt.receiver.balance must not exceed limit
        sender.balance - receipt.sender.balance = receipt.receiver.balance - receiver.balance
```

The project defines [`Money`, `Account` and `Receipt`](examples/rejections/specs/accounts.spec.axv). The [implementation](examples/rejections/src/transfer.axv) computes the new balances. The contract checks them. The example uses immutable account snapshots and moves no real funds.

## Run the example

[macOS arm64](https://github.com/ktoyou/axioven/releases/download/v1.2.0/axioven-1.2.0-macos-arm64.tar.gz) · [Linux x86_64](https://github.com/ktoyou/axioven/releases/download/v1.2.0/axioven-1.2.0-linux-x86_64.tar.gz) · [VS Code](https://github.com/ktoyou/axioven/releases/download/v1.2.0/axioven-1.2.0.vsix) · [SHA256SUMS](https://github.com/ktoyou/axioven/releases/download/v1.2.0/SHA256SUMS)

[Verify and unpack the archive](docs/reference/installation.md). In the extracted directory, run `export PATH="$PWD/bin:$PATH"`. If you already have the CLI on your path, you can also start from the repository root. This example runs locally without a server, a solver or an AI account.

```sh
cd examples/rejections
axioven check --with-markdown
axioven test
axioven invoke Transfer <<'JSON'
{
  "sender":   {"id": 1, "balance": "100.00"},
  "receiver": {"id": 2, "balance": "9.50"},
  "amount": "0.50",
  "limit": "10.00"
}
JSON
```

All six cases should pass. The JSON reply contains `"status":"Accepted"` and the two new balances. Repeat just the `invoke` block with `"amount": "0.51"` to get `TransferError.CreditLimitExceeded`. A rejection is an expected decision. A broken guarantee is a runtime fault.

**To start your own project**, run these commands in a fresh directory. The starter prints `Hello, Axioven!`.

```sh
axioven new hello
cd hello
axioven run
```

## What does a passing check mean?

| Command | What it tells you |
| --- | --- |
| `axioven check` | The declarations and implementations agree on signatures, types and allowed effects. |
| `axioven run` | The program ran through `main` and checked the contracts it reached. |
| `axioven test` | The declared cases produced the expected outcomes. |
| `axioven verify` | The report distinguishes proved requirements, reproduced violations and missing evidence. |

With [Z3 installed](docs/reference/installation.md#optional-capabilities), run this in `examples/rejections` to check the contract across the supported input domain.

```sh
axioven verify --solver z3 --strict
```

The example reports **Proven**. Z3 proves 15 obligations and leaves none open. Strict mode fails on `Unknown` as well as `Violated`. For a useful counterexample, [payments](examples/payments) passes all nine tests, yet the solver finds a balance that overflows. See the [proof scope and results](docs/reference/readiness.md).

## From requirements to running code

| File | Who writes it and what it does |
| --- | --- |
| [`transfer.spec.md`](examples/rejections/specs/transfer.spec.md) | Optionally describe purpose, behavior, logic and acceptance criteria in English or Russian. |
| [`transfer.spec.axv`](examples/rejections/specs/transfer.spec.axv) | The owner defines the executable rules, rejection order and guarantees. |
| [`transfer.axv`](examples/rejections/src/transfer.axv) | A developer or agent implements the operation. |
| [`cases.spec.axv`](examples/rejections/specs/cases.spec.axv) | Executable examples capture the boundary cases that matter. |

Start a [Markdown draft](docs/reference/markdown.md) with `axioven spec init transfer`. After filling in all four sections, use `axioven spec check` and export a local translation task with `axioven spec translate transfer --prompt`. The [translation workflow](docs/reference/translation.md) lets an agent propose a contract. Only explicit owner approval writes the reviewed file. Prose alone supplies no proof.

## Explore Axioven

- **Language** · [Types and contracts](specs/1.0/language.md) · [Domain concepts](examples/verified/specs/account.spec.axv) · [Payment states](examples/lifecycle) · [Batch processing](examples/batch)
- **Developer tools** · [VS Code and debugger](editors/vscode/README.md) · [Agent commands](docs/reference/agent.md) · [Read-only MCP server](docs/reference/agent.md#connect-an-mcp-client)
- **Build and integrate** · [Native and WASI targets](docs/reference/cli.md#building-a-command) · [C interface](specs/runtime/ffi.md) · [JSON and HTTP](docs/reference/application.md)
- **REST API · 1.3 development** · [Build and run a local API](docs/reference/rest.md) · [Task collection and uploads](examples/rest/rest.axv)
- **Web** · [Cookies, login and redirects](docs/reference/web.md) · [Runnable routes](examples/web/web.axv)
- **Distributed systems** · [SQLite ledger](docs/reference/application.md#persistent-transfers) · [Kafka and RabbitMQ](docs/reference/distributed.md#kafka-and-rabbitmq) · [Saga compensation](docs/reference/distributed.md#compensate-a-checkout)

Run trusted projects only. The interpreter has no sandbox or execution time limit. The local web example supports sessions. The JSON and RPC demo servers have no authentication. Read the [security review](docs/reference/security.md) before deploying.

## Contribute

[![CI](https://github.com/ktoyou/axioven/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ktoyou/axioven/actions/workflows/ci.yml)

[Build and test](CONTRIBUTING.md) · [Compatibility](specs/1.0/compatibility.md) · [Upgrade guide](docs/reference/migration.md) · [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md)
