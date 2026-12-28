# Implementation status • Memory reconstruction branch

See the [branch guide](memory/README.md) for schema 6, component effects, evolving links, alias-preserving regions and the [new measurements](memory/RESULTS.md). The following table records the original 0.1.0 baseline.

This is a working engineering preview. The source of truth for counts is [measured results](benchmarks/RESULTS.md). Read the [limits](LIMITATIONS.md) before reusing output. No production replacement of a public C library is claimed.

| Subsystem | Delivered and exercised | Next blocking question |
|---|---|---|
| Build | Directory, file, explicit list, compilation database, real CMake targets, mixed GCC/Clang test, compilation and optional link | Recover complete build graphs, generated artifacts, extensions and ABI variants |
| Syntax | Clang JSON declarations, source ranges, typed operations, implicit conversions, uses, macros through expansion | Persist precise macro origin and header-only definition contracts |
| Semantics | Typed scalar expressions, casts, local state, lazy branches, bounded counted loops, fields, wrapping arithmetic under definedness assumptions | General CFG, effects, range proofs and recursive summaries |
| Knowledge | Versioned unit facts, qualified linkage, call closures, reverse effect propagation | Global object identities and scalable inverse dependence queries |
| Pointers | Local origin constraint worklist, dynamic frames, allocation epochs, offsets, retained aliases and observed relationships | Interprocedural memory, byte copies, stale references and address generations |
| Tracing | Selected or full LLVM recording, replay, loss detection, process observations, allocation-denial experiments | Automatic witness generation for arbitrary input protocols |
| Shape | Contiguity, resize, parent sharing, cycle and ordering evidence, bounded slice and owned-buffer emitters | Infer semantic operation boundaries and observer closure in unseen clients |
| Ownership | Local borrowing and owned reduction rules, per-object policy elimination, conditional destructor witnesses | Separate transfer from delegation and prove cleanup on unexecuted exits |
| Rust | Independent Cargo sources, scalar and record functions, copy slices, Vec fold, linked calls, limited standalone executable | Migrate interacting modules and boundary adapters with explicit contracts |
| Verification | Native and checked C, Rust comparison, typed inputs, evidence reuse, mutation and process controls | Caller-derived input domains, independent multi-operation oracles and formal checks |
| Decisions | Six explicit states, reasons, constraints, provenance, check output, counterexamples | Per-assumption review and revocation history |
| Parallelism | Bounded analysis, object and verification workers, deterministic merge, worker and contention metrics | Aggregate budgeting, batching, reducing repeated compiler work |
| Revisions | Locked snapshots, manifests, dependency rehash, source re-discovery, rollback, clean oracle | Stress process interruption at every publication step, prune safely, handle toolchain changes |
| Delivery | CLI, reusable core, scripts, CI definition, offline HTML, examples, benchmark inputs and results | Release policy, platform matrix and distribution license |

## Resume here

The baseline uses schema 5. This branch uses schema 6. Start a new store when upgrading from experimental versions. Use `bash scripts/check.sh` and the [reproduction guide](TESTING.md). Existing archives are independent baselines and are not prerequisites. The baseline’s last candidate policy is the direct-field projection. It expands coverage to simple accessors on pointer-containing records. It cannot determine who owns their pointed-to objects.

The next unit of work should connect one projected accessor to its real callers. Recover nullability, field initialization, scalar ranges and escape obligations. Emit an independently executable test of the caller path, including a failing allocation or cleanup case if relevant. Compare a held-out library against the frozen current release. Do not use the same tuned library as an independent test. See the [roadmap](DEVELOPMENT_ROADMAP.md).
