# Changelog

## Unreleased • Memory reconstruction

* Added the `memory STORE` command, component effects, evolving trace links and candidate rejection records. Start a fresh store for schema 6.
* Lowered eligible region operations into safe Rust calls and checked post-call state across all test slots.
* Added [reproduction instructions](memory/README.md), control cases, an interactive trace and measurements against 0.1.0.

## 0.1.0 • Initial engineering preview

* Added the Rust core and CLI, build reconstruction, Clang inventory and deterministic cross-unit analysis.
* Generated separate safe Rust libraries, a limited standalone executable, scoped borrows, projections, bounded copy slices and owned reductions.
* Added native and checked C comparison, program and mutation observers, explicit decisions, immutable revisions, reuse and rollback.
* Added optional LLVM pointer and lifetime tracing, allocation denial, ownership hypotheses and lost-event rejection.
* Added regression tests, continuous integration, six library evaluations, synthetic 2,048-file experiments and the offline design.
* Fixed large AST transport, mixed compiler header tracking, overlapping writer invalidation and file-local symbol stability across project relocation during evaluation.
* Public ABI replacement, general pointer ownership and unrestricted application conversion remain open.
