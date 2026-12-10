use super::*;
use std::cell::RefCell;

/// A document the walk can write to, standing in for a `LoroDoc`. The steps
/// record the hops they ran, and the ordering assertions read that record.
#[derive(Default)]
struct Trace(RefCell<Vec<u32>>);

fn v(version: u32) -> Version<Schema> {
    Version::<Schema>::new(version)
}

fn step_to(to: u32) -> fn(&Trace) -> Result<(), String> {
    // One body per version this test registry reaches. A registry row holds
    // a plain `fn`, so a closure will not do.
    match to {
        1 => |t: &Trace| {
            t.0.borrow_mut().push(1);
            Ok(())
        },
        2 => |t: &Trace| {
            t.0.borrow_mut().push(2);
            Ok(())
        },
        _ => |t: &Trace| {
            t.0.borrow_mut().push(3);
            Ok(())
        },
    }
}

fn registry() -> Vec<SchemaMigration<Trace>> {
    (1..=3)
        .map(|to| SchemaMigration {
            from: v(to - 1),
            to: v(to),
            apply: step_to(to),
        })
        .collect()
}

#[test]
fn an_absent_register_reads_as_zero_and_zero_is_older_than_any_release() {
    assert_eq!(SCHEMA_VERSION_ABSENT.get(), 0);
    assert_eq!(verdict(SCHEMA_VERSION_ABSENT, v(1)), SchemaVerdict::Older);
}

#[test]
fn the_three_comparisons_are_the_three_verdicts() {
    assert_eq!(verdict(v(3), v(3)), SchemaVerdict::Current);
    assert_eq!(verdict(v(2), v(3)), SchemaVerdict::Older);
    assert_eq!(verdict(v(4), v(3)), SchemaVerdict::Newer);
}

#[test]
fn a_chain_runs_every_hop_in_order() {
    let doc = Trace::default();
    migrate_schema(&registry(), v(0), v(3), &doc).expect("the registry is complete");
    assert_eq!(*doc.0.borrow(), vec![1, 2, 3]);
}

#[test]
fn a_document_at_the_current_version_runs_nothing() {
    let doc = Trace::default();
    migrate_schema(&registry(), v(3), v(3), &doc).expect("the identity");
    assert!(doc.0.borrow().is_empty());
}

#[test]
fn a_gap_in_the_registry_stops_the_walk_where_it_broke() {
    let doc = Trace::default();
    let gapped: Vec<_> = registry().into_iter().filter(|s| s.from != v(1)).collect();
    let err = migrate_schema(&gapped, v(0), v(3), &doc).expect_err("the walk cannot reach 3");
    assert_eq!(err, SchemaError::NoMigrationPath { from: v(1) });
    // The hop that did run is not rolled back -- the caller drops the
    // scratch document, which is why nothing here has to undo.
    assert_eq!(*doc.0.borrow(), vec![1]);
}

#[test]
fn a_failing_step_names_its_own_hop() {
    let doc = Trace::default();
    let steps = vec![SchemaMigration {
        from: v(0),
        to: v(1),
        apply: (|_: &Trace| Err("the register would not write".to_owned()))
            as fn(&Trace) -> Result<(), String>,
    }];
    let err = migrate_schema(&steps, v(0), v(1), &doc).expect_err("the step fails");
    assert_eq!(
        err,
        SchemaError::MigrationFailed {
            from: v(0),
            to: v(1),
            reason: "the register would not write".to_owned(),
        }
    );
}

/// The heads of a history, as a document reports them.
fn heads<const N: usize>(ids: [(u64, i32); N]) -> [(crate::PeerId, crate::OpCounter); N] {
    ids.map(|(peer, counter)| (crate::PeerId::new(peer), crate::OpCounter::new(counter)))
}

#[test]
fn one_history_derives_one_migration_peer() {
    let ours = heads([(7, 41), (3, 9)]);
    assert_eq!(
        migration_peer(ours),
        migration_peer(heads([(3, 9), (7, 41)])),
        "the order the heads arrive in does not count"
    );
    assert_ne!(
        migration_peer(ours),
        migration_peer(heads([(7, 42), (3, 9)]))
    );
    assert_ne!(migration_peer(ours), migration_peer(heads([(7, 41)])));
    // Pinned: a peer on another build must derive the same identity.
    assert_eq!(migration_peer([]), migration_peer(Vec::new()));
    assert_eq!(
        migration_peer(heads([(1, 0)])),
        crate::PeerId::new(0xe0f9_c7c0_c2dd_425e)
    );
}

/// One scaffolding derives one identity, and any other derives another.
#[test]
fn one_scaffolding_derives_one_peer() {
    assert_eq!(scaffold_peer(b"board"), scaffold_peer(b"board"));
    assert_ne!(scaffold_peer(b"board"), scaffold_peer(b"board!"));
    assert_ne!(scaffold_peer(b""), migration_peer([]));
}

#[test]
fn the_walk_refuses_to_run_backwards() {
    let doc = Trace::default();
    let err = migrate_schema(&registry(), v(4), v(3), &doc).expect_err("no downgrade path");
    assert_eq!(
        err,
        SchemaError::DocumentTooNew {
            document: v(4),
            binary: v(3)
        }
    );
    assert!(doc.0.borrow().is_empty());
}
