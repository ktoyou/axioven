# Write a specification in Markdown

The optional Markdown layer is available in source builds after 1.0.0. It lets people agree on behavior before an executable contract exists. A reviewer can read the entire document without learning Axioven syntax.

## Start with a question

Run these commands from a new project or use an existing directory containing axioven.toml.

```sh
axioven new payments
cd payments
axioven spec init transfer
```

Open `specs/transfer.spec.md`. Replace the title and fill in the four sections. The comments are prompts and do not count as content. The same command with `--lang ru` creates a [Russian draft](../../examples/rejections/specs/transfer.spec.md) instead. Names such as `billing/refund` create subdirectories under specs. Existing files are never replaced.

```md
# Transfer between accounts

## Purpose

The account holder needs to pay someone without spending reserved funds.

## Behavior

Show a receipt with both new balances on success. A refusal leaves both balances unchanged.

## Logic

Only the balance above the reserve is available. The recipient may reach the account limit but cannot exceed it.

## Acceptance criteria

- With 100.00 on the account and 10.00 reserved, sending 90.00 to an empty account with a limit of 100.00 leaves 10.00 and 90.00.
- Under the same conditions, sending 90.01 leaves 100.00 and 0.00.
```

Use one title. Each of the four roles needs one second-level heading and meaningful text. Write them in any order. Additional sections can cover inputs, rejected cases, edge conditions, terminology or decisions still open for review. The [format reference](../../specs/tooling/markdown.md) lists the accepted English and Russian headings.

## Check the document

```sh
axioven spec check
axioven spec check --format json
```

The check reads only files ending in `.spec.md` under the current project's specs directory. It needs no implementation or solver. No documents is a valid result. A missing, repeated or empty required section produces E6501. Fix the section identified by the file and line. If a heading is missing, the diagnostic points to the end of the document.

## Add an executable contract when ready

Write the companion by hand or [ask an agent for a translation](translation.md). You can inspect the resulting contract and example cases before writing the first implementation. Approval is a separate owner action.

Keep the same relative path to pair the documents. The transfer example includes an [English description](../../examples/verified/specs/transfer.spec.md), a [formal contract](../../examples/verified/specs/transfer.spec.axv), an [implementation](../../examples/verified/src/transfer.axv) and [executable cases](../../examples/verified/specs/scenarios.spec.axv).

```sh
axioven check --with-markdown
axioven test
axioven verify --solver z3 --strict
```

The first command runs static checks and validates the Markdown structure. The JSON report separates `markdown.status` (StructureChecked) from the compiler verdict. A companion path is a navigation aid. A null companion is valid for a standalone draft. Review the meaning of the text against the formal contract yourself. Only the formal project supplies executable cases and proof obligations.

The default check, formatter, compiler, agent graph, semantic diff and verifier ignore the prose. Review Markdown changes with a normal file diff. Use `axioven spec check` as a separate review step if you want to check prose before the code is ready.
