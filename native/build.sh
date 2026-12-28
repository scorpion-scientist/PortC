#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p build
cfg=${LLVM_CONFIG:-llvm-config}
# llvm-config deliberately expands a list of compiler/linker switches.
# shellcheck disable=SC2046
"${CXX:-g++}" -O1 probes.cc $("$cfg" --cxxflags --ldflags --libs core irreader transformutils --system-libs) -o build/portc-probes
"$( "$cfg" --bindir )/clang" -O2 -std=c11 -c runtime.c -o build/runtime.o
"$( "$cfg" --bindir )/clang" -O2 -std=c11 -c faults.c -o build/faults.o
