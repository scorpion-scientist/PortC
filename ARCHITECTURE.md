# PortC runtime architecture

See the [complete offline design](PortC_Software_Design_Document.html) for the intended architecture and research history. This page maps release 0.1.0 to source. Public types live in `portc_core::model`. The CLI uses `portc_core::run(&Request) -> anyhow::Result<Report>` and `portc_core::status(path, rollback)`. Use `Mode::TraceVerify` to request both workflows. Callers must set `trust` explicitly before native execution and inspect the returned decisions. A successful library call may report a behavioral mismatch.

## From build to evidence

| Module | Current contract |
|---|---|
| `build.rs` | Select a single configuration, reconstruct ordered flags, collect preprocessed output and header dependencies, compile each original object, link if main exists. |
| `process.rs` | Launch without a shell, control environment, directories, limits and timeout, compare observable effects. |
| `front.rs` | Read Clang JSON through a bounded pipe, retain wire bytes and expand top-level declarations one at a time. Extract spans, types, effects, access records, operation counts and call names. |
| `points.rs` | Solve local pointer-copy inclusions over finite sets of abstract origins using a worklist. Conditional alternatives union. Unsupported expressions stay unknown. |
| `lower.rs` and `lower/owned.rs` | Match declaration identity and typed expression order. Construct code, literal partitions, parameter model and caller obligations. Reject unmodeled syntax. |
| `graph.rs` | Link internal functions within a unit, external functions by unique definition. Propagate may-effects backward until stable. Order eligible acyclic closures from leaves. Hold ambiguous, recursive and unsupported dependencies. Propagate failed checks. |
| `native` and `trace.rs` | Rewrite selected IR, execute clean and instrumented workloads, require replay stability, reconstruct epochs, offsets, interactions, assignment links and policy witnesses. |
| `emit.rs` | Render an independent Cargo library and optional executable. Run rustfmt and rustc. Regenerate the approved subset after verification. |
| `verify.rs` | Generate function-specific native and Rust probes, link direct dependencies, check native and instrumented arithmetic, compare observations and isolate failures by subdivision. Separately compare program processes. |
| `store.rs` | Serialize revisions under an exclusive advisory lock. Verify manifests, detect changed inputs and protect manual edits. |
| `lib.rs` | Schedule, merge, decide, measure and publish. The CLI parses arguments and displays progress and results. |

## Selection and execution

Only UTF-8 paths, one configuration per canonical C file and a reviewed host toolchain are in scope. The direct-file form ignores neighboring project settings. With a directory, `portc.json` can select either `database` or `sources`. Otherwise the default database is `compile_commands.json`. Fallback discovery walks regular C files excluding symlinks, PortC stores, .git, target, build and .portc. Source paths and explicit flags are relative to the project root for plain lists. Database compilation uses the row's directory. Do not supply an unreviewed command or arbitrary compiler path.

| Field | Semantics |
|---|---|
| `compiler` | Optional override. Host clang, gcc or cc names and numeric version suffixes. Clang always supplies the analysis. |
| `flags` | Extra allowed switches appended to the per-unit flags. Direct lists default to C11. See the allowlist in `build::clean`. |
| `link` | Ordered libraries, directories, pthread, archives and selected GNU wrap switches. First driver links relative to the root. Explicit link options disable check reuse. |
| `workloads` | List of UTF-8 stdin strings for tracing. Default empty input, with additional numeric probes for recognized scanf calls. |
| `roots` | Optional function names. Select the union of their known call closures. With none, instrument all units. |
| `thin` | Omit ordinary scalar memory, offset and conditional branch probes. Retain lifetime and pointer observations. |
| `deny_allocations` | For each input run the ordinary program and a pair of wrapped binaries for each positive ordinal. The fault wrapper reports whether the ordinal was reached. Reject conflicts with user wrap switches. |

At most 64 input/fault combinations are permitted. Workloads get a fresh working directory. Stdin is a regular file. The environment uses UTC and the C locale. The recorder writes outside that directory. Reference status, byte streams and hashes of resulting regular files must match. This does not compare the full history of file operations. A failure-mode comparison is between two builds of C with the same intervention.

## Representation and decisions

