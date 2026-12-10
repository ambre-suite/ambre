// ambre-logic/src/fixtures.rs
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
/// The frozen artifacts of the corpus and the few of each type it keeps.
mod frozen;

pub use bench::{
    BASELINE_DIR, BenchBaseline, BenchMeasurement, CommitHash, baselines_in, criterion_means,
};
pub use check::{CorpusReport, Degraded, Drift, check_corpus, unfrozen_versions};
pub use frozen::{
    FROZEN_KEEP_PER_TYPE, FrozenArtifacts, FrozenEntry, freeze, frozen_entries, retain_frozen,
};

// -----------------------------------------------------------------------------
// On-disk layout
// -----------------------------------------------------------------------------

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
struct Named<'r> {
    name: Validated<FixtureName>,
    generator: &'r dyn FixtureGen,
}

/// Every generator of `registry` under its name, in registry order.
///
/// The one parse of each name a walk makes. A refused name stops the walk.
/// The run then fails with the refused text, before it touches a file.
fn named<'r>(registry: &[&'r dyn FixtureGen]) -> Result<Vec<Named<'r>>, FixtureError> {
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

// -----------------------------------------------------------------------------
// Errors
// -----------------------------------------------------------------------------

/// Failures of the *corpus*, distinct from failures of the *container*.
///
/// [`DocFileError`] (`docfile`) stays the authority on malformed bytes; this
/// wraps it and adds the conditions only a corpus has.
#[derive(Debug, thiserror::Error)]
pub enum FixtureError {
    /// No such artifact under the corpus root.
    #[error("no fixture at `{}` in the corpus", path.display())]
    NotFound { path: PathBuf },

