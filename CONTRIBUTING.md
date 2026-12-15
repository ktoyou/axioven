# Contributions
Follow AGENTS.md. Link the requirement ID in each change, include a failing case and a successful case, and review diagnostic changes as API changes. Request owner review for specification edits. Branch protection and required owner checks remain deployment tasks.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```
