# Patched copy of naga 28.0.0

Upstream: https://github.com/gfx-rs/wgpu (crate `naga` 28.0.0), licensed
MIT OR Apache-2.0 by the gfx-rs developers. The workspace uses this copy
through `[patch.crates-io]` in the root `Cargo.toml`.

The copy holds `src/`, `Cargo.toml`, `build.rs`, `LICENSE.APACHE`,
`LICENSE.MIT` and `README.md` of the published crate. It leaves out the
change log, `Cargo.lock`, `Cargo.toml.orig`, `.cargo_vcs_info.json`,
`.cargo/config.toml`, `.gitattributes` and `.gitignore`.

## Why

The WebGL2 backend of wgpu links the constant evaluator of naga into the Main
instance. Each numeric built-in of that evaluator calls one generic function
with a closure of its own. So the build compiled the whole body of that
function once per closure: 40 copies, about 228 KB of raw wasm. The Main
ceiling of `ambre-spec-budgets.md` section 5 holds raw bytes.

## The change

`ambre.patch` beside this file is the whole change, as a unified diff from the
published crate to this copy. `python3 scripts/vendored_crates.py write-patch naga`
writes it from the crate in the cargo cache. Each changed site carries the
words "Ambre patch" in a comment.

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

## The gate

`just vendored-crates`, which `just crate-boundaries` runs in CI, fails unless
this copy is the published crate plus `ambre.patch`, byte for byte. It
reverses the patch over a copy of this tree and hashes the result. It needs
no network: `scripts/vendored_crates.py` pins the checksum of the `.crate`
tarball, `618f6672...`, which `Cargo.lock` recorded before the patch. It also
pins the digest of the files this copy keeps. When the cargo cache holds the
tarball, the gate checks both pins against it.

## Leaving

The copy leaves once naga, or the wgpu release the workspace moves to,
compiles the body once per arity. Then the `[patch.crates-io]` line and this
directory go, by the The vendored naga leaves Story (`ambre-roadmap.md`).

The text below is a pull request for the owner to file upstream. Nobody has
filed it yet.

### Title

naga: compile the component-wise constant evaluator once per arity

### Description

`gen_component_wise_extractor!` generates `component_wise_scalar`,
`component_wise_float`, `component_wise_concrete_int` and
`component_wise_signed`. Each is generic over its handler closure `F`. Every
math function of `ConstantEvaluator::math` passes a closure of its own, so the
compiler emits the whole body once per call site. On a `wasm32` build of an
application linking wgpu with the `webgl` feature, `twiggy monos` counted 40
copies of these bodies, about 228 KB of code. Most of it was
`component_wise_float`, 30 copies of about 5.9 KB each.

This change keeps each function as a thin generic shim. The body moves into a
nested function that takes the handler as
`&mut dyn FnMut(Target<N>) -> Result<Target<M>, ConstantEvaluatorError>`. The
recursion over the components of a vector calls the nested function with the
same handler, so the `Clone` bound is no longer needed by the body. The body
is now compiled once per `(N, M)` pair. The handler is called on the same
components in the same order, so evaluation results are unchanged.

Measured on a release `wasm32-unknown-unknown` build at `opt-level = "z"` with
fat LTO: the module shrank by 173 174 bytes. The cost is one indirect call per
component, during constant evaluation alone.
