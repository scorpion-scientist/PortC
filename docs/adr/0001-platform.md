# ADR 1 • Compiler boundary and deterministic core

**Accepted for 0.1.0.** Use Rust for coordination, typed rules and the evidence API. Consume Clang semantics through a subprocess. Use a separately built C++ LLVM IR rewriter and a minimal C recorder only for tracing. Generate Cargo sources with no runtime bridge or AI. This keeps normal compilation independent of LLVM development libraries and makes the behavioral reference separately executable.

Clang JSON has substantial bandwidth and version costs. A 128 MiB intermediate failed on libpng. Reading up to 512 MiB from a pipe and expanding individual declarations recovered the unit. Evaluate a compact LibTooling exporter if header expansion remains dominant. Keep the same IR and compare native and JSON frontends before switching.
