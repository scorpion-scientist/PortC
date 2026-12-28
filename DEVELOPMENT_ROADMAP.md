# Development roadmap

The current engineering preview combines initial build, translation, reference checks, persistent revisions and scoped diagnostics. M0 through M4 in the design have exercised subsets. M5 and M6 remain partial. Finite test success permits review under a stated contract. It never authorizes silent replacement.

The estimates below are planning ranges for one engineer familiar with Rust and LLVM. They cover the next scoped increments, not a projection for arbitrary C. Re-estimate after each independent trial.

| Priority | Deliverable and dependency | Exit test | Risk and estimate |
|---|---|---|---|
| 1 | Source and ABI identity, header definitions, explicit interface contracts. Builds on current unit inventory. | Reconstruct selected Make and CMake targets, match symbol and layout oracles, hold ambiguous variants and revalidate tool changes. | Compiler extensions, 3–5 weeks |
| 2 | Caller-aware ranges and field-level effects after 1. Derive CFG, use-def, pointer inclusions and SCC summaries. | Distinguish safe projection, adjacent mutation, escapes, aliasing and unreachable test domains. Every discharged precondition links to evidence. | Precision and cost, 5–9 weeks |
| 3 | General span and allocation semantics after 2. Add initialized ranges, byte transfer, lifetime and fallible allocation events. | Preserve old data after denial, invalidate aliases on success, detect partial overwrites and wrong cleanup. | C provenance and custom allocators, 4–8 weeks |
| 4 | First complete library region after 2 and 3. Reconstruct a container, users and boundary together. | Preserve identity-sensitive reads, order, deletion, reinsertion, error and release. Demonstrate a real switched caller in an isolated target. | External dependencies, 6–12 weeks |
| 5 | Further verification and scale in parallel with 2–4. Batch compilation, isolate failing cases, add aggregate memory limits and interruption tests. | Compare against current unbatched oracles, detect all known mutants and reproduce edited/clean equivalence across schedules in a large native project. | Observer bias, 4–8 weeks |
| 6 | New held-out transfer and release readiness after 4–5. | Publish exact targets, full funnel, independent replay, outstanding manual work, runtime and memory. Require review of unsafe boundaries, permissions and licensing. | Target diversity, 3–6 weeks |

Prioritize real caller behavior and elimination of unsound acceptances before increasing the function count. Retain generated C and Rust evidence. A failed experiment stays in the record even after a revised algorithm works. Keep prior research and raw client inputs outside release archives.
