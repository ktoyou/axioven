# LANG-CAP-003 · Explicit console authority · 0.5 · Draft

## Goal and terminology
The owner requires capability-based effects. A capability is a value supplied by the host that authorizes a particular operation. This proposal starts with the existing Console.Write effect and a single output stream per run. It is an optional extension of the architecture declaration.

## Rules
An architecture may include `grant Console.Write to main` once under its composition root. The root must host a non-rejecting main with exactly one ConsoleWriter argument, a Unit result and a declared Console.Write effect. No other grant recipient or effect is supported. A program with no grant keeps the zero-argument entry point and the one-argument form of print. Reserve ConsoleWriter as a built-in type and permit its use only with the grant.

In a granted project, print takes a ConsoleWriter followed by the value. Check this throughout the project, even in unreachable bodies. The entry point receives a fresh run-local authority on program startup. Ordinary calls, including calls to main, must supply the writer themselves. No expression constructs one. The writer may be passed, shared and returned. It cannot grant permissions to a layer or function. Existing transitive effect, predicate purity and protected-value checks apply independently. Test cases receive no implicit authority. The solver has no model for the writer.

## Example

```text
    composition root app
        grant Console.Write to main
```

```text
fn emit(out: ConsoleWriter, id: Int) -> Unit effects [Console.Write] {
    print(out, id);
}
fn main(out: ConsoleWriter) -> Unit effects [Console.Write] {
    emit(out, 42);
}
```

## Acceptance and limits
Check cross-module forwarding, one and two argument print forms, malformed grants, wrong entry signatures, fake writers, layer ceilings, secret payloads, ungranted projects and diagnostics. The report must locate the grant and distinguish it from proof evidence. See the capabilities integration tests and protected example. This is a shared capability. It provides no revocation, linear ownership, operating-system isolation, general effect polymorphism or authority over other resources.
