# Executive summary

**PortC reconstructs a selected, reproducible C program into reviewable Rust under an explicit behavior contract.** Its users are maintainers of working systems who need to reduce raw pointer exposure without breaking callers. A migration can change storage, interfaces and control flow together, provided every required observable is accounted for. It must be possible to inspect why a decision was made and to revoke it.

The first release targets trusted, deterministic, single-threaded Linux C projects. The primary delivery unit is a generated private Rust API with the original C preserved. Selected no-input programs also receive a separate executable. A user may inspect thousands of files while changing only a few functions. This design tracks those counts separately. A complete application migration also requires callers, configuration, ABI, environment and resource behavior to move together. That remains a longer-term objective.

**Feasibility.** The five studies established working building blocks, a narrow safe subset and a serious boundary problem. The pointer graph inside a component may be clear while a different file still observes identity or failure. Keep uncertainty explicit. No model, learned ranking, hosted inference, fallback service or GPU is part of PortC.

[FLOW Architecture | Build inputs > Typed units > Linked facts > Obligations > Rust region > Comparison]

## How to read this specification

<span class="badge research">Research</span> means measured in earlier experiments. <span class="badge planned">Design</span> describes the target architecture. <span class="badge shipped">Implemented</span> denotes a tested subset listed in the release section. Examples are contracts and test cases, never default approvals. Timings describe the indicated environment only.

@@STATUS@@

# Research consolidation

The complete prior archives stay with the project owner. Paths below are relative to the corresponding unpacked phase. Phase 5 includes the earlier ZIPs as a nested chain. The design review compared every archived file with the unpacked trees, verified the nested manifests and reran the offline evidence audit. There were 1,138, 2,080, 4,554, 817 and 2,603 files respectively including their manifests. The codebase does not require those archives at runtime.

| Study | Demonstrated | Failure or uncertainty | Engineering action |
|---|---|---|---|
| 1 • Behavioral boundary | 15 graph cases agreed across C builds. Three corruptions changed 3, 3 and 12 rows. A fallible arena and a fixed representation agreed within a limited observer. | Fixed storage lost allocation hook behavior. The 14 list exports remained unsafe in compatibility output. | Preserve initialization, identity, untouched output and cleanup. Reuse the control protocol from `experiments/reference.py` and `experiments/graph`. |
| 2 • Context and translation | 12 C2Rust compatibility cases, all still unsafe interfaces. A deterministic extension increased verified private scalar results from 2 to 6 on a 12-function panel. | Misunderstanding inputs and missing emitters both caused failures. No complete safe project slice. | Separate eligibility from evidence and count manually supplied adapters. See `comprehension.md`, `scripts/baseline.py` and `results.csv`. |
| 3 • Mapping and ownership | Four supplied mappings recovered. Six initialized views matched 4,416 comparisons. A finite constraint pass eliminated 91 of 96 plans. | A new rounding case differed 513 times in 516 tests. Four passing graph templates still depended on supplied implementations. | Preserve exact typed operations and view assumptions. Port concepts from `scripts/mapping.py`, `scripts/scalar.py` and `scripts/increment.py`. |
| 4 • Linked revisions | Typed interpreter and Rust matched 20,020 observations over 26 related builds. Twelve revisions matched clean results. Losing identity appeared in 256 of 2,048 executions with equal returns. | Three macro variants caused 1,024 discrepancies each. Zero eligible return spellings among 210 candidates made the 20-caller sample incapable of testing the proposed rule. | Bind expanded source to its build. Require development positives and negatives before testing transfer. See `typed/pairs.py`, `life/engine.py` and `field/code/field.py`. |
| 5 • Integration and scale | 39,074 events over 50 streams. 226 heap epochs. Four list clients with 52 assertions and two held stream adapters passed. 2,670 weakly connected sources indexed in a multi-target corpus. | All three analysis arms gave 13 passing rows, 3 vetoes and 2 holds. A 518-command graph stream missed a lost write. A single executable included 423 sources and only one guarded Rust kernel with a manual unsafe boundary. | Treat selective tracing as a source of witnesses. Adapt `trace/probes.cc` and `lifetime.py`. Replace name-bound `policy.py` and line-based `templates.py`. Compare `results/decisions.csv`, `results/hybrid.json` and `results/scale.csv`. |

