# LANG-OUTCOME-003 · 0.2 · Draft

## Goal
Represent recoverable business rejections, exact quantities and executable specification cases. The owner requested these capabilities. Syntax and bounds below are Draft decisions.

## Declarations and semantics
An enum has one unique identifier per indented line. EnumName.Member is a nominal constant. A value has a based on line (Decimal, Int or String) and a constraints section. Numeric clauses are minimum is N and maximum is N. Decimal supports precision is N (maximum fractional places, 0 to 6). Strings support is not empty and length must not exceed N in Unicode scalars. Each constraint may appear once. Construct explicitly, for example Money(1.25). Same-type addition and subtraction preserve refinements and recheck constraints. Decimal is signed i64 millionths, with widened intermediate arithmetic. Reject overflow, excess literal precision and inexact division or multiplication. Never round silently. An integer zero literal is accepted as either comparison boundary for numeric values. Decimal formatting uses at least two digits after the decimal point.

A spec can add a reject section. Each eight-space when predicate has a twelve-space reason identifier. Evaluate rules first, then guards in source order. The first true guard bypasses the body and returns an error of the generated enum OperationError. Otherwise check the implementation against the success type and run exit predicates. Calls expose accepted (Bool), value (declared output) and error (operation-specific enum). Reading an inactive payload traps. A failure section requires reject. An input remains unchanged is a static guarantee from immutable inputs and skipped execution. Other failure predicates are checked on rejected calls against the original inputs. No storage rollback is implied. A rejecting main is invalid. The caller must handle the outcome before exiting.

An examples Operation declaration contains one or more case Name sections. Each has given and expect sections with twelve-space clauses. Supply every argument explicitly as name = expression. Use constructor expressions or complete dotted assignments such as sender.balance = Money(100.00). Missing fields are errors. Expect the named output or rejection is Reason. In a success expectation a same-typed input name also present in the returned record denotes its new snapshot. On rejection an unchanged input can be asserted. Compile all cases during check. Only test executes them. Each case must call the actual operation once. Mismatches and runtime traps fail the case and the command. An empty suite returns exit code 1. Results demonstrate specific executions only.

## Acceptance and limits
See examples/payments and the outcomes integration suite. Check 0.10 + 0.20 = 0.30 exactly, reject Money(0.001) at precision 2, test both successful and rejected transfers, and fail a corrupted expectation. No general generics, persistence, currency conversion, automatic fixtures or proof engine.

## Executable grammar additions
Indent each nested level by four spaces. These additions extend LANG-SPEC-002. New type names cannot collide with existing constructors or functions.

    enum = "enum" id NL { member NL }
    value = "value" id NL "based on" base NL "constraints" NL constraint+
    reject = "reject" NL { "when" predicate NL reason NL }
    failure = "failure" NL { predicate NL | input "remains unchanged" NL }
    examples = "examples" operation NL case+
    case = "case" id NL [given] expect
    given = "given" NL { path "=" fixture NL }
    expect = "expect" NL { predicate NL | "rejection is" reason NL }

Present sections require at least one entry. No extra effect is granted to fixtures. Expressions in fixtures and expectations can construct data but cannot call arbitrary application functions. Failure inputs remain original snapshots. Static checks use the nominal type and the skipped body guarantee. The test runner evaluates fixtures in signature order and conditions in source order.
