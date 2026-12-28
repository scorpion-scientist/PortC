# PortC

**Memory reconstruction branch** · [Run and reproduce](memory/README.md) · [Offline interactive design](PortC_Memory_Model_Design.html) · [Evidence and limits](memory/RESULTS.md)

This branch adds a deterministic memory model and generates shared-region operations for a restricted set of C functions. Use a fresh store for schema 6. The original 0.1.0 materials below describe the baseline.

PortC analyzes a configured C project, reconstructs a supported subset in safe Rust and checks the results against compiled C. It runs locally on x86-64 Linux. It has no AI, model, Python or network dependency at application runtime.

**0.1.0 • Engineering preview.** The main output is a separate Rust crate with a decision and evidence trail for each function. PortC also emits a runnable Rust program for a restricted no-input entry point. It leaves C source files, callers and public interfaces in place. It cannot yet replace an arbitrary application or certify equivalence.

[Offline software design](PortC_Software_Design_Document.html) · [Build](BUILD.md) · [Capabilities](IMPLEMENTATION_STATUS.md) · [Measurements](RESEARCH_STATUS.md) · [Limits](LIMITATIONS.md)

## Try it

Use a trusted project and trusted compilers. Native verification and tracing run binaries with your account's permissions. The resource controls do not provide a security sandbox. Use a disposable, isolated VM for unfamiliar inputs.

Install Rust, rustfmt, Clang and the system linker as described in [BUILD.md](BUILD.md). From this directory run

```sh
cargo build --locked
P=./target/debug/portc
OUT="$(mktemp -d)"
"$P" migrate examples/records --output "$OUT" --workers 2 --verify --trust
"$P" explain "$OUT" clamp_reading
"$P" status "$OUT"
R="$OUT/runs/$(cat "$OUT/CURRENT")"
cat "$R/verified/src/lib.rs"
```

The records example contains two source files with ten functions. Inspect the nine conditionally verified bodies and the refusal for the indirect callback. Review the conditions before using any generated code. For a runnable artifact use a separate store and copy the package out of the revision before running Cargo. Cargo creates a lockfile and build products, which would count as edits.

```sh
APP="$(mktemp -d)"
"$P" verify examples/standalone --trust -o "$APP"
WORK="$(mktemp -d)"
cp -R "$APP/runs/$(cat "$APP/CURRENT")/verified" "$WORK/app"
cargo build --offline --manifest-path "$WORK/app/Cargo.toml"
rc=0
"$WORK/app/target/debug/reconstructed" || rc=$?
test "$rc" -eq 12
```

It should print `above limit` and `complete` on successive lines. Exit 12 is the C application's expected result. To observe a queue's ownership, reinsertion and cleanup in four executions, add the optional LLVM tools.

```sh
bash native/build.sh
QUEUE="$(mktemp -d)"
"$P" migrate examples/queue --trace --verify --trust -o "$QUEUE"
"$P" report "$QUEUE" > "$WORK/queue-report.json"
```

## Commands

| Operation | Output |
|---|---|
| `analyze INPUT -o STORE` | Preprocess, extract typed facts, infer local origins and link calls. No native executable run. |
| `build INPUT -o STORE` | Also compile original objects and link when the selected program defines main. Object files are temporary. |
| `translate INPUT -o STORE` | Also generate and compile a pending candidate package when any function qualifies. |
| `verify INPUT -o STORE --trust` | Compare C and Rust, retain checks and compile the accepted subset. |
| `trace INPUT -o STORE --trust` | Compare, replay and trace a C executable. Inspect `trace/N/objects.json` and `events.jsonl`. |
| `migrate INPUT -o STORE [--verify [--trace] --trust]` | Translate, optionally execute comparisons and collect trace evidence in the same revision. |
| `memory STORE` | Print the current memory model and decisions as JSON. Stale evidence requires a new analysis. |
| `status STORE`, `report STORE`, `explain STORE NAME` | Show current summary, complete JSON or matching decisions. Names can instead be exact function IDs. |
| `rollback STORE` | Select the prior intact revision. Freshness checks still apply. |

Use `--workers N` or `-j N` with 1–16 workers, `--clean` to bypass reuse, `--json` for machine output, `--quiet` to silence progress and `--version` to identify the CLI. Keep outputs outside the source tree. Only empty directories or intact PortC stores are accepted. Each run keeps the original build history. Watch available disk space.

A successful command can include unsupported and unresolved functions. A detected mismatch produces a nonzero exit **after** writing the evidence. Check `stats.verified`, `stats.verified_program`, `stale` and every decision, including `obligations`. A compiled function in `candidate` can still be unverified. `remaining_c` counts original bodies preserved, including those with Rust counterparts.

## Project selection

A single `.c` path uses Clang and C11. A directory accepts `portc.json`, a compilation database, or recursive discovery in that order subject to explicit configuration. To use CMake, configure and build the intended target first. Export a database with `-DCMAKE_EXPORT_COMPILE_COMMANDS=ON`. Select one configuration per C file. For Make, provide a captured database or specify the compiled source list and equivalent flags yourself. PortC never runs Make or CMake as a discovery shortcut.

```json
{
  "database": "build/compile_commands.json",
  "link": ["-lm"],
  "workloads": ["0\n", "1\n"],
  "roots": ["main"],
  "thin": false
}
```

Replace `database` with `"sources": ["main.c", "table.c"]` for an explicit list. Optional `compiler` and `flags` choose a driver and extra arguments. Optional `deny_allocations` lists one-based allocation ordinals for additional diagnostic executions. [Configuration and artifacts](ARCHITECTURE.md) describes the semantics and restrictions.

## Engineering references

* [Testing and reproduction](TESTING.md) and [benchmark results](benchmarks/RESULTS.md)
* [Architecture](ARCHITECTURE.md), [implementation status](IMPLEMENTATION_STATUS.md) and [roadmap](DEVELOPMENT_ROADMAP.md)
* [Limitations](LIMITATIONS.md), [contributing](CONTRIBUTING.md) and [changes](CHANGELOG.md)

No distribution license has been selected for this repository. Upstream benchmark projects remain separately licensed. Their source is obtained on demand.
