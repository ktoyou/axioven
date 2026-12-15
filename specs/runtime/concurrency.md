# RUNTIME-CONC-005 · Execution isolation · 0.6 · Draft

Each program executes one ordered control flow. Every invocation owns its frames, depth and diagnostic state. Generated constant tables are immutable. Independent pure foreign calls may run on separate host threads. They share no interpreter, output handle, last-error slot or return buffer. The host owns the lifetime of the loaded library and must keep it loaded through every call.

Acceptance requires interleaving successes with failures without stale results and running independent calls concurrently in a foreign host. A console writer is local to one command invocation. Shared mutable objects, language threads, asynchronous work and synchronization primitives are outside this stage.