    /// A generator or a command line names a fixture with a text the rule of
    /// [`FixtureName`] refuses. The error echoes the text.
    #[error("{0}")]
    Name(#[from] Refused<FixtureName>),

    /// A file of the corpus tree carries a stem that no fixture name, or no
    /// frozen stem, reads as. No generator writes such a file.
    #[error("`{}` is no artifact stem: {reason}", path.display())]
    Stem { path: PathBuf, reason: String },

    /// Unreadable corpus root, permissions, IO.
    #[error("fixture corpus IO error: {0}")]
    Io(#[from] std::io::Error),

    /// The bytes are not a valid `.ambre`. Carried verbatim, never
    /// reinterpreted. A caller that separates a bad magic from an unsupported
    /// version matches on the inner error, not on a flattened string.
    #[error("fixture is not a valid .ambre container: {0}")]
    Container(#[from] DocFileError),

    /// No engine could be built for `doc_type`: `Murmure` has none yet, and
    /// Prose's constructor answers `None` when it cannot seed a document.
    /// Unreachable for any fixture this spec produces, and present so the
    /// loader degrades cleanly.
    #[error("no engine for document type {doc_type:?}")]
    NoEngine { doc_type: DocType },

    /// The sidecar next to an artifact is missing or is not the JSON the
    /// manifest schema describes.
    #[error("unreadable fixture manifest `{}`: {reason}", path.display())]
    Manifest { path: PathBuf, reason: String },
}

// -----------------------------------------------------------------------------
// Decoding a state (the manifest's independent witness)
// -----------------------------------------------------------------------------

/// Decode a state into the coarse summary the manifest records.
///
/// On the loader side rather than on [`FixtureGen`]. The manifest-integrity
/// check then has something independent to compare against. A generator
/// declaring its own shape would assert only that it agrees with itself.
pub fn shape_of(state: &DocState) -> FixtureShape {
    match state {
        DocState::Trame(s) => s.fixture_shape(),
        DocState::Toile(s) => s.fixture_shape(),
        DocState::Prose(s) => s.fixture_shape(),
    }
}

/// The canonical semantic form of a document: every user-visible value, in a
/// deterministic order, as text.
///
/// **Not** the CRDT. Two documents agreeing on content still differ in op
/// history, peer ids and commit timestamps. No byte or state comparison can
/// express "same document by a different route". The frozen belt of
/// `FIXTURE-019` compares this text, so a failure prints a readable diff rather
/// than a length mismatch.
///
/// **Read-only in meaning, not in bytes.** Reaching a Loro container by name
/// materializes it. Dumping a document can therefore register containers a
/// sparse one never created, and change what its next `export_snapshot` emits.
/// Every engine reseed performs the same lazy materialization, which is why
/// `FIXTURE-013` states the round trip as a fixed point, not byte equality. It harms no consumer here: the drift gate diffs bytes read off
/// disk, never bytes re-exported from a dumped state. It stays a reason not to
/// dump a document and then persist it.
pub fn canonical_dump(state: &DocState) -> String {
    match state {
        DocState::Trame(s) => s.canonical_dump(),
        DocState::Toile(s) => s.canonical_dump(),
        DocState::Prose(s) => s.canonical_dump(),
    }
}

// -----------------------------------------------------------------------------
// Loading
// -----------------------------------------------------------------------------

/// The corpus root: `<workspace root>/fixtures`.
///
/// Resolved from `CARGO_MANIFEST_DIR` walked up to the workspace root, **never**
/// from the process working directory. `cargo test` runs a test binary with the
/// CWD at its own package root. A bare relative `fixtures/` would then resolve
/// differently for every consumer crate. The `env!` expands when *this* crate
/// compiles, so the anchor stays `ambre-logic`'s own directory whoever calls.
///
/// # Errors
///
/// [`FixtureError::Io`] when a manifest cannot be read or no ancestor holds a
/// workspace.
pub fn corpus_root() -> Result<PathBuf, FixtureError> {
    let start = Path::new(env!("CARGO_MANIFEST_DIR"));
    for dir in start.ancestors() {
        let manifest = dir.join("Cargo.toml");
        if !manifest.is_file() {
            continue;
        }
        // The workspace root is the first ancestor whose manifest declares one.
        // Reading the file rather than trusting the directory depth keeps this
        // correct if the crate ever moves under `crates/`.
        if fs::read_to_string(&manifest)?.contains("[workspace]") {
            return Ok(dir.join(CORPUS_DIR));
        }
    }
    Err(FixtureError::Io(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        format!("no workspace root above {}", start.display()),
    )))
}

/// Load a committed fixture by name -- the entry point every consumer uses.
///
/// Resolves `<corpus root>/current/<name>.ambre` and hands the bytes to
/// [`import_fixture`], which is the production import path.
///
/// # Errors
///
/// As [`load_fixture_from`].
pub fn load_fixture(
    name: &Validated<FixtureName>,
) -> Result<(Id<Document>, DocState), FixtureError> {
    load_fixture_from(&corpus_root()?.join(CURRENT_DIR), name)
}

/// Load a scale fixture by name, out of the git-ignored `bench/` tree
/// (`FIXTURE-022`).
///
/// The benches' entry point, and the reason a bench never spells the directory:
/// a corpus that moved would then move in one place. The error a missing
/// artifact yields is [`FixtureError::NotFound`], which tells the author to run
/// `just fixtures-bench-corpus`.
///
/// # Errors
///
/// As [`load_fixture_from`].
pub fn load_bench_fixture(
    name: &Validated<FixtureName>,
) -> Result<(Id<Document>, DocState), FixtureError> {
    load_fixture_from(&corpus_root()?.join(BENCH_DIR), name)
}

/// [`load_fixture`] against an explicit corpus directory.
///
/// The parameterized form the belt drives with a temporary directory. `just
/// fixtures-check` uses it to load the tree it just regenerated instead of the
/// committed one. Same body, so testing this tests the shipping path.
///
/// # Errors
///
/// [`FixtureError::NotFound`] when no artifact has that name, and
/// [`FixtureError::Io`] when it cannot be read. Otherwise as [`import_fixture`].
pub fn load_fixture_from(
    dir: &Path,
    name: &Validated<FixtureName>,
) -> Result<(Id<Document>, DocState), FixtureError> {
    let path = artifact_path(dir, name);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(FixtureError::NotFound { path });
        }
        Err(e) => return Err(FixtureError::Io(e)),
    };
    import_fixture(&ambre_core::Payload::<ambre_core::PlaintextContainer>::new(
        bytes,
    ))
}

