# Upgrading to Axioven 1.3

## From 1.2 to 1.3

Install the matching [1.3.0 CLI and VSIX](installation.md). The language and report versions remain at 1. Existing programs, JSON hosts, browser sessions and RPC commands keep their interfaces. The new [REST profile](rest.md) reads rest.axv only when invoked. Check a project with `axioven rest check` before serving it. REST has no browser login or user authentication.

To roll back, stop the REST process, back up any SQLite file, remove REST commands from automation and restore the [1.2.0 downloads](https://github.com/ktoyou/axioven/releases/tag/v1.2.0). In-memory collections disappear at shutdown. The previous release cannot serve these collections. Reverting the CLI does not reverse database changes.

## From 1.1 to 1.2

Install the matching 1.2.0 CLI and optional VSIX. The language and JSON report versions remain at 1. Existing programs, `serve`, gRPC and WebSocket hosts keep their behavior. The [browser host](web.md) only reads web.axv when you invoke `web check` or `web serve`. Use both the ordinary project checks and `web check` for a web application.

To roll back, stop the web process, restore the [1.1.0 CLI and VSIX](https://github.com/ktoyou/axioven/releases/tag/v1.1.0) and remove web commands from automation. Stopping the process invalidates sessions. Keep private user files outside the checkout. The older JSON host provides no cookie authentication.

## From 1.0 to 1.1

Install the matching 1.1 CLI and optional VSIX. No source, manifest or protocol migration is needed. The executable version changes to 1.1.0. The language and JSON report versions stay at 1. The new [Markdown workflow](markdown.md) is optional. Ordinary project checks ignore Markdown. Only an explicit `spec translate NAME --agent codex` starts a model session.

To roll back, restore the [1.0.0 binaries](https://github.com/ktoyou/axioven/releases/tag/v1.0.0) and remove any new CLI flags from automation. Markdown can remain in the project. An approved formal contract is an ordinary source change. Review its history separately before reverting it.

## From 0.9

Keep a clean checkout, the previous executable and the previous solver version. Build or install the new CLI in a separate directory. A compatible project needs no manifest or source conversion. The empty project marker and named local packages both remain valid. Money, Account and similar terms remain declarations in your project.

## Before changing CI

From a project directory, set OLD and NEW to absolute executable paths. Check the same source revision with both. This example leaves your project unchanged.

```sh
"$OLD" --version
"$NEW" --version --format json
"$OLD" check --format json
"$NEW" check --format json
"$OLD" doc --format json
"$NEW" doc --format json
"$NEW" agent diagnostics
```

Check languageVersion and reportVersion before consuming JSON. Compare public names and signatures, requirement identities, declared tests, package edges and diagnostic codes. Ignore additional object keys and prose differences. Source locations count UTF-8 bytes and one-based Unicode scalar columns. Each command reports its own outcome. Version 0.9 supports the plain version command.

## Recheck application behavior

1. Run `axioven test --format json` when cases exist. An empty suite returns exit 1. Compare individual outcomes, output and first failures with 0.9. Only run code you trust.
2. Run `axioven audit --solver z3 --strict` with the same Z3 version as before. Investigate missing evidence and replayed violations separately. An offline strict failure is expected when obligations need a solver. A test observation cannot replace a proof.
3. Rebuild generated artifacts from source. Keep a C header with its own library. Compare the supported target's output and diagnostics with the interpreter. E6001 identifies an unsupported operation.
4. Point editor and MCP clients at the new absolute executable. Keep the project directory and trust policy unchanged. Clear cached graph digests and load context before sending a proposal.

If results diverge, save the two versions, command, status, code, location and a minimal redacted source example. Switch the client back to the previous executable while investigating. Retain the original tests and specification. Do not retry a state-changing host call merely to compare versions. Use disposable storage for adapter checks.

The [compatibility contract](../../specs/1.0/compatibility.md) defines the guarantees. The [frozen corpus](../../conformance/v1/baseline.json) and [tests](../../tools/compatibility.test.mjs) exercise this migration from the repository root.
