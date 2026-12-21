use std::collections::BTreeSet;
use std::path::PathBuf;

use super::check;
use crate::scope::{CrateName, Scope};

/// A tree written to a fresh directory, removed on drop.
struct Tree(PathBuf);

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A tree of `files`, each a path and its text.
fn tree(files: &[(&str, &str)]) -> Tree {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("ambre-files-{}-{n}", std::process::id()));
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
        std::fs::write(path, text).expect("a written file");
    }
    Tree(std::fs::canonicalize(&root).expect("a root"))
}

/// The nested workspaces the gate names, each declaring one.
const NESTED: [(&str, &str); 2] = [
    ("fuzz/Cargo.toml", "[workspace]\n"),
    (
        "crates/ambre-primitives/driver/Cargo.toml",
        "[package]\nname = \"d\"\n[workspace]\n",
    ),
];

#[test]
fn a_rust_file_no_compile_reads_is_refused() {
    let mut files = NESTED.to_vec();
    files.extend([
        ("Cargo.toml", "[workspace]\n"),
        ("crates/demo/src/lib.rs", ""),
        ("crates/demo/src/orphan.rs", ""),
        ("fuzz/fuzz_targets/a.rs", ""),
        ("vendor/x/src/lib.rs", ""),
        ("target/debug/build/out.rs", ""),
        ("crates/ambre-primitives/driver/src/main.rs", ""),
    ]);
    let tree = tree(&files);
    let read: BTreeSet<PathBuf> = [tree.0.join("crates/demo/src/lib.rs")].into();
    let refusals = check(&tree.0, &read, &Scope::Workspace);
    let [refusal] = refusals.as_slice() else {
        panic!("one refusal expected: {refusals:?}");
    };
    assert!(
        refusal.starts_with("crates/demo/src/orphan.rs: no compile of the lint reads this file"),
        "{refusal}"
    );
}

// A `git worktree` under the root is a whole stale copy of the tree: its
// orphans, its manifests and its features are none of this workspace's.
#[test]
fn a_nested_worktree_is_not_scanned() {
    let mut files = NESTED.to_vec();
    files.extend([
        ("Cargo.toml", "[workspace]\n"),
        ("crates/demo/src/lib.rs", ""),
        (".claude/worktrees/agent/.git", "gitdir: /elsewhere\n"),
        (".claude/worktrees/agent/Cargo.toml", "[workspace]\n"),
        (".claude/worktrees/agent/crates/demo/src/orphan.rs", ""),
        ("nested/.git/HEAD", "ref: refs/heads/main\n"),
        ("nested/src/orphan.rs", ""),
    ]);
    let tree = tree(&files);
    let read: BTreeSet<PathBuf> = [tree.0.join("crates/demo/src/lib.rs")].into();
    let refusals = check(&tree.0, &read, &Scope::Workspace);
    assert!(refusals.is_empty(), "{refusals:?}");
}

#[test]
fn a_stray_workspace_and_a_named_one_that_declares_none_are_refused() {
    let tree = tree(&[
        ("Cargo.toml", "[workspace]\n"),
        (
            "crates/stray/Cargo.toml",
            "[package]\nname = \"s\"\n[workspace]\n",
        ),
        ("fuzz/Cargo.toml", "[package]\nname = \"f\"\n"),
        NESTED[1],
    ]);
    let refusals = check(&tree.0, &BTreeSet::new(), &Scope::Workspace);
    assert_eq!(refusals.len(), 2, "{refusals:?}");
    assert!(
        refusals
            .iter()
            .any(|r| r.starts_with("crates/stray/Cargo.toml: declares a workspace"))
    );
    assert!(
        refusals
            .iter()
            .any(|r| r.starts_with("fuzz: named as a nested workspace"))
    );
}

// The driver reads the crate by its name, so the rename only hides it from a
// reader; the rule keeps it refused (`ARCH-046`).
#[test]
fn a_renamed_zeroize_crate_is_refused() {
    let mut files = NESTED.to_vec();
    files.extend([
        ("Cargo.toml", "[workspace]\n"),
        (
            "crates/demo/Cargo.toml",
            "[package]\nname = \"demo\"\n[dependencies]\nwipe = { package = \"zeroize\", version = \"1\" }\nzeroize = \"1\"\n",
        ),
    ]);
    let tree = tree(&files);
    let refusals = check(&tree.0, &BTreeSet::new(), &Scope::Workspace);
    let [refusal] = refusals.as_slice() else {
        panic!("one refusal expected: {refusals:?}");
    };
    assert!(
        refusal.contains("renames the zeroize crate as wipe"),
        "{refusal}"
    );
}

