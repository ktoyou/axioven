# Translate Markdown into a proposed Axioven contract

Available in source builds after 1.0.0. Start with a [structured Markdown document](markdown.md). You can use a directory containing only an axioven.toml marker and a specs directory. The first implementation can come later.

## A bank transfer from scratch

Read the [Russian requirements](../../examples/rejections/specs/transfer.spec.md) and a [self-contained translation](translation/transfer.spec.axv). The proposed contract defines Money, Account and Receipt locally. It checks refusal reasons in order. With 9.50 already credited and a 10.00 limit, a transfer of 0.50 succeeds and one of 0.51 fails. A zero transfer to the same account reports InvalidAmount first. All three examples can run once the operation has an implementation.

To try the same starting point, run these commands from a checkout with the new axioven executable on PATH. The copy deliberately leaves out the existing formal contract and implementation.

```sh
axioven new transfer-review
cp examples/rejections/specs/transfer.spec.md transfer-review/specs/
cd transfer-review
axioven spec check
axioven spec translate transfer --prompt > task.json
```

Open task.json before sharing it. It contains instructions, a syntax example, an exact sourceDigest, the whole Markdown document, its existing formal companion if any, selected context and the response schema. Links in the text are never followed by Axioven. Project code and unrelated documents stay out of the prompt. The revision covers the local formal project and resolved package graph as well as the selected Markdown.

## Choose a translator

**Codex CLI.** With a trusted, authenticated [Codex CLI](https://developers.openai.com/codex/noninteractive/) on PATH, run the following command only when the document may be sent to that provider. Usage can count against the account's limits. Inspect the local prompt first if it may include sensitive information.

```sh
axioven spec translate transfer --agent codex > review.json
```

Axioven runs one ephemeral read-only session in a temporary directory, skips user configuration, disables the shell tool and web search, and requests a schema-constrained answer. It uses the installed CLI's authentication. A nonzero exit, timeout after 180 seconds or invalid reply stops translation. Check `codex exec --help` for the required flags and `codex login status` for access. Use the JSON exchange below if your client lacks those options.

If domain types already live in a separate file, explicitly include it. For instance, inside the existing [rejections project](../../examples/rejections), run `axioven spec translate transfer --agent codex --include accounts --include cases > review.json`. Both files become visible to the agent. The same selection works with `--prompt`. Only the target companion can be proposed for replacement.

**An existing chat or another model.** Give the exported task.json to the chosen agent. Save its JSON answer as reply.json without Markdown fences. The four required fields are sourceDigest copied from the task, contract containing the complete formal file, assumptions as a list of strings and questions as a list of strings. Check the reply locally.

```sh
axioven spec translate transfer --stdin < reply.json > review.json
```

Both methods use the same checker. Keep task, reply and review files private and outside the source trees. Never redirect output to the Markdown file or its companion. A shell truncates a redirected file before starting Axioven.

## Review and decide

```sh
axioven spec review transfer < review.json
```

* **NeedsClarification** shows the questions. Resolve them in the Markdown and translate again. Such a reply must have an empty contract and has no approval digest.
* **PendingOwnerReview** shows a statically checked contract. Check every guarantee, the priority of rejection reasons, units, rounding and the examples against the original text. Compare any existing contract with its proposed replacement. The list of missing implementations covers the root project. A static check cannot establish fidelity to prose. It runs no cases or proofs.
* A failed command exits with status 1 and a JSON diagnostic. E6501 identifies a Markdown problem. E6502 identifies a translation, revision or review problem. Invalid Axioven retains its compiler diagnostic and source location where available. The diagnostic includes the rejected reply in `rejectedTranslation`. Correct that object, resubmit it with `--stdin` and inspect a new review. Add `--format json` to review for structured output.

Only the owner should take the following step. Replace the quoted placeholder with the full digest displayed for the review you actually read. Keep other writers out of the project during approval.

```sh
axioven spec approve transfer 'sha256:REVIEWED_DIGEST' < review.json
```

The CLI rechecks the proposal, compares the digest and writes exactly specs/transfer.spec.axv. A change to the selected Markdown, any formal source, resolved package graph, proposal text or assumptions invalidates the decision. Discarding a proposal takes no action. The digest identifies reviewed content. Enforce owner identity with filesystem and repository permissions. The MCP server remains read-only.

Once the missing functions exist, run `axioven check --with-markdown`, `axioven test` and the usual verification workflow. Future Markdown edits need an explicit translation or manual change. There is no background synchronization.

## Limits

The Markdown file, combined formal context and agent response each have an independent 1 MiB limit. Reviews on stdin have a 2 MiB limit. Standard project budgets apply to the in-memory candidate. A translation must declare at least one operation in the target. Missing root implementations are allowed during review. Dependencies and any implementations already present must pass static checks against the proposed signatures. See [TOOL-TRANSLATE-015](../../specs/tooling/translation.md) for the draft contract and [ADR-0048](../adr/0048.md) for the design.
