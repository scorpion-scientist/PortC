# Building PortC 0.1.0

## Supported environment

The measured platform was Debian 13 x86-64, LP64, little endian, Rust and Cargo 1.100.1, Clang/LLVM 19.1.7, GCC/G++ 14.2, CMake 3.31.6 and Python 3.12. The workspace declares Rust 1.82 as its language floor. The complete tests were run on the measured toolchain. There is no validation on macOS, Windows or a cross target.

| Purpose | Required tools |
|---|---|
| Compile CLI and library | Stable Rust, Cargo, system C linker, libc development headers, cached or downloadable crates in Cargo.lock |
| Analyze and generate | Clang in PATH, rustc, rustfmt, target project's headers, configured C compiler, libraries and linker |
| Optional tracing | Matching LLVM development files, llvm-config, Clang, C++ compiler and GNU-compatible linker |
| Test and benchmark | Additional GCC, Clippy, Python 3.12+, Bash, Make, CMake 3.x, curl, coreutils and zlib development headers |
| Rebuild offline HTML | Python and Pandoc. Reading the HTML requires only a browser. |

On Debian 13 with rustup already installed, a typical setup is

```sh
sudo apt-get install build-essential clang-19 llvm-19-dev python3 cmake curl zlib1g-dev pandoc
export PATH="/usr/lib/llvm-19/bin:$PATH"
rustup component add rustfmt clippy
cargo fetch --locked
cargo build --locked --release
target/release/portc --version
bash native/build.sh
export PORTC_NATIVE="$PWD/native/build"
```

Set `LLVM_CONFIG` and `CXX` for nondefault development installations. Use the same Clang major for generating and consuming IR. The LLVM helper and objects are read from `PORTC_NATIVE` or the build directory under the original Cargo source checkout. If relocating the CLI, copy `portc-probes`, `runtime.o` and `faults.o` together and set `PORTC_NATIVE`. The optional fault model uses GNU ld wrapping on direct references. No LLVM shared library is linked into the Rust CLI.

For the measured development profile use `cargo build --locked`. With cached dependencies add `--offline`. If `CARGO_TARGET_DIR` is set, substitute that path for `target`. The locked workspace uses anyhow for diagnostic chains, serde and serde_json for IR and evidence, SHA-256 for content identities, shlex for splitting compiler arguments, and libc for Linux resource limits and advisory locks. No daemon, database server or Python process is needed for CLI use.

## Build identity and reproducibility

The deployment package contains source, tests, example inputs, documentation, benchmark programs and compact results. It excludes compilers, downloaded libraries, private evidence stores and Cargo caches. Build from an intact checkout. Keep a separate store per project and toolchain. Use the same checkout location when comparing build identities across worker counts. File-local symbols under the project root now use project-relative paths. Moving the checkout still changes build keys. Revisions deliberately have unique IDs. Timestamps, phase timings and raw runtime addresses are outside the determinism claim.

Use `bash scripts/check.sh` to build the optional native components and run the local checks. With a populated cache set `CARGO_NET_OFFLINE=true`. See [TESTING.md](TESTING.md) for evaluation and [LIMITATIONS.md](LIMITATIONS.md) for tool restrictions.
