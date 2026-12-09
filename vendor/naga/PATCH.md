# Patched copy of naga 28.0.0

Upstream: https://github.com/gfx-rs/wgpu (crate `naga` 28.0.0), licensed
MIT OR Apache-2.0 by the gfx-rs developers. The workspace uses this copy
through `[patch.crates-io]` in the root `Cargo.toml`.

The copy holds `src/`, `Cargo.toml`, `build.rs`, `LICENSE.APACHE`,
`LICENSE.MIT` and `README.md` of the published crate. The change log,
`Cargo.lock` and `Cargo.toml.orig` are left out.

## Why

The WebGL2 backend of wgpu links the constant evaluator of naga into the Main
instance. Each numeric built-in of that evaluator calls one generic function
with a closure of its own. So the build compiled the whole body of that
function once per closure: 40 copies, about 228 KB of raw wasm. The Main
ceiling of `ambre-spec-budgets.md` section 5 holds raw bytes.

## The change

Each change against the published crate, read on 2026-12-09 by a `diff -r`
against the crate from crates.io. Each changed site carries the words
"Ambre patch" in a comment.

* `src/proc/constant_evaluator.rs`: each `component_wise_*` function of the
  `gen_component_wise_extractor!` macro is a thin generic shim. Its body moves
  into a nested function that takes the handler as `&mut dyn FnMut`. The
  nested function compiles once per pair of arities, and the recursion over
  the components of a vector calls it with the same handler. The handler runs
  on the same components in the same order, so no result changes.
* `src/lib.rs`: allows `warnings`. Cargo caps the lints of a registry crate,
  never those of a path dependency, and the lint recipes build with
  `-D warnings`.
* `build.rs`: allows `semicolon_in_expressions_from_non_local_macros`, for
  the same reason. The macro of `cfg_aliases` ends in a semicolon that the
  toolchain of the workspace warns on.

On 2026-12-09, `just size` read 173 174 raw bytes less for Main.

Drop the copy once a release of naga compiles that body once per arity.
