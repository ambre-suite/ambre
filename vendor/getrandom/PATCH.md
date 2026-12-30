# Patched copy of getrandom 0.2.17

Upstream: https://github.com/rust-random/getrandom (crate `getrandom`
0.2.17), licensed MIT OR Apache-2.0 by the Rand Project developers. The
workspace uses this copy through `[patch.crates-io]` in the root `Cargo.toml`.

The copy holds every file of the published crate but the change log and the
cargo and git metadata.

## Why

The module that reads an earlier version of a document links Loro
(`ambre-spec-versions.md` section 3). Loro draws the identity of each document
it opens from getrandom, and it turns on the `js` feature itself. That feature
imports JavaScript functions. A module reaches no capability, so the loader
answers each import with a trap (`ARCH-079`), and the first document would end
the module.

## The change

`ambre.patch` beside this file is the whole change, as a unified diff from the
published crate to this copy. `python3 scripts/vendored_crates.py write-patch
getrandom` writes it from the crate in the cargo cache. Each changed site
carries the words "Ambre patch".

* `Cargo.toml`: a feature `fixed`, which only the `versions` family of
  `ambre-convert` turns on.
* `src/fixed.rs`: a sequence with no import. It is no source of entropy. The
  identities it gives stay in the module, which writes no operation.
* `src/lib.rs`: the feature selects that sequence before `js`, on
  `wasm32-unknown-unknown` without the `atomics` target feature. The Main and
  the Sync instances build with threads, so neither can take it, whatever
  features a build unifies.

It also allows the deprecated names the crate uses, since cargo shows the
warnings of a vendored crate.

## When it leaves

The copy leaves once Loro takes the identity of a document from its caller, or
once Loro moves to a getrandom whose backend a build selects.
