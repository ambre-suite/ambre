//! The units an earlier run read, and the seal that says whether a record
//! still answers for its unit (`ARCH-137` to `ARCH-139`).
//!
//! The driver writes the record of a unit when cargo compiles it. Cargo
//! compiles again only what its fingerprint calls stale, so a unit can be
//! fresh to cargo while its record answers for other code. A cargo run by
//! hand in the build directory of the gate writes a unit with no record. An
//! edit that keeps the time of a file escapes cargo. A new driver reads more
//! than the old one.
//!
//! So the gate seals each record it takes. The seal names the driver and the
//! digest of the record. It names the digest of each file the record names,
//! and the size and time of each output of the unit. A later run computes the
//! seal again from the files as they stand, and the record holds while both
//! texts are equal. A unit whose seal does not hold loses its outputs. Cargo
//! then compiles it again through the driver, and each unit that depends on
//! it after it.
//!
//! The cache lives in `<target>/gate`:
//!
//! | Path | What it holds |
//! | :--- | :--- |
//! | `driver` | the digest of the driver every seal names |
//! | `units/<stem>.tsv`, `units/<stem>.seal` | the record of each unit and its seal |
//! | `line/` | the records the driver writes during one compile line |
//! | `records/` | the records of every unit the last run named, the set the judge reads |
//! | `build/` | the target directory of the lines, which no other recipe builds into |

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::hash::Hasher;
use std::path::{Path, PathBuf};

/// The digest of the bytes of one file: SipHash 1-3 with the zero keys of
/// `DefaultHasher::new`.
///
/// The gate compares two digests it computed itself, never one another
/// program wrote. A toolchain that changes the hash only reads every unit
/// again, once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digest(u64);

impl Digest {
    /// The digest of the file at `path`, `None` when it cannot be read.
    pub fn of_file(path: &Path) -> Option<Self> {
        let bytes = std::fs::read(path).ok()?;
        let mut hasher = std::hash::DefaultHasher::new();
        hasher.write(&bytes);
        Some(Self(hasher.finish()))
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

/// The digest of each source file one run read, so a file many units name is
/// read once. A file the run cannot read is `None`, written `absent`.
#[derive(Debug, Default)]
struct Sources {
    digests: HashMap<PathBuf, Option<Digest>>,
}

impl Sources {
    fn digest(&mut self, path: &Path) -> Option<Digest> {
        *self
            .digests
            .entry(path.to_path_buf())
            .or_insert_with(|| Digest::of_file(path))
    }
}

/// The seal of one record, as text. Two seals are equal when the driver, the
/// record, each source file and each output are the same.
#[derive(Debug, PartialEq, Eq)]
pub struct Seal {
    text: String,
}

impl Seal {
    /// The seal of the record at `record` and of the outputs `outputs`, as
    /// the files stand now. `None` when the record cannot be read.
    fn of(
        driver: Digest,
        record: &Path,
        outputs: &[PathBuf],
        sources: &mut Sources,
    ) -> Option<Self> {
        let body = std::fs::read_to_string(record).ok()?;
        let mut text = format!("driver\t{driver}\nrecord\t{}\n", Digest::of_file(record)?);
        for path in body.lines().filter_map(|line| line.strip_prefix("file\t")) {
            let digest = sources
                .digest(Path::new(path))
                .map_or_else(|| "absent".to_owned(), |digest| digest.to_string());
            text.push_str(&format!("source\t{digest}\t{path}\n"));
        }
        for output in outputs {
            let stamp = std::fs::metadata(output).ok().and_then(|meta| {
                let time = meta
                    .modified()
                    .ok()?
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()?;
                Some(format!("{}\t{}", meta.len(), time.as_nanos()))
            });
            text.push_str(&format!(
                "output\t{}\t{}\n",
                stamp.as_deref().unwrap_or("absent"),
                output.display()
            ));
        }
        Some(Self { text })
    }

    /// The outputs the seal names. The gate deletes them when the seal no
    /// longer holds, so cargo compiles the unit again.
    fn outputs(&self) -> Vec<PathBuf> {
        self.text
            .lines()
            .filter_map(|line| line.strip_prefix("output\t"))
            .filter_map(|rest| rest.rsplit_once('\t'))
            .map(|(_, path)| PathBuf::from(path))
            .collect()
    }
}

/// Whether the cache answered for the driver the run built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    /// The cache names this driver.
    Kept,
    /// The cache named another driver, or none: it was dropped whole, and no
    /// record of it holds.
    Reset,
}

/// The record files of the units the gate read, their seals, and the digests
/// of one run.
#[derive(Debug)]
pub struct Cache {
    dir: PathBuf,
    driver: Digest,
    sources: Sources,
}

impl Cache {
    /// Opens the cache in `dir` for the driver of digest `driver`. A cache of
    /// another driver is dropped whole.
    pub fn open(dir: &Path, driver: Digest) -> (Self, Opened) {
        let stamp = dir.join("driver");
        let named = std::fs::read_to_string(&stamp).ok();
        let opened = if named.as_deref() == Some(driver.to_string().as_str()) {
            Opened::Kept
        } else {
            let _ = std::fs::remove_dir_all(dir.join("units"));
            let _ = std::fs::create_dir_all(dir)
                .and_then(|()| std::fs::write(&stamp, driver.to_string()));
            Opened::Reset
        };
        let _ = std::fs::create_dir_all(dir.join("units"));
        let cache = Self {
            dir: dir.to_path_buf(),
            driver,
            sources: Sources::default(),
        };
        (cache, opened)
    }

