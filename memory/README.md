# Memory reconstruction

[Interactive design and graph replay](../PortC_Memory_Model_Design.html) · [Architecture](DESIGN.md) · [Sources and mathematical basis](RESEARCH.md) · [Results](RESULTS.md) · [Generated Rust](results/generated.rs)

Run from the repository root on x86-64 Linux with the [build prerequisites](../BUILD.md). Use matching Clang and LLVM 19. These scripts compile and execute native code with your permissions. Only use trusted inputs in an isolated environment. Keep each project in its own new output store. The feature uses schema 6 and the original baseline uses schema 5.

## Inspect the translated program

```sh
cargo build --locked --release
bash native/build.sh
export PORTC_NATIVE="$PWD/native/build"
BIN="${CARGO_TARGET_DIR:-$PWD/target}/release/portc"
D="$(mktemp -d)"
"$BIN" verify memory/cases/regions -o "$D/store" --trust
"$BIN" memory "$D/store" > "$D/memory.json"
"$BIN" explain "$D/store" relink
R="$D/store/runs/$(cat "$D/store/CURRENT")"
cat "$R/verified/src/lib.rs"
```

Read the function facts and candidate decisions in `memory.json` alongside the generated code. In `relink`, the caller reads a parent handle and passes it into `touch` with the same mutable region. Before using this private API a client must establish the layout, root bounds, identity mapping, live links and exclusive access requirements. Source C and public callers remain unchanged.

## Check and replay

```sh
bash scripts/check.sh
python3 memory/demo.py "$BIN" "$D/demo"
python3 memory/measure.py "$BIN" "$D/feature.json"
python3 memory/runtime.py "$BIN" "$D/runtime.json"
python3 memory/render.py
```

The suite exercises the original regression controls, region eligibility, schema mismatches, stale evidence, ownership ambiguity, concurrent and external holds, and cross-file invalidation. The demo runs a traced three-file project, writes the observed intervals, a decision and the generated library to `$D/demo`. Trace intervals are half-open and describe one run. The renderer uses the checked-in samples and Pandoc to regenerate the offline document. The runtime driver compares an independent C client, two Rust embeddings and a deliberately broken update.

For the optional bounded solver check, use a Python environment with `z3-solver==4.13.3.0` and run `python3 memory/laws.py`. Expect `unsat` for the specified relation and `sat` for the stale read. Specific witnesses can vary. Neither Z3 nor Python is a PortC runtime dependency.

## Compare against the baseline

Use a Git checkout containing commit `0b25ba535968c3df22e0d63a165e646b61ba4027`. For an archive-only installation, obtain that revision from [GitHub](https://github.com/scorpion-scientist/PortC/tree/0b25ba535968c3df22e0d63a165e646b61ba4027) and extract it at `$D/base` in place of the first two commands. Both binaries use the same unchanged native helper.

```sh
mkdir "$D/base"
git archive 0b25ba535968c3df22e0d63a165e646b61ba4027 | tar -x -C "$D/base"
cargo build --locked --release --manifest-path "$D/base/Cargo.toml" --target-dir "$D/base-target"
OLD="$D/base-target/release/portc"
python3 memory/measure.py "$OLD" "$D/base.json"
python3 memory/scale.py "$OLD" "$BIN" "$D/scale.json"
python3 benchmarks/external.py "$OLD" "$D/archives" "$D/external-base" --projects held zlib
python3 benchmarks/external.py "$BIN" "$D/archives" "$D/external-feature" --projects held zlib
python3 benchmarks/compare.py "$D/external-base" "$D/external-feature"
```

The external harness downloads digest-pinned archives on a cache miss. It builds and runs third-party code. The original baseline panel predates the separate protocol workload, which the current driver runs on both versions. Only the feature has interval histories. The scale driver checks 48 files cold, warm, after a leaf edit and with clean recomputation. It then translates 1,000 files with both binaries and compares the feature at two worker counts. Append `--repeat` for the feature-only two-worker translation. Use `6ba34b2` as the earlier feature build to compare the in-memory report writer with the streamed implementation. Compare outcomes, source digests and case counts before timings. No behavioral conclusion follows from the large compile alone.
