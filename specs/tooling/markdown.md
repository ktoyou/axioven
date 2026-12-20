# TOOL-MD-014 · Human-readable specifications · 1.x · Draft

## Purpose and ownership

The owner requested an optional Markdown layer and approved four mandatory sections on 20 December 2026. A document describes intent in everyday language. A formal contract is an executable Axioven specification. The CLI, layout and validation choices below are proposed tooling conventions.

## Structure

Use a nonempty top-level H1 title and one top-level H2 for each role, in any order. Either spelling in each row names the same role. Ignore letter case, surrounding whitespace and the distinction between е and ё in приёмки.

| Role | English | Russian | Question |
| --- | --- | --- | --- |
| purpose | Purpose | Назначение | Who needs this and why? |
| behavior | Behavior | Поведение | What should the user observe? |
| logic | Logic | Логика | Which rules and decisions produce that result? |
| acceptance | Acceptance criteria | Критерии приёмки | Which examples show that the result is right? |

Allow other sections, subheadings, Markdown lists and inline formatting. Require visible alphanumeric text in each required body. Headings, comments, fenced or indented code blocks and blank lines alone do not count. Nested headings inside quotes or lists cannot introduce a role. Do not fetch links, render HTML or execute any content.

## Commands and semantics

* From a directory with a regular axioven.toml marker, `axioven spec init NAME [--lang en|ru]` creates a UTF-8 draft at `specs/NAME.spec.md`. English is the default. Accept slash-separated name components made of letters, digits, underscores and hyphens. Create missing directories. Refuse links, traversal and existing files. Prompts are HTML comments. A fresh template needs human input to pass.
* `axioven spec check` checks only these Markdown documents recursively in the root project's specs tree, in stable path order. No src directory, resolved dependency, companion or implementation is needed. A project with zero documents succeeds and reports zero. Ordinary Markdown stays out of scope.
* `axioven check --with-markdown` additionally checks the Axioven project. A companion is the regular .spec.axv at the same relative stem, if present. This associates files for navigation only. Ordinary check, run, fmt, diff, test, verify, audit and agent inputs stay unchanged.
* Support trailing `--format json` for creation and checks. Report schemaVersion 1, file paths, companion or null and required heading lines on successful validation. Never include the prose in reports. Fail on the first invalid document with E6501, phase markdown, a source location and the affected role where applicable. Use existing E0001 for arguments and project I/O. Bound each Markdown file to 1 MiB and the collection to the usual project file, byte and entry budgets.

## Acceptance and limits

The [bank transfer](../../examples/verified/specs/transfer.spec.md) must pass independently and alongside its formal counterpart. A draft with a missing Logic heading, an empty acceptance list or two headings for behavior must fail even when code samples include the missing text. A rejected creation must preserve the owner's file. The [CLI tests](../../crates/axioven-cli/tests/cli/markdown.rs) cover these cases, languages, nested paths and opt-in isolation.

Validation establishes structure only. It cannot infer intended meaning, prove equivalence, fill in a program or turn acceptance examples into executed tests.
