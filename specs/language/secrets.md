# LANG-SECRET-002 · Opaque values · 0.5 · Draft

## Goal and terminology
The owner requires secret types and information flow checks. This proposal starts at an explicit protection boundary. A protected value is an immutable payload carried by `Secret<T>`. An observation is console output or structural equality, including inequality. Neither operation may inspect a protected payload.

## Semantics
Evaluate the one argument of `protect(value)` normally, then seal its result as `Secret<T>`. Reserve Secret and protect in the prelude. No conversion, field, pattern, operator or function exposes the payload. Allow passing, returning and storing the sealed value. Public siblings, container lengths and the tags of outer sums remain observable. Example inputs may construct sealed test values.

Reject observations of protected types with E3101 before execution. A record, outcome, list or sum is protected as a whole if any field, possible payload or type argument is protected. Treat unused type arguments conservatively. Inspect all possible variants and handle recursive declarations without recursive expansion. Check contracts, examples, unreachable code and generic calls. Infer which generic parameters must be safe to observe and propagate those requirements to callers until stable, including across module and recursion boundaries. A generic identity function may carry secrets.

For defense in depth, redact runtime display and debug output and omit protected values from concrete model serialization. Suppress source excerpts containing protection calls in evidence or diagnostics. Unsupported proof translations remain Unknown. These checks cover typed observations after protection. They do not cover the original unsealed expression, source storage, timing, memory erasure, encryption or external secret management. Never embed real credentials in source files.

## Example and acceptance

```text
struct Request { id: Int, key: Secret<String> }
let request = Request(42, protect("fixture"));
print(request.id);
```

In a function with console permission the last line prints 42. Reject `print(request)`, comparison of its key with itself, and indirect printing of a list of requests through a generic helper. Preserve generic helpers for public arguments. Test concealed payloads in enum definitions and nested calls, malformed constructors, checked fixtures, diagnostics, runtime display and unsupported proofs. See the secrets integration tests.
