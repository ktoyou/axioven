# Axioven release notes

## 1.3.0 · 25 December 2026

The [REST profile](docs/reference/rest.md) adds opt-in routes, header policies, typed inputs, multipart file uploads, generated OpenAPI and transactional CRUD with optional SQLite persistence. See the [tasks example](examples/rest/rest.axv). Existing commands retain their mappings.

## 1.2.0 · 20 December 2026

Use [web routes](docs/reference/web.md) to sign in, authorize requests, set or expire cookies and redirect browsers. The [example](examples/web/web.axv) includes form and JSON login, a role check, a theme preference and CSRF-protected logout. The ordinary serve, gRPC and WebSocket commands keep their previous behavior.

Run `axioven web check` to validate routes before opening a listener. Create an account with `axioven web user` and start the host with `axioven web serve`. The listener is restricted to loopback. Restarting it revokes all sessions. The language and JSON report versions remain at 1.

## 1.1.0 · 20 December 2026

Axioven 1.1 adds optional Markdown authoring and translation. Existing projects need no changes. The language and JSON report versions remain at 1.

* Create optional [Markdown specifications](docs/reference/markdown.md) in English or Russian. Check their structure before writing code or opt in during static checking. Markdown has no effect on execution or proof results.
* [Translate a Markdown specification](docs/reference/translation.md) into a proposed formal contract with Codex or a JSON-speaking agent. Review type-checked drafts, assumptions, acceptance cases and missing implementations before explicitly accepting a revision.
* Use `spec review` to compare the original description, any existing companion and the proposed contract. Unresolved questions block approval. The separate `spec approve` command rechecks the exact revision before writing it.

The Codex adapter is opt-in and shares the selected document, companion and any explicitly included contracts with the provider. Axioven checks formal validity. The owner judges whether the translation captures the intended meaning. See the [installation guide](docs/reference/installation.md) and [upgrade notes](docs/reference/migration.md).

## 1.0.0 · 18 December 2026

Axioven 1.0 establishes the [1.x compatibility contract](specs/1.0/compatibility.md) for the specification-first language and local tools. Existing 0.9 projects retain their syntax, project markers, public commands, error identities and JSON v1 reports.

* Inspect compiler, language and report versions with `axioven --version --format json`. Compare old and new behavior with the frozen [compatibility suite](tools/compatibility.test.mjs).
* Check [resource limits](docs/reference/security.md) before upgrading very large inputs. Oversized projects, manifests and Git blobs now fail early. E1004 identifies the first token beyond the lexical budget. Editor and formatter checks apply the same project budgets.
* Download the macOS arm64 or Linux x86_64 CLI archive, the optional VSIX and SHA256SUMS from the [release](https://github.com/ktoyou/axioven/releases/tag/v1.0.0). The binary includes a versioned set of reports. Each archive includes ten example projects and a manifest of the CLI and dependency lock digests.
* See [installation](docs/reference/installation.md), [migration and rollback](docs/reference/migration.md), [performance measurements](docs/reference/performance.md) and [readiness](docs/reference/readiness.md).

Z3 is optional. Proof results depend on the modeled obligations. The foundations and payments examples intentionally exhibit violations. Protected and transfer retain unknowns. The native and WASI profiles accept a scalar subset. The demo servers are for trusted loopback use. The macOS package has no Developer ID signature or notarization.
