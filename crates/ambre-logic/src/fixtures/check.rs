//! The check of the corpus: each artifact against its generator, and each
//! frozen artifact against the reader of today.

use super::{
    AMBRE_VERSION, CURRENT_DIR, Container, Count, DocType, FROZEN_DIR, FROZEN_KEEP_PER_TYPE,
    FixtureError, FixtureGen, FixtureName, FrozenArtifacts, FrozenEntry, Named, Path, Validated,
    Version, artifact_path, artifact_stems, canonical_dump, digest_of, frozen_entries, fs,
    import_fixture, load_fixture_from, named, read_manifest, write_fixture,
};

/// One way the committed corpus and the live registry disagree.
///
/// Every variant fails `just fixtures-check`. A drift is a fact about the tree,
/// never a diagnosis. The recipe prints them and the contributor reads the
/// manifest diff, which is what the sidecar exists for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drift {
    /// A generator with no committed artifact (`FIXTURE-031`). Silent on the run
    /// that introduces it unless the gate says so: a new generator is a diff
    /// with nothing to diff.
    Missing { name: Validated<FixtureName> },

    /// A committed artifact whose generator is gone (`FIXTURE-025`). A byte diff
    /// reports nothing here, because the term it would compare against is the
    /// one that vanished.
    Orphan { name: Validated<FixtureName> },

    /// A committed artifact whose bytes no longer match a regeneration
    /// (`FIXTURE-006`).
    Bytes { name: Validated<FixtureName> },

    /// A committed sidecar that is unreadable, or that describes a different
    /// document from the one a regeneration produces.
    Manifest {
        name: Validated<FixtureName>,
        reason: String,
    },

    /// A frozen artifact that fails one of the three semantic checks
    /// (`FIXTURE-019`). Those are its digest against its bytes and its load
    /// through the migration chain. The third is its migrated canonical dump
    /// against the live artifact its manifest names.
    Frozen { stem: FrozenEntry, reason: String },

    /// More frozen artifacts for one document type than retention keeps
    /// (`FIXTURE-021`). The remedy is `just fixtures`, which runs the pass.
    FrozenOverflow {
        doc_type: DocType,
        kept: Count<FrozenArtifacts>,
    },

    /// A superseded container version with no frozen artifact for a document
    /// type the registry generates (`DOCFILE-018`). A bump that skipped its
    /// freeze reads this way, and so does the drop of the last artifact a
    /// version kept.
    Unfrozen {
        doc_type: DocType,
        ambre_version: Version<Container>,
    },
}

impl std::fmt::Display for Drift {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing { name } => {
                write!(f, "{name}: generator has no committed artifact")
            }
            Self::Orphan { name } => write!(f, "{name}: committed artifact has no generator"),
            Self::Bytes { name } => write!(f, "{name}: committed bytes differ from a regeneration"),
            Self::Manifest { name, reason } => write!(f, "{name}: manifest {reason}"),
            Self::Frozen { stem, reason } => write!(f, "frozen/{stem}: {reason}"),
            Self::FrozenOverflow { doc_type, kept } => write!(
                f,
                "frozen/: {kept} artifacts for {doc_type:?}, retention keeps {FROZEN_KEEP_PER_TYPE}"
            ),
            Self::Unfrozen {
                doc_type,
                ambre_version,
            } => write!(
                f,
                "frozen/: no {doc_type:?} artifact at superseded container version \
                 {ambre_version}; no writer can produce one now, so restore it from history"
            ),
        }
    }
}

/// A frozen artifact whose semantic comparison is retired rather than failed.
///
/// Two causes (`FIXTURE-020`, `FIXTURE-026`): the live generator declares a
/// different `generator_version`, or it is gone. Nothing can reconstruct what
/// the old generator would have produced at the new schema. The artifact
/// reports as degraded, and the next freeze restores the coverage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Degraded {
    pub stem: FrozenEntry,
    pub reason: String,
}

/// What one gate run found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CorpusReport {
    pub drifts: Vec<Drift>,
    pub degraded: Vec<Degraded>,
    /// Frozen artifacts whose dump still matches the live one. Reported so a
    /// corpus that degrades to zero held comparisons is visible before the next
    /// version bump rather than after it.
    pub frozen_held: Count<FrozenArtifacts>,
}

impl CorpusReport {
    pub fn is_clean(&self) -> bool {
        self.drifts.is_empty()
    }
}

/// Compare the committed corpus under `root` against `registry`.
///
/// `scratch` is a directory the caller owns and the gate regenerates into. The
/// committed tree is never written, so a red gate leaves the working copy
/// exactly as it found it.
///
/// # Errors
///
/// An error that stops the comparison itself, from [`write_fixture`] or from
/// reading the tree. A disagreement is a [`Drift`] in the report instead.
pub fn check_corpus(
    registry: &[&dyn FixtureGen],
    root: &Path,
    scratch: &Path,
) -> Result<CorpusReport, FixtureError> {
    let current = root.join(CURRENT_DIR);
    let named = named(registry)?;
    let mut report = CorpusReport::default();

    for generator in &named {
        let name = &generator.name;
        let fresh = write_fixture(generator.generator, scratch)?;
        let committed = match fs::read(artifact_path(&current, name)) {
            Ok(bytes) => ambre_core::Payload::<ambre_core::PlaintextContainer>::new(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                report.drifts.push(Drift::Missing { name: name.clone() });
                continue;
            }
            Err(e) => return Err(FixtureError::Io(e)),
        };
        if digest_of(&committed) != fresh.digest {
            report.drifts.push(Drift::Bytes { name: name.clone() });
        }
        match read_manifest(&current, name) {
            Ok(manifest) if manifest == fresh => {}
            Ok(_) => report.drifts.push(Drift::Manifest {
                name: name.clone(),
                reason: "describes a different document from a regeneration".to_owned(),
            }),
            Err(e) => report.drifts.push(Drift::Manifest {
                name: name.clone(),
                reason: e.to_string(),
            }),
        }
    }

    for name in artifact_stems::<Validated<FixtureName>>(&current)? {
        if named.iter().any(|g| g.name == name) {
            continue;
        }
        report.drifts.push(Drift::Orphan { name });
    }

    check_frozen(&named, root, &mut report)?;
    report
        .drifts
        .extend(unfrozen_versions(registry, root, AMBRE_VERSION)?);
    Ok(report)
}

