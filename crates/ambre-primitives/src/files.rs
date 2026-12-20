//! The file-level checks of the gate, which read the tree rather than a type
//! (`ARCH-033`, `ARCH-046`, `UI-THREAD-062`).
//!
//! * A `.rs` file under the workspace root fails when no compile of the gate
//!   reads it, test builds included. No file sits in the tree that no build
//!   checks. The check leaves out the `.git/` and `target/` of the root, the
//!   vendored crates and the nested workspaces of [`NESTED_WORKSPACES`]. It
//!   also leaves out each directory under the root that holds a `.git` entry:
//!   a nested repository or worktree is another checkout. Any
//!   other manifest that declares a workspace of its own fails, so a nested
//!   workspace is named here or refused.
//! * A manifest that renames the `zeroize` crate fails (`ARCH-046`). The
//!   driver reads the crate by its name, so a rename hides nothing from it;
//!   the rule keeps the name the reader greps for.
//! * A `.rs` file of a crate [`THREAD_LAYOUTS`] names fails when it sits
//!   outside every directory of its thread, the crate root aside
//!   (`UI-THREAD-062`). The driver reads the thread of a file off its path.
//!   A file at the top of `src/` serves a thread no rule can name.
//!
//! The listing follows no link to a directory.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::scope::Scope;

/// The nested workspaces under the root, each built apart: the fuzz targets,
/// which `cargo fuzz` builds on its own, and the rustc driver of the gate.
pub const NESTED_WORKSPACES: &[&str] = &["fuzz", "crates/ambre-primitives/driver"];

/// The vendored crates, patched third-party code built as a dependency.
pub const VENDORED: &[&str] = &["vendor"];

/// The application crates whose source is split by thread: the source
/// directory, and the directories under it that each file sits in
/// (`UI-THREAD-062`). The driver reads `logic` as an engine's handlers.
/// `ui` and `chrome` take the shape of its UI-thread list, and `message`
/// holds the vocabulary both threads read. Trame adds `render`, the
/// painters the screen and the print share.
pub const THREAD_LAYOUTS: &[(&str, &[&str])] = &[
    (
        "crates/ambre-murmure/src",
        &["logic", "ui", "chrome", "message"],
    ),
    (
        "crates/ambre-prose/src",
        &["logic", "ui", "chrome", "message"],
    ),
    (
        "crates/ambre-toile/src",
        &["logic", "ui", "chrome", "message"],
    ),
    (
        "crates/ambre-trame/src",
        &["logic", "ui", "chrome", "message", "render"],
    ),
];

/// The directories of the root no listing reads.
const SKIPPED: &[&str] = &[".git", "target"];

/// Every file under `dir`, links to a directory left out.
///
/// A directory under `dir` that holds a `.git` file or directory is left out
/// with its whole subtree. A `git worktree` or a nested clone under the root
/// is another checkout: its files belong to no build of this workspace. The
/// marker is the one git itself writes, so the rule holds for any path a
/// tool picks, hidden or not.
pub fn listing(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&next) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                let skipped = entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| SKIPPED.contains(&name));
                let checkout = path.join(".git").symlink_metadata().is_ok();
                if !skipped && !checkout {
                    pending.push(path);
                }
            } else if kind.is_file() {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Whether `path` sits under one of `dirs` of `root`.
fn under(root: &Path, path: &Path, dirs: &[&str]) -> bool {
    dirs.iter().any(|dir| path.starts_with(root.join(dir)))
}

/// Each refusal of the file checks. `files` holds every file a compile read,
/// absolute, each `..` undone. A `.rs` file no compile read is refused in a
/// crate `scope` reads alone (`ARCH-142`).
pub fn check(root: &Path, files: &BTreeSet<PathBuf>, scope: &Scope) -> Vec<String> {
    let mut refusals = Vec::new();
    let all = listing(root);
    for path in &all {
        let shown = path
            .strip_prefix(root)
            .unwrap_or(path)
            .display()
            .to_string();
        let skipped = under(root, path, NESTED_WORKSPACES) || under(root, path, VENDORED);
        let read = scope.owns(path.strip_prefix(root).unwrap_or(path));
        if path.extension().is_some_and(|ext| ext == "rs")
            && !skipped
            && read
            && !files.contains(path)
        {
            refusals.push(format!(
                "{shown}: no compile of the lint reads this file, so no gate checks it (ARCH-033). \
                 Declare it in a module of a crate, or remove it"
            ));
        }
        if path.file_name().is_some_and(|name| name == "Cargo.toml") {
            refusals.extend(manifest(root, path, &shown));
        }
        refusals.extend(layout(root, path, &shown));
    }
    for dir in NESTED_WORKSPACES {
        let declares = std::fs::read_to_string(root.join(dir).join("Cargo.toml"))
            .ok()
            .and_then(|text| text.parse::<toml::Table>().ok())
            .is_some_and(|table| table.contains_key("workspace"));
        if !declares {
            refusals.push(format!(
                "{dir}: named as a nested workspace, and its manifest declares none. Remove it \
                 from NESTED_WORKSPACES"
            ));
        }
    }
    refusals
}

/// The refusal of a `.rs` file of a split crate that sits under no
/// directory of its thread, the crate root aside (`UI-THREAD-062`).
fn layout(root: &Path, path: &Path, shown: &str) -> Option<String> {
    if path.extension().is_none_or(|ext| ext != "rs") {
        return None;
    }
    let (src, dirs) = THREAD_LAYOUTS
        .iter()
        .find(|(src, _)| path.starts_with(root.join(src)))?;
    let placed = path == root.join(src).join("lib.rs") || under(&root.join(src), path, dirs);
    (!placed).then(|| {
        format!(
            "{shown}: sits outside every thread directory of {src} ({}), so no rule reads \
             the thread it serves (UI-THREAD-062). Move it under the directory of its thread",
            dirs.join(", ")
        )
    })
}

/// The refusals of one manifest: a workspace of its own outside the root and
/// the nested workspaces, and a rename of the `zeroize` crate.
fn manifest(root: &Path, path: &Path, shown: &str) -> Vec<String> {
    let mut refusals = Vec::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return refusals;
    };
    let Ok(table) = text.parse::<toml::Table>() else {
        refusals.push(format!("{shown}: does not parse as TOML"));
        return refusals;
    };
    let nested = NESTED_WORKSPACES
        .iter()
        .any(|dir| path == root.join(dir).join("Cargo.toml"));
    if table.contains_key("workspace") && path != root.join("Cargo.toml") && !nested {
        refusals.push(format!(
            "{shown}: declares a workspace of its own, which no compile of the lint reads. Name \
             it in NESTED_WORKSPACES with its reason, or remove the key"
        ));
    }
    let sections = ["dependencies", "dev-dependencies", "build-dependencies"];
    let mut tables: Vec<&toml::Table> = sections
        .iter()
        .filter_map(|section| table.get(*section).and_then(toml::Value::as_table))
        .collect();
    if let Some(targets) = table.get("target").and_then(toml::Value::as_table) {
        for target in targets.values().filter_map(toml::Value::as_table) {
            tables.extend(
                sections
                    .iter()
                    .filter_map(|section| target.get(*section).and_then(toml::Value::as_table)),
            );
        }
    }
    for deps in tables {
        for (name, value) in deps {
            let package = value
                .get("package")
                .and_then(toml::Value::as_str)
                .unwrap_or(name);
            if package == "zeroize" && name != "zeroize" {
                refusals.push(format!(
                    "{shown}: renames the zeroize crate as {name}. Name it zeroize, the name the \
                     Secret module alone writes (ARCH-046)"
                ));
            }
        }
    }
    refusals
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
