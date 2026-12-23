#!/usr/bin/env bash
# wtests.sh <tree>: the panel crates of `just test-wasm`, one summary per target.
cd "$1"
E='RUSTFLAGS="-Awarnings -C debuginfo=0" CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner WASM_BINDGEN_TEST_ONLY_WEB=1 python3 scripts/wasm_driver.py'
run() { echo "## $*"; eval "$E cargo test --target wasm32-unknown-unknown $* --no-fail-fast" 2>&1 | grep -E "^test result|^error|FAILED|failed|panicked at" | head -40; }
run -p ambre-trame
run -p ambre-chrome
run -p ambre-toile
run -p ambre-prose --test chrome_panel --test chrome_ui --test chrome_keys --test chrome_styles
run -p ambre-murmure --test chrome_relay --test phone_bench
