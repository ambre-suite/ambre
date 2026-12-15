//! The benchmark baselines of the corpus (`FIXTURE-023`): one file per machine,
//! and the means criterion measured.

use super::{FixtureError, Ns, Path, PathBuf, Refused, Refuses, Rule, TimeSpan, Validated, fs};

/// Committed benchmark baselines, relative to the workspace root
/// (`FIXTURE-023`). One file per machine, named after it.
pub const BASELINE_DIR: &str = "benches/baselines";

// -----------------------------------------------------------------------------
// Benchmark baselines (`FIXTURE-023`)
// -----------------------------------------------------------------------------

/// One committed set of benchmark figures, and the machine that produced them.
///
/// **The machine is not optional.** `criterion` measures wall clock, so a figure
/// from one machine means nothing on another. A baseline read as an absolute
/// target then fails on hardware rather than on code (`FIXTURE-023`). The type
/// makes the field unskippable, and [`BenchBaseline::names_its_machine`] refuses
/// an empty one, which the type cannot.
#[derive(serde::Serialize, serde::Deserialize, PartialEq, Eq, Clone, Debug)]
pub struct BenchBaseline {
    /// Free text describing the hardware: the CPU model, the core count, the
    /// operating system. No field set survives contact with the machines
    /// contributors use. A reader recognizes a machine rather than parsing it.
    pub machine: String,

    /// The commit the run covered, so a later reader knows which tree the
    /// figures describe. `None` is a checkout git did not answer for, written
    /// `unknown` in the file.
    #[serde(with = "unknown_commit")]
    pub commit: Option<Validated<CommitHash>>,

    /// One entry per benchmark: its `criterion` id, and the mean in nanoseconds.
    /// Nanoseconds because that is what `criterion` reports, and a converted
    /// figure is one more thing to get wrong.
    pub measurements: Vec<BenchMeasurement>,
}

/// The rule of a git commit id, abbreviated or full: 4 to 40 lowercase
/// hexadecimal digits. A `Validated<CommitHash>` holds one.
pub enum CommitHash {}

/// A text that is no commit id: too short, too long, or not lowercase hex.
/// The error, `Refused<CommitHash>`, echoes the refused text.
impl Refuses for CommitHash {
    type Raw = String;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("InvalidCommitHash");

    fn message(raw: &Self::Raw, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{raw:?} is not a commit id")
    }
}

impl Rule for CommitHash {
    type Error = Refused<CommitHash>;

    const LOGGED_AS: Option<&'static str> = Some("CommitHash");

    fn admit(text: String) -> Result<String, Refused<CommitHash>> {
        let hex = text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if hex && (4..=40).contains(&text.len()) {
            Ok(text)
        } else {
            Err(Refused::new(text))
        }
    }
}

/// The file form of a baseline's commit: the id, or `unknown` for none.
mod unknown_commit {
    use super::CommitHash;
    use ambre_core::Validated;
    use serde::{Deserialize, Deserializer, Serializer};

    const UNKNOWN: &str = "unknown";

    pub(super) fn serialize<S: Serializer>(
        commit: &Option<Validated<CommitHash>>,
        out: S,
    ) -> Result<S::Ok, S::Error> {
        out.serialize_str(commit.as_ref().map_or(UNKNOWN, Validated::as_str))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        input: D,
    ) -> Result<Option<Validated<CommitHash>>, D::Error> {
        let text = String::deserialize(input)?;
        if text == UNKNOWN {
            return Ok(None);
        }
        Validated::parse(text)
            .map(Some)
            .map_err(serde::de::Error::custom)
    }
}

/// One benchmark's mean, as `criterion` estimated it.
#[derive(serde::Serialize, serde::Deserialize, PartialEq, Eq, Clone, Debug)]
pub struct BenchMeasurement {
    pub id: String,
    pub mean_ns: TimeSpan<Ns>,
}

impl BenchBaseline {
    /// Whether this baseline names its machine (`FIXTURE-023`).
    ///
    /// A present but blank field is the failure the type cannot express, and the
    /// one a hurried contributor produces.
    pub fn names_its_machine(&self) -> bool {
        !self.machine.trim().is_empty()
    }
}

/// Collect the mean of every benchmark `criterion` last wrote under `dir`.
///
/// Reads `<dir>/**/new/estimates.json`, which is where `criterion` puts the
/// estimates of the most recent run. The `criterion` id is the directory path
/// below `dir`, which is how a grouped benchmark keeps its group in its name.
///
/// An empty result means no bench has run, which the caller reports rather than
/// committing an empty baseline.
///
/// # Errors
///
/// [`FixtureError::Io`] when a directory or an estimate file cannot be read.
pub fn criterion_means(dir: &Path) -> Result<Vec<BenchMeasurement>, FixtureError> {
    let mut out = Vec::new();
    // A tree that is not there is a run that has not happened. The caller says
    // so, with the recipe to fix it; an IO error here would bury that message.
    if !dir.is_dir() {
        return Ok(out);
    }
    collect_means(dir, dir, &mut out)?;
    // Sorted by id, so two runs on one machine produce a reviewable diff rather
    // than a reordering.
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

/// Walk `dir` for `new/estimates.json` files, naming each by its path below
/// `root`.
fn collect_means(
    root: &Path,
    dir: &Path,
    out: &mut Vec<BenchMeasurement>,
) -> Result<(), FixtureError> {
    for entry in fs::read_dir(dir)?.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            collect_means(root, &path, out)?;
            continue;
        }
        // `base/estimates.json` is the previous run, which a fresh baseline has
        // no use for.
        let is_new_estimate = path.file_name().is_some_and(|f| f == "estimates.json")
            && path.parent().is_some_and(|p| p.ends_with("new"));
        if !is_new_estimate {
            continue;
        }
        // The id is the path below `root`, minus the trailing `new`.
        let Some(id) = path
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.strip_prefix(root).ok())
            .map(|p| p.to_string_lossy().replace('\\', "/"))
        else {
            continue;
        };
        // `criterion` reports a float; a mean in nanoseconds is an integer to
        // every reader, and the fraction is far below the measurement noise.
        let text = fs::read_to_string(&path)?;
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(mean) = value
            .get("mean")
            .and_then(|m| m.get("point_estimate"))
            .and_then(serde_json::Value::as_f64)
        else {
            continue;
        };
        out.push(BenchMeasurement {
            id,
            mean_ns: TimeSpan::<Ns>::from_mean(mean),
        });
    }
    Ok(())
}

/// Every committed baseline under `root`, with the file each came from.
///
/// The belt walks them and refuses one that names no machine. A file that is
/// neither JSON nor a baseline raises an error rather than a skip. A baseline
/// nobody can read is not a baseline.
///
/// # Errors
///
/// [`FixtureError::Io`] on an unreadable file, and [`FixtureError::Manifest`]
/// on a file that is not a baseline.
pub fn baselines_in(dir: &Path) -> Result<Vec<(PathBuf, BenchBaseline)>, FixtureError> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    // Sorted, so a report reads the same way twice.
    paths.sort();
    for path in paths {
        let text = fs::read_to_string(&path)?;
        let baseline =
            serde_json::from_str::<BenchBaseline>(&text).map_err(|e| FixtureError::Manifest {
                path: path.clone(),
                reason: e.to_string(),
            })?;
        out.push((path, baseline));
    }
    Ok(out)
}

// -----------------------------------------------------------------------------
// The generator registry
// -----------------------------------------------------------------------------
