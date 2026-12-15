# LANG-EFFECT-001 · 0.1 · Draft

## Goal and normative owner requirement
Reject undeclared direct and transitive Console.Write, including cycles.

## Draft terminology, semantics and limits
An effect is permission for observable behavior. Missing lists mean pure. Implementations inherit spec permissions. Calls require the callee's declared permissions even if unused. Reject unknown or duplicate permissions. No effect polymorphism.

## Acceptance and related tests
The effects tests must accept the positive case and detect the negative case at the specified phase. Fragments assume appropriate enclosing declarations and file roles.

- Positive — `fn f()->Unit effects [Console.Write]{print(1);}`
- Negative — `fn f()->Unit{print(1);}`