<details><summary>Evidence that changed the architecture</summary>

* A second run changed all 50 raw pointer streams but preserved every decoded history. Use creation ordinals and offsets, never numeric address equality between processes.
* A denied grow left an interior view readable. A successful grow at the same base ended the former epoch. Model survival and value flow separately.
* A fully drained list permits both give-and-return and client-only policies. Observing an attached node freed by the destructor removes the latter under an owner-only rule. Allow delegated destruction and both fit again. Preserve that ambiguity.
* A shared write was observable only on a later read through a second path. A directed probe exposed the missed update in 32/32 follow-ups. The snapshot must carry both the writer and the distinguishing use.
* The first design proposed SQLite for every fact. A file-backed, immutable unit cache initially reduces schema and concurrency risk. Add indexed relations when measured query latency or memory warrants the cost. SQLite with one writer is the first candidate. Graph semantics must remain independent of storage.
* Executing 557,125 calls through the broader numerical shim did not certify array validity. ABI compatibility and native Rust coverage have different denominators. Never silently replace a public entry point.

</details>

# Functional requirements

Each row is a product requirement. The release ledger defines current coverage. A missing requirement with an effect on a proposed change forces a hold.

| ID and interface | Input and prerequisite | Observable result and acceptance | Failure path |
|---|---|---|---|
| F01 Capture | Root, build commands and toolchain | Record TUs, paths, definitions, includes, flags and target. Recreate the selected build. | Ambiguous commands or link settings require explicit selection. |
| F02 Extract | Well-formed compiled translation unit | Typed declarations, definitions, expressions, source spans, records, function pointers and diagnostics | Reject parse errors. Retain unsupported node kinds. |
| F03 Connect | Stable symbols and target manifest | Resolve internal and unique external calls, shared data, escapes and propagated effects. | Unknown and duplicate definitions stay open. |
| F04 Observe | Trusted workload plus exact executable | Preserve status and ordered effects. Validate instrumented reference against clean C. | Timeout, dropped events, nondeterminism or unexpected writes block use. |
| F05 Infer | Operation profile, aliases, use sites and ownership constraints | Explain survivors and witnesses for exclusions. | An ambiguous responsibility that affects behavior stays open. |
| F06 Generate | Closed candidate and typed IR | Produce safe, readable Rust plus source mapping and outstanding boundary obligations. | No unimplemented stub can be accepted. |
| F07 Verify | Separate C and Rust binaries, same inputs | Compare declared observations. Require an executed behavioral check for each acceptance. | Save first differing input, origin, observed values and status. |
| F08 Decide | Build-scoped evidence | Distinguish pending, accepted under conditions, rejected, unresolved, unsupported and invalidated. | Unknown external effects cannot pass on test success. |
| F09 Persist | Snapshot and dependency versions | Avoid work on unchanged units. Publish coherent revisions, protect edits and support rollback. | Retain previous revision if publication is interrupted. |
| F10 Operate | CLI or library request | Human diagnostics, JSON, operation counts, timings, machine-readable refusals. | Fail loudly on invalid configuration, resource limits and infrastructure faults. |

# Quality attributes

* **Reliability and reproducibility.** Identity includes compiler, flags, target, ordered library inputs, versions and content. Commit only complete revisions. Different worker schedules must produce equivalent canonical facts, source and decisions. Logs and timestamps are separate observations.
* **Performance and memory.** Report cold, warm and edited builds separately. Bound active commands, AST sizes, trace length, elapsed time and worker count. Aim for linear storage in facts and edges. File count by itself says little about frontend cost.
* **Security.** Compilers and workloads execute trusted project code. Require explicit permission for native execution. Use fresh directories, process groups, minimal environment, file and CPU limits and no core dumps. External isolation remains mandatory for hostile inputs. Keep sensitive command lines and addresses local.
* **Portability.** One target ABI per run. Model C integer ranks, alignment, byte order, char signedness and floating environment. No extrapolation from LP64 to Windows, GPU code or embedded targets. Introduce a target matrix only with target-native test oracles.
* **Maintainability and extensibility.** A grammar extension requires typed extraction, eligibility, emission, adversarial examples and an independent oracle. Frontend versions are replaceable. Keep host orchestration separate from target semantics.
* **Testability and observability.** Reconstruct paths from a decision to a build, input, rule, counterexample and source range. Preserve counts for every abstention. Timing instrumentation must never affect a semantic digest.