    fn record(&self, stem: &str) -> PathBuf {
        self.dir.join("units").join(format!("{stem}.tsv"))
    }

    fn seal(&self, stem: &str) -> PathBuf {
        self.dir.join("units").join(format!("{stem}.seal"))
    }

    /// Drops each unit whose seal no longer holds: its outputs, so cargo
    /// compiles it again, then its record and its seal. Returns how many it
    /// dropped.
    pub fn drop_stale(&mut self) -> usize {
        let Ok(entries) = std::fs::read_dir(self.dir.join("units")) else {
            return 0;
        };
        let stems: BTreeSet<String> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.strip_suffix(".seal")
                    .or_else(|| name.strip_suffix(".tsv"))
                    .map(str::to_owned)
            })
            .collect();
        let mut dropped = 0;
        for stem in &stems {
            let kept = std::fs::read_to_string(self.seal(stem))
                .ok()
                .map(|text| Seal { text });
            let record = self.record(stem);
            let holds = match &kept {
                Some(kept) => Seal::of(self.driver, &record, &kept.outputs(), &mut self.sources)
                    .is_some_and(|now| now == *kept),
                None => false,
            };
            if !holds {
                for output in kept.map(|kept| kept.outputs()).unwrap_or_default() {
                    let _ = std::fs::remove_file(output);
                }
                self.forget(stem);
                dropped += 1;
            }
        }
        dropped
    }

    fn forget(&self, stem: &str) {
        let _ = std::fs::remove_file(self.seal(stem));
        let _ = std::fs::remove_file(self.record(stem));
    }

    /// An empty directory for the records the driver writes during one
    /// compile line. A record cargo did not have the driver write in that
    /// line is never in it.
    pub fn line(&self) -> PathBuf {
        let line = self.dir.join("line");
        let _ = std::fs::remove_dir_all(&line);
        let _ = std::fs::create_dir_all(&line);
        line
    }

    /// Takes into the cache the record the driver wrote in the line directory
    /// `line` for a unit cargo compiled, and seals it. Returns its stem,
    /// `None` when the driver wrote no record under any of `stems`.
    pub fn take(&mut self, line: &Path, stems: &[String], outputs: &[PathBuf]) -> Option<String> {
        let stem = stems
            .iter()
            .find(|stem| line.join(format!("{stem}.tsv")).is_file())?;
        let record = self.record(stem);
        std::fs::rename(line.join(format!("{stem}.tsv")), &record).ok()?;
        let seal = Seal::of(self.driver, &record, outputs, &mut self.sources)?;
        std::fs::write(self.seal(stem), &seal.text).ok()?;
        Some(stem.clone())
    }

    /// The stem of a unit cargo calls fresh whose seal holds. `None` when no
    /// stem of `stems` has one: the gate must read the unit again.
    pub fn holds(&mut self, stems: &[String], outputs: &[PathBuf]) -> Option<String> {
        for stem in stems {
            let Ok(kept) = std::fs::read_to_string(self.seal(stem)) else {
                continue;
            };
            let record = self.record(stem);
            let now = Seal::of(self.driver, &record, outputs, &mut self.sources);
            if now.is_some_and(|now| now.text == kept) {
                return Some(stem.clone());
            }
        }
        None
    }

    /// Writes the record of each unit of `named` into an empty `records`
    /// directory, the one set the judge reads (`ARCH-139`). Then drops each
    /// unit no line named, and returns the directory.
    pub fn publish(&self, named: &BTreeSet<String>) -> Result<PathBuf, String> {
        let records = self.dir.join("records");
        let _ = std::fs::remove_dir_all(&records);
        std::fs::create_dir_all(&records).map_err(|e| format!("{}: {e}", records.display()))?;
        for stem in named {
            let to = records.join(format!("{stem}.tsv"));
            std::fs::copy(self.record(stem), &to).map_err(|e| format!("{}: {e}", to.display()))?;
        }
        let Ok(entries) = std::fs::read_dir(self.dir.join("units")) else {
            return Ok(records);
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let stem = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned());
            if stem.is_some_and(|stem| !named.contains(&stem)) {
                let _ = std::fs::remove_file(path);
            }
        }
        Ok(records)
    }
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;
