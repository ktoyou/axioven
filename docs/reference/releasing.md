# Release procedure

Use a clean checkout on the target host. Prepare a recent stable Rust compiler with edition 2024 support, the host C toolchain, Node.js, npm, Git, Python 3.9 or later and Z3. Install wasm32-wasip1 for the WebAssembly tests. Keep the Cargo and npm locks. Use a private, trusted directory with sufficient free space. Run these commands from the repository root.

## 1. Qualify behavior

* Follow [CONTRIBUTING](../../CONTRIBUTING.md) and review applicable [compatibility guarantees](../../specs/1.0/compatibility.md). Confirm the package, CLI, lockfile and editor versions agree.
* Test a clean install in an empty prefix. Set AXIOVEN_BIN to the installed command when running the conformance and input suites. Recheck old manifests, public interfaces, negative examples and protocol behavior. Exercise C clients and both supported command targets.
* Review [dependencies and deployment risks](security.md). Resolve release blockers. Check broker integration jobs and the documented evidence matrix. A new violation, false proof, missing mandatory test or unresolved critical finding blocks qualification. Preserve intentionally failing regression fixtures.
* Run the [performance comparison](performance.md) on a matching host with the intended executable. Investigate threshold breaches. Store the executable hash and raw measurements.

## 2. Assemble and test

```sh
python3 -B tools/build_release.py
python3 -B tools/build_release.py --target-dir target/distribution-repeat
cmp target/distribution/release/axioven target/distribution-repeat/release/axioven
python3 -B tools/test_package.py
npm ci --prefix editors/vscode --ignore-scripts
(cd editors/vscode && npx @vscode/vsce@4.1.1 package --out ../../target/axioven-1.2.0.vsix)
python3 -B tools/package.py --vsix target/axioven-1.2.0.vsix --output-dir target/release-bundle
python3 -B tools/package.py --vsix target/axioven-1.2.0.vsix --output-dir target/release-repeat
diff -r target/release-bundle target/release-repeat
AXIOVEN_VSIX="$PWD/target/release-bundle/axioven-1.2.0.vsix" node tools/test-vscode.mjs --packaged
```

Each archive output directory must be new. The build driver selects the CLI package and remaps source paths before linking. The packaging driver checks CLI identity, input paths, archive contents, editor metadata and version. It normalizes file order, permissions and timestamps. The editor test opens a temporary profile with a copied bank project. The installed command remains separate from the extension.

For a CLI-only archive omit --vsix. Check SHA256SUMS with `shasum -a 256 -c SHA256SUMS` on macOS or `sha256sum --check SHA256SUMS` on Linux. Extract the archive into a fresh directory, point AXIOVEN_BIN at its absolute bin/axioven path and rerun `node --test tools/compatibility.test.mjs tools/limits.test.mjs`. Run check, test and run inside the extracted examples/verified directory. In examples/web run web check and test, then point AXIOVEN_BIN at the extracted executable for `node --test tools/web.test.mjs` from the repository root.

## 3. Decide and record

Review both platform results, tool versions, checksums, security dispositions and solver limitations. Require owner acceptance of any changes to the compatibility boundary. Review the [status log](../../.axioven/STATUS.md) and confirm the candidate commit matches the remote branch with every required CI job green. A failed gate stops distribution until the issue is resolved and checked again.

The Linux workflow stores its archive and checksums as a build artifact. Retention is subject to repository settings. Release publication, code signing, notarization and registry distribution are separate actions. Keep the previous executable and source revision available for [rollback](migration.md).
