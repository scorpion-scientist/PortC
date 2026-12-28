# Research status

The [offline design](PortC_Software_Design_Document.html) consolidates the five studies, their source references, mathematical basis and proposed systems. The [measurement report](benchmarks/RESULTS.md) covers application experiments. Keep their denominators separate. The original research archives were compared against 11,192 unpacked entries across the five trees. The Phase 5 offline evidence audit passed. No preexisting research source, executable or workload is required by the application.

## Evidence that informed the implementation

| Prior evidence | Use in 0.1.0 | Unresolved |
|---|---|---|
| Phase 1 shared graph and failure controls | Independent fixture repeats the 15-case observer and three corruptions. Identity and untouched outputs distinguish errors. | Approval of an arbitrary graph rewrite needs caller and cleanup obligations. |
| Phase 2 context helped some scalars while compatibility wrappers stayed unsafe | Preserve typed expressions, require compiled Rust and behavioral comparison. Keep ABI migration a separate decision. | A private body cannot justify all callers. |
| Phase 3 deterministic mapping, view extraction and ownership constraints | Recognize initialized views, keep exact conversion order and distinguish policies. | General object matching, ambiguous ownership, rare input partitions and numeric range proofs. |
| Phase 4 incremental linked decisions and lost identity observations | Carry build-specific facts, link direct callees, invalidate old approvals, compare edited and clean builds. | Namespace, linkage, header definitions and interprocedural access paths. |
| Phase 5 targeted probes and allocation epochs | Adapt the LLVM instrumentation to unannotated input, remove fixture-name dependencies, attach trace evidence to the CLI revision. | Dynamic evidence cannot close unexecuted paths, determine unique ownership or certify a Rust boundary. |

## Application findings

**Does greater understanding alone fix translation failures?** The first c-algorithms pass accepted zero of 198 definitions. Its record model required every field to be representable. An emitter that supports a read-only projection accepted seven length or count accessors on the same input. Two projections also passed on newly held json-c. This identifies a missing representational capability. It does not show that broader alias inference alone will translate linked structures.

**Can deterministic inference replace ownership guesses?** After allocation, return, insertion, removal, reinsertion and cleanup, two hypotheses still fit the queue. Both return transfer and delegated destruction are plausible. Creator-only obligations fail the observed sequence. Compare a borrowed node that must survive container teardown with an attached node released during teardown. Track the caller's next observable use. Require a static account of all permitted exits. The generated Vec rule succeeds only where a local lifetime can be enumerated structurally.

**What is the limiting factor at scale?** C compilation, repeated driver compilation and native comparison dominate the shallow synthetic test. Large headers dominate peak memory on libpng. A shared header with a narrow fan-out of simple predicates bears little resemblance to a complex call graph. Batch checks, isolate failures and retain the single-worker oracle before considering distributed execution.

**How much is ready?** The generated application can run a small standalone case. The six real libraries yielded 25 conditional private equivalents out of 1,453 definitions and no ABI replacements. There is no defensible percentage of the full intended product completed. Use a per-project funnel and an independent caller-level benchmark. This evidence supports continued engineering of deterministic partial modernization. It does not establish general automatic safe replacement.

## Next experiments

1. Compare projected fields with whole records and caller-visible state using the same independent observers. Include a deliberately missed neighboring-field mutation.
2. Build field-sensitive summaries for argument escape, immutable reads, shared mutation and release. Include recursive groups and unknown callbacks as explicit top effects. Measure precision and new incorrect approvals independently.
3. Infer span length and signed ranges from actual caller guards. Retain the libpng trap as a negative probe outside any inferred positive domain. Require an independently justified precondition before narrowing the corpus.
4. Compare per-call object logging with byte-range tracking through moves and resize. Measure dropped events, exact and unknown dependencies, memory and runtime. Avoid dereferencing invalid pointers.
5. Freeze the next grammar before a new library. Count APIs that can switch callers, contracts that need manual intervention and generated code that survives adversarial tests.

No learned inference is part of the application. Evidence collection, candidate selection, generation and verification are deterministic. Ambiguity is a visible outcome.
