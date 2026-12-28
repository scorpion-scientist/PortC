## Release ledger • 0.1.0

<span class="badge shipped">Implemented</span> The command-line application and core library work on trusted, single-threaded x86-64 Linux projects. The engineering preview preserves all original sources. The design describes both the current system and the broader target. Use this ledger to distinguish them.

| Gate | Evidence in this release | Remaining work |
|---|---|---|
| M0 • Reference | Native C, checked C and Rust probes. A changed arithmetic operation affected 122 of 366 observations. All three shared-graph corruptions were detected. | Link test domains to legal caller states. Check unobserved effects and boundaries. |
| M1 • Build | Selected CMake databases, explicit source lists, GCC and Clang compilation, transitive headers, linked effects, local origin constraints and selected target builds. | Full build recipes, header implementations, ABI matrix, memory SSA and interprocedural alias summaries. |
| M2 • Rust | Nine of ten functions in the two-file records example passed 1,068 comparisons. A separate no-input program reproduced its two lines, file state and exit code 12. | General I/O, callbacks, global state, caller migration and public API replacement. |
| M3 • Revision | Header and leaf edits, invalidation, reuse, manifest refusal, clean-output equality, rollback and relocation tests. | Exhaustive crash injection, deduplication and toolchain/environment tracking. |
| M4 • Diagnostics | LLVM full and selected modes, epochs, direct pointer stores, live links, identity, resize outcomes, denial schedules and file-state checks. Trace loss blocks publication. | Arbitrary byte copies, one-past provenance, custom allocators and concurrent programs. |
| M5 • Ownership | One bounded Vec lifetime, scoped borrows, read-only projections, disjoint slice copying and partial policy elimination. | Discover and migrate unknown containers with their clients. Disambiguate delegated destruction. |
| M6 • Transfer | Real libraries, worker-count equality and 2,048-file generated stress. | Large real application migration and representative performance studies. |

### Measured transfer

<span class="badge research">Application measurement</span> Across six C library targets, PortC analyzed **221 files and 1,453 functions**. It emitted and compiled 26 safe Rust bodies. Of those, 25 matched on 2,776 completed observations under declared conditions. A checked C driver trapped on the other. There were 1,419 unsupported functions and nine holds in total. No C ABI was replaced.

| Target | Function definitions | Verified private equivalents | Interpretation |
|---|---:|---:|---|
| zlib 1.3.1 | 152 | 3 | First frozen transfer |
| LZ4 1.10.0 | 278 | 4 | First frozen transfer |
| libpng 1.6.44 | 464 | 5 | Known family, after fixing AST transport |
| c-algorithms | 198 | 7 | Development retest after field projection, originally zero |
| CLAPACK BLAS | 151 | 0 | Explicit array and alias contracts missing |
| json-c 0.18 | 210 | 6 | Additional frozen transfer, two scalar projections |

The first libpng attempt hit a 128 MiB file limit. The frontend now reads a bounded AST pipe and decodes one declaration at a time. An independent GCC UBSan replay reproduced signed overflow in the generated private call to png_safe_add. Its checked invocation does not establish reachability through the library's public API. The decision remains unresolved.

<details><summary>Scalability, incremental costs and independent checks</summary>

* An earlier application build verified 2,048 connected synthetic arithmetic functions with 249,856 comparisons in 411.028 s. A later compile-only run emitted identical Rust in 102.885 s. There is no general migration estimate in that experiment.
* On a 192-file synthetic family the one, two and four worker times were 15.859, 8.531 and 7.699 s. All three Rust and decision digests agreed. The host quota was two CPUs. Timings are individual runs.
* A 128-file cold verification took 23.833 s, an unchanged rerun 4.394 s, a leaf edit 4.647 s and clean recomputation 24.334 s. The edited and clean source and decision hashes matched.
* Initial repeated runs changed ten observation digests because file-local names incorporated absolute paths. Project-relative names fixed this for sources inside the root. Two optimized runs across all six targets then agreed on all 25 accepted evidence records.
* The shared graph produced 1,953 full events. Reduced detail under a selected root produced 615. The queue had zero tracked live heap allocations after normal execution and each of three forced allocation denials. Both return transfer and delegated destruction fit the observed normal run.

</details>

### Operational contract

The shipped schema is 5. Run `portc verify INPUT --trust -o STORE` for differential checks. Use `portc migrate INPUT --verify --trace --trust -o STORE` to include LLVM diagnostics. An intact run contains a JSON report, function decisions, a unit index, facts, a manifest and conditional artifacts. A pending candidate is separate from the accepted crate. Inspect the documented domain, especially non-null, initialization, disjointness, arithmetic and allocation assumptions. Keep manual changes outside the store.

The app requires trusted compilers and project inputs. Its resource limits and temporary directories do not isolate filesystem, network or process permissions. Use a disposable external environment for unfamiliar code. The full result matrix and replay commands ship in `benchmarks/RESULTS.md` and `TESTING.md`.

<span class="badge planned">Next engineering gate</span> Recover signed ranges, nullability and escape information for one projected accessor and its actual callers. Evaluate swapped callers, neighboring-field mutations and failure transitions under an independent observer before replacing a real boundary.
