# LANG-SPEC-002 · 0.2 · Draft

## Goal and owner requirements
Combine structured input, output, rules, guarantees and effects with readable semantic phrases and project-defined concepts. A bank transfer must demonstrate all three. No LLM is required to build or run a project.

## Draft grammar
Use one declaration style per file. Existing spec fn files stay valid. A declaration starts at column one. Indent sections by four spaces and clauses by eight. Ignore blank lines and // comments. Each clause occupies one line. After the header and any applies to line, sections may occur once in any order and must contain at least one clause.

    file        = (entity | concept | operation)+
    entity      = "entity" id NL fields [invariants]
    concept     = "concept" id NL "applies to" type NL [input] means
    operation   = "spec" id NL [input] output [rules] [success] [guarantees] [effects]
    fields, input, output = section name followed by lines of id ":" type
    means, invariants, rules, success, guarantees = section name followed by predicates
    effects     = "effects" NL ("none" | "allow Console.Write")
    predicate   = expression
                | expression "is" ["not"] (positive | negative | zero | non-negative | Concept)
                | expression "is" ["not"] "in" "state" id
                | expression "is" ["not"] "the number of leading" expression "satisfying" Concept "(" [expression {"," expression}] ")"
                | expression "satisfies" Concept "(" [expression {"," expression}] ")"
                | expression "must not exceed" expression
                | path ("increases" | "decreases") "by" expression
                | expression "remains" ("unchanged" | "non-negative")

## Draft semantics
Types are core types or named immutable entities. Construct by calling the entity name with fields in declaration order. Reject recursive layouts and layouts deeper than 64 levels. Check all invariants on construction. Access fields with a dot. An entity has structural equality within its nominal type.
A concept is a pure conjunction. Built-in property names positive, negative and zero are reserved for these predicates. The subject is called self. Bare field names refer to self unless shadowed by a concept parameter. Concept references must be acyclic. Expressions use core operators with = for equality. Calls to implementation functions are excluded from this notation.
Rules are entry conditions. Success and guarantees are checked on normal return. Exactly one named output is visible only in these exit sections. In transition predicates the left side describes the input and the matching fields of the output. For example, sender.balance decreases by amount compares receipt.sender.balance with sender.balance - amount. For remains unchanged project every referenced input through the output. For remains non-negative check both snapshots. Projected expressions support field paths, sums and differences. All other references retain their entry values. A missing effect list grants nothing.
Contract failure traps. There is no implicit persistence, rollback, recoverable error value, Decimal or infrastructure guarantee. Unknown sections are errors.

### 0.4 draft · State predicates
The subject of `payment is in state Approved` must have a lifecycle type. Resolve the state within that graph. A missing state or a different subject type fails checking with E2501. The negated form is `payment is not in state Approved`. Either form tests the current snapshot without constructing a new state. It is valid in a concept, rule, invariant, guard, exit clause or example expectation. A bare lifecycle member remains unavailable as an expression.

### LANG-PREFIX-006 · Leading elements · 0.4 · Draft
Specify the exact length of an accepted prefix using a project concept. In `count is the number of leading amounts satisfying Payable(limit)`, count must be an Int and amounts a list. Evaluate the list once. Apply the concept to successive items with the supplied arguments until the first false result. The count excludes that item. Return the length if every item matches and zero for the empty list. An evaluated trap propagates. No later element or argument expression is evaluated after the first false result. Negation reverses the final equality. Ordinary concept purity, module visibility and type rules apply.

Acceptance covers the empty list, an exact limit, intervening failures, a later trap that must be skipped, an incorrect count within bounds and an incompatible concept. See [COMP-VERIFY-006](../compiler/verification.md).

## Acceptance and tests
Run examples/transfer and the legacy bank through the CLI. Require exact debit and credit, conservation and valid daily spending. Reject an unavailable account, an excessive transfer, a wrong credit, malformed indentation, cycles, ill-typed predicates, output references in rules and forbidden output. See the declarative integration tests. Verification remains Unknown.
