# COMP-IR-001 · Executable scalar IR v1 · 0.6 · Draft

## Goal and terminology
Derive an executable representation from a Program that passed all static checks. A slot holds one typed scalar. A site identifies a span in the original source collection. A function has numbered parameter slots, a result slot, a structured body and a single exit block containing its postconditions.

## Semantics
1. Select the program entry or an explicitly requested export. Traverse the static call graph including predicates, both branches and syntactically present statements after a return. Reject unsupported reachable code at its own site with E6001. Still check the entire original program before lowering. Unreferenced functions and fixtures do not enter the artifact.
2. Lower Int, Bool, Decimal, literal String, Unit, ConsoleWriter, numeric and string refinements, ordinary monomorphic calls and concepts. Intern equal strings by content. Slots are local to one invocation. Bindings in nested blocks shadow names without changing incoming slots. Reject unsupported data, generic calls, loops, rejection outcomes and secret operations explicitly.
3. Emit depth guards at the interpreter's expression, branch and call positions. Preserve order for operands, arguments and contract clauses. A conditional executes only its selected block. Short-circuit conjunction and disjunction lower to conditional blocks. Each evaluated arithmetic node checks its intermediate result. Division truncates toward zero. Both integer division and remainder trap on MIN with -1. Decimal arithmetic widens to signed 128 bits, requires exact millionths, then checks the signed 64-bit range.
4. Evaluate preconditions before entering the implementation. A return exits nested blocks and transfers the value to the shared exit checks. Unit may fall through. Postconditions see only original parameters and result. A false precondition relates to the call site and a false postcondition to the implementation. Propagate the first trap, preserving earlier output.
5. Keep IR construction private. An unsupported instruction, excess frame or missing entry is a located build error. Runtime diagnostics retain the existing R codes and source locations. No solver result authorizes check removal.

## Acceptance and limits
Use the bank withdrawal as a differential test. Correct `withdraw(100, 20)` prints 80. Bad credit fails R4102. Excess withdrawal fails R4101. Compare first faults, ordered and skipped operands, nested shadowing, early returns, recursion, exact decimals and string data. Keep the existing interpreter as the default. See executable integration tests. This version defines an internal interchange between compiler stages. There is no public format for importing untrusted IR.