# Architecture and data flow

[FLOW Components | CLI / API > Coordinator > Clang workers > Graph solver > Region emitter > Evidence store]

[FLOW Data flow | Commands > Preprocessing > Local facts > Summaries > Candidates > Artifacts]

The coordinator owns revision transitions. Workers consume immutable inputs and return values tagged by build and unit. Every replacement is conditional on a particular observation boundary. This allows local proofs to compose and prevents unrelated units from conferring approval. The system supports discovery, dry generation, conditional verification and opt-in diagnosis. New evidence only changes a decision after the dependent predicates are recomputed.

[SEQ Verification]

## Component contracts

Let B be source plus preprocessed bytes, A the AST size, V functions and objects, E graph edges, b effect bits, K candidates, R events, L live intervals, Q validation cases and W active workers. Complexity excludes external compilers unless stated. Each contract has adversarial acceptance tests.

| Subsystem and entry | Structure, dependencies and result | Algorithm and typical cost | Failure and regression |
|---|---|---|---|
| Capture • discover | Commands, cwd, flag arrays and host tools → ordered UnitSpec set | Parse compilation database or explicit inputs. Normalize execution paths, reject conflicting variants. O(B + V log V) | Ambiguous flags, missing generated headers. Test spaces and defines. |
| Compiler • extract | UnitSpec → Clang JSON AST, canonical types, resolved declarations and source locations | One compiler per active TU, reduce AST to facts and bounded lowering. O(A) beyond Clang | Header origin, expansion and cast handling. Test shadowed identifiers and typedefs. |
| Semantics • lower | Typed expressions → value conversions, locals, guards and calls | Ordered AST visitor. Capture every cast, explicit wrapping arithmetic and short circuit. O(A) | Reject unmodeled operations. Test widths, sign conversion, overflow and guarded operations. |
| Knowledge • link | Local and external symbols, writes, callback edges → summaries | Qualified symbol index, reverse worklist. O(b(V + E)) with compact IDs | Hold duplicate or missing callees. Test same static name and cycles. |
| Aliases • connect | Pointer expressions → access, transfer and offset constraints | Local flow-insensitive inclusion today. Generalized inclusion can reach O(V³) | Do not infer exclusivity from a missing edge. Test writes through a second name. |
| Trace • observe | Instrumentation map, executable and stdin → logical events | LLVM operations, per-run interval map and frame stack. O(R log L) before overlapping memory ranges | Loss, abnormal return or divergence makes a stream unusable. Test resize and trace saturation. |
| Structures • classify | Observed stores, access strides, link changes and probes → alternatives | Fit operation rules then discard incompatible identity, order and growth policies. O(KR) | Insufficient evidence for FIFO leaves both sequence orders open. Test renamed code. |
| Ownership • constrain | Creation, aliases, escapes and releases → candidate owners | Finite capability checks. Enumerating a block with n binary choices costs O(2ⁿ) worst case | Bound exploration and preserve remaining hypotheses. Test delegated destruction. |
| Rust • emit | Accepted grammar and transitive dependencies → source, API and locations | Stable naming and deterministic dependency order. O(A + E) plus formatting | No guessed ABI or placeholder implementations. Compile clean output and check diagnostics. |
| Oracle • compare | Separate binaries, typed inputs → observed state, output and differences | Stable boundary, seeded and directed tests. O(Q × execution cost) | Missing comparison is unresolved. Test deliberate corruption and stderr. |
| Decision • resolve | Requirements, closed dependencies and comparison records → verdict | Contradiction first, then missing facts, then eligibility. Propagate failed dependencies. O(V + E) per worklist pass | Tests passing cannot override a missing requirement. Test invalidation. |
| Parallel • schedule | Jobs ordered by dependencies → sorted result stream | Bounded workers for independent TUs. Strongly connected components are indivisible for recursive summaries. O(V + E) scheduling | Fatal worker error cancels publication. Test one, two and four workers. |
| Storage • commit | Cache and complete snapshot → current revision | Content identities, staging, lock, atomic rename and checked rollback. O(changed bytes + manifest) | Stale state, manual edits, interrupted staging. Inject corruption and compare a clean run. |

## Representation boundaries

