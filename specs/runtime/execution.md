# RUNTIME-EXEC-001 · 0.1 · Draft

## Goal and normative owner requirement
Evaluate typed functions, guard recursion and check preconditions on entry and postconditions before normal return.

## Draft terminology, semantics and limits
A trap stops execution. Evaluate arguments left to right and short-circuit logical operators. Check integer overflow, divide toward zero and give remainder the dividend sign. print writes one value and newline. No termination proof.

## Acceptance and related tests
The execution tests must accept the positive case and detect the negative case at the specified phase. Fragments assume appropriate enclosing declarations and file roles.

- Positive — `7 / 2 gives 3`
- Negative — `1 / 0 traps`

Draft limit — the interpreter rejects combined evaluation depth 192, counting calls, block descent and expression evaluation. A dedicated worker uses a 16 MiB stack. This does not limit total execution time, output or heap use. The recursive_contract_is_bounded test covers reentry from predicates.

## 0.5 proposed extension
In an explicitly granted project, startup supplies a ConsoleWriter for this run. Printing requires the writer and one payload. A malformed internal call fails before any output. Ordinary source calls cannot create a writer. The [capability tests](../../crates/axiovenc/tests/capabilities.rs) cover startup, forwarding and compatibility. Protected payloads have redacted runtime formatting as a fallback to static observation checks.
