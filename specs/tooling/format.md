# TOOL-FMT-003 · Source-preserving formatting · 0.7 · Draft

## Invariants
Check the complete project first. Format ordinary code, brace contracts and declarative files with the compiler lexer. Keep raw tokens, literal escape sequences, line comments and their order. Keep the line layout and four-space levels of indentation-sensitive clauses. Preserve CRLF files. Use four spaces for each brace level. Normalize punctuation, operator and parameter spacing. Split compact statement blocks. Leave at most one blank line between groups and finish nonempty files with a newline.

## Checks and writes
Re-lex every candidate and compare original token spellings. Recheck the candidate project and require a second pass to produce identical bytes. On any failure publish no edits. The initial check mode lists changed paths without writing and returns 1 for drift. Default fmt writes only the listed files after preflight. Check for intervening edits and stage a replacement in the same directory with original permissions. Publication is atomic per file. No whole-project transaction is promised. The language server returns edits for an open document only and never writes.

The CLI formats root sources only. A document request formats its explicitly selected file, including an open library document. Preserve package ownership when rechecking.

## Acceptance
Compare examples before and after formatting, including executable cases, interpreter results and solver outcomes. Check quoted comment delimiters, Unicode, nested generics, unary and binary operators, inline comments, line endings, invalid syntax, preflight failure and repeated formatting. Reject any formatting invariant failure with E6101.
