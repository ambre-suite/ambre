#!/usr/bin/env bash
# bench.sh <tree> <target-dir> <extra-rustflags> [--no-run]
set -e
cd "$1"
RUSTFLAGS="-Awarnings -C debuginfo=0 $3" CARGO_TARGET_DIR="$2" CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner WASM_BINDGEN_TEST_ONLY_WEB=1 WASM_BINDGEN_TEST_TIMEOUT=600 \
  python3 scripts/wasm_driver.py cargo test --profile wasm-release --target wasm32-unknown-unknown -p ambre-trame --test spike_panel_bench $4 -- --nocapture
