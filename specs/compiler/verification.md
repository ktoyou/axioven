# COMP-VERIFY-001 · 0.4 · Draft for owner review

## First solver experiment (historical scope)

Keep the solver optional. Ordinary verify remains a static evidence report. With --solver z3, generate SMT-LIB for supported predicates from typed IR. Use a separate backend. Never run main or an example. Only replay a solver witness inside an isolated pure operation. Preserve the existing strict requirement for a proof of every nonstructural obligation.

## Meaning of a proof

- The domain of an operation consists of signed 64-bit integers and booleans for which all entry predicates evaluate normally to true. Require a satisfiable domain. A contradictory specification gives Unknown.
- For each ensures clause independently, search the full domain for a normal return falsifying it, or a trap in the implementation or that clause. An unsatisfiable search proves checked execution and that clause under the entry assumptions. It says nothing about callers or other exit clauses.
- At entry, requires is an assumption for the body. Separately prove each requires for every explicit call in the loaded project when all argument tuples are literals. This is a conservative check of syntactic calls, including dead branches. No callers, implicit case invocations or nonliteral arguments leave caller evidence Unknown. External callers remain outside this proof.
- Use mathematical integers with signed 64-bit bounds at every evaluated arithmetic node. Division truncates toward zero. Remainder is dividend minus quotient times divisor. Zero divisors and MIN with -1 trap for both operations. Respect short circuit and branch guards. Evaluate immutable locals and early returns in lexical scope.
- Limit translation to pure monomorphic Int and Bool operations. Unsupported nodes, recursion, loops, effects, nominal data, solver errors, timeouts and unconfirmed witnesses stay Unknown. There is no assumption of loop termination or external state consistency.
- A model becomes Violated only when the checked interpreter reproduces the failed predicate or arithmetic trap. Report inputs, result if available, diagnostic and both locations. A confirmed violation fails the command even without --strict. Unknown fails strict mode. Keep runtime evidence distinct.

## Acceptance

Prove both bank exit conditions and the concrete caller obligations. Detect an incorrect credit and replay its model. Cover negative division, intermediate overflow, traps, branches, unsatisfiable assumptions, unavailable solvers, unsupported programs and the original no-solver interface. Test through the CLI against real Z3.

## COMP-VERIFY-002 · Symbolic callers and immutable data · Draft for review

This revises the first experiment’s nonliteral, fixture and type coverage. Prove entry clauses over symbolic arguments at explicit calls. Model each caller independently over valid input values satisfying its own entry predicates. Track lexical bindings, early returns, ordered evaluation and short-circuit conditions. Keep the existing conservative check of direct scalar literal tuples even in dead code. For nonliteral arguments quantify over paths reaching the call. A missing caller or an unsupported site cannot yield a proof. Counterexamples replay the projected argument tuple against the relevant predicate in isolation.

Encode Decimal as signed millionths. Exact multiplication and division must have zero remainder at that scale. Refined values use their base representation. Assume bounds and precision on typed inputs. Prove each bound at explicit construction and refinement-preserving arithmetic sites before assuming it on the produced value. Numeric zero in a comparison is a boundary only. Represent finite immutable entities by their fields. Assume input invariants and check constructor invariants on actual arguments. Do not assume the invariant under test. Exclude fixtures from program-site proofs explicitly. A requirement without a program site stays Unknown.

For postconditions of rejecting operations, require all entry conditions and normal false results for all rejection guards. This proves only successful paths. Rejection, failure and lifecycle obligations remain independent. Check overflow even if the contract only mentions a different field. Preserve Unknown for unsupported operations, exhausted budgets and unconfirmed witnesses.

Acceptance includes guarded and unsafe variable calls, nested account values, exact cents, corrupted balances, invalid constructor arguments, and an end-to-end withdrawal whose program obligations all pass strict verification. Retain the original bank and confirm that a transfer credit can overflow without a receiver capacity rule.

The proposed extension treats a possible trap before numeric validation as a coverage gap for that constraint. An independently reproduced predicate or arithmetic failure takes precedence over missing evidence. The verified transfer uses a caller-supplied receiver limit, checks capacity by subtraction, and compares the two balance deltas. This example does not revise the original transfer specifications.

## COMP-VERIFY-003 · Ordered rejection and failure · Draft for review

Use the checked input types, their invariants and all normally true entry predicates as the initial domain. At guard i, evaluate only paths for which every preceding guard evaluated normally to false. Split the remaining inputs into a trap, a first match and a normal false continuation. Only the continuation can reach the next guard or the success body. Distinguish rules by position even if several produce the same reason.

