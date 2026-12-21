//! The lint lines narrowed to the crates of a change (`ARCH-141`).
//!
//! A line of `--workspace` compiles every member. On a change, the gate runs
//! it as `-p` of each crate it reads, and drops a line that compiles none of
//! them. A member alone would build with fewer features than the whole line
//! turns on it: `ambre-logic/fixtures` turns on `ambre-trame/fixtures`. So
//! the gate asks `cargo tree` which features the whole line turns on each
//! crate it keeps, and names them. On a line of `--workspace`, cargo then
//! unifies the features of the dependencies over the whole workspace, as the
//! full line does.

use std::collections::BTreeSet;
use std::path::Path;

use crate::run::Compile;
use crate::scope::CrateName;

/// The arguments that take the next word as their value and select packages
/// or features. The narrowed line writes its own.
const SELECTORS: &[&str] = &["-p", "--package", "--exclude", "--features", "-F"];

/// The arguments that take the next word as their value.
const VALUED: &[&str] = &[
    "-p",
    "--package",
    "--exclude",
    "--features",
    "-F",
    "--target",
    "--test",
    "--bench",
    "--example",
    "--bin",
];

/// The flags that select every member.
const EVERY: &[&str] = &["--workspace", "--all"];

/// The flags that build a target with the dev-dependencies.
const DEV_TARGETS: &[&str] = &[
    "--all-targets",
    "--tests",
    "--test",
    "--benches",
    "--bench",
    "--examples",
    "--example",
];

/// The arguments the gate adds so that cargo unifies the features of the
/// dependencies over every member, not over the selected ones alone.
pub const UNIFY: &[&str] = &[
    "-Zfeature-unification",
    "--config",
    "resolver.feature-unification=\"workspace\"",
];

/// Each argument of a line with its value, `--name=value` split in two.
fn pairs(args: &[String]) -> Vec<(&str, Option<&str>)> {
    let mut out = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if let Some((name, value)) = arg.split_once('=')
            && VALUED.contains(&name)
        {
            out.push((name, Some(value)));
        } else if VALUED.contains(&arg.as_str()) {
            out.push((arg.as_str(), iter.next().map(String::as_str)));
        } else {
            out.push((arg.as_str(), None));
        }
    }
    out
}

/// The packages a line compiles: each `-p`, or every member less each
/// `--exclude` under `--workspace`. `None` for a line that names neither,
/// whose packages cargo picks from the directory: the gate cannot narrow it.
pub fn packages(args: &[String], members: &BTreeSet<CrateName>) -> Option<BTreeSet<CrateName>> {
    let pairs = pairs(args);
    let every = pairs.iter().any(|(name, _)| EVERY.contains(name));
    let named = |flag: &[&str]| -> BTreeSet<CrateName> {
        pairs
            .iter()
            .filter(|(name, _)| flag.contains(name))
            .filter_map(|(_, value)| *value)
            .map(CrateName::new)
            .collect()
    };
    if every {
        let excluded = named(&["--exclude"]);
        return Some(members.difference(&excluded).cloned().collect());
    }
    let chosen = named(&["-p", "--package"]);
    (!chosen.is_empty()).then_some(chosen)
}

/// The line with `keep` in place of its packages, `features` in place of
/// its own, and [`UNIFY`] when the line compiles every member. A line of
/// `-p` unifies over its own packages alone, so its narrowed line does too:
/// unified over the workspace, a Wasm line would turn on the features of a
/// native member, such as the `net` of Tokio that Mio refuses on Wasm.
/// Every other argument stays.
pub fn narrowed(line: &Compile, keep: &BTreeSet<CrateName>, features: &[String]) -> Compile {
    let every = pairs(&line.args)
        .iter()
        .any(|(name, _)| EVERY.contains(name));
    let mut args: Vec<String> = pairs(&line.args)
        .into_iter()
        .filter(|(name, _)| !SELECTORS.contains(name) && !EVERY.contains(name))
        .flat_map(|(name, value)| std::iter::once(name).chain(value).map(str::to_owned))
        .collect();
    for name in keep {
        args.push("-p".to_owned());
        args.push(name.as_str().to_owned());
    }
    if !features.is_empty() {
        args.push("--features".to_owned());
        args.push(features.join(","));
    }
    if every {
        args.extend(UNIFY.iter().map(|word| (*word).to_owned()));
    }
    Compile {
        rustflags: line.rustflags.clone(),
        args,
    }
}