/// Parse plaintext `.ambre` bytes into a live state through the production import
/// path (`FIXTURE-008`: the fixture loader **is** the production importer).
///
/// Two hops. First the header, read type-agnostically. The file names its own app
/// (`docfile` I2), so nothing here has to be told which importer to reach for.
/// That is what lets one `load_fixture` serve every corpus. Then the app's own
/// `import_ambre_plaintext`, which owns the payload half.
///
/// **The payload half is the app's to judge, not this function's.** That is why
/// the second hop is not `DocState::import_snapshot`. `import_snapshot` returns
/// display events, and the engines disagree about how a refused payload appears
/// in them: Trame returns none, Toile returns an error *event*. A loader reading
/// rejection off that vector would accept a corrupt Toile artifact and hand back
/// an empty board. Each engine's `import_ambre_plaintext` returns a typed
/// [`DocFileError::PayloadRejected`] instead, carried out verbatim.
///
/// # Errors
///
/// [`FixtureError::Container`] on bytes the container or the engine refuses,
/// and [`FixtureError::NoEngine`] for a type with no engine.
pub fn import_fixture(
    container: &ambre_core::Payload<ambre_core::PlaintextContainer>,
) -> Result<(Id<Document>, DocState), FixtureError> {
    let doc_type = read_ambre_plaintext(container)?.doc_type;
    // Pinned reader, not `DocState::new`: the receiving state commits its own
    // scaffolding before the merge, so the peer it picks lands in the imported
    // document. A random one would make a restored fixture differ run to run,
    // which `FIXTURE-019` compares. It would also leave the manifest's peer
    // count unable to tell the reader from an author.
    let mut state = match doc_type {
        DocType::Trame => DocState::Trame(Box::new(TrameState::with_peer(FIXTURE_IMPORT_PEER))),
        DocType::Toile => DocState::Toile(Box::new(ToileState::with_peer(FIXTURE_IMPORT_PEER))),
        DocType::Prose => match ProseState::with_peer(FIXTURE_IMPORT_PEER) {
            Some(prose) => DocState::Prose(Box::new(prose)),
            None => return Err(FixtureError::NoEngine { doc_type }),
        },
        DocType::Murmure | DocType::Settings => return Err(FixtureError::NoEngine { doc_type }),
    };
    // The same bytes, header included: each app re-reads the header through
    // `read_ambre_plaintext_as`, which is also where the dispatch rule fires.
    // That re-reads (and re-copies) the payload, which is the price of keeping
    // one import path instead of two; nothing here is on a hot path.
    let document_id = match &mut state {
        DocState::Trame(trame) => trame.import_ambre_plaintext(container).map(|(id, _)| id),
        DocState::Toile(toile) => toile.import_ambre_plaintext(container).map(|(id, _)| id),
        DocState::Prose(prose) => prose.import_ambre_plaintext(container).map(|(id, _)| id),
    }?;
    Ok((document_id, state))
}

/// The stem of an artifact: its path relative to its tree, extension
/// excluded. A [`FixtureName`] in `current/` and `bench/`, a [`FrozenEntry`]
/// in `frozen/`.
///
/// The one way a stem reaches a file path, so no unchecked text forms one.
pub trait Stem: Sized {
    /// The stem the artifact at `relative` carries. `relative` is the path
    /// below the tree, extension dropped.
    ///
    /// # Errors
    ///
    /// [`FixtureError::Stem`] when the rule of the stem refuses the path.
    fn read(relative: &Path) -> Result<Self, FixtureError>;

    /// The path of the artifact below its tree, extension excluded.
    fn relative(&self) -> PathBuf;
}

/// A live name is its own stem: `trame/grid_literals` is the subdirectory
/// `trame` and the file stem `grid_literals`.
impl Stem for Validated<FixtureName> {
    fn read(relative: &Path) -> Result<Self, FixtureError> {
        let refused = |reason: String| FixtureError::Stem {
            path: relative.to_path_buf(),
            reason,
        };
        let text = relative
            .to_str()
            .ok_or_else(|| refused("the path is not UTF-8".to_owned()))?;
        Self::parse(text.replace('\\', "/")).map_err(|e| refused(e.to_string()))
    }

    fn relative(&self) -> PathBuf {
        PathBuf::from(self.as_str())
    }
}

/// `<dir>/<stem>.ambre`. A stem may carry `/` (`"trame/formula_dag_deep"`).
/// That `/` is a subdirectory the driver creates, not an escape. The rule of
/// [`FixtureName`] admits no `..` and no leading `/`. No stem
/// holds a `.`, so the extension is the only one the file name carries.
pub fn artifact_path(dir: &Path, stem: &impl Stem) -> PathBuf {
    dir.join(stem.relative().with_extension(ARTIFACT_EXT))
}

