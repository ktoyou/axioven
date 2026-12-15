# TOOL-CLI-001 · 0.1 · Draft

## Goal and normative owner requirement
Create projects, check, run, report verification evidence and reject missing proofs in strict mode.

## Draft terminology, semantics and limits
A project has an axioven.toml marker, src and optional specs directories. One global namespace. run requires a parameterless Unit main. verify never runs code. Each predicate requires proof for strict success. No solver.

## Acceptance and related tests
The cli tests must accept the positive case and detect the negative case at the specified phase. Fragments assume appropriate enclosing declarations and file roles.

- Positive — `axioven new bank`
- Negative — `axioven verify --strict on bank fails`

The [command reference](../../docs/reference/cli.md) defines Draft discovery, stream, strict mode and evidence semantics. The nested_sources_and_call_span test covers recursive discovery.
