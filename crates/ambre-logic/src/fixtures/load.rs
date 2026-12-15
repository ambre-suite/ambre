//! The loading of a fixture through the production import, and the paths of
//! its artifact and its sidecar.

use super::{
    ARTIFACT_EXT, BENCH_DIR, CORPUS_DIR, CURRENT_DIR, DocState, DocType, Document,
    FIXTURE_IMPORT_PEER, FixtureError, FixtureManifest, FixtureName, Id, MANIFEST_EXT, Path,
    PathBuf, ProseState, ToileState, TrameState, Validated, fs, read_ambre_plaintext,
};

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
