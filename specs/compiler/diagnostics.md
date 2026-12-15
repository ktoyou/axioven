# COMP-DIAG-001 · 0.1 · Draft

## Goal and normative owner requirement
Emit deterministic located errors with stable codes, phase and related spans.

## Draft terminology, semantics and limits
Locations use one-based Unicode scalar columns and lines. JSON schemaVersion 1 includes byte offsets. Stop on first error. Project errors may have no source location.

## Acceptance and related tests
The diagnostics tests must accept the positive case and detect the negative case at the specified phase. Fragments assume appropriate enclosing declarations and file roles.

- Positive — `valid input produces no error`
- Negative — `@ produces E1001`
