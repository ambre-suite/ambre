use ambre_bus::conduit::{self, Receiver};
use ambre_bus::{Confidential, Plaintext, Request, RestCommand, RestEvent};
use ambre_core::Seq;
use ambre_core::{Payload, SealedRowBytes};
use leptos::prelude::WithUntracked as _;
use wasm_bindgen_test::wasm_bindgen_test;

use super::*;

async fn sleep(ms: i32) {
    let wait = js_sys::Promise::new(&mut |resolve, _| {
        let _ = web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(wait).await;
}

/// The next command on `rx`, once one comes.
async fn next(rx: &Receiver<LogicCommand>) -> LogicCommand {
    for _ in 0..200 {
        if let Ok(cmd) = rx.try_recv() {
            return cmd;
        }
        sleep(10).await;
    }
    panic!("nothing came");
}

/// The next service request the vault sent.
async fn request(rx: &Receiver<LogicCommand>) -> (Seq<Request>, RestCommand) {
    match next(rx).await {
        LogicCommand::Rest { id, cmd } => (id, cmd),
        other => panic!("expected a service request, got {other:?}"),
    }
}

/// What Logic receives for one read back.
async fn restored(rx: &Receiver<LogicCommand>) -> (Option<Vec<u8>>, Vec<Vec<u8>>) {
    match next(rx).await {
        LogicCommand::RestoreLocalSnapshot {
            snapshot, deltas, ..
        } => (
            snapshot.map(Payload::<ambre_core::SnapshotBytes>::into_bytes),
            deltas
                .into_iter()
                .map(Payload::<ambre_core::DeltaBytes>::into_bytes)
                .collect(),
        ),
        other => panic!("expected a restore, got {other:?}"),
    }
}

thread_local! {
    static RELOADS: Cell<u32> = const { Cell::new(0) };
    // The store under test, whose writes in flight a reload reads.
    static UNDER_TEST: std::cell::RefCell<Option<LocalStore>> = const { std::cell::RefCell::new(None) };
}

fn count_reload() {
    let idle = UNDER_TEST.with(|store| {
        store
            .borrow()
            .as_ref()
            .is_some_and(|store| store.inner.in_flight.get().is_zero())
    });
    // A panic in a callback fails no test: the count stays at zero.
    if idle {
        RELOADS.with(|reloads| reloads.set(reloads.get() + 1));
    }
}

/// `SETTINGS-048`: the page reloads once the copy queued before the
/// reload landed, and not while its seal is still out.
#[wasm_bindgen_test]
async fn the_page_reloads_once_the_copy_before_the_reload_landed() {
    let store = PersistenceStore::open().await.unwrap().unwrap();
    let (logic_tx, _logic_rx) =
        conduit::local(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<8>());
    let (vault_tx, vault_rx) =
        conduit::local(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<8>());
    let local = LocalStore::open(
        store.clone(),
        crate::outbox::ShellOutbox::new(logic_tx),
        Vault::new(crate::outbox::ShellOutbox::new(vault_tx.clone())),
        None,
        RwSignal::new(HashSet::new()),
    )
    .await;
    local.inner.reloads.set(count_reload);
    UNDER_TEST.with(|store| *store.borrow_mut() = Some(local.clone()));
    let vault = local.inner.vault.clone();
    let doc = Id::<Document>::mint();
    local.apply(
        doc,
        PersistWrite::Snapshot(Payload::<ambre_core::SnapshotBytes>::new(b"fr".to_vec())),
    );
    local.apply(doc, PersistWrite::Reload);
    let (seal, _) = request(&vault_rx).await;
    sleep(20).await;
    assert_eq!(RELOADS.with(Cell::get), 0, "the copy is not sealed yet");
    vault.answer(
        Some(seal),
        RestEvent::LocalRowSealed {
            sealed: Payload::<SealedRowBytes>::new(b"sealed fr".to_vec()),
        },
    );
    for _ in 0..100 {
        if RELOADS.with(Cell::get) > 0 {
            break;
        }
        sleep(10).await;
    }
    assert_eq!(RELOADS.with(Cell::get), 1);
    assert_eq!(
        store.load_snapshot(doc).await.unwrap(),
        Some(Payload::<SealedRowBytes>::new(b"sealed fr".to_vec())),
        "the reload found the copy in the store"
    );
}

/// A copy reaches the store sealed: the bytes the store holds are the
/// worker's, and the plaintext comes back only through its open. A copy
/// whose row does not open leaves the store, and Logic receives none
/// (`RESID-025`, `RESID-027`). The home reads the copy from the moment
/// it lands until it leaves (`CHROME-529`).
#[wasm_bindgen_test]
async fn a_copy_lands_sealed_and_one_that_does_not_open_leaves() {
    let store = PersistenceStore::open().await.unwrap().unwrap();
    let (logic_tx, logic_rx) =
        conduit::local(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<8>());
    let (vault_tx, vault_rx) =
        conduit::local(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<8>());
    let local = LocalStore::open(
        store.clone(),
        crate::outbox::ShellOutbox::new(logic_tx),
        Vault::new(crate::outbox::ShellOutbox::new(vault_tx.clone())),
        None,
        RwSignal::new(HashSet::new()),
    )
    .await;
    // The answers reach the vault as the switchboard hands them.
    let vault = local.inner.vault.clone();
    let copies = local.inner.copies;
    let doc = Id::<Document>::mint();
    assert!(!copies.with_untracked(|held| held.contains(&doc)));

    local.apply(
        doc,
        PersistWrite::Snapshot(Payload::<ambre_core::SnapshotBytes>::new(
            b"the document".to_vec(),
        )),
    );
    local.apply(
        doc,
        PersistWrite::Delta(Payload::<ambre_core::DeltaBytes>::new(b"an edit".to_vec())),
    );
    let (first, cmd) = request(&vault_rx).await;
    let RestCommand::SealLocalRow { place, plaintext } = cmd else {
        panic!("expected a seal");
    };
    assert_eq!(place, RowPlace::Document(doc));
    assert_eq!(plaintext.into_plaintext(), b"the document");
    let (second, _) = request(&vault_rx).await;
    // The delta's seal answers first: the store still waits for the
    // snapshot's, so the delta never lands under it.
    vault.answer(
        Some(second),
        RestEvent::LocalRowSealed {
            sealed: Payload::<SealedRowBytes>::new(b"sealed edit".to_vec()),
        },
    );
    vault.answer(
        Some(first),
        RestEvent::LocalRowSealed {
            sealed: Payload::<SealedRowBytes>::new(b"sealed document".to_vec()),
        },
    );
    assert_eq!(
        store.load_snapshot(doc).await.unwrap(),
        Some(Payload::<SealedRowBytes>::new(b"sealed document".to_vec()))
    );
    assert_eq!(
        store.load_deltas(doc).await.unwrap(),
        [Payload::<SealedRowBytes>::new(b"sealed edit".to_vec())]
    );
    assert!(
        copies.with_untracked(|held| held.contains(&doc)),
        "the home reads no copy"
    );

    // A read back asks the worker to open both rows, in order.
    local.apply(
        doc,
        PersistWrite::ReadBack {
            doc_type: DocType::Prose,
        },
    );
    let (id, cmd) = request(&vault_rx).await;
    let RestCommand::OpenLocalRows { rows } = cmd else {
        panic!("expected an open");
    };
    let sealed: Vec<&[u8]> = rows.iter().map(|row| row.sealed.as_bytes()).collect();
    assert_eq!(sealed, [b"sealed document".as_slice(), b"sealed edit"]);
    vault.answer(
        Some(id),
        RestEvent::LocalRowsOpened {
            rows: vec![
                Some(Confidential::<Plaintext>::new(b"the document".to_vec())),
                Some(Confidential::<Plaintext>::new(b"an edit".to_vec())),
            ],
        },
    );
    assert_eq!(
        restored(&logic_rx).await,
        (Some(b"the document".to_vec()), vec![b"an edit".to_vec()])
    );

    // One row that does not open: the copy leaves.
    local.apply(
        doc,
        PersistWrite::ReadBack {
            doc_type: DocType::Prose,
        },
    );
    let (id, _) = request(&vault_rx).await;
    vault.answer(
        Some(id),
        RestEvent::LocalRowsOpened {
            rows: vec![
                Some(Confidential::<Plaintext>::new(b"the document".to_vec())),
                None,
            ],
        },
    );
    assert_eq!(restored(&logic_rx).await, (None, Vec::new()));
    assert_eq!(store.load_snapshot(doc).await.unwrap(), None);
    assert!(store.load_deltas(doc).await.unwrap().is_empty());
    assert!(
        !copies.with_untracked(|held| held.contains(&doc)),
        "the home reads a copy that left"
    );
    drop(vault_tx);
}
