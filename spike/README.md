# Spike: leptos 0.9.0-rc2 (lane AM), 2026-12-23

Throwaway. Session container, 4 vCPU, headless Chrome via `scripts/wasm_driver.py`.

* Base: `c70ca51b` (leptos 0.8), in a worktree. Spike: this branch.
* Size: `just size`. The erased build adds `"--cfg", "erase_components"` to the
  wasm32 rustflags of `.cargo/config.toml` for the build alone.
* Perf: `crates/ambre-trame/tests/spike_panel_bench.rs`, run by
  `bench.sh <tree> <target-dir> <extra-rustflags>`. 200 panels, one cold round
  and six warm ones per run, eight runs per configuration, interleaved
  base / 0.9 / 0.9 erased. A figure is the median of the run medians, per panel.
  Raw lines: `perf.log`.
* Tests: `wtests.sh <tree>`, the panel crates of `just test-wasm`.

| | 0.8 base | 0.9 typed | 0.9 erased |
|---|---|---|---|
| Main raw | 12 661 945 | 12 672 771 | 11 844 808 |
| Main brotli | 3 474 572 | 3 476 264 | 3 206 206 |
| First download (br) | 3 940 417 | 3 942 318 | 3 672 260 |
| Sync raw | 1 574 499 | 1 574 499 | 1 574 499 |
| Nodes per panel | 737 | 676 | 676 |
| Mount | 12.09 ms | 7.07 ms | 9.87 ms |
| Lone -> range -> lone | 4.11 ms | 2.79 ms | 3.76 ms |
| Arrow move | 53.8 us | 53.1 us | 56.5 us |
| Memory growth, cold round | 120 512 KB | 121 344 KB | 199 296 KB |

0.9 drops one redundant `<g>` per icon (tachys, "stop wrapping inert SVG
children"): 61 nodes per panel, the whole node gap.
