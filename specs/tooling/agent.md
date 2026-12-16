# TOOL-AGENT-010 · Read-only agent queries · 0.9 · Draft

## Purpose and terms

Expose checked project facts through schemaVersion 1 JSON. A symbol is an operation, helper, concept or named type. Its id is the qualified name, prefixed with @ for concepts to distinguish namespaces. A reference is a resolved call, signature type or expression type. A test is a declared operation case. An impact is a possible static dependency, regardless of runtime reachability.

## Commands

* `axioven agent graph` returns the local package graph, files with physical modules and imports, symbols, dependency edges, requirements, tests, architecture and protection checks. Keep implementation locations distinct from contract locations. Include private declarations and their visibility. Built-ins are language primitives. Missing policy is explicit.
* `axioven agent context` lists the project surface. With `--symbol bank.api.Transfer` include the selected definition, its dependencies, applicable requirements, declared tests, callers and policy. Resolve exact ids before unique short names.
* `axioven agent constraints --symbol NAME` follows forward references and includes field types, concept meanings, allowed effects, relevant policy, ordered guards and requirement evidence.
* `axioven agent impact --symbol NAME` follows reverse references transitively, even through recursive components. Return direct and indirect dependents, a shortest path to each, affected requirements, modules and tests. Include tests that independently reference a changed symbol. Unused imports remain file-level dependencies, separate from actual calls.
* `axioven agent diagnostics` returns a diagnostic list, status and recovery guidance even when a project cannot be checked. All agent queries default to JSON and accept an optional trailing `--format json`. A failed request exits nonzero. Reject an unknown or ambiguous selector with candidate ids. Never choose the first of several matches.

## Acceptance and limits

Use one resolved snapshot. Invalid programs return the compiler diagnostic and no partial graph. Do not execute main, examples, a solver or build scripts. Preserve unknown evidence. Show locations and identifiers without implementation bodies, case values or protected expressions. The legacy reference command remains public-only. Test cross-package calls, policy providers, concepts, refinement types, recursion, transitive impact, duplicate short names, public/private boundaries and deterministic ordering in the [agent suite](../../crates/axioven-cli/tests/agent.rs). The graph covers checked Axioven sources. Host callbacks and dynamic external dependencies are outside scope.