/// `<dir>/<stem>.manifest` -- the JSON sidecar beside the artifact.
pub fn manifest_path(dir: &Path, stem: &impl Stem) -> PathBuf {
    dir.join(stem.relative().with_extension(MANIFEST_EXT))
}

/// Read a sidecar back off disk. Used by `fixtures-check` and by the frozen belt,
/// which both compare a committed manifest against a recomputed one.
///
/// # Errors
///
/// [`FixtureError::NotFound`] when there is no sidecar, and [`FixtureError::Io`]
/// when it cannot be read. [`FixtureError::Manifest`] when it does not parse,
/// or names a generator the rule refuses.
pub fn read_manifest(dir: &Path, stem: &impl Stem) -> Result<FixtureManifest, FixtureError> {
    let path = manifest_path(dir, stem);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(FixtureError::NotFound { path });
        }
        Err(e) => return Err(FixtureError::Io(e)),
    };
    serde_json::from_str(&text).map_err(|e| FixtureError::Manifest {
        path,
        reason: e.to_string(),
    })
}

// -----------------------------------------------------------------------------
// The driver
// -----------------------------------------------------------------------------

/// Assemble the manifest for freshly generated bytes.
///
/// **Seq is a round trip**, and that is the point rather than a cost.
/// [`FixtureGen::build`] returns bytes while [`shape_of`] needs a decoded state,
/// so the driver re-imports what was just generated. That proves the artifact
/// loads through the production importer before it is ever committed.
///
/// The driver, not the generator, produces this: a [`FixtureGen`] has no method
/// that could.
///
/// # Errors
///
/// As [`import_fixture`], and [`FixtureError::Container`] when the bytes hold
/// another type than the generator declares. [`FixtureError::Name`] when the
/// rule refuses the name of the generator.
pub fn manifest_for(
    generator: &dyn FixtureGen,
    container: &ambre_core::Payload<ambre_core::PlaintextContainer>,
) -> Result<FixtureManifest, FixtureError> {
    let name = generator.name()?;
    let (_document_id, state) = import_fixture(container)?;
    if state.doc_type() != generator.doc_type() {
        return Err(FixtureError::Container(DocFileError::WrongDocType {
            found: state.doc_type(),
        }));
    }
    Ok(FixtureManifest {
        generator: name,
        generator_version: generator.generator_version(),
        seed: generator.seed(),
        doc_type: generator.doc_type(),
        ambre_version: AMBRE_VERSION,
        // The register the document actually carries (`SCHEMA-004`), read back
        // from the generated state rather than assumed. A manifest that names a
        // version the artefact does not hold is worse than no manifest.
        schema_version: state.schema_version(),
        digest: digest_of(container),
        shape: shape_of(&state),
    })
}

/// BLAKE2b over the **whole `.ambre` file, header included**, so a flipped
/// `document_id` byte is caught by the write-once check.
///
/// The keyless digest is [`ambre_crypto::hash::file_digest`], never a link
/// of the snapshot chain.
pub fn digest_of(
    container: &ambre_core::Payload<ambre_core::PlaintextContainer>,
) -> ambre_core::FixedBytes<ambre_core::FileDigest> {
    ambre_crypto::hash::file_digest(container)
}

/// Run one generator and write its artifact plus sidecar under `dir`.
///
/// Returns the manifest it wrote, so a caller can diff it against a committed one
/// without re-reading the disk.
///
/// # Errors
///
/// As [`manifest_for`], and [`FixtureError::Io`] when a file cannot be written.
pub fn write_fixture(
    generator: &dyn FixtureGen,
    dir: &Path,
) -> Result<FixtureManifest, FixtureError> {
    let container = generator.build();
    let manifest = manifest_for(generator, &container)?;
    let bytes = container.as_bytes();
    let artifact = artifact_path(dir, &manifest.generator);
    if let Some(parent) = artifact.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&artifact, bytes)?;
    // Pretty-printed with a trailing newline. The sidecar exists to be *read* in
    // a diff, and a single-line JSON blob would be as opaque as the binary it
    // describes.
    let sidecar = manifest_path(dir, &manifest.generator);
    let mut json = serde_json::to_string_pretty(&manifest).map_err(|e| FixtureError::Manifest {
        path: sidecar.clone(),
        reason: e.to_string(),
    })?;
    json.push('\n');
    fs::write(sidecar, json)?;
    Ok(manifest)
}

