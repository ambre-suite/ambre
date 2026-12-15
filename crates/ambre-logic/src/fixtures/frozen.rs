//! The frozen artifacts of the corpus: one per container and schema version a
//! release wrote, and the few of each type the corpus keeps.

use super::{
    CURRENT_DIR, Container, Count, DocType, FROZEN_DIR, FixtureError, FixtureGen, FixtureName,
    HashMap, NarrowCount, Path, PathBuf, Schema, Stem, Validated, Version, artifact_path,
    artifact_stems, fs, manifest_path, named, read_manifest,
};

/// One artifact in `fixtures/frozen/`, as its filename describes it. Its stem
/// is `<name>@v<ambre>-s<schema>`, relative to `frozen/`: the filename minus
/// the extension, and what a report names. `Display` writes that stem.
///
/// Membership is positional: a frozen artifact is one that sits under
/// `frozen/`, and no flag in the manifest can contradict the path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrozenEntry {
    generator: Validated<FixtureName>,
    pub(super) ambre_version: Version<Container>,
    schema_version: Version<Schema>,
}

impl FrozenEntry {
    /// The entry of the artifact `generator` wrote at the two versions, that
    /// is, the outgoing ones.
    #[must_use]
    pub const fn new(
        generator: Validated<FixtureName>,
        ambre_version: Version<Container>,
        schema_version: Version<Schema>,
    ) -> Self {
        Self {
            generator,
            ambre_version,
            schema_version,
        }
    }

    /// The generator the artifact came from -- the part before the `@`.
    #[must_use]
    pub const fn generator(&self) -> &Validated<FixtureName> {
        &self.generator
    }

    /// The container version the artifact was written at.
    #[must_use]
    pub const fn ambre_version(&self) -> Version<Container> {
        self.ambre_version
    }

    /// The schema version the artifact was written at.
    #[must_use]
    pub const fn schema_version(&self) -> Version<Schema> {
        self.schema_version
    }

    /// The ordering key of `FIXTURE-021`: the version pair, compared as two
    /// numbers.
    ///
    /// **Numeric, not the lexicographic order of the filename.** The two agree
    /// only while every version stays one digit. `s10` sorts before `s9` as text
    /// and after it as a number. A corpus that survives ten schema bumps would
    /// start dropping its newest artifact instead of its oldest.
    fn age_key(&self) -> (Version<Container>, Version<Schema>) {
        (self.ambre_version, self.schema_version)
    }
}

/// The stem, `<name>@v<ambre>-s<schema>`.
impl std::fmt::Display for FrozenEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}@v{}-s{}",
            self.generator, self.ambre_version, self.schema_version
        )
    }
}

/// Read off the path rather than the manifest. The manifest of a frozen
/// artifact is a copy of the one written at freeze time. The path is the only
/// statement about the artifact that freezing itself produced.
impl Stem for FrozenEntry {
    fn read(relative: &Path) -> Result<Self, FixtureError> {
        let refused = |reason: &str| FixtureError::Stem {
            path: relative.to_path_buf(),
            reason: reason.to_owned(),
        };
        let file = relative
            .file_name()
            .and_then(|file| file.to_str())
            .ok_or_else(|| refused("no UTF-8 file name"))?;
        let (stem, versions) = file
            .rsplit_once('@')
            .ok_or_else(|| refused("no `@` before the version pair"))?;
        let (ambre, schema) = versions
            .strip_prefix('v')
            .and_then(|pair| pair.split_once("-s"))
            .ok_or_else(|| refused("no `v<ambre>-s<schema>` version pair"))?;
        let ambre = ambre.parse().map_err(|_| refused("no container version"))?;
        let schema = schema.parse().map_err(|_| refused("no schema version"))?;
        Ok(Self::new(
            Validated::<FixtureName>::read(&relative.with_file_name(stem))?,
            Version::<Container>::new(ambre),
            Version::<Schema>::new(schema),
        ))
    }

    fn relative(&self) -> PathBuf {
        let mut path = self.generator.relative().into_os_string();
        path.push(format!("@v{}-s{}", self.ambre_version, self.schema_version));
        PathBuf::from(path)
    }
}

