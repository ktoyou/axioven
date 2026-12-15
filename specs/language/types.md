# LANG-TYPE-001 · 0.1 · Draft

## Goal and normative owner requirement
Check names, argument counts and types, duplicate declarations and all return paths.

## Draft terminology, semantics and limits
Int is signed i64, Bool is logical, String is UTF-8 and Unit denotes absence of data. Immutable locals infer types. Nested blocks may shadow outer bindings. Only Unit can fall through. Equality requires identical types, ordering and arithmetic require Int, logical operators require Bool. No implicit conversions.

## Acceptance and related tests
The types tests must accept the positive case and detect the negative case at the specified phase. Fragments assume appropriate enclosing declarations and file roles.

- Positive — `fn f(x:Int)->Int{return x;}`
- Negative — `fn f()->Int{if true{return 1;}}`
