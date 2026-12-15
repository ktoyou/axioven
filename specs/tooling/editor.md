# TOOL-EDITOR-002 · Project snapshots and language service · 0.7 · Draft

## Requirements
The CLI and editor must submit the same ordered sources to the compiler. Resolve the nearest project marker within the client workspace. Load specs before src and sort paths within each group. Reject symlinks in source trees and file-role mismatches. An open UTF-8 document replaces its disk text until close. New unsaved source paths under src or specs participate. Apply changes to one version atomically in order. Never let a stale version, invalid range or a path outside the project change a snapshot. Closing discards unsaved content and rechecks disk. Never write files, execute user code or start a solver while checking documents.

For [local dependencies](packages.md) inside a workspace, use the enclosing consuming project when its resolved graph contains the library. Edits to a library then invalidate its consumers in that application.

## Protocol
Serve the [LSP 3.17](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/) subset over stdio with byte-counted UTF-8 JSON-RPC messages. Limit headers to 8 KiB and a body to 16 MiB. Support initialize, initialized, incremental and full sync, save, watched-file refresh, shutdown and exit. Accept local file URIs. Use zero-based UTF-16 code units for editor ranges. Keep COMP-DIAG-001 byte spans and one-based CLI coordinates unchanged. Use exclusive end positions. Reject edits splitting a surrogate pair. Count CRLF as one line break.

For open documents provide formatting edits and public document symbols. Use the same checked snapshot as diagnostics. Return an empty symbol list on invalid source. The [reference index](documentation.md) supplies public names and selection ranges.

## Diagnostics and acceptance
Publish the first compiler error by URI with its code, severity, message, original phase, range and related locations. Include document versions when available. Clear obsolete errors by publishing empty lists. Report unlocated project failures separately. Test the actual framed server with multiple unsaved documents, nested paths, encoded filenames, stale edits, cross-file errors, recovery and clean shutdown. Compare bank, transfer and protected with CLI diagnostics. Limit support to local projects on macOS and Linux for now.
