# PortC 0.1.0 measurements

Measured on x86-64 Debian 13 with a two-CPU cgroup quota and 8 GiB memory limit, AMD EPYC 9V74 host. Rust 1.100.1, Clang/LLVM 19.1.7, GCC 14.2.0, CMake 3.31.6. PortC used the Cargo development profile unless specified. Timings are single runs in a shared environment except the separate runtime sample. Other engineering jobs overlapped some long runs. Use these values for planning a repeat experiment, never as hardware-independent speed claims.

[Protocol](PROTOCOL.md) · [Reproduction](../TESTING.md) · [Limitations](../LIMITATIONS.md)

## Library transfer

A file is one selected C translation unit. Each cold run below discovered, parsed and analyzed every file in the row. Functions are definitions in those source files, including local ones. Included header bodies are outside the denominator. Every eligible function in this table was emitted into the safe Rust candidate crate and compiled. Accepted means conditional agreement inside the private API contract. No entry point was replaced. The final column describes files containing at least one accepted body.

| Library | Files | Functions | Eligible / emitted / compiled | Accepted | Manual | Comparisons | Files with an acceptance |
|---|---:|---:|---:|---:|---:|---:|---:|
| [zlib 1.3.1](results/second/zlib.json) | 15 | 152 | 3 | 3 | 149 | 287 | 3 |
| [LZ4 1.10.0](results/second/lz4.json) | 5 | 278 | 4 | 4 | 274 | 433 | 2 |
| [libpng 1.6.44](results/second/png.json) | 17 | 464 | 6 | 5 | 459 | 549 | 1 |
| [c-algorithms 90c1c80](results/second/held.json) | 19 | 198 | 7 | 7 | 191 | 812 | 7 |
| [CLAPACK BLAS 3.2.1](results/second/clapack.json) | 151 | 151 | 0 | 0 | 151 | 0 | 0 |
| [json-c 0.18](results/second/json-c.json) | 14 | 210 | 6 | 6 | 204 | 695 | 4 |
| **Total** | **221** | **1,453** | **26** | **25** | **1,428** | **2,776** | **17** |

The accepted private-body count was 25/1,453 (1.72%). All 26 generated bodies compiled under `forbid(unsafe_code)`. Zero unsafe bodies were generated. There were 1,419 unsupported and nine unresolved, including one checked-C failure. Zero completed comparisons disagreed. Every original C function remains present. There were zero complete library migrations. Neither the 25 conditional acceptances nor the 17 files with any acceptance establish safe library coverage. A comparison is an observed invocation, with possible repeated values. It is not a unique path.

| Development profile | Analysis ms | Rust translation ms | Verification ms | Elapsed s | Parent peak KiB | Largest child KiB |
|---|---:|---:|---:|---:|---:|---:|
| zlib | 3825 | 45 | 590 | 5.041 | 126040 | 103732 |
| LZ4 | 1721 | 41 | 589 | 2.808 | 81032 | 99408 |
| libpng | 15516 | 44 | 2821 | 19.435 | 641260 | 419824 |
| c-algorithms | 1281 | 43 | 956 | 2.763 | 21036 | 101436 |
| CLAPACK BLAS | 13271 | 0 | 0 | 16.500 | 103556 | 100220 |
| json-c | 3574 | 45 | 691 | 4.900 | 109756 | 101776 |

Elapsed includes invoking PortC, building C and publishing. External CMake preparation is excluded. Stage times are internal. The two RSS high-water marks come from Linux getrusage. They do not measure concurrent process-tree peak. An expensive header can dominate file count.

### What changed between freezes

1. Application rules froze at `2da3e21`. Protocol amendment `4ee13ef` corrected prior libpng exposure and added LZ4 before running the libraries. The new zlib and LZ4 targets gave [3/152](results/transfer/zlib.json) and [4/278](results/transfer/lz4.json). The passing functions included compressBound, a dictionary index predicate, byte swaps and constants. They do not perform full compression. The two known pointer-heavy sets gave [0/198](results/transfer/held.json) and [0/151](results/transfer/clapack.json).
2. [libpng failed before analysis completed](results/transfer/png.json). One intrinsics translation unit exceeded the original 128 MiB output-file limit. The pipeline now reads a bounded 512 MiB AST pipe and materializes one declaration at a time. The [retest](results/retest/png.json) at `4859bec` yielded 464 functions and six compiled bodies, five accepted. The four completed initial targets retained their counts.
3. [An independent GCC UBSan replay](results/libpng-check.json) confirmed an overflow in the generated private call to png_safe_add. The second addend was −1 and an intermediate computed INT_MAX minus −1. The first diagnostic came from the Clang trap build. The supplied caller domain has not established reachability in a real PNG workload. This is evidence of an unsuitable test domain or a missing input constraint. Keep the verdict unresolved.
4. The all-fields rule excluded simple observations on pointer-containing records. Freeze `8918ba0` allowed direct, read-only scalar projections if the remaining fields never participate in the lowering. c-algorithms moved from 0/198 to 7/198 in a development retest. The additional unseen json-c library gave 6/210, including two such projections, array_list_length and lh_table_length. The remaining libraries retained their prior counts. This change supports accessors. It gives no ownership verdict for the original containers.