A guard earns Proven when its trap search is unsatisfiable and there exists an input that selects it first. Replay the selection through the interpreter and report the input, ordinal and reason separately from counterexamples. A replayed evaluation trap is Violated. An empty first-match set, including shadowing by earlier rules, is Unknown and fails strict verification. This checks safety and reachability under the declared order. The intended business priority remains an owner decision.

Independently check each ordinary failure predicate on the union of first matches. It must evaluate normally to true on original inputs. Do not assume sibling failure predicates. An empty rejection domain is Unknown. A false predicate or a trap is Violated only after interpreter replay confirms entry, the first matching guard, and the fault. The implementation and success predicates never run in this replay. A guard trap is not a rejection. Immutable input guarantees retain structural evidence only. No rollback or external storage claim follows.

Unsupported translations, incomplete models, solver failures and replay mismatches remain Unknown. Site checks in failure expressions use the rejection domain. Plain verify retains its no-solver semantics.

Acceptance covers overlapping rules, repeated reason names, shadowed guards, empty domains, short-circuit evaluation, unsafe guard reordering, false and trapping failure predicates, unchanged inputs, and a strict banking example with successful and rejected cases. Keep earlier examples and offline verification compatible.

## COMP-VERIFY-004 · Lifecycle transitions · Draft for review

Use the validated graph of each nominal lifecycle. An input may be in any declared state, including a terminal state. An initial value has the declared initial state. A transition evaluates its operand first, checks the directed edge and returns a fresh snapshot in the target state. A disallowed edge traps with R4201. The proof must see the path immediately before this check. Only a permitted edge can contribute to subsequent normal execution.

With a solver, report two independent obligations.

1. For each production transition expression, search for a normally evaluated source state with no edge to the requested target. Include targets without any incoming edges. A confirmed forbidden step is Violated. Require an unsatisfiable violation query and a feasible site for Proven. A dead or unsupported site is Unknown.
2. For each declared edge, find a production site and a feasible input selecting exactly that source and target. Require a replayed witness for Proven. An unused edge is Unknown, even if it is reachable in the abstract graph or appears in an example fixture. A coverage witness cannot discharge a site safety obligation.

As in COMP-VERIFY-002, quantify over functions independently. Respect entry conditions, ordered guards, the selected match arm, short circuit and early returns. The solver supplies the caller inputs and projected state. Replay the projected step through the interpreter in isolation. Require the exact expected edge for coverage and R4201 for a violation. Preserve both source locations. Never invoke main or examples to obtain proof evidence. Unknown fails strict mode. Plain verify retains the original graph report.

Acceptance covers opaque typed state predicates, terminal states, guarded and unguarded inputs, shared targets, nested steps, module-qualified names, unreachable code, malformed models, unsupported sites, solver fallback, and a strict banking project with executable success and rejection cases. These obligations say nothing about eventual settlement, persistent state, concurrency or reachability from an application entry point.

## COMP-VERIFY-005 · Immutable iteration · 0.4 · Draft

For annotated loops over finite scalar lists, check every reached invariant in order. Include the head at index zero and the head at length. A head is reachable exactly when every smaller index has completed normally without returning. A predicate failure, an evaluation trap or a return prevents later iterations. A body proof uses the first noncontinuing index. A check inside a loop can occur at any reached index. Model the entire input length range. A finite limit for replaying concrete lists must never restrict the search for violations.

Prove progress separately. The remaining length is nonnegative at each head. Whenever the body continues, incrementing the cursor is representable and the new rank is strictly smaller and nonnegative. This proves termination of the iteration control, conditional on execution of individual steps. A trap is still a failure of a normal-return guarantee.

An infeasible head, unsupported body, nested symbolic loop, solver failure or unconfirmed model gives Unknown. Plain unannotated loops retain their conservative proof status. Replay a candidate failure of a pure operation with its original list and verify the exact failed predicate. A projected call inside a loop follows COMP-VERIFY-002.

Acceptance covers the empty list, early returns, late faults, typed list inputs, literals, call sites, checked arithmetic, non-vacuity and replay limits. A banking example must pass strict mode. Mutations must fail with concrete evidence.

## COMP-VERIFY-006 · Exact prefix counts · 0.4 · Draft

The specification and implementation select their own stopping positions over the same list. Each earlier element must satisfy the concept without a trap. The stopping position must be the length or an element where the concept fails or traps. Preserve the difference between a false predicate and an evaluation error. Do not equate the two cursors by assumption. Require a replayed counterexample for an implementation that always returns zero on nonempty valid input. Keep all existing bounds and checks.
