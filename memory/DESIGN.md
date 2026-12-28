# Engineering decision

**Use one caller-owned region and stable object identities for closed, non-reclaiming memory operations.** The original pointer-to-reference route cannot express two overlapping mutable arguments safely. A region boundary changes both the function signature and the code using the pointers. It can also preserve cycles, multiple memberships and alias-visible mutations without allocating one object per edge.

This is an experimental extension of PortC 0.1.0. It answers the central question positively within a narrow domain. The system synthesizes a safe private API for eligible operations. It does not reconstruct arbitrary C ownership or migrate a library's public clients.

| Measured outcome | Scope |
|---|---|
| 0 → 8 of 8 | New conditional equivalents on a designed memory panel, 33,534 comparisons |
| 513 of 513 | Matching snapshots during two million iterations on 17 nodes. An incorrect parent link changed every snapshot. |
| 10 → 10 of 350 | Accepted functions in two known external libraries. No additional transfer demonstrated. |
| 1,000 of 1,000 | Linked synthetic memory functions compiled, zero behavior checks at that size |
| 48 of 48 | Smaller linked project verified, including reuse and a clean recomputation |

## Inspect an evolving memory graph

The viewer uses the actual edge intervals from the integrated C trace in `memory/results/timeline.json`. Three stack objects have two simultaneous link fields. The client initializes both relations, forms a two-node cycle and rewires a link to a third node. The table is a rendering of the corresponding Rust representation. It is derived from the C log. Independent C and Rust state comparisons come from the private function probes and the separate 17-node client.

MEMORYFIGURE

The C workload ran for 80 recorded events. At event 38, objects 1 and 2 point to each other through next. At event 61, object 1 points to object 3 instead. At 65, object 3's parent moves to object 1. The final return closes the stack epochs at event 80. Of the ten intervals, six initialize the links, three change a target and one repeats a prior target. The model preserves even same-target assignments.

## Overlap and identity

```text
One region     [ 0 ][ 1 ][ 2 ][ 3 ][ 4 ][ 5 ]
p starts at      ^    |                       p[1] writes slot 1
q starts at           ^    |                  q[1] writes slot 2
                      └── q[0] sees the earlier p[1] store
```

The generated windows operation takes one mutable slice and two indices. All writes use that slice. The relative positions are dynamic even though the subscript constants are fixed. Equal roots and partial overlap are allowed. Independent subviews with overlapping mutable Rust borrows would violate the representation contract.

# Architecture

```text
C configuration and translation units
  └── Clang typed trees, one unit per worker
        ├── Ordinary lowering and effect summaries
        └── Memory adapter → Region → Rust policy filter → proposed body
                                ↓                            ↓
                     shape and argument map ←→ direct-call linker
                                               ↓
                                     closed dependency order
                                               ↓
                       safe declarations, signatures, calls and updates
                                               ↓
                         C reference + checked C + Rust comparisons
                                               ↓
          effect components + decisions + optional trace → immutable revision
```

The original visitor gets first refusal. A rejected ordinary lowering can enter a distinct memory frontend. The memory model has no Rust type names or Clang node IDs in its operation grammar. Its adapters translate between source declarations, positional identities and target-specific code. This is an incremental integration. Previously supported cell, record, copy and Vec lowerings still use their existing paths. Only the C adapter and Rust backend have been implemented.

## Modules and responsibilities

