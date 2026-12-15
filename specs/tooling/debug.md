# TOOL-DEBUG-006 · Live source debugger · 0.7 · Draft

## Runtime contract
Use the checked interpreter for debug sessions. Stop before executing a selected statement, precondition, postcondition, entity invariant, rejection guard, failure condition or loop invariant. Expose a single thread, the live call stack, original file coordinates and local names. Show numeric and Boolean values. Redact secrets and summarize strings, containers and capabilities without exposing their payloads. Do not evaluate user expressions for introspection. Execution must preserve output, check order, depth guards and the first diagnostic. A disconnect at a stop ends execution.

## Transport and scope
Serve the [Debug Adapter Protocol](https://microsoft.github.io/debug-adapter-protocol/specification) over stdio through axioven debug. Support initialize, launch, setBreakpoints, configurationDone, threads, stackTrace, scopes, variables, continue, next, stepIn, stepOut and disconnect. Load a saved project at launch. Declare executable lines and leave non-executable breakpoints unverified. Use native source paths, UTF-16 columns and the client's line and column base. Send program output through output events. Exit and termination events carry the application outcome. Reject unsupported requests. Only launch executes an application. The editor service never starts one implicitly.

R4401 is an internal cancellation diagnostic returned to the adapter when the observer requests a disconnect. The adapter terminates the session without presenting cancellation as a language fault.

## Acceptance
Test an actual protocol conversation that crosses a contract and its implementation, inspects caller and result, continues after stepping, and verifies output. Exercise invalid source, a contract violation, protected locals, breakpoint replacement and disconnect before execution. Native debugging, runtime expression evaluation, variable mutation, attach and asynchronous pause are deferred.
