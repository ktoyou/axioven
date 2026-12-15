# RUNTIME-ABI-003 · Command and call boundary · 0.6 · Draft

## Command boundary
Start with a checked Unit main, optionally passing the one console writer granted under LANG-CAP-003. The initial evaluation depth is zero. Standard output contains application output alone. A first runtime fault stops execution with exit 1 and a located diagnostic on standard error. Normal completion exits 0. Prior output persists. WebAssembly commands use WASI Preview 1 and its standard streams.

## Internal calls
Pass the caller site, absolute depth and ordered scalar argument values. Each call returns one checked slot or a fault carrying kind, primary site, optional related site and contract owner. Use no exception across language boundaries. This internal convention may evolve independently of the external ABI.

## Acceptance and limits
Check a guarded writer and the original implicit stream. Preserve related locations across a failing nested call. Test separately with a host command and a WASI host. No object ABI, shared offsets into the process or foreign memory ownership is promised. Foreign entry rules are specified separately.