/// Every superseded container version below `current` that owes a frozen
/// artifact for a document type of `registry`, and holds none (`DOCFILE-018`).
///
/// Container versions count from 1, so each one below `current` is superseded.
/// A version is owed only while retention could still keep its artifact. Once
/// a document type holds [`FROZEN_KEEP_PER_TYPE`] newer ones, the cap of
/// `FIXTURE-021` has dropped it by design.
///
/// # Errors
///
/// [`FixtureError::Io`] when the frozen tree cannot be listed.
pub fn unfrozen_versions(
    registry: &[&dyn FixtureGen],
    root: &Path,
    current: Version<Container>,
) -> Result<Vec<Drift>, FixtureError> {
    let frozen = root.join(FROZEN_DIR);
    // An unreadable sidecar is reported by `check_frozen`; it attributes
    // nothing here.
    let typed: Vec<(DocType, Version<Container>)> = frozen_entries(root)?
        .into_iter()
        .filter_map(|entry| {
            let manifest = read_manifest(&frozen, &entry).ok()?;
            Some((manifest.doc_type, entry.ambre_version))
        })
        .collect();
    let mut doc_types: Vec<DocType> = Vec::new();
    for generator in registry {
        if !doc_types.contains(&generator.doc_type()) {
            doc_types.push(generator.doc_type());
        }
    }
    let mut owed = Vec::new();
    for doc_type in doc_types {
        let of_type = || typed.iter().filter(move |(t, _)| *t == doc_type);
        for ambre_version in (1..current.get()).map(Version::<Container>::new) {
            let newer = Count::of(of_type().filter(|(_, v)| *v > ambre_version).count());
            let held = of_type().any(|(_, v)| *v == ambre_version);
            if newer < FROZEN_KEEP_PER_TYPE && !held {
                owed.push(Drift::Unfrozen {
                    doc_type,
                    ambre_version,
                });
            }
        }
    }
    Ok(owed)
}

/// The frozen half of [`check_corpus`], in strengthening order: the digest, the
/// load through the migration chain, then the canonical dump.
fn check_frozen(
    named: &[Named<'_>],
    root: &Path,
    report: &mut CorpusReport,
) -> Result<(), FixtureError> {
    let frozen = root.join(FROZEN_DIR);
    let current = root.join(CURRENT_DIR);
    let mut per_type: Vec<(DocType, Count<FrozenArtifacts>)> = Vec::new();

    for entry in frozen_entries(root)? {
        let manifest = match read_manifest(&frozen, &entry) {
            Ok(manifest) => manifest,
            Err(e) => {
                report.drifts.push(Drift::Frozen {
                    stem: entry.clone(),
                    reason: e.to_string(),
                });
                continue;
            }
        };
        match per_type.iter_mut().find(|(t, _)| *t == manifest.doc_type) {
            Some(slot) => slot.1 = slot.1.incremented(),
            None => per_type.push((manifest.doc_type, Count::new(1))),
        }
        let bytes = ambre_core::Payload::<ambre_core::PlaintextContainer>::new(fs::read(
            artifact_path(&frozen, &entry),
        )?);
        if digest_of(&bytes) != manifest.digest {
            report.drifts.push(Drift::Frozen {
                stem: entry.clone(),
                reason: "bytes no longer match the digest its manifest carries".to_owned(),
            });
            continue;
        }
        // The load is the migration: `read_ambre_plaintext` walks the container
        // chain before the application sees the payload.
        let migrated = match import_fixture(&bytes) {
            Ok((_id, state)) => state,
            Err(e) => {
                report.drifts.push(Drift::Frozen {
                    stem: entry.clone(),
                    reason: format!("does not load through the migration chain: {e}"),
                });
                continue;
            }
        };
        let Some(live) = named.iter().find(|g| g.name == manifest.generator) else {
            report.degraded.push(Degraded {
                stem: entry.clone(),
                reason: format!("generator `{}` no longer exists", manifest.generator),
            });
            continue;
        };
        let live_version = live.generator.generator_version();
        if live_version != manifest.generator_version {
            report.degraded.push(Degraded {
                stem: entry.clone(),
                reason: format!(
                    "generator is at version {live_version}, the artifact at {}",
                    manifest.generator_version
                ),
            });
            continue;
        }
        let (_id, live_state) = match load_fixture_from(&current, &live.name) {
            Ok(loaded) => loaded,
            Err(e) => {
                report.drifts.push(Drift::Frozen {
                    stem: entry.clone(),
                    reason: format!("the live artifact it names does not load: {e}"),
                });
                continue;
            }
        };
        if canonical_dump(&migrated) == canonical_dump(&live_state) {
            report.frozen_held = report.frozen_held.incremented();
        } else {
            report.drifts.push(Drift::Frozen {
                stem: entry,
                reason: "migrated dump differs from the live artifact it names".to_owned(),
            });
        }
    }

    report.drifts.extend(
        per_type
            .into_iter()
            .filter(|(_, kept)| *kept > FROZEN_KEEP_PER_TYPE)
            .map(|(doc_type, kept)| Drift::FrozenOverflow { doc_type, kept }),
    );
    Ok(())
}
