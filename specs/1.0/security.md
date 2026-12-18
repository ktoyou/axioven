# REL-SEC-002 · Security qualification · 1.0 · Draft

## Purpose and terms

A snapshot is one resolved project, including local libraries and unsaved or proposed sources. The host chooses the root and trusted executables. Untrusted file contents must be checked before interpreting or publishing anything. These implementation budgets operationalize the [language boundary](compatibility.md).

## Rules

* Limit a manifest to 1 MiB, one source to 16 MiB, all sources in a snapshot to 64 MiB and the source count to 4096. Count UTF-8 bytes before parsing, including whitespace. Cap a Git listing at 32 MiB. Stop reading on overflow even when metadata changes. Do not retain partial results. A directory scan also bounds the number of entries examined.
* Reject linked package paths and source symlinks. Keep package resolution below the chosen root. Never follow a final source link during publication checks. Re-read through a bounded reader. Keep the existing staging, read-only and concurrent change checks. Assume trusted directory ownership and no adversarial concurrent file replacement.
* Cap one lexical pass at 262144 non-EOF tokens. Preserve source, parser, interpreter, target and solver budgets. Fail with a located lexer diagnostic at the first excess token. Never turn an unavailable solver into successful proof.
* Bound messages on each editor, MCP and application transport. A malformed MCP frame must leave the next complete request usable. Project reads and failed comparisons cannot write files, execute fixtures or start external proof processes.

## Acceptance and residual risk

The [input suite](../../tools/limits.test.mjs) exercises regular and oversize sources, manifests, diagnostics, package paths, Git blobs, missing solver evidence and failed writes. A 16 MiB source of whitespace fits. An extra byte or a linked file fails before compilation. Keep the [protocol suite](../../tools/mcp.test.mjs) and compiler tests active. Review direct and transitive dependencies before release.

Budgets bound input and individual operations. They cannot guarantee a whole-process resource ceiling, constant-time evaluation, filesystem isolation or safe execution of arbitrary code. Run untrusted builds and applications in an isolated environment with external time, memory, process and output limits.
