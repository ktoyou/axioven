# LANG-ITER-005 · Checked iteration · 0.4 · Draft

## Goal
Give a finite snapshot loop a named position and executable invariant clauses. Preserve existing unannotated programs. The syntax and proof limits are design proposals.

    iteration = "for" item ["at" cursor] "in" expression { "invariant" expression } block

## Semantics
Evaluate the list once. The cursor counts completed iterations from zero. At each head, including the empty list and normal exhaustion, check each pure Bool invariant in source order. The cursor is an Int available in predicates and the body. The item is local to the body. Both bindings disappear at loop exit. They may shadow outer locals but must have distinct names. The words at and invariant are contextual.

The first false invariant raises R4301 with the predicate, loop location, index and snapshot length. Expression traps keep their diagnostic. A normal iteration advances the cursor by exactly one. A return exits immediately and skips subsequent checks. The nonnegative number of remaining elements decreases at each advance. This establishes finite iteration when steps complete. It gives no termination guarantee for arbitrary called functions.

## Acceptance
Test empty and multi-element lists, shadowing, early returns, bad annotations, purity through calls, traps and nested loops. Verify must inventory each declared invariant without executing main. A runtime check alone cannot pass strict verification.
