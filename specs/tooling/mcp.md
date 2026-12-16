# TOOL-MCP-013 · Read-only agent service · 0.9 · Draft

## Purpose and terms

Expose the checked project to Model Context Protocol clients over stdio. The host chooses the project by starting `axioven mcp` in its directory. A frame is one newline-delimited UTF-8 JSON-RPC 2.0 message. A candidate is a temporary overlay as defined by [TOOL-DIFF-012](changes.md).

## Protocol and operations

* Follow [stdio framing](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio), [versioning](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning), [discovery](https://modelcontextprotocol.io/specification/2026-07-28/server/discover) and [tool calls](https://modelcontextprotocol.io/specification/2026-07-28/server/tools). Support stateless 2026-07-28 requests with a protocol version and client capabilities in params._meta. Identify complete results and return server metadata. Report unsupported versions with -32022 and supported versions.
* Also support the [2025-11-25 lifecycle](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle) with initialize, notifications/initialized, ping, tools/list and tools/call. Accept 2025-06-18, 2025-03-26 and 2024-11-05 clients for this subset. Negotiate the latest supported legacy version for an unknown initialize version. Keep lifecycle state local to the process.
* Read frames sequentially. Limit requests to 1 MiB and serialized responses to 16 MiB. Drain oversized input, continue after bad frames and stop on EOF. Echo string and integer request ids. Never answer notifications or log to stdout. Reject duplicate object keys, batches, malformed messages, unknown methods and unrecognized tools with protocol errors.
* List closed object schemas and read-only annotations. Expose axioven_graph, axioven_context, axioven_constraints, axioven_impact, axioven_diagnostics, axioven_audit, axioven_verify, axioven_spec_diff and axioven_spec_propose. Return the corresponding offline CLI report in structuredContent and as JSON text. Report invalid arguments, failed checks and strict missing proofs with isError. Keep protocol failures distinct from compiler diagnostics.
* Read a new project snapshot for each call. Permit only the working project's resolved local packages. Never accept a replacement root, filesystem baseline, Git selector, shell command, test execution or solver. Reject links and path escapes. Share the CLI redaction policy. Never apply or retain proposed changes.

## Examples, acceptance and limits

Calling axioven_context with {"symbol":"bank.api.Transfer"} in the verified example identifies the operation's requirements. Calling axioven_audit with {"tests":true} must fail. An invalid candidate must not affect a subsequent graph. Compare all tools against the CLI, including strict failures, unknown symbols and redaction. Exercise both client lifecycles, repeated reads after file changes, malformed frames and symlink rejection in the [process tests](../../tools/mcp.test.mjs).

Only local stdio is supported. Work is synchronous with one active request. No resources, prompts, subscriptions, sampling, network listener, mutation or solver capabilities are advertised. Run in a trusted working directory. Checked metadata and ordinary specification text can be sensitive.
