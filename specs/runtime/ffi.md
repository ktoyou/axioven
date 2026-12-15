# RUNTIME-FFI-004 · Scalar C exports · 0.6 · Draft

## Goal and rules
Expose a selected pure operation to a C caller. An export must be explicitly requested, have an accessible specification, accept only Int and Bool parameters and return Int, Bool or Unit. For named modules require a public contract. Reject implementation helpers, effects, implicit capabilities, protected data and high-level aggregate layouts. The boundary passes values by copy and transfers no pointers or ownership. Boolean inputs must be exactly zero or one.

The versioned C entry returns status and result separately. Zero status means a successful value. A trapped invocation must return a nonzero status, zero payload and source location information to its caller without terminating the host. A caller can invoke the same operation again after failure. Export no ambient foreign imports from source programs.

## Acceptance and limits
Compile and link an independent C client against a produced shared library. Exercise a successful withdrawal, precondition and postcondition failures, malformed inputs and another success. The header must identify argument order and exact integer widths. No variadic calls, callbacks, pointer arguments or arbitrary external symbol resolution in this version.

## ABI v1
Use the native C calling convention and default packing. One header and one shared library define axioven_v1_call for a single operation. Pass each argument as int64_t in specification order. The result holds an int64_t value followed by eight uint32_t fields for status, primary file, line, column, related file, line, column and a reserved zero. Unit returns zero. Bool returns zero or one. Unused fields are zero. Locations use one-based file IDs and Unicode character columns. The header resolves file IDs locally.

The numeric suffix of a runtime code supplies the status. Invalid Bool input returns 6004 before evaluating the operation. For an external call the selected entry declaration supplies the caller site. An inaccessible or incompatible export is a build error E6003. Compiling a library does not require main. See [ADR-0023](../../docs/adr/0023.md) for the symbol, lifetime and host obligations.
