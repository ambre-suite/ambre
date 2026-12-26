# Patched copy of reactive_graph 0.2.16

Upstream: https://github.com/leptos-rs/leptos (crate `reactive_graph`
0.2.16), licensed MIT by the Leptos developers. The workspace uses this copy
through `[patch.crates-io]` in the root `Cargo.toml`.

The copy holds the published crate without `Cargo.lock`, `Cargo.toml.orig`
and `.cargo_vcs_info.json`. The published crate carries no licence file, so
the patch adds the `LICENSE` of the upstream repository.

## Why

`Effect::new` is generic over its closure, and `RenderEffect` over the type of
its state. Each compiled its whole wake loop once per type: about 105 copies
of the first and 119 of the second. The Main ceiling of
`ambre-spec-budgets.md` section 5 holds raw bytes.

## The change

`ambre.patch` beside this file is the whole change, as a unified diff from the
published crate to this copy. `python3 scripts/vendored_crates.py write-patch
reactive_graph` writes it. Each changed site carries the words "Ambre patch".

* `src/effect/effect.rs`: `Effect::new` boxes its closure and hands it to
  `new_boxed`. The wake loop moves to `spawn_loop`, which is not generic. It
  runs one boxed step per wake.
* `src/effect/render_effect.rs`: the wake loop of a render effect is the same
  `spawn_loop`. The first run stays synchronous, as before.
* `src/lib.rs`: allows `warnings`. Cargo caps the lints of a registry crate,
  never those of a path dependency.

The order of a run holds: the pause check, the update check, the clear of the
sources, the cleanup of the owner, then the closure under the observer. The
previous value is now taken inside the cleanup and the observer, where it was
taken just before them. The cost is one allocation per effect, and one or two
indirect calls per run.

On 2026-12-26, a `wasm-release` build through wasm-bindgen read 124 380 raw
bytes less for Main: 67 612 for `Effect` and 56 768 for `RenderEffect`.

`tests/effect_immediate.rs` of the published crate fails now and then under
parallel test threads: 131 of 1 500 loaded runs without this patch, 99 with
it. Run it with `--test-threads=1`.

## The gate

`just vendored-crates`, which `just crate-boundaries` runs in CI, fails unless
this copy is the published crate plus `ambre.patch`, byte for byte.

## Leaving

The copy leaves once `reactive_graph`, or the leptos release the workspace
moves to, compiles the wake loop once. Then its `[patch.crates-io]` line, its
row of `scripts/vendored_crates.py` and this directory go. Nobody has proposed
the change upstream yet.
