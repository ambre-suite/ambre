# Patched copy of read-fonts 0.39.2

Upstream: https://github.com/googlefonts/fontations (crate `read-fonts`
0.39.2), licensed MIT OR Apache-2.0 by the fontations developers. The
workspace uses this copy through `[patch.crates-io]` in the root `Cargo.toml`.

The copy holds the published crate without `Cargo.lock`, `Cargo.toml.orig`
and `.cargo_vcs_info.json`.

## Why

The evaluator of CFF charstrings is generic over the sink that takes its
commands. skrifa and swash give it eight sink types, so Main held eight copies
of `Evaluator::evaluate_operator`, about 8.4 KB each. The Main ceiling of
`ambre-spec-budgets.md` section 5 holds raw bytes. The evaluator cannot go:
the workspace ships `NotoSansSC-Regular.otf`, a CFF font.

## The change

`ambre.patch` beside this file is the whole change, as a unified diff from the
published crate to this copy. `python3 scripts/vendored_crates.py write-patch
read-fonts` writes it. Each changed site carries the words "Ambre patch".

* `src/ps/cs.rs`: `evaluate` runs its evaluator over `dyn CommandSink`, so one
  copy serves every sink. `Evaluator` accepts an unsized sink. The public
  signature does not change.
* `src/lib.rs`: allows `warnings`. Cargo caps the lints of a registry crate,
  never those of a path dependency.

The sink receives the same commands in the same order. Over every glyph of
`NotoSansSC-Regular.otf` at 16 pixels, hinted and unhinted, the two crates
gave the same hash of 2.1 million outline commands. The native run was no
slower. The cost is one indirect call per command.

On 2026-12-26, a `wasm-release` build through wasm-bindgen read 91 006 raw
bytes less for Main.

## The gate

`just vendored-crates`, which `just crate-boundaries` runs in CI, fails unless
this copy is the published crate plus `ambre.patch`, byte for byte.

## Leaving

The copy leaves once `read-fonts`, or the skrifa release the workspace moves
to, compiles the evaluator once. Then its `[patch.crates-io]` line, its row of
`scripts/vendored_crates.py` and this directory go. Nobody has proposed the
change upstream yet.
