# LANG-FOUND-004 · Language Foundations · 0.3 · Draft

## Goal
Support modules, imports, visibility, cross-module contracts, structures, generic functions and data, exhaustive matching, Option and Result, collection iteration and checked lifecycle transitions. Syntax and bounds are Draft design decisions.

## Modules
A file can begin with a single unindented module path followed by zero or more import paths, each on its own line. Paths use dots. An import names one public symbol and introduces its final identifier in this file. No wildcard, alias or implicit re-export. Files without a module share the existing root. Declarations in a named module are private unless marked pub. Import dependencies between modules must form a DAG. Reject missing, private, ambiguous and duplicate imports. Symbols in the same module share a namespace. A project may have a single main.
A spec owns the qualified operation and permissions. An implement declaration binds a same-module spec or a directly imported public spec. Imports are resolved at each declaration site. Binding an implementation does not add a reverse import. The complete call graph participates in effects, including loops, match arms and imported functions.

## Data and control
Structures have immutable positional construction and named fields. Type parameters are invariant. Functions and structures declare parameters in angle brackets. Infer type arguments from inputs or a known result type. Reject conflicting arguments, unknown type variables and ambiguous constructors. Generic bodies are checked once using abstract type parameters. No trait bounds, subtyping or implicit conversions.
Option<T> has Some(T) and None. Result<T,E> has Ok(T) and Err(E). A match expression evaluates its subject once. Every variant occurs exactly once. Payload bindings are local to an arm and all arms return the same type. Bool, finite enums and generated rejection outcomes also support match. A List<T> literal has homogeneous elements. len returns Int, get returns Option and for iterates an immutable snapshot in order. A loop may run zero times.
A lifecycle declares one initial state, directed edges and explicit terminal states. No edges leave a terminal. Every declared state is reachable. Construct at the initial state, then use a checked transition to produce a new value. The original snapshot is immutable. No database or concurrency guarantees.

## Acceptance and tests
See the foundations integration tests and examples/foundations. Exercise private symbol rejection, ambiguous and cyclic imports, cross-module effects, generic mismatch, missing match arms, collections and invalid transitions. Preserve all earlier examples. Run the contribution gates. An incomplete match such as only Some(x) for Option<Int> is a static error. A valid example is identity<T>(value: T) returning its argument.

## Syntax additions

```text
path       = identifier { "." identifier }
header     = [ "module" path newline ] { "import" path newline }
parameters = "<" identifier { "," identifier } ">"
type       = identifier [ "<" type { "," type } ">" ]
field      = identifier ":" type
structure  = "struct" identifier [ parameters ] "{" field { "," field } "}"
variant    = identifier [ "(" type ")" ]
sum        = "enum" identifier [ parameters ] "{" variant { "," variant } "}"
arm        = identifier [ "(" identifier ")" ] "=>" expression
selection  = "match" expression "{" arm { "," arm } "}"
list       = "[" [ expression { "," expression } ] "]"
iteration  = "for" identifier ["at" identifier] "in" expression { "invariant" expression } block
local      = "let" identifier [ ":" type ] "=" expression ";"
```

Prefix exported declarations with pub. Function type parameters follow the name in fn, spec fn and implement. Inference uses the expected result and arguments in order. Supply a local type when a constructor leaves parameters unknown. For example, `let pending: Option<Int> = None;`. There are no explicit call-site type arguments. User constructors use Family.Variant or Family.Variant(value). The prelude provides Some, None, Ok and Err without qualification. Arm names are unqualified. There are no guards or catch-all arms. Business rejection matches as Err with a generated error enum. Importing the rejecting operation brings its error type into scope.

Indexing starts at zero. Negative or out-of-range get returns None. Contract operands permit len, get and the prelude payload constructors. Arbitrary implementation calls remain excluded from declarative predicates.

```text
lifecycle Payment
    initial
        Submitted
    transitions
        Submitted -> Approved
        Approved -> Settled
    terminal
        Settled
```

State names come from the graph. Every nonterminal needs an outgoing transition. Use `initial(Payment)` and `transition(payment, Approved)`. A forbidden immediate edge from a known initial state fails checking. A forbidden edge selected dynamically traps with R4201. Exhaustiveness covers the whole declared state set.

The [0.4 state predicates](declarative.md) allow specifications to test a snapshot. The [verification rules](../compiler/verification.md) separate safety of each dynamic step from coverage of declared edges.

See [checked iteration](iteration.md) for the proposed 0.4 cursor and invariant clauses.