/// The arguments of `cargo tree` that resolve the features of a line: its
/// packages, its features and its target. The dev edges count only when the
/// line builds a target that has them.
pub fn tree_args(line: &Compile) -> Vec<String> {
    let pairs = pairs(&line.args);
    let mut args: Vec<String> = [
        "tree", "--quiet", "--prefix", "none", "--depth", "0", "--format", "{p}\t{f}",
    ]
    .iter()
    .map(|word| (*word).to_owned())
    .collect();
    let dev = pairs.iter().any(|(name, _)| DEV_TARGETS.contains(name));
    args.push("--edges".to_owned());
    args.push(
        if dev {
            "normal,build,dev"
        } else {
            "normal,build"
        }
        .to_owned(),
    );
    for (name, value) in pairs {
        let kept = SELECTORS.contains(&name)
            || EVERY.contains(&name)
            || matches!(
                name,
                "--target" | "--no-default-features" | "--all-features"
            );
        if kept {
            args.push(name.to_owned());
            args.extend(value.map(str::to_owned));
        }
    }
    args
}

/// The features `cargo tree` reports for each package of `keep`, as
/// `package/feature`, from the text of [`tree_args`].
pub fn tree_features(text: &str, keep: &BTreeSet<CrateName>) -> Vec<String> {
    let mut out = BTreeSet::new();
    for line in text.lines() {
        let Some((package, features)) = line.split_once('\t') else {
            continue;
        };
        let Some(name) = package.split_whitespace().next() else {
            continue;
        };
        if !keep.contains(&CrateName::new(name)) {
            continue;
        }
        out.extend(
            features
                .split(',')
                .map(str::trim)
                .filter(|feature| !feature.is_empty())
                .map(|feature| format!("{name}/{feature}")),
        );
    }
    out.into_iter().collect()
}

/// The lines narrowed to the crates `read`, each with the features the whole
/// line turns on them. A line that compiles none of them is dropped.
///
/// # Errors
///
/// A line the gate cannot narrow, and a `cargo tree` that fails: the gate
/// fails closed.
pub fn lines(
    root: &Path,
    lines: &[Compile],
    members: &BTreeSet<CrateName>,
    read: &BTreeSet<CrateName>,
    cargo: &dyn Fn() -> std::process::Command,
) -> Result<Vec<Compile>, Vec<String>> {
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for line in lines {
        let Some(packages) = packages(&line.args, members) else {
            errors.push(format!(
                "cargo check {}: names no package and no --workspace, so the gate cannot \
                 narrow it to the change, and fails closed. Run `just primitives-full`",
                line.args.join(" ")
            ));
            continue;
        };
        let keep: BTreeSet<CrateName> = packages.intersection(read).cloned().collect();
        if keep.is_empty() {
            continue;
        }
        let mut command = cargo();
        command.current_dir(root).args(tree_args(line));
        match command.output() {
            Ok(output) if output.status.success() => {
                let features = tree_features(&String::from_utf8_lossy(&output.stdout), &keep);
                out.push(narrowed(line, &keep, &features));
            }
            Ok(output) => errors.push(format!(
                "cargo {}: fails, so the gate cannot read the features of the line: {}",
                tree_args(line).join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            )),
            Err(e) => errors.push(format!("cannot run cargo tree: {e}")),
        }
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
#[path = "narrow_tests.rs"]
mod tests;
