# TOOL-PKG-004 · Local package management · 0.7 · Draft

## Model
A project may define a package name under [package] in axioven.toml. A legacy empty marker denotes a standalone root. Each [dependencies] entry maps a package name to a local directory relative to the declaring manifest. Names use ASCII letters, digits, hyphens and underscores. Resolve a closed graph below the top-level project, without network, scripts or symbolic links. Reject escaped paths, missing manifests, invalid TOML, ambiguous names, name mismatches and cycles. Directories under src and specs cannot be packages. Support shared transitive dependencies once. Resolve at most 256 packages.

## Language boundary
Load each selected package once. Keep application paths unchanged and prefix dependency paths with the package directory. Require named modules in libraries. A module belongs to one package. Each import must target the same package or a direct dependency. LANG-FOUND-004 visibility rules still apply. Only the root can supply main or a project-wide architecture policy. Check the combined program for signature, effect and security rules. The editor must include unsaved library changes in the consuming project. Root formatting must never rewrite dependencies.

## Commands and acceptance
Use package list for the deterministic graph and package add DIR or package remove NAME to edit only direct root dependencies. Check the candidate graph before replacing the manifest. Preserve unrelated TOML and comments. Never delete library sources. The next check validates source references. Support --format json. Report E6201 for manifest or resolution failures and E6202 for violations of source package boundaries. Test a real cross-package program, a shared dependency, manifest failures, undeclared imports, private types, editor updates and root-only formatting. Registry access, downloads and version solving are deferred.
