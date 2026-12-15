//! The layout of the corpus on disk, and the registries of generators the
//! driver walks.

use super::{
    FixtureError, FixtureGen, FixtureName, PROSE_FIXTURES, TOILE_BENCH_FIXTURES, TOILE_FIXTURES,
    TRAME_BENCH_FIXTURES, TRAME_FIXTURES, Validated,
};

/// The corpus root, relative to the workspace root.
pub const CORPUS_DIR: &str = "fixtures";
/// Artifacts a live generator produces; rewritten by every `just fixtures` run.
pub const CURRENT_DIR: &str = "current";
/// Artifacts copied out of `current/` at a version bump; **never** regenerated,
/// because no current generator can produce them.
pub const FROZEN_DIR: &str = "frozen";
/// Scale corpora: produced on demand, git-ignored.
pub const BENCH_DIR: &str = "bench";

/// Extension of the document artifact itself -- an ordinary plaintext `.ambre`.
pub const ARTIFACT_EXT: &str = "ambre";
/// Extension of the JSON sidecar carrying the artifact's provenance.
pub const MANIFEST_EXT: &str = "manifest";

/// Every generator this build knows, in the order the driver walks them.
///
/// The per-engine registries, concatenated rather than spelled out here.
/// Each generator sits next to the engine whose commands it drives, so adding
/// one takes a single edit in that crate. A second list here is the edit a
/// contributor forgets, and the gate would then report a generator-less
/// artifact rather than the truth.
///
/// The driver takes its registry as a parameter ([`generate_into`]) rather than
/// reading this constant directly. The belt then drives the same code path with
/// a synthetic registry, the pattern `ambre_client_core::docfile`'s migration walk
/// already uses.
pub const REGISTRY: &[&dyn FixtureGen] = &merged_registry();

/// The per-engine registries, concatenated at compile time.
///
/// A `const fn` rather than a hand-written list, for the reason [`REGISTRY`]
/// states. The `while` loops are what a `const fn` has instead of an iterator.
#[expect(
    clippy::indexing_slicing,
    reason = "const evaluation turns an index out of bounds into a build error"
)]
const fn merged_registry() -> [&'static dyn FixtureGen; REGISTRY_LEN] {
    // Every slot is overwritten below; the repeated element only gives the array
    // a value to start from, which a `const fn` cannot obtain any other way.
    let mut out: [&dyn FixtureGen; REGISTRY_LEN] = [TRAME_FIXTURES[0]; REGISTRY_LEN];
    let mut i = 0;
    while i < TRAME_FIXTURES.len() {
        out[i] = TRAME_FIXTURES[i];
        i += 1;
    }
    let mut i = 0;
    while i < TOILE_FIXTURES.len() {
        out[TRAME_FIXTURES.len() + i] = TOILE_FIXTURES[i];
        i += 1;
    }
    let mut i = 0;
    while i < PROSE_FIXTURES.len() {
        out[TRAME_FIXTURES.len() + TOILE_FIXTURES.len() + i] = PROSE_FIXTURES[i];
        i += 1;
    }
    out
}

const REGISTRY_LEN: usize = TRAME_FIXTURES.len() + TOILE_FIXTURES.len() + PROSE_FIXTURES.len();

/// Every scale generator this build knows (`FIXTURE-022`).
///
/// A registry of its own rather than more entries in [`REGISTRY`], because the
/// two go to two directories. `just fixtures` writes [`REGISTRY`] into
/// `current/`, which git carries. This one writes into `bench/`, which the
/// ignore file covers. One registry carrying both would drop a multi-megabyte
/// artifact into the working copy on every regeneration.
pub const BENCH_REGISTRY: &[&dyn FixtureGen] = &merged_bench_registry();

/// Both per-engine scale registries, concatenated at compile time. The reasoning
/// is [`merged_registry`]'s.
#[expect(
    clippy::indexing_slicing,
    reason = "const evaluation turns an index out of bounds into a build error"
)]
const fn merged_bench_registry() -> [&'static dyn FixtureGen; BENCH_REGISTRY_LEN] {
    let mut out: [&dyn FixtureGen; BENCH_REGISTRY_LEN] =
        [TRAME_BENCH_FIXTURES[0]; BENCH_REGISTRY_LEN];
    let mut i = 0;
    while i < TRAME_BENCH_FIXTURES.len() {
        out[i] = TRAME_BENCH_FIXTURES[i];
        i += 1;
    }
    let mut i = 0;
    while i < TOILE_BENCH_FIXTURES.len() {
        out[TRAME_BENCH_FIXTURES.len() + i] = TOILE_BENCH_FIXTURES[i];
        i += 1;
    }
    out
}

const BENCH_REGISTRY_LEN: usize = TRAME_BENCH_FIXTURES.len() + TOILE_BENCH_FIXTURES.len();

/// One generator of a registry, under the name it parsed once for the run.
pub(super) struct Named<'r> {
    pub(super) name: Validated<FixtureName>,
    pub(super) generator: &'r dyn FixtureGen,
}

/// Every generator of `registry` under its name, in registry order.
///
/// The one parse of each name a walk makes. A refused name stops the walk.
/// The run then fails with the refused text, before it touches a file.
pub(super) fn named<'r>(registry: &[&'r dyn FixtureGen]) -> Result<Vec<Named<'r>>, FixtureError> {
    registry
        .iter()
        .map(|generator| {
            Ok(Named {
                name: generator.name()?,
                generator: *generator,
            })
        })
        .collect()
}