| File under crates/portc-core/src | Implemented interface and boundary |
|---|---|
| memory/mod.rs | Public neutral value types with ordered instructions, argument sorts, shapes and paths. Checked shape, arity, result and positional compatibility. |
| memory/extract.rs | Exact typed subset extracted from Clang after resolving parameter IDs. Rejects unknown fields and unmodeled operations. |
| memory/synthesis.rs | Capability screening and deterministic preference order, shared or exclusive access, slot declaration and expression generation. |
| memory/observe.rs | Independent C and Rust driver text. Initializes equivalent data and observes return and every slot after each call. |
| graph.rs, emit.rs | Unique symbol linking, dependency holds and coherent slot names per schema. Emit each type once per crate. |
| memory/summary.rs | Iterative strongly connected components, role propagation, open targets, provenance and report streaming. Summaries are diagnostic. |
| memory/timeline.rs, trace.rs | Interval reconstruction over logical object epochs. Intersect store validity with both endpoint lifetimes. |
| lib.rs, store.rs, verify.rs | Coordinate direct calls, thread-creation veto, comparisons, evidence and incremental publication. |

## Neutral representation and evidence

A region is defined by a shape, arguments, operations and result sort. A scalar cell is a 32-bit word. A record is a finite ordered list of word and identity fields. A path starts at a formal argument and follows zero or more identity links. Values are input words, constants, identity paths, loads and equality tests. An operation writes a field or element, returns a value or forwards arguments to a result-producing callee. No arbitrary address is created. Each load follows the current links when it executes. Ordered statements preserve updates through aliases.

A temporal vertex is a run-local allocation epoch. A relation identifies source object and byte offset, target object and byte offset, start and exclusive end event, plus the ending cause. For a store starting at byte b with width w, a previously recorded pointer slot starting at a is invalidated when [a,a+8) intersects [b,b+w). A new tracked pointer store opens another edge. At finalization clip the end to the earlier destruction of its endpoints. Missing end means open at end of the selected recording. This is a validity interval for an observed binding, not a proof of a borrow's full lifetime.

| Evidence class | Location and interpretation |
|---|---|
| Static | `memory.json` contains admitted instructions, source operations and linked and open call names. These are syntactic or typed facts within the selected configuration. |
| Inferred | Origins, component IDs and propagated may-roles. Over-approximation is limited to the modeled relations. |
| Assumed | `assumptions` list non-null, initialization, bounds, exclusivity, identity, lifetime and other prerequisites. A user must establish them at a boundary. |
| Observed | `trace/N/objects.json`, `relations.json` and `events.jsonl` provide per-run objects, intervals and ordered events. Null and unmapped pointer reads and stores are distinguished. |
| Unresolved | Questions, missing targets, unsupported rules, rejected checks and dependency failures. No successful trace overrides them. |
| Validated on samples | `report.json` and `checks` retain the C and Rust observations. `memory.json` joins representation selection to the final verdict. |

The neutral grammar describes new closed regions. Auxiliary source summaries still retain C provenance strings. No second source language has tested portability. The representation lacks arbitrary allocation operations, general path predicates and a thread memory-order semantics.

## Representation synthesis

Only inputs passing the structural gate receive the 18-alternative comparison. Each policy has explicit rejection or preference reasons. Choose the first survivor in a deterministic order. This is finite template selection over an inferred region. It is neither unrestricted synthesis nor a proof of global optimality.

| Constraint | Decision |
|---|---|
| Caller-owned initialized words | Prefer a slice and explicit offsets. |
| Caller-owned linked schema | Prefer an arena represented by a slice of slots and nonowning indices. A type fingerprint covers the full schema. |
| Only observations | Use a shared slice. A store or forwarded call conservatively requires exclusive region access. |
| Possible aliasing or retained link identity | Separate references alone do not express the full shared identity space. The selected representation allows repeated indices. |
| No ownership transfer | Exclude owning Box, Rc, Arc, Vec and VecDeque conversions at this boundary. No reference-counted anchor justifies Weak. |
| Shared mutation | RefCell and lock-based strategies introduce additional failure or blocking conditions. Cow detachment could break alias visibility. Pin alone cannot express the edges. |
| Fixed live set | Generational handles add unnecessary state. Slot reuse would require new obligations. The safe policy disables raw unsafe access. |