Keep compiler-native layout, token expansion and type rules in Clang. Preserve the fully qualified C signature and exact build context when a Rust interface differs. The compact IR consists of declarations, typed operations, relation edges, proposed lowerings and their assumptions. A source reference uses a TU, file and line together. A future relational index should support queries for all reachable writers, affected callers, escaping parameters and the justification of each emitted statement. Source text remains available to the reviewer.

[FLOW Dependencies | Source / flags > TU identity > Callee facts > Caller closure > Plan version > Verdict]

## Trust boundary and lifecycle

A scoped decision is valid only for its exact revision and contract. An old revision is useful for replay. It cannot authorize a changed build. Use a single writer, stage on the destination filesystem, reject edited outputs and atomically change a pointer to an immutable revision. Preserve user work even on errors. A rollback changes which evidence is selected. It does not edit C inputs.

```rust
enum Decision {
    PendingVerification,
    AcceptedUnderConditions,
    Rejected,
    Unresolved,
    Unsupported,
    Invalidated,
}
```

The enum lists the implemented states. Serialized names and schema are versioned in the implementation. A source mismatch is an invalidation even if the generated bytes happen to match.

# Mathematical and algorithmic foundations

## Observational correctness

For a configured build b, admitted state/input pairs D and observer O, require **∀(s,x) ∈ D, O(Cᵦ(s,x)) = O(R(s,x))** for deterministic behavior. Equivalence of pointer configurations uses a partial bijection between corresponding live identities preserving offsets, equality, reachable edges and permitted mutations. Never compare addresses across processes. Differential testing establishes equality only on its finite tested subset. Undefined C supplies no usable oracle. Unspecified order requires a set of permitted traces or a refusal.

<details><summary>Observable obligations and nonfunctional cost</summary>

The observer can include return bits, stdout, stderr, exit status, order, changed fields, file state, externally visible callbacks, denial behavior and cleanup. Choose it before running candidates. A security-relevant guard must survive even when ordinary runs never fail. Require a concrete test of each admitted failure mode. Treat internal allocator calls as observable if hooks are part of the contract. A speedup cannot excuse a changed result.

</details>

## Static analysis

Build a directed graph G = (V,E) of functions, external effects, global data and dependencies. Reachability and Tarjan SCC decomposition are O(V + E). For may-effects on a finite lattice, S(f) = local(f) ∪ ⋃ S(g) for g in callees(f). Start from local facts. Every bit is inserted at most once per vertex. A reverse worklist avoids scanning all callers for each change. On deletion reset the closure of both old and new inverse edges. Pure union loses branch correlations.

```text
queue ← functions with local effects
while queue contains f
    for each caller p of f
        joined ← effects[p] union effects[f]
        if joined differs from effects[p]
            effects[p] ← joined
            enqueue p
```

* **Control and data flow.** A structured visitor models sequenced statements and lazy branches. Future CFG edges should distinguish early exits and cleanup. At a join, reaching definitions use union and definite initialization uses intersection. SSA assigns one name per definition and φ values at merges. Reuse LLVM SSA for low-level queries instead of rebuilding its optimizer. Keep source-level signedness alongside IR.
* **Abstract interpretation.** Must and may facts have different consumers. An interval or bitmask proof may discharge a cast or bounds guard. Widen loops and hold unknown values when a proof depends on precision. Do not model C signed overflow as a defined Rust panic. Preserve implicit conversions in typed order.
* **Points-to and escape.** For assignment p = q, propagate Pt(q) ⊆ Pt(p). A store through p contributes to each pointed-to location. A possible global store, returned borrowed pointer or unmodeled callee opens an obligation. A dynamic access witnesses one possibility. A future inclusion analysis and memory SSA are precision improvements, not current general proofs.
* **Slicing.** Start with a field, alias or observed event at risk. Follow backward definitions and guards, then forward all callers that can observe the change. For a fixed dependence graph this is O(V + E). Missing dependencies reach an unknown node.

## Allocation and shape

For address a inside [base, base + size), use (run, kind, creation ordinal, a − base). The same numeric base may refer to many epochs. Successful nonzero realloc terminates its previous epoch and preserves a prefix of min(old size, new size) bytes. Denial preserves the existing epoch. Pointer copies change reachability. Ownership changes require a separate obligation. One-past, overlapping allocators, integer casts and missing lifetime events require conservative handling.