A unit contains a compact source inventory, each function's direct effects, declared calls, type and location evidence, and either a lowering or an issue. The lowering retains structured parameter kinds, a typed result, preconditions and a provisional Rust body. Unresolved direct calls use symbolic slots until project linking. This is a limited typed representation. General CFGs, SSA and whole-program points-to sets remain design work. Local origin terms include parameters, allocation sites, function references, local addresses, interior markers and unknown. They support diagnosis. They never authorize a unique mutable reference.

An accepted Rust function is a **separate API**. Its documented preconditions define the admitted inputs. `View` means a record of typed fields. For a partial view the function must have only supported direct reads of those fields, no observed member writes and no use of the unmodeled fields. A record with links can therefore support a length accessor without any conclusion about the links. A slice copy requires two disjoint initialized live spans. The owned reduction requires one exact extent, a checked allocation, full initialization, one consuming reduction and a unique release. Escapes, observable allocator identity and unproved caller lengths disqualify it. Rust uses fallible reservation with a consuming fold. Arbitrary collection lifecycles are still diagnostic.

The object decoder indexes a live interval by base, storing a new ordinal on every creation. Successful nonzero resize terminates one epoch and relates its replacement. Denial retains the old identity. A read can cite an exact-width write in the same epoch. Overlap invalidates the prior whole definition. No byte-accurate reconstruction through arbitrary copies is implied. Pointer stores yield directed edges. The current graph is checked for shared parents and cycles. Per heap epoch a finite policy table records creator-only, return transfer, borrow-only, delegated release and an open arena alternative. More than one may fit. The consumer must treat each as conditional on the recorded history. Every trace report explicitly sets `approval` to false.

The coordinator keeps all original functions in the inventory. A refusal during lowering is `unsupported`. A missing prerequisite, failed oracle or dependency hold is `unresolved`. Compilation alone leaves `pending_verification`. A differing observation gives `rejected`. Only passing observations with eligible callees give `accepted_under_conditions`. A stale historical acceptance becomes `invalidated` on inspection. No user C tree is rewritten.

## Persistent artifacts

```text
STORE/
  .portc-store
  CURRENT
  runs/<revision>/
    manifest.json
    report.json
    units.json
    facts/<unit-hash>.json
    candidate/{Cargo.toml,src/}
    verified/{Cargo.toml,src/}
    checks/<check-hash>/{oracle.c,probe.rs,expected,actual,metrics.json,complete}
    process/{native.json,rust.json}
    trace/sites.json
    trace/<workload>/{stdin,stdout,stderr,events.jsonl,objects.json}
```

Only relevant outputs are created. A failed check may have partial diagnostic files and no complete marker. `report.json` includes normalized compiler commands, dependency identities, tool versions, stage metrics, previous revision and a decision per function. `source` is an artifact path followed by a Rust symbol. A check digest covers normalized observation rows. Use the corresponding driver to recover the inputs by row number. Raw C drivers include local paths. Treat the store as private.

The schema is versioned in `model.rs`. A unit key binds compiler versions, invocation, preprocessed content and dependency bytes. Verification fingerprints include the generated probes, reachable unit keys, emitted code and link settings. Only the selected previous revision participates in reuse. `--clean` bypasses both caches. Build changes revoke the prior approval set even if unaffected evidence can be reused in a new revision. `status` checks discovery and stored input bytes. Re-run after compiler, environment or external library changes. It does not fingerprint an entire operating system.

The coordinator stages private directories on the destination filesystem, writes content digests, syncs and renames a complete run, then atomically replaces CURRENT. An interruption before selection leaves the prior revision readable. Orphan directories are ignored. Rollback requires a valid current and previous manifest. Keep manual work in a separate copy. A modified revision blocks writes instead of being overwritten. These mechanisms assume trusted local filesystems and are not authentication against tampering.

## Scale model

Workers use an atomic job index and merge by input order. Parsing, local lowering, object builds and independent verification groups run in parallel. Verification uses at most four workers. Linking, trace decoding, package emission and publication remain serial. A reverse worklist propagates finite effect sets. Topological elimination leaves recursive and recursion-dependent nodes unresolved. With a fixed effect domain this scales with the functions and edges, plus ordered-map costs. Each closure check may revisit shared dependencies. Graph cycle and sharing tests can be linear in current edges per update. Snapshot checking and writing are proportional to retained bytes. Keep worker counts low on projects with large headers.
