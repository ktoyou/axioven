# Working on Axioven
Read the relevant specs and acceptance criteria first. The owner controls approved requirements. Propose a change when requirements conflict. Never silently edit them.
Preserve tests, checks and constraints. Never weaken a test to pass CI, hide an error or add a fake implementation.
Require separate justification for unsafe code and a concrete need for each dependency. Avoid unrelated large refactors and irreversible shortcuts.
Record significant design choices in ADRs. Add checks for every change and run the contribution gates. Record actual results in .axioven/STATUS.md. Claim only executed tests and implemented features.
