# RUNTIME-APP-006 · Host effects and structured concurrency · 0.8 · Draft

A composition root selects a checked public contract and grants only the host resources it supplies. The application cannot resolve components by name from request data. Network accept and reply belong to the listener. Storage read and write belong to an injected store. Pure operations receive immutable values and no ambient I/O, handles, configuration, writer, or protected data. The existing effect graph must pass before binding. Even a declared unused effect disqualifies an entry. In named modules require pub. Reject helpers, constructors, generics and unsupported shapes at binding.

Each call owns its interpreter, frames, input values and result. The host can share an immutable checked program. Preserve the interpreter depth and stack limits. No application feature changes the language execution order. Serialization errors, invalid inputs, ordered business rejections, contract faults, external failures and overload have distinct outcomes. Errors at the public boundary omit payloads, database paths, SQL and source text. Execution is runtime evidence only. A proof about Transfer assumes valid inputs and says nothing about a store or the network.

## Asynchronous host

Specify a bounded number of independent connections and blocking workers. Do not execute blocking operations on the I/O scheduler. The listener owns its connection tasks. Each connection owns in-flight work until completion. Cancellation stops admission, closes idle or incomplete reads and drains started work before shutdown returns. Drop unstarted work without invoking it. Bound request bytes and time spent waiting for input. A started synchronous call runs to completion even if the peer disconnects. Do not detach it or claim preemptive cancellation. A lost response can follow a committed transaction. No automatic replay. Release permits on all exits, including faults. Shutdown liveness assumes terminating handlers and responsive storage. Language-level async syntax and distributed guarantees remain separate work.

## Acceptance

Reject an effectful public operation and protected data before invoking. Exercise concurrent calls on one program with distinct results. Use an actual loopback listener for simultaneous requests, overload, stalled reads, cancellation during a started operation and shutdown. Observe worker completion before returning. Inject store and transaction failures and verify unchanged state on rollback. Document external assumptions and exercise the real database independently of the pure handler.
