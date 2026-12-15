# LANG-CONTRACT-001 · 0.1 · Draft

## Goal and normative owner requirement
Bind each spec to one matching implementation and check pure Bool predicates.

## Draft terminology, semantics and limits
A signature includes ordered parameter names and types and return type. The reserved result binding exists only in ensures. Predicates can use parameters and pure functions. No local implementation bindings are visible.

## Acceptance and related tests
The binding tests must accept the positive case and detect the negative case at the specified phase. Fragments assume appropriate enclosing declarations and file roles.

- Positive — `spec fn f()->Int{ensures result>0;} implement f()->Int{return 1;}`
- Negative — `spec fn f()->Int{requires result>0;} implement f()->Int{return 1;}`
