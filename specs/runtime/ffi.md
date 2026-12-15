# RUNTIME-FFI-004 · Scalar C exports · 0.6 · Draft

## Goal and rules
Expose a selected pure operation to a C caller. An export must be explicitly requested, have an accessible specification, accept only Int and Bool parameters and return Int, Bool or Unit. For named modules require a public contract. Reject implementation helpers, effects, implicit capabilities, protected data and high-level aggregate layouts. The boundary passes values by copy and transfers no pointers or ownership. Boolean inputs must be exactly zero or one.

The versioned C entry returns status and result separately. Zero status means a successful value. A trapped invocation must return a nonzero status, zero payload and source location information to its caller without terminating the host. A caller can invoke the same operation again after failure. Export no ambient foreign imports from source programs.

## Acceptance and limits
Compile and link an independent C client against a produced shared library. Exercise a successful withdrawal, precondition and postcondition failures, malformed inputs and another success. The header must identify argument order and exact integer widths. No variadic calls, callbacks, pointer arguments or arbitrary external symbol resolution in this version.