/// Every artifact under `<root>/frozen/`, newest last.
///
/// # Errors
///
/// [`FixtureError::Io`] when the frozen tree cannot be listed, and
/// [`FixtureError::Stem`] when a file of it carries no frozen stem.
pub fn frozen_entries(root: &Path) -> Result<Vec<FrozenEntry>, FixtureError> {
    let dir = root.join(FROZEN_DIR);
    let mut entries: Vec<FrozenEntry> = artifact_stems(&dir)?;
    entries.sort_by(|a, b| {
        a.age_key()
            .cmp(&b.age_key())
            .then_with(|| a.generator.cmp(&b.generator))
    });
    Ok(entries)
}

/// How far back the frozen tree exercises migration (`FIXTURE-021`).
///
/// The gate loads and migrates every frozen artifact, so an unbounded set walks
/// into the `fixtures-check` budget one version bump at a time.
pub const FROZEN_KEEP_PER_TYPE: Count<FrozenArtifacts> = Count::new(3);

/// The artifacts of `frozen/` one document type holds.
pub enum FrozenArtifacts {}

impl NarrowCount for FrozenArtifacts {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("FrozenArtifacts");
}

/// Copy one named artifact out of `current/` into `frozen/`, and report where it
/// landed.
///
/// The version suffix comes from the artifact's own manifest rather than from a
/// person typing it, so the path cannot disagree with the bytes. The call refuses
/// an existing target rather than overwriting it: a frozen artifact takes its
/// bytes once (`FIXTURE-018`).
///
/// # Errors
///
/// As [`read_manifest`], [`FixtureError::Manifest`] when the target is already
/// frozen, and [`FixtureError::Io`] when a copy fails.
pub fn freeze(root: &Path, name: &Validated<FixtureName>) -> Result<PathBuf, FixtureError> {
    let current = root.join(CURRENT_DIR);
    let manifest = read_manifest(&current, name)?;
    let stem = FrozenEntry::new(
        name.clone(),
        manifest.ambre_version,
        manifest.schema_version,
    );
    let frozen = root.join(FROZEN_DIR);
    let target = artifact_path(&frozen, &stem);
    if target.exists() {
        return Err(FixtureError::Manifest {
            path: target,
            reason: "already frozen at this version pair; a frozen artifact is written once"
                .to_owned(),
        });
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(artifact_path(&current, name), &target)?;
    fs::copy(manifest_path(&current, name), manifest_path(&frozen, &stem))?;
    Ok(target)
}

/// Drop the frozen artifacts the retention rule no longer keeps, and report
/// them.
///
/// Two causes, one pass (`FIXTURE-021`, `FIXTURE-026`). One is an artifact past
/// the cap for its document type. The other is an artifact whose generator is
/// gone, which has lost the second term of its comparison for good.
///
/// # Errors
///
/// [`FixtureError::Io`] when the tree cannot be listed or a file cannot be
/// removed.
pub fn retain_frozen(
    registry: &[&dyn FixtureGen],
    root: &Path,
) -> Result<Vec<PathBuf>, FixtureError> {
    let frozen = root.join(FROZEN_DIR);
    let named = named(registry)?;
    let entries = frozen_entries(root)?;
    let mut kept_per_type: HashMap<DocType, Count<FrozenArtifacts>> = HashMap::new();
    let mut dropped = Vec::new();
    // Newest first, so the cap keeps the head of each document type's run.
    for entry in entries.iter().rev() {
        let live = named.iter().find(|g| g.name == entry.generator);
        let doc_type = match read_manifest(&frozen, entry) {
            Ok(manifest) => manifest.doc_type,
            // An unreadable sidecar leaves the artifact unattributable, and the
            // gate reports it. Retention keeps it rather than deleting what it
            // cannot describe.
            Err(_) => continue,
        };
        let kept = kept_per_type.entry(doc_type).or_insert(Count::ZERO);
        if live.is_none() || *kept >= FROZEN_KEEP_PER_TYPE {
            dropped.push(artifact_path(&frozen, entry));
            fs::remove_file(artifact_path(&frozen, entry))?;
            fs::remove_file(manifest_path(&frozen, entry))?;
            continue;
        }
        *kept = kept.incremented();
    }
    Ok(dropped)
}

// -----------------------------------------------------------------------------
// The gate
// -----------------------------------------------------------------------------
