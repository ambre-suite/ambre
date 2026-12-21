//! Which crates one run of the gate reads (`ARCH-141`, `ARCH-142`).
//!
//! A full run reads every workspace crate. A run on a change reads only the
//! crates that own a changed file, and the crates an allowlist line of the
//! change names. A crate that depends on a changed crate is not read again.
//! A site whose meaning moves through an upstream crate waits for the daily
//! full run (`ARCH-143`). A change to a file every crate's reading depends on
//! makes the run a full one.
//!
//! This module is pure: the paths and the lines come in, the scope goes out.
//! `changes.rs` asks git and cargo for them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::records::SiteKey;

/// The files whose change alters how the gate reads every crate. They are
/// the root manifest and lock, the toolchain and the lint lines. The feature
/// exclusions and the families spec count too. `changes.rs` drops the
/// `justfile` when its lint lines did not change.
const WHOLE: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    crate::run::JUSTFILE,
    crate::features::EXCLUSIONS,
    crate::aliases::SPEC,
];

/// The directories whose change alters how the gate reads every crate: the
/// cargo configuration, and the gate itself, its driver included.
const WHOLE_DIRS: &[&str] = &[".cargo/", "crates/ambre-primitives/"];

/// The allowlists whose lines name a crate in their first field.
pub const ALLOWLISTS: &[&str] = &[
    crate::ALLOWLIST,
    crate::unwraps::UNWRAP_ALLOWLIST,
    crate::newtypes::NEWTYPES,
];

/// The package name of a workspace member, the first field of every key.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CrateName(String);

impl CrateName {
    /// The name as cargo and the keys write it.
    pub fn new(name: &str) -> Self {
        Self(name.to_owned())
    }

    /// The name, for a message or a `-p` argument.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One workspace member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    /// The package name.
    pub name: CrateName,
    /// Its directory below the workspace root, `/` between the parts.
    pub dir: String,
}

/// One changed path below the workspace root, added, modified or deleted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// The path, `/` between the parts.
    pub path: String,
    /// For an allowlist, each line the change added or removed.
    pub lines: Vec<String>,
}

/// What one run reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Every crate, and every check of the workspace.
    Workspace,
    /// The crates of a change.
    Crates {
        /// The names of the crates the run reads.
        read: BTreeSet<CrateName>,
        /// Every member, its name to its directory.
        members: BTreeMap<CrateName, String>,
    },
}

impl Scope {
    /// Whether a key or a line of the crate `name` is judged in this run. A
    /// name that is no member is judged in every run: a line on a crate
    /// that is gone is stale wherever it is read.
    pub fn judges(&self, name: &CrateName) -> bool {
        match self {
            Self::Workspace => true,
            Self::Crates { read, members } => read.contains(name) || !members.contains_key(name),
        }
    }

    /// Whether the file `path`, below the root, belongs to a crate the run
    /// reads. Every file does in a full run.
    pub fn owns(&self, path: &Path) -> bool {
        match self {
            Self::Workspace => true,
            Self::Crates { read, members } => {
                let path = path.to_string_lossy();
                owner(&path, members).is_some_and(|name| read.contains(name))
            }
        }
    }

    /// Whether the run reads the key of a site, an unwrap or a newtype.
    pub fn judges_key(&self, key: &str) -> bool {
        self.judges(&CrateName::new(first_field(key)))
    }
}

/// The first field of a key or an allowlist line: the crate it names.
fn first_field(line: &str) -> &str {
    line.split(SiteKey::SEPARATOR)
        .next()
        .unwrap_or_default()
        .trim()
}

/// The member whose directory holds `path`, the deepest one first.
fn owner<'m>(path: &str, members: &'m BTreeMap<CrateName, String>) -> Option<&'m CrateName> {
    members
        .iter()
        .filter(|(_, dir)| {
            path.strip_prefix(dir.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
        })
        .max_by_key(|(_, dir)| dir.len())
        .map(|(name, _)| name)
}

/// The scope of a change. A path of [`WHOLE`] or under [`WHOLE_DIRS`] makes
/// it the workspace. A path under a member adds the member, deleted or not.
/// A changed line of an allowlist adds the member its first field names. Any
/// other path adds nothing.
pub fn select(changes: &[Change], members: &[Member]) -> Scope {
    let members: BTreeMap<CrateName, String> = members
        .iter()
        .map(|m| (m.name.clone(), m.dir.trim_end_matches('/').to_owned()))
        .collect();
    let mut read = BTreeSet::new();
    for change in changes {
        let path = change.path.as_str();
        if WHOLE.contains(&path) || WHOLE_DIRS.iter().any(|dir| path.starts_with(dir)) {
            return Scope::Workspace;
        }
        if ALLOWLISTS.contains(&path) {
            read.extend(
                change
                    .lines
                    .iter()
                    .filter(|line| !line.starts_with('#'))
                    .map(|line| CrateName::new(first_field(line)))
                    .filter(|name| members.contains_key(name)),
            );
            continue;
        }
        if let Some(name) = owner(path, &members) {
            read.insert(name.clone());
        }
    }
    Scope::Crates { read, members }
}

/// The text of an allowlist with each line of a crate the run does not read
/// turned into a comment. The line numbers stay, so a message still points
/// at the line of the file.
pub fn masked(text: &str, scope: &Scope) -> String {
    if *scope == Scope::Workspace {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        if line.starts_with('#')
            || line.trim().is_empty()
            || scope.judges(&CrateName::new(first_field(line)))
        {
            out.push_str(line);
        } else {
            out.push('#');
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
#[path = "scope_tests.rs"]
mod tests;