CMake databases were filtered to static targets. CLAPACK used the BLAS directory and the prior flag group. c-algorithms used a list of its src C files. [Acquisition and target selection](external.py) includes URLs, exact hashes and options. No per-function annotations or external client adapters were supplied. Workload and format assumptions are built into the generator. Prior exposure is assessed against the available research record. Re-runs are regressions.

## Scheduling and large projects

The [generator](scale.py) emits a shared header, a common arithmetic function and independently named client files calling that function. This intentionally isolates cross-file throughput. The graph is shallow and uniform.

* [2,048-file verification](results/verify-2048.json) at `61e05ea`, two workers. 2,048 files discovered, parsed and analyzed. 2,048 functions eligible, emitted, compiled and conditionally accepted. 249,856 observed invocations, zero mismatches, zero manual bodies, zero ABI changes. All C retained. Elapsed 411.028 s, CPU 720.751 s, parent peak 20,756 KiB and largest child 113,284 KiB. Analysis took 63.196 s, C compilation 34.275 s, Rust translation 0.347 s and verification 308.077 s. Verification consumed about three quarters of elapsed time. Repeated builds of small probes are a promising optimization target.
* [Later 2,048-file translation](results/translate-2048.json) at `8918ba0` took 102.885 s. It regenerated and compiled all 2,048 bodies. The generated source hash equals the first run's verified Rust hash. This later run performed **zero** behavioral checks.
* [Worker sweep](results/workers.json) at `8918ba0` used 192 fresh files per run. All three runs produced identical Rust and decision SHA-256 values. No verification requested. Workers 1, 2 and 4 took 15.859, 8.531 and 7.699 s respectively, giving 1.00×, 1.86× and 2.06×. Involuntary context switches rose from 1,054 to 2,569 to 9,810. This is a contention indicator, not a measure of lock wait. Keep two workers as the default until repeated tests on larger hardware.
* [Incremental verification](results/incremental.json) at `8918ba0` used 128 files. Cold 23.833 s, unchanged 4.394 s, one leaf edited 4.647 s, forced clean after the same edit 24.334 s. Unit and check hits were 0, 128, 127 and 0. Each report accounts for 15,616 observations including reused rows. The unchanged run executed no new private probes. Post-edit source and decision digests matched clean recomputation. The comparison includes re-preprocessing and object builds.

## Runtime and behavioral controls

[Optimized microbenchmark](results/runtime.json) runs a 20-million-iteration unsigned recurrence in separate C and Rust callers using one generated multiply function. Clang -O3 and rustc -O, no explicit LTO, one warmup and nine alternating timed launches per language including process startup. All 20 launches returned 2650810135. Median C 31.3001 ms and Rust 23.5979 ms, ratio 0.754. Compiler inlining, host scheduling and loop structure can dominate this result. No performance claim follows for a migrated library or pointer-heavy workload.

[Example observations](results/examples.json) include the following.

* Records and slices produced nine accepted bodies of ten and 1,068 comparisons. An indirect callback stayed unsupported. Changing a generated multiply to addition changed 122 of 366 rows in that unit. The intact replay changed zero.
* The standalone program matched on exit 12, two output lines, empty stderr and file state. Its two helpers and process check contributed 239 observations. The local owned-buffer example matched on 122 successful-allocation cases. Its denial path is an explicit limitation.
* Graph controls agreed on 15 rows using Clang -O0 and GCC -O2. Split identity, a redirected edge and premature failure writes changed 3, 3 and 12 rows. Full recording saw 1,953 events. Selecting only explore with reduced detail yielded 615 and still found a cycle. Both scope and detail changed, so this comparison cannot isolate either effect.
* The queue ran normally and with failures on allocations one through three. The heap epoch counts were 3, 0, 1 and 2. The return-transfer and delegated-free policies both fit normal execution. Each run ended with zero tracked live heap allocations. This cannot exclude untracked leaks.
* Resize success created two epochs. The denial run retained a readable interior alias and one epoch. Forced recorder overflow blocked publication. Working-file comparison was exercised separately. Observations of the queue, graph and resize mechanisms do not constitute Rust translations.

All measurements concern the named inputs. Never average the synthetic structural result with the library transfer rate to estimate project completion.

## Independent replay and relocation

[Optimized PortC](results/optimized) reproduced all second-freeze library counts. Ten static-function observation hashes changed between the original two temporary checkout roots. The tag prefix included a hash of the absolute source path. File-local symbol identities now use project-relative paths for sources within the root. The unit cache still uses the configured location. An added regression deliberately moves a project.

The final optimized binary was run twice in independent directories, repeating preparation and verification of all six libraries. [Run A](results/relocated-a), [run B](results/relocated-b) and the [comparison](results/relocation.json) preserve the results. The [checker](compare.py) asserted identical counts, decision histograms, and complete per-function evidence summaries including both observation hashes, names, source file, line, cases and representation for the 25 accepted functions. It does not assert identical timings, revision IDs or diagnostic strings. Output names outside the project root may still depend on absolute paths.
