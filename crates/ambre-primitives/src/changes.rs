//! The change a run of the gate reads: what git and cargo say, handed to the
//! pure selection of `scope.rs` (`ARCH-141`).
//!
//! The change is every path that differs from the merge base of `HEAD` and
//! `origin/main`. The commits, the index, the working tree and the untracked
//! files all count. A pull request and a local branch read the same change.

use std::path::Path;
use std::process::Command;

use crate::boundaries::{Graph, metadata};
use crate::scope::{ALLOWLISTS, Change, CrateName, Member, Scope, select};

/// The branch the change is read against.
const BASE: &str = "origin/main";

/// The scope of the change in the checkout at `root`.
///
/// # Errors
///
/// A message when git or cargo cannot answer: the gate then fails closed.
pub fn scope(root: &Path) -> Result<Scope, String> {
    let base = git(root, &["merge-base", "HEAD", BASE]).map_err(|e| {
        format!(
            "no merge base with {BASE}, so the gate cannot read the change: {e}. Fetch \
             {BASE}, or run `just primitives-full`"
        )
    })?;
    let base = base.trim();
    let mut paths: Vec<String> = git(root, &["diff", "--name-only", "--no-renames", base])?
        .lines()
        .map(str::to_owned)
        .collect();
    let untracked: Vec<String> = git(root, &["ls-files", "--others", "--exclude-standard"])?
        .lines()
        .map(str::to_owned)
        .collect();
    paths.extend(untracked.iter().cloned());
    paths.sort();
    paths.dedup();
    let mut changes = Vec::new();
    for path in paths {
        if path == crate::run::JUSTFILE && same_lint_lines(root, base) {
            continue;
        }
        let lines = if ALLOWLISTS.contains(&path.as_str()) {
            if untracked.contains(&path) {
                std::fs::read_to_string(root.join(&path))
                    .unwrap_or_default()
                    .lines()
                    .map(str::to_owned)
                    .collect()
            } else {
                changed_lines(&git(
                    root,
                    &["diff", "-U0", "--no-renames", base, "--", &path],
                )?)
            }
        } else {
            Vec::new()
        };
        changes.push(Change { path, lines });
    }
    Ok(select(&changes, &members(root)?))
}

/// The scope of a run over the crates `names` alone.
///
/// # Errors
///
/// A message when cargo cannot answer, or when a name is no member.
pub fn only(root: &Path, names: &[&str]) -> Result<Scope, String> {
    let members: std::collections::BTreeMap<CrateName, String> = members(root)?
        .into_iter()
        .map(|member| (member.name, member.dir))
        .collect();
    let read: std::collections::BTreeSet<CrateName> =
        names.iter().map(|name| CrateName::new(name)).collect();
    if let Some(gone) = read.iter().find(|name| !members.contains_key(name)) {
        return Err(format!(
            "{} is no member of the workspace, so the gate cannot read it, and fails closed",
            gone.as_str()
        ));
    }
    Ok(Scope::Crates { read, members })
}

/// The workspace members, each with its directory below `root`.
fn members(root: &Path) -> Result<Vec<Member>, String> {
    let graph = Graph::parse(&metadata(root)?)?;
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    Ok(graph
        .members()
        .into_iter()
        .filter_map(|(name, manifest)| {
            let manifest = std::fs::canonicalize(&manifest).unwrap_or(manifest);
            let dir = manifest.parent()?.strip_prefix(&root).ok()?;
            Some(Member {
                name: CrateName::new(&name),
                dir: dir.to_string_lossy().replace('\\', "/"),
            })
        })
        .collect())
}

/// Whether the lint lines of the `justfile` at `base` are those of the
/// working tree. An edit to another recipe changes no reading.
fn same_lint_lines(root: &Path, base: &str) -> bool {
    let before = git(root, &["show", &format!("{base}:{}", crate::run::JUSTFILE)]);
    let after = std::fs::read_to_string(root.join(crate::run::JUSTFILE));
    match (before, after) {
        (Ok(before), Ok(after)) => matches!(
            (crate::run::compiles(&before), crate::run::compiles(&after)),
            (Ok(before), Ok(after)) if before == after
        ),
        _ => false,
    }
}

/// Each line a unified diff adds or removes, its sign dropped.
fn changed_lines(diff: &str) -> Vec<String> {
    diff.lines()
        .filter(|line| !line.starts_with("+++") && !line.starts_with("---"))
        .filter_map(|line| line.strip_prefix('+').or_else(|| line.strip_prefix('-')))
        .map(str::to_owned)
        .collect()
}

/// The standard output of one git command at `root`.
fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|e| format!("git does not run: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {} fails: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
