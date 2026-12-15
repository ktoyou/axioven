# RUNTIME-MEM-002 · Scalar memory model · 0.6 · Draft

## Scope and rules
An invocation owns an indexed frame of at most 4096 64-bit slots, including up to 64 parameters. Reject larger frames during lowering. Integers and Decimal millionths use all 64 bits. Booleans use zero and one. Unit has a single representation. A writer represents authority for the current run. Strings are immutable indices into a per-program table of UTF-8 literals. Equal text has the same index. No source-level pointer or reference into a frame escapes.

Each function receives argument copies. Its frame is released on return or trap. Charge the interpreter's combined depth limit of 192 at identical decision points. The slot budget is at most 6 MiB over 192 simultaneous frames. This excludes executable text, literals, host stacks, buffering, compiler memory and allocator overhead. The reference executor uses a separate 16 MiB worker stack. A failed frame reservation reports R4004. Process-wide out-of-memory termination and host stack exhaustion are outside language traps.

## Acceptance and limits
Nested calls cannot mutate an outer slot. Repeated recursion must trap at the same location as interpreted execution. Excess frame size must fail during build. See executable tests. Heap aggregates, escaping references, mutable aliases and a native object layout are deferred.
