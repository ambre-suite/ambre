use std::collections::BTreeSet;
use std::path::Path;

use super::{Change, CrateName, Member, Scope, masked, select};

/// Three members, one nested in the directory of another.
fn members() -> Vec<Member> {
    [
        ("ambre-core", "crates/ambre-core"),
        ("ambre-crdt", "crates/ambre-crdt"),
        ("ambre-prose", "crates/ambre-prose"),
        ("ambre-prose-form", "crates/ambre-prose/form"),
    ]
    .into_iter()
    .map(|(name, dir)| Member {
        name: CrateName::new(name),
        dir: dir.to_owned(),
    })
    .collect()
}

fn change(path: &str, lines: &[&str]) -> Change {
    Change {
        path: path.to_owned(),
        lines: lines.iter().map(|l| (*l).to_owned()).collect(),
    }
}

/// The names a scope of crates reads, or `None` for the workspace.
fn read(scope: &Scope) -> Option<BTreeSet<&str>> {
    match scope {
        Scope::Workspace => None,
        Scope::Crates { read, .. } => Some(read.iter().map(CrateName::as_str).collect()),
    }
}

#[test]
fn a_file_of_a_crate_reads_that_crate_alone() {
    let scope = select(
        &[change("crates/ambre-core/src/unit/px.rs", &[])],
        &members(),
    );
    assert_eq!(read(&scope), Some(BTreeSet::from(["ambre-core"])));
}

#[test]
fn a_file_of_a_nested_crate_reads_the_nested_crate() {
    let scope = select(
        &[change("crates/ambre-prose/form/src/lib.rs", &[])],
        &members(),
    );
    assert_eq!(read(&scope), Some(BTreeSet::from(["ambre-prose-form"])));
}

#[test]
fn a_crate_manifest_reads_its_crate() {
    let scope = select(&[change("crates/ambre-crdt/Cargo.toml", &[])], &members());
    assert_eq!(read(&scope), Some(BTreeSet::from(["ambre-crdt"])));
}

#[test]
fn a_deleted_file_reads_the_crate_it_sat_in() {
    // git names a deleted file like any other; the directory of its crate
    // still holds the path.
    let scope = select(&[change("crates/ambre-crdt/src/gone.rs", &[])], &members());
    assert_eq!(read(&scope), Some(BTreeSet::from(["ambre-crdt"])));
}

#[test]
fn an_allowlist_line_reads_the_crate_it_names() {
    let scope = select(
        &[change(
            "specs/1-Foundations/ambre-unwrap.tsv",
            &[
                "ambre-crdt | src/a.rs | crate::a | Len::get -> f\t1\treason",
                "# a comment names no crate",
                "ambre-gone | src/b.rs | crate::b | X::get -> g\t1\treason",
            ],
        )],
        &members(),
    );
    assert_eq!(read(&scope), Some(BTreeSet::from(["ambre-crdt"])));
}

#[test]
fn a_file_outside_every_crate_reads_nothing() {
    let scope = select(
        &[
            change("specs/ambre-roadmap.md", &[]),
            change("crates/README.md", &[]),
            change("crates/ambre-corex/src/lib.rs", &[]),
        ],
        &members(),
    );
    assert_eq!(read(&scope), Some(BTreeSet::new()));
}

#[test]
fn a_file_every_reading_depends_on_reads_the_workspace() {
    for path in [
        "Cargo.toml",
        "Cargo.lock",
        "justfile",
        "crates/ambre-primitives/src/main.rs",
        "crates/ambre-primitives/driver/src/lib.rs",
        "specs/1-Foundations/ambre-features.tsv",
    ] {
        let scope = select(
            &[
                change("crates/ambre-core/src/lib.rs", &[]),
                change(path, &[]),
            ],
            &members(),
        );
        assert_eq!(read(&scope), None, "{path}");
    }
}

#[test]
fn a_dependent_of_a_changed_crate_is_not_read() {
    // ambre-crdt depends on ambre-core; the scope holds no graph.
    let scope = select(&[change("crates/ambre-core/src/lib.rs", &[])], &members());
    assert!(!scope.judges(&CrateName::new("ambre-crdt")));
    assert!(scope.judges(&CrateName::new("ambre-core")));
    assert!(
        scope.judges(&CrateName::new("ambre-gone")),
        "a crate that is gone is judged"
    );
    assert!(scope.owns(Path::new("crates/ambre-core/src/lib.rs")));
    assert!(!scope.owns(Path::new("crates/ambre-crdt/src/lib.rs")));
}

#[test]
fn a_masked_allowlist_keeps_its_line_numbers_and_the_lines_read() {
    let scope = select(&[change("crates/ambre-core/src/lib.rs", &[])], &members());
    let text = "# head\nkey\tcategory\tnote\nambre-core | a\tx\ty\nambre-crdt | b\tx\ty\nambre-gone | c\tx\ty\n";
    assert_eq!(
        masked(text, &scope),
        "# head\nkey\tcategory\tnote\nambre-core | a\tx\ty\n#\nambre-gone | c\tx\ty\n"
    );
    assert_eq!(masked(text, &Scope::Workspace), text);
}
