# Test and replication guide

Read [build requirements](BUILD.md) and [trust limits](LIMITATIONS.md). Run from the repository root on a trusted Linux host. Python scripts use the standard library. Leave Python assertions enabled. Use new result directories to preserve the recorded evidence.

## Local checks

```sh
bash scripts/check.sh
cargo build --release --locked
export PORTC_NATIVE="$PWD/native/build"
P="$PWD/target/debug/portc"
R="$PWD/target/release/portc"
D="$(mktemp -d)"
python3 tests/regress.py "$R" --record "$D/examples.json"
```

With an external Cargo target directory adjust P and R. The check script runs formatting, Clippy with warnings denied, workspace tests, the native build and the Python control suite. It does not require external benchmark archives. The GitHub workflow also runs an eight-file incremental check.

* Rust unit tests cover monotone pointer propagation, epoch reuse, overlap invalidation and lost events.
* CLI tests invoke the actual binary. They cover approval versus compilation, an indirect callback, two potentially aliasing pointers, recursion, a missing definition, a disallowed switch, compiler-specific behavior, GCC and Clang database rows, scoped static linkage, signed-UB isolation, callee failure propagation, partial field projections, loop guards, an owned buffer, escaping and incomplete lifetimes, header edits, discovery changes, rollback, a failed rebuild, tamper detection and relocation.
* The include-level regression deliberately changes the C observation by including the source in a probe. A mismatch exits nonzero and leaves a rejected decision with a first difference. This checks the refusal mechanism and illustrates a possible observer defect.
* Python tests replay the verified crate against a mutated arithmetic implementation, check graph controls under two C compilers, perform forced denial and resize cases, validate an externally built copy of the generated standalone crate, check a working-file effect, select a reduced root and overflow the recorder. Inspect [example data](benchmarks/results/examples.json).

## Scaling

```sh
python3 benchmarks/scale.py "$P" 192 "$D/workers.json" --mode translate --workers 1 2 4
python3 benchmarks/scale.py "$P" 128 "$D/incremental.json" --incremental --workers 2
python3 benchmarks/scale.py "$P" 2048 "$D/translation.json" --mode translate --workers 2
python3 benchmarks/scale.py "$P" 2048 "$D/verification.json" --workers 2
python3 benchmarks/runtime.py "$P" "$D/runtime.json"
```

Allow several minutes for verification. The 2,048-file family is generated deterministically. A cold pass compiles one shared function and many linked wrappers. `--incremental` performs cold, unchanged, leaf edit and clean-after-edit passes in one store. The script asserts equality of decision and source hashes between incremental and fresh builds. Count only new checks when reporting verification work. For descriptive elapsed times use `elapsed_s`. The internal `wall_ms` stops before manifest publication. The runtime program separately measures optimized C and generated Rust callers, including process startup.

## External projects

The [frozen protocol](benchmarks/PROTOCOL.md) identifies the targets. [external.py](benchmarks/external.py) pins the upstream tarballs by URL and SHA-256. Review those projects and licenses first. This test uses network access if the cache lacks archives. It executes third-party configuration, builds and C drivers. Use a disposable machine. It requires sufficient temporary space and the tools in BUILD.md.

```sh
python3 benchmarks/external.py "$P" "$D/archives" "$D/development"
python3 benchmarks/external.py "$R" "$D/archives" "$D/release-a"
python3 benchmarks/external.py "$R" "$D/archives" "$D/release-b"
python3 benchmarks/compare.py "$D/release-a" "$D/release-b"
python3 benchmarks/diagnose.py "$R" "$D/archives" "$D/libpng-diagnostic.json"
```

Use `--projects zlib lz4` to select a subset. The cache filenames are `zlib.tgz`, `lz4.tgz`, `png.tgz`, `json-c.tgz`, `held.tgz` and `clapack.tgz`. The last two can be copied from the Phase 5 inputs directory. The harness filters CMake compilation databases to the named static library targets and supplies explicit lists for the two prior research families. No downloaded code or licensed third-party source is included in this package. The diagnostic script needs GCC UBSan and stdbuf.

The [published data](benchmarks/RESULTS.md) preserves historical revision IDs. To repeat the exact implementation behind an older measurement, obtain that commit from Git, build in a separate checkout and supply its binary to the current script with the registered project set. The original libpng attempt is expected to fail. The original 2,048-function verification uses `61e05ea`. Timing, host resource use, diagnostic paths and old internal symbol tags can vary. A source-only ZIP contains the final code and historical measurements. Use Git for earlier implementations.

## Replaying an individual decision

1. Re-run `verify` with `--clean --trust` in a fresh output store. Keep the selected source and exact compiler environment available.
2. Use `explain STORE NAME` to find the evidence and obligations. In the selected run, inspect `checks/<id>/oracle.c` and `probe.rs`. The expected and actual text rows contain the function tag, case ordinal and typed results in hexadecimal. Driver sources show the exact argument construction. A failed probe can have only diagnostics.
3. Compare the source and dependency identities, input domain and first differing observation. For a program compare `process/native.json` and `process/rust.json`. For a trace re-use the recorded stdin, fault ordinal and scope and compare logical object histories.
4. Preserve unexpected failures before changing any rule. A repaired run has to pass prior positive and negative controls. Its result on the original input is a development regression.

## Optional presentation check

With Node.js, Playwright and Chromium already installed, run `node tests/document.cjs`. Set `CHROMIUM` for a nondefault executable. The offline test exercises mobile and desktop widths, navigation, filtering, theme, disclosure controls, diagrams and highlighted code. It is independent of application runtime and CI.
