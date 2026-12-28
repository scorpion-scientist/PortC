#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked --workspace
bash native/build.sh
export PORTC_NATIVE="$PWD/native/build"
target="$(cargo metadata --no-deps --format-version=1 | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')"
python3 tests/regress.py "$target/debug/portc"
python3 memory/check.py "$target/debug/portc"
