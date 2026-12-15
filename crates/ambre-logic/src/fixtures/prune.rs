//! The removal of each artifact no generator of a registry produces.

use super::{
    ARTIFACT_EXT, FixtureError, FixtureGen, FixtureName, Path, PathBuf, Stem, Validated,
    artifact_path, fs, manifest_path, named,
};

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
pub(super) fn artifact_stems<S: Stem>(dir: &Path) -> Result<Vec<S>, FixtureError> {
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
