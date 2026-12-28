# Experimental findings

## What changed

The feature automatically reconstructed **eight of eight** deliberately supported memory functions. PortC 0.1.0 accepted **zero of eight**. Each new function received a representation, compiled in a separate Rust crate under `forbid(unsafe_code)`, and passed the recorded comparisons. Across the eight positive and nine conservative functions, this is 8/17 selected, 8/8 compiled, 8/8 conditional matches, 8/8 safe generated bodies and 9/17 held. None replaced an existing public C interface.

The capability is narrow. The test panel is a development set, with legal region layouts supplied by the test harness. It does not estimate coverage of arbitrary codebases. The program adapter discovers the fields, operations and call argument mapping from the Clang tree. The embedding of actual caller-owned memory into a dense region remains a caller precondition.

| Function | Result and observer | Cases |
|---|---|---:|
| touch | Create object links in both directions, mutate payload and read through another handle | 6,561 |
| observe | Write along next, read along parent | 6,561 |
| ring | Establish a cycle, traverse it | 6,561 |
| identify | Test identity with a read-only region | 6,561 |
| relink | Resolve a link, reborrow the same region in another file | 6,561 |
| update | Write and observe a potentially aliased scalar cell | 243 |
| pass | Cross-file scalar forwarding | 243 |
| windows | Two overlapping or distinct subranges with ordered writes | 243 |
| **Total** | **Zero differing rows** | **33,534** |

The linked two-file panel took 1.0002 s in the final measurement versus 0.2658 s in the baseline, which ran no private comparisons on that input. The report for the panel occupies 23,833 bytes beyond existing evidence. Seven of the eight signatures borrow exclusively, and one is shared. No automatic owning-value promotion was attempted. The nine conservative cases exercise retention, callback dispatch, mutexes, thread creation, atomics, conditional free, conditional creation, returned allocation and recursion. All nine retained C. No new compiler failure, exercised undefined behavior trap or accidental approval was observed in these panels. A held function provides no behavioral validation.

## Ownership, aliasing and mutation controls

The separate protocol program records 69 events for a loan and 71 for ownership. One run writes the local through a retained callback alias and prints 42. The other allocates, calls the same callback, releases in a different file and prints 17. Both runs matched uninstrumented reference C. The single observed heap allocation in this protocol had no uniquely inferred ownership policy. Return transfer and delegated release both fit. This is a useful refusal. A rate of successful ownership reconstruction beyond the fixed borrowed domain is not established.

The 17-node mixed-operation driver executed two million iterations per launch. It compared all payloads, next and parent edges, and a running result after the first 512 iterations and at the final iteration. Each correct Rust variant matched all 513 sampled snapshots. A wrong reverse link changed 513/513. This observer is independent of the per-function generator. Its client loop and identity mapping were hand-written. Intermediate states between sampled points could still differ.

The bounded Z3 4.13.3 test varied roots, all two-link topologies on three objects, all slot permutations, and 32-bit payloads for the abstract observe operation. The disagreement formula was unsatisfiable. A version reading prior state produced a satisfying model. This is a bounded law of the encoding. No solver checks the entire translator. See `results/laws.json` for the counterexample.

## Transfer and regressions

[Original](results/external-base) and [feature](results/external) builds used the same pinned external harness. Both accepted 7/198 c-algorithms definitions across 19 files and 3/152 zlib definitions across 15 files. The [evidence comparison](results/library-comparison.json) matched for all ten, including 812 and 287 observed calls respectively. Neither library gained an accepted function. They are prior research targets. Still missing are variable extents, arbitrary record combinations, nullable links, opaque allocator policies and safe adaptation of real client state.

The original records and owned-buffer examples retained 9/10 and 1/1 conditional matches. The shared graph, reallocation and queue trace workloads retained their event counts. The full local suite includes nine CLI tests, six core tests and both Python control suites. Changes to a callee removed its caller, differently ordered schemas were held, renaming identifiers preserved eligibility and stale memory evidence was refused. Test harnesses use native trusted input.

## Throughput and overhead

Debian 13 x86-64, two-CPU quota, 8 GiB memory limit, Clang/LLVM 19.1.7 and Rust 1.100.1, optimized PortC. The large runs overlapped other engineering work. Each scale point is a single run. The one/two-worker elapsed ratio is descriptive. Toolchain builds, file caching and scheduling confound any speed estimate. Do not infer a speedup from the baseline taking longer despite generating nothing.

| Synthetic alias fan-out | Compiled / verified | Wall s | Parent peak KiB | Largest child KiB |
|---|---:|---:|---:|---:|
| Original, 1,000 files, 2 workers | 0 / 0 | 72.377 | 11,832 | 63,516 |
| Feature, 1,000 files, 1 worker | 1,000 / 0 | 139.391 | 86,428 | 102,244 |
| Feature, 1,000 files, 2 workers | 1,000 / 0 | 65.399 | 86,908 | 102,460 |
| Streamed report, 1,000 files, 2 workers | 1,000 / 0 | 74.664 | 15,488 | 102,404 |

The 1,000-file experiment used translate. The three generated source and decision hashes matched. A complete JSON tree with repeated alternatives drove memory overhead. Streaming reduced observed parent peak by 82.2%. Child peaks are separate high-water marks. Total concurrent RSS was not measured.

The 48-file verification trial made 11,664 comparisons on a cold run in 10.642 s. Unchanged replay took 1.941 s with 48 reused checks. A leaf edit took 2.360 s with 47 reused checks. Clean recomputation took 10.952 s and matched the edited decision and source hashes. Reused comparisons are historical observations.

The optimized client benchmark used nine measured launches per variant after warm-up, rotating order. Median C runtime was 21.719 ms, direct-slot Rust 22.535 ms (1.04× C) and permuted-slot Rust 34.122 ms (1.57× C). Each slot occupied 24 bytes on this host. A first run with background activity measured 22.682 ms and 57.2 ms for C and permuted Rust. The follow-up added direct slots and ran after the large trials. Mapping cost and its effect on optimization are material in this workload. The measurements include startup and output and exclude converting a live external graph or maintaining a handle map. They give no universal overhead bound.

## Evidence map

* [Baseline](results/baseline.json), [pre-stream feature](results/feature.json) and [final feature](results/final.json) contain the command-level summaries and protocol observations.
* [Scale](results/scale.json), [streamed repeat](results/streamed.json), [runtime](results/runtime.json) and [bounded check](results/laws.json) contain stage metrics, hashes and measured data.
* [Generated Rust](results/generated.rs), [one complete decision](results/touch.json), [observed link changes](results/timeline.json) and [MemorySSA diagnostic](results/memoryssa.txt) connect the analyses to tangible outputs.

The most valuable next milestone is a checked adapter from an existing application's live objects to region handles. Measure one real client end to end before expanding representation families. Treat outside retention, allocation failure, synchronization and identity at the boundary as blocking requirements.
