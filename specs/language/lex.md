# LANG-LEX-001 · 0.1 · Draft

## Goal and normative owner requirement
Tokenize UTF-8 input with spans and reject invalid characters.

## Draft terminology, semantics and limits
A span is a half-open byte range. Identifiers use ASCII letters or underscore followed by those or digits. Decimal integers, quoted UTF-8 strings with backslash, quote, n, r and t escapes, line comments starting with // and ASCII whitespace are supported. No multiline strings.

## Acceptance and related tests
The lexer tests must accept the positive case and detect the negative case at the specified phase. Fragments assume appropriate enclosing declarations and file roles.

- Positive — `let x = true; // ok`
- Negative — `@`
