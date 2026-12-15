# COMP-VERIFY-001 · 0.4 · Draft for owner review

## First solver experiment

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