A name in a candidate list does not imply an implemented emitter for it. The new emitter produces shared or exclusive slices with offsets or custom slot types. The existing owned reduction may still generate a Vec through its separate lifetime rule. A region is a borrowed allocation policy, not a recovered heap owner. Scoped exclusivity relies on the external caller. Indices are ordinary usize values, without runtime region branding. Borrowed return values and explicit multi-lifetime signatures are outside this grammar.

CODEHERE

## Cross-file integration and iteration

Ordinary name resolution supplies the callee. A region tail call evaluates arguments into temporaries before borrowing the region for the callee. The linker checks both shapes and every argument sort. Mismatch, missing callee, recursive dependency or a failed behavioral check holds the caller. In a test, adding an unsupported conditional in the writer removed both that function and its unchanged caller from the accepted set. A reversed field order across two translation units was also held.

An iterative Kosaraju pass groups the direct-call graph in O(V + E). Local role sets include reads, writes, possible escape, allocation, destruction, conditional paths, external calls, thread transfer, synchronization and atomic use. Their least union solution on the component DAG is obtained in reverse order. For bounded role count R, propagation costs O(R(V + E)) apart from set costs. Unlinked-name discovery can scan each function's callees repeatedly. Worst-case cost includes the sum of squared out-degrees. This analysis is context-insensitive and cannot prove ownership.

Schema 6 preserves the existing per-unit and closure-keyed reuse. The new region travels with cached unit facts. All project linking and component summaries are recomputed. Analysis workers can process independent units, while whole-program decisions and trace decoding remain coordinated. Streaming the evidence avoids building a second complete JSON tree. The store still reads individual artifacts when verifying manifests. No incremental SCC algorithm or aggregate RAM governor is implemented.

## Verification protocol

The new drivers use six word slots with roots at positions 0–2 and literal subscripts 0–3, or three record slots with total links and at most three roots. The first two-link, two-root example has 3⁸ = 6,561 combinations. Assignment of roots and links uses base-three digits. The generator enforces a minimum of 243 cases and caps the exponent at eight. Larger shapes can miss combinations and higher fields may always use zero. Scalar values follow deterministic patterns, not exhaustive domains. No null or reclaimed link appears in these observations. Compare numeric values and pointer differences relative to the C slot array against Rust indices. The independent larger client also permutes slot identity.

All new Rust output compiles under `forbid(unsafe_code)`. The native program, private boundary and the CLI's Linux system interfaces retain their own safety requirements. The baseline's independent checked-C harness runs with UB traps. A diagnostic or failing dependency prevents approval. An observed match does not establish all-input equivalence. Avoid untrusted projects. Explicit native execution, resource limits and a fresh working directory cannot isolate hostile software.

## What remains open

| Situation | Demonstration and limit |
|---|---|
| Shared mutation | Same or distinct roots, direct reads after writes, cross-file tail calls. No simultaneous outside observer. |
| Circular graph | Shared indices and cyclic paths work with fixed slots. No per-node reclamation. |
| Intrusive membership | Two link fields can change independently. No proof of general queue or index invariants. |
| Overlap | Dynamic root offsets with fixed literal element displacements. General computed byte ranges and arbitrary copies remain open. |
| Conditional ownership | Two native executions distinguish borrowed and allocated histories. No union-of-lifetimes generator. |
| Transfer | Creation, retention, forwarding and cleanup across files are observed. Delegated release remains ambiguous. |
| Dynamic structures | Links can change over time and observed graphs can grow. Generated region operations assume the live set stays fixed. |
| Concurrency | Atomic, mutex and thread roles are reported. Known thread creation prevents tracing. No general race, synchronization or reclamation proof. |
| External relationships | Unlinked targets and callbacks are recorded. Retention contracts and native foreign boundaries remain unresolved. |

The next experiment should derive an embedding for a real caller's allocation graph, validate that every entry has a unique live slot, and preserve foreign observers when returning mutated data. Then add nullable handles, deletion generations and guarded release. Avoid widening the accepted contract until independent clients can distinguish wrong aliasing and cleanup.
