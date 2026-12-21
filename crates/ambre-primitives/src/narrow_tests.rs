use std::collections::BTreeSet;

use super::{UNIFY, narrowed, packages, tree_args, tree_features};
use crate::run::Compile;
use crate::scope::CrateName;

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

fn set(names: &[&str]) -> BTreeSet<CrateName> {
    names.iter().map(|n| CrateName::new(n)).collect()
}

#[test]
fn a_workspace_line_compiles_every_member_but_the_excluded() {
    let members = set(&["a", "b", "c"]);
    assert_eq!(
        packages(&words("--target w --workspace --exclude b --lib"), &members),
        Some(set(&["a", "c"]))
    );
    assert_eq!(
        packages(&words("-p a --package=c --tests"), &members),
        Some(set(&["a", "c"]))
    );
    assert_eq!(packages(&words("--all-targets"), &members), None);
}

#[test]
fn a_narrowed_line_names_the_kept_crates_and_their_features_and_keeps_the_rest() {
    let line = Compile {
        rustflags: Some("-D warnings".to_owned()),
        args: words("--workspace --all-targets --features x/f,y/g --exclude z --target w"),
    };
    let out = narrowed(&line, &set(&["a"]), &["a/f".to_owned()]);
    let mut want = words("--all-targets --target w -p a --features a/f");
    want.extend(UNIFY.iter().map(|w| (*w).to_owned()));
    assert_eq!(out.args, want);
    assert_eq!(out.rustflags, line.rustflags);
}

#[test]
fn a_narrowed_line_of_packages_keeps_their_own_unification() {
    let line = Compile {
        rustflags: None,
        args: words("-p a -p b --lib --tests --target w"),
    };
    let out = narrowed(&line, &set(&["a"]), &[]);
    assert_eq!(out.args, words("--lib --tests --target w -p a"));
}

#[test]
fn the_tree_of_a_line_reads_its_packages_features_and_target_and_dev_edges_for_tests() {
    let lib = Compile {
        rustflags: None,
        args: words("--target w --workspace --exclude s --lib"),
    };
    let args = tree_args(&lib);
    assert!(args.windows(2).any(|w| w == ["--edges", "normal,build"]));
    assert!(args.windows(2).any(|w| w == ["--target", "w"]));
    assert!(args.windows(2).any(|w| w == ["--exclude", "s"]));
    assert!(args.contains(&"--workspace".to_owned()));
    assert!(!args.contains(&"--lib".to_owned()));
    let tests = Compile {
        rustflags: None,
        args: words("-p a --test chrome_ui --features a/f"),
    };
    let args = tree_args(&tests);
    assert!(
        args.windows(2)
            .any(|w| w == ["--edges", "normal,build,dev"])
    );
    assert!(args.windows(2).any(|w| w == ["--features", "a/f"]));
    assert!(!args.contains(&"chrome_ui".to_owned()));
}

#[test]
fn the_features_of_the_tree_are_read_for_the_kept_crates_alone() {
    let text = "a v0.1.0 (/r/crates/a)\tdefault,fixtures\n[dev-dependencies]\nb v0.1.0 (/r/crates/b)\tx\nc v0.1.0 (/r/crates/c)\t\n";
    assert_eq!(
        tree_features(text, &set(&["a", "c"])),
        ["a/default", "a/fixtures"]
    );
}
