// ambre-logic/src/fixtures/mod.rs
// ============================================================================
// The document-fixture loader, registry and driver (`ambre-spec-fixtures.md`).
//
// Three homes, one dependency grain: the *types* in `ambre-core`, where the
// orphan rule needs `FixtureGen` upstream of both app crates. The *generators*
// sit next to the engine whose commands they drive; the *loader and driver* live
// here, over every `DocState` variant.
//
// Fixture code (I4) behind the non-default `fixtures` feature, since
// `ambre-logic` ships to wasm; `DocState::import_snapshot` and
// `DocState::export_snapshot` stay ungated production code in `doc_state.rs`.
//
// Not `#[cfg(test)]`: such a module is reachable only from its own crate's test
// harness, whereas `just fixtures` invokes the driver from a binary.
// ============================================================================

use ambre_core::Version;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use ambre_client_core::docfile::{AMBRE_VERSION, Container, DocFileError, read_ambre_plaintext};
use ambre_core::id::{Document, Id};
use ambre_core::{
    DocType, FIXTURE_IMPORT_PEER, FixtureGen, FixtureManifest, FixtureName, FixtureShape, Schema,
};

use ambre_prose::ProseState;
use ambre_prose::logic::fixtures::PROSE_FIXTURES;
use ambre_toile::logic::state::ToileState;
use ambre_toile::logic::state::fixtures::{TOILE_BENCH_FIXTURES, TOILE_FIXTURES};
use ambre_trame::logic::TrameState;
use ambre_trame::logic::fixtures::{TRAME_BENCH_FIXTURES, TRAME_FIXTURES};

use crate::DocState;
use ambre_core::{Count, NarrowCount, Ns, Refused, Refuses, Rule, TimeSpan, Validated};

/// The benchmark baselines of the corpus, one file per machine.
mod bench;
/// The check of the corpus against its generators and its frozen artifacts.
mod check;
/// The decode of a state the manifest records, its independent witness.
mod decode;
/// The driver: each generator run, and its artifact and sidecar written.
mod driver;
/// The failures of the corpus: [`FixtureError`].
mod error;
/// The frozen artifacts of the corpus and the few of each type it keeps.
mod frozen;
/// The loading of a fixture, and the paths of its artifact and sidecar.
mod load;
/// The removal of each artifact no generator produces.
mod prune;
/// The layout of the corpus on disk, and the registries of generators.
mod registry;

pub use bench::{
    BASELINE_DIR, BenchBaseline, BenchMeasurement, CommitHash, baselines_in, criterion_means,
};
pub use check::{CorpusReport, Degraded, Drift, check_corpus, unfrozen_versions};
pub use frozen::{
    FROZEN_KEEP_PER_TYPE, FrozenArtifacts, FrozenEntry, freeze, frozen_entries, retain_frozen,
};

pub use decode::{canonical_dump, shape_of};
pub use driver::{digest_of, generate_bench_into, generate_into, manifest_for, write_fixture};
pub use error::FixtureError;
pub use load::{
    Stem, artifact_path, corpus_root, import_fixture, load_bench_fixture, load_fixture,
    load_fixture_from, manifest_path, read_manifest,
};
use prune::artifact_stems;
pub use prune::prune_orphans;
pub use registry::{
    ARTIFACT_EXT, BENCH_DIR, BENCH_REGISTRY, CORPUS_DIR, CURRENT_DIR, FROZEN_DIR, MANIFEST_EXT,
    REGISTRY,
};
use registry::{Named, named};