For proposed operation profiles compare movement order, count deltas, stride, gate, failure and visibility. The following example illustrates doubling with n initialized bytes and a nonzero logical capacity c, assuming size arithmetic stays in range.

```c
if (n == c) {
    unsigned char *fresh = realloc(data, 2 * c);
    if (!fresh) return -1;
    data = fresh;
    c *= 2;
}
data[n++] = value;
```

Rust Vec is admissible only when the capacity policy and all outstanding views are modeled. An exposed node identity can require stable IDs or a central owner. A shared cycle can use generations and nonowning edges. Explicitly compare against unique storage, slices, VecDeque, sets, maps, heaps, weak references and custom representations. Complexity requirements such as sorted iteration or bounded front removal are obligations. A hash table cannot replace visible order by default.

## Constraint solving and verification

Let H be a finite menu of representations. For each required predicate classify a candidate as established, contradicted or open. Remove contradicted choices and keep open choices unresolved. Rank established choices lexicographically by behavior, safety, simplicity, convention, allocation cost, runtime, maintenance and unsafe surface. Try an explicit owner and scoped references before runtime sharing. Never insert a lock merely to satisfy the borrow checker. For cycles constrain the liveness of references separately from the liveness of owners.

Candidate enumeration is effective for small sets. For unresolved high-cost predicates, future bounded symbolic execution can solve path constraints for a witness. Guard against exponential paths. A bounded proof may check a loop-free integer expression by comparing defined bit-vector semantics and asking for a counterexample. Report bounds, assumptions and solver timeout. Neither a solver nor formal proof is a dependency for the initial release.

# Repository and delivery

| Path | Responsibility |
|---|---|
| `Cargo.toml`, `Cargo.lock` | Workspace, pinned dependency resolution, build profiles |
| `crates/portc-core/src` | Configuration, command limits, frontend, typed generation, graph, trace, inference, verification, transactions and evidence |
| `crates/portc/src` | CLI adapter and human or machine output |
| `native` | Optional LLVM instrumentation and recorder. Separate ABI from the generated safe crate |
| `examples`, `tests` | Small reproducible workloads, contracts and regressions |
| `benchmarks`, `scripts` | Evaluation, fixture acquisition, release and reproduction |
| `docs`, `docs/adr` | This design source, renderer and decision records |
| `.github/workflows` | Continuous checks where repository permissions allow |

```sh
portc analyze ./project --output ./evidence --workers 2
portc migrate ./project --output ./evidence --verify --trust
portc status ./evidence
```

Commands in this design are examples. Consult the versioned README for required trust settings and the supported configuration. A user must opt in to executing native tests. The original tree stays under the developer's own version control.

# Roadmap and acceptance gates

Estimates are planning assumptions for one full-time compiler engineer familiar with Rust and C. Status is updated in the release ledger. Each row depends on the previous output unless described separately.

| Gate | Deliverable and acceptance | Risk and estimate |
|---|---|---|
| M0 • Oracle | Execute real C and independent Rust, save differences, catch known mutations. | Incomplete observer, 3–5 days |
| M1 • Build and index | Accurate dependency keys, target membership and cross-TU facts. Parse known real projects and compare schedules. | Toolchain variety, 2–4 weeks |
| M2 • Private changes | Generate typed scalar operations and borrowed views. Reject unmodeled conversions and unsafe external effects. | Definedness and control flow, 3–6 weeks |
| M3 • Revision workflow | Cache hits and clean equality, revoked approvals on mutation, rollback, crash tests. | Publication races, 2–4 weeks |
| M4 • Object diagnostics | Recover resize and alias histories, confirm output neutrality and reject losses. Can progress after M1. | Trace size and provenance, 3–6 weeks |
| M5 • Collection migration | Generate a private collection and coordinate users, preserve failure and reject observable stale views. | Discovering the observer boundary, 4–8 weeks |
| M6 • Transfer | Freeze before external testing, verify multiple interacting regions, measure memory and edit cost at 2,000+ units. | Hidden caller contracts and engineering effort, 4–8 weeks |

**Research gates.** Require an unseen project after changing any primary rule. Keep unsupported declarations in the denominator. Separate parsed units, linked functions, emitted bodies, passing cases and complete replacements. Aim to widen the verified domain with independent oracles. Do not extrapolate success from a toy family or a structural scan.
