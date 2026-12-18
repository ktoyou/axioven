# REL-DIST-004 · Distribution and acceptance · 1.0 · Draft

## Purpose and rules

Distribute the approved [version 1 language](language.md) as a local command on macOS arm64 and Linux x86_64. The CLI, locked workspace and installable editor package must agree on 1.0.0. Use the host Rust toolchain for generated commands. Z3 remains optional. A target that cannot be built or a proof that cannot be obtained must fail its applicable gate.

Build the CLI from the locked dependency graph. Publish a portable directory inside a gzip-compressed tar archive with a single versioned root. Include the executable, MIT license, getting started instructions, a version and digest manifest and tracked example sources. Keep editor binaries separate. Exclude developer caches, user settings, credential files, broker data, build products and temporary projects. For identical input bytes and tool versions, assembly must be deterministic. Record SHA-256 checksums. A checksum detects accidental corruption and cannot authenticate an untrusted download.

## Acceptance

Release builds remap the local home, Cargo cache, workspace and target paths. Check the command for residual build-machine paths before bundling it. Compare fresh build directories on the same host and document any binary differences separately from archive repeatability.

1. Test the [compatibility corpus](compatibility.md) against the installed and extracted command. Build the [VSIX](../tooling/vscode.md) and check a real editor with an isolated profile. Reject a version mismatch or a bundle that contains the compiler.
2. Run the compiler, application, editor, MCP, target, solver and broker suites. Exercise [input limits](security.md), [performance comparisons](performance.md), a legacy source project and invalid inputs. Verify that every supported platform produces a usable archive. Rebuild the archive and compare bytes. Reject modified archive contents.
3. Document prerequisites, verification limits, migration and rollback. Record actual results in [status](../../.axioven/STATUS.md). Distinguish readiness for local use from an authenticated network deployment. Never publish to a registry during qualification.

See [packaging tests](../../tools/test_package.py) and the [assembly driver](../../tools/package.py). Cross-toolchain bit identity, signing, notarization, public marketplace publishing and unattended installation are outside this profile.