/// Run a whole registry into `dir`, in registry order.
///
/// Takes the registry as a parameter rather than reading [`REGISTRY`]. The belt
/// drives this same body with a synthetic registry while the shipping one is
/// still empty. The walk is therefore proven before the first real generator
/// lands.
///
/// # Errors
///
/// The first error [`write_fixture`] returns.
pub fn generate_into(
    registry: &[&dyn FixtureGen],
    dir: &Path,
) -> Result<Vec<FixtureManifest>, FixtureError> {
    registry
        .iter()
        .map(|generator| write_fixture(*generator, dir))
        .collect()
}

/// Write every scale generator that has no artifact yet under `dir`
/// (`FIXTURE-022`), and report the names it built.
///
/// Skips a generator whose artifact and sidecar are both already there. The
/// corpus takes minutes to build and the benches that read it run far more
/// often, so a rerun costs nothing when the corpus stands. A generator whose
/// output changed on purpose is rebuilt by deleting its artifact, the same
/// gesture as for any cache.
///
/// No drift gate rides on this tree. The committed corpus has one
/// (`check_corpus`), and it exists because git keeps a committed artifact
/// forever; a generated-on-demand tree is rebuilt from the seed instead.
///
/// # Errors
///
/// The first error [`write_fixture`] returns.
pub fn generate_bench_into(
    registry: &[&dyn FixtureGen],
    dir: &Path,
) -> Result<Vec<Validated<FixtureName>>, FixtureError> {
    let mut built = Vec::new();
    for generator in registry {
        let name = generator.name()?;
        if artifact_path(dir, &name).is_file() && manifest_path(dir, &name).is_file() {
            continue;
        }
        write_fixture(*generator, dir)?;
        built.push(name);
    }
    Ok(built)
}

// -----------------------------------------------------------------------------
// The frozen tree
// -----------------------------------------------------------------------------

/// Delete every artifact under `dir` that no generator in `registry` produces,
/// and report what went.
///
/// Detecting an orphan is the gate's job; removing one is this function's. The
/// fix for a red gate is therefore `just fixtures`, never a manual delete.
///
/// # Errors
///
/// [`FixtureError::Io`] when the tree cannot be listed or an artifact cannot be
/// removed. [`FixtureError::Name`] when the rule refuses the name of a
/// generator, and [`FixtureError::Stem`] when a file carries no name.
pub fn prune_orphans(
    registry: &[&dyn FixtureGen],
    dir: &Path,
) -> Result<Vec<PathBuf>, FixtureError> {
    let named = named(registry)?;
    let mut removed = Vec::new();
    for name in artifact_stems::<Validated<FixtureName>>(dir)? {
        if named.iter().any(|g| g.name == name) {
            continue;
        }
        fs::remove_file(artifact_path(dir, &name))?;
        // A sidecar may already be gone; its absence is not a second failure.
        let _ = fs::remove_file(manifest_path(dir, &name));
        removed.push(artifact_path(dir, &name));
    }
    Ok(removed)
}

/// Every artifact stem under `dir`, relative to it and sorted by path.
///
/// A stem carries its subdirectory (`"trame/grid_literals"`), because that is
/// what a generator name is. A missing directory is an empty corpus rather than
/// an error: the first run of `just fixtures` creates the tree. A file whose
/// stem the rule of `S` refuses fails the walk: no generator wrote it, and
/// its name forms no checked path.
fn artifact_stems<S: Stem>(dir: &Path) -> Result<Vec<S>, FixtureError> {
    let mut relatives = Vec::new();
    collect_stems(dir, dir, &mut relatives)?;
    relatives.sort();
    relatives.iter().map(|relative| S::read(relative)).collect()
}

/// Walk `dir` for artifacts, pushing each path below `root`, extension
/// dropped.
fn collect_stems(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), FixtureError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(FixtureError::Io(e)),
    };
    for entry in entries {
        let path = entry?.path();
        if path.is_dir() {
            collect_stems(root, &path, out)?;
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some(ARTIFACT_EXT) {
            continue;
        }
        // The stem reads the path through its own rule, so a non-UTF-8 name
        // fails the walk rather than pass in silence.
        if let Ok(relative) = path.with_extension("").strip_prefix(root) {
            out.push(relative.to_path_buf());
        }
    }
    Ok(())
}