#[test]
fn a_murmure_file_outside_its_thread_directories_is_refused() {
    let placed = [
        "crates/ambre-murmure/src/lib.rs",
        "crates/ambre-murmure/src/logic/channel/state.rs",
        "crates/ambre-murmure/src/logic/channel/closing.rs",
        "crates/ambre-murmure/src/ui/view/state.rs",
        "crates/ambre-murmure/src/chrome/mod.rs",
        "crates/ambre-murmure/src/message/mod.rs",
        "crates/ambre-murmure/tests/message.rs",
    ];
    let stray = [
        "crates/ambre-murmure/src/paint.rs",
        "crates/ambre-murmure/src/logicx/state.rs",
    ];
    let mut files = NESTED.to_vec();
    files.push(("Cargo.toml", "[workspace]\n"));
    files.extend(placed.iter().chain(&stray).map(|path| (*path, "")));
    let tree = tree(&files);
    let read: BTreeSet<PathBuf> = placed
        .iter()
        .chain(&stray)
        .map(|path| tree.0.join(path))
        .collect();
    let refusals = check(&tree.0, &read, &Scope::Workspace);
    assert_eq!(refusals.len(), stray.len(), "{refusals:?}");
    for path in stray {
        assert!(
            refusals.iter().any(|r| r.starts_with(&format!(
                "{path}: sits outside every thread directory of crates/ambre-murmure/src"
            ))),
            "{path}: {refusals:?}"
        );
    }
}

#[test]
fn each_split_crate_reads_its_own_thread_directories() {
    let placed = [
        "crates/ambre-trame/src/lib.rs",
        "crates/ambre-trame/src/render/cells.rs",
        "crates/ambre-prose/src/logic/document/schema.rs",
        "crates/ambre-toile/src/ui/view/driver.rs",
    ];
    let stray = [
        "crates/ambre-prose/src/render/page.rs",
        "crates/ambre-toile/src/walk.rs",
    ];
    let mut files = NESTED.to_vec();
    files.push(("Cargo.toml", "[workspace]\n"));
    files.extend(placed.iter().chain(&stray).map(|path| (*path, "")));
    let tree = tree(&files);
    let read: BTreeSet<PathBuf> = placed
        .iter()
        .chain(&stray)
        .map(|path| tree.0.join(path))
        .collect();
    let refusals = check(&tree.0, &read, &Scope::Workspace);
    assert_eq!(refusals.len(), stray.len(), "{refusals:?}");
    for path in stray {
        assert!(
            refusals
                .iter()
                .any(|r| r.starts_with(&format!("{path}: sits outside"))),
            "{path}: {refusals:?}"
        );
    }
}

#[test]
fn every_split_crate_names_a_source_directory_of_the_workspace() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (src, dirs) in super::THREAD_LAYOUTS {
        assert!(
            root.join(src).join("lib.rs").is_file(),
            "{src}: no crate root"
        );
        for dir in *dirs {
            assert!(
                root.join(src).join(dir).is_dir(),
                "{src}/{dir}: no such directory"
            );
        }
    }
}

#[test]
fn a_run_on_a_change_refuses_an_unread_file_of_its_crates_alone() {
    let mut files = NESTED.to_vec();
    files.extend([
        ("Cargo.toml", "[workspace]\n"),
        ("crates/demo/src/lib.rs", ""),
        ("crates/demo/src/orphan.rs", ""),
        ("crates/other/src/lib.rs", ""),
    ]);
    let tree = tree(&files);
    let read: BTreeSet<PathBuf> = [tree.0.join("crates/demo/src/lib.rs")].into();
    let members = [("demo", "crates/demo"), ("other", "crates/other")];
    let scope = |name: &str| Scope::Crates {
        read: [CrateName::new(name)].into(),
        members: members
            .iter()
            .map(|(n, d)| (CrateName::new(n), (*d).to_owned()))
            .collect(),
    };
    // The run reads `demo`: its orphan is refused, and `other` is not judged.
    let refusals = check(&tree.0, &read, &scope("demo"));
    let [refusal] = refusals.as_slice() else {
        panic!("one refusal expected: {refusals:?}");
    };
    assert!(
        refusal.starts_with("crates/demo/src/orphan.rs"),
        "{refusal}"
    );
    // The run reads `other` alone: the orphan of `demo` waits for the full run.
    let refusals = check(&tree.0, &read, &scope("other"));
    let [refusal] = refusals.as_slice() else {
        panic!("one refusal expected: {refusals:?}");
    };
    assert!(refusal.starts_with("crates/other/src/lib.rs"), "{refusal}");
}
