use super::store::{IdbKey, request_database};
use super::*;
use ambre_core::PeerId;
use wasm_bindgen_test::wasm_bindgen_test;

wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

/// A stored row: the store keeps the bytes it is handed, sealed or not.
fn row(bytes: &[u8]) -> Payload<SealedRowBytes> {
    Payload::<SealedRowBytes>::new(bytes.to_vec())
}

/// The `IdbFactory` for this origin (headless Chrome always has one).
fn factory() -> web_sys::IdbFactory {
    web_sys::window()
        .and_then(|w| w.indexed_db().ok().flatten())
        .expect("IndexedDB available in the test browser")
}

/// Delete a database and resolve once the request settles, so each test
/// starts from a clean slate regardless of what a prior run left behind.
async fn delete_db(name: &str) {
    let (tx, rx) = answer::<()>();
    let req = factory().delete_database(name).expect("delete_database");
    let tx2 = tx.clone();
    let done = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
        tx2.send(());
    });
    req.set_onsuccess(Some(done.as_ref().unchecked_ref()));
    req.set_onerror(Some(done.as_ref().unchecked_ref()));
    done.forget();
    let _ = rx.await;
}

/// A database at [`DB_VERSION`] with ONLY the `snapshots` store, holding
/// one snapshot row. It stands for a browser that holds documents and
/// lacks a store the next version adds.
async fn seed_snapshots_only(name: &str, doc_id: Id<Document>, bytes: &[u8]) {
    let (tx, rx) = answer::<()>();
    let req = factory()
        .open_with_u32(name, DB_VERSION.get())
        .expect("open at the current version");

    // An upgrade that creates `snapshots` alone, unconditionally.
    let upgrade = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        if let Some(db) = request_database(&event) {
            let _ = db.create_object_store(IdbStore::Snapshots.name());
        }
    });
    req.set_onupgradeneeded(Some(upgrade.as_ref().unchecked_ref()));
    upgrade.forget();

    let key = IdbKey::document(doc_id);
    let payload = bytes.to_vec();
    let tx2 = tx.clone();
    let success = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        if let Some(db) = request_database(&event) {
            if let Ok(txn) = db.transaction_with_str_and_mode(
                IdbStore::Snapshots.name(),
                IdbTransactionMode::Readwrite,
            ) && let Ok(store) = txn.object_store(IdbStore::Snapshots.name())
            {
                let arr = Uint8Array::new_with_length(payload.len() as u32);
                arr.copy_from(&payload);
                let _ = store.put_with_key(arr.as_ref(), &key.to_js());
            }
            db.close();
        }
        tx2.send(());
    });
    req.set_onsuccess(Some(success.as_ref().unchecked_ref()));
    success.forget();

    let _ = rx.await;
}

/// A document's key is its 32 hex digits, and reads back as that
/// document. The hyphenated form is no key.
#[wasm_bindgen_test]
fn a_document_key_reads_back_as_its_document() {
    let doc = Id::<Document>::from_bytes([0xab; 16]);
    let key = IdbKey::document(doc);
    assert_eq!(key.to_string(), "ab".repeat(16));
    assert_eq!(IdbKey::document_of(&key.to_string()), Some(doc));
    assert_eq!(IdbKey::document_of(&doc.to_string()), None);
}

/// The pin of `byte`: an exchange key, and a signing key that differs
/// from it.
fn pinned(byte: u8) -> ambre_bus::RecipientKeys {
    ambre_bus::RecipientKeys {
        exchange: FixedBytes::from_array([byte; 32]),
        signing: FixedBytes::from_array([byte ^ 0x80; 32]),
    }
}

/// `CHROME-141`: a pin reads back only as the two keys, the exchange key
/// first. A row of the exchange key alone, as a pin held before the
/// signing key, reads as no pin, and so does a longer row.
#[wasm_bindgen_test]
fn a_pin_reads_back_only_as_both_keys() {
    let keys = pinned(0x5A);
    let row = [keys.exchange.as_slice(), keys.signing.as_slice()].concat();
    assert_eq!(pinned_keys(&row), Some(keys));
    assert_eq!(
        pinned_keys(keys.exchange.as_slice()),
        None,
        "the exchange key alone"
    );
    assert_eq!(
        pinned_keys(&[row.as_slice(), &[0]].concat()),
        None,
        "a longer row"
    );
}

#[wasm_bindgen_test]
async fn trusted_key_roundtrips_and_absent_is_none() {
    let name = "ambre-test-trusted-roundtrip";
    delete_db(name).await;
    let store = PersistenceStore::open_named(DbName(name))
        .await
        .expect("channel")
        .expect("store opens");

    let user = Id::<User>::from_bytes([7; 16]);
    // Absent before any write.
    assert_eq!(store.load_trusted_key(user).await.unwrap(), None);

    // Pin, then read both keys back byte-for-byte.
    let keys = pinned(0xAB);
    store.save_trusted_key(user, &keys);
    assert_eq!(store.load_trusted_key(user).await.unwrap(), Some(keys));

    // A different user is still absent (keys are per-Id<User>).
    assert_eq!(
        store
            .load_trusted_key(Id::<User>::from_bytes([9; 16]))
            .await
            .unwrap(),
        None
    );
}

/// Confirming a key again moves that recipient's pin and no other
/// (`CHROME-078`).
#[wasm_bindgen_test]
async fn a_repin_leaves_every_other_pin_as_it_was() {
    let name = "ambre-test-trusted-repin";
    delete_db(name).await;
    let store = PersistenceStore::open_named(DbName(name))
        .await
        .expect("channel")
        .expect("store opens");

    let (alice, bob) = (
        Id::<User>::from_bytes([1; 16]),
        Id::<User>::from_bytes([2; 16]),
    );
    store.save_trusted_key(alice, &pinned(0xA1));
    store.save_trusted_key(bob, &pinned(0xB1));
    store.save_trusted_key(alice, &pinned(0xA2));
    assert_eq!(
        store.load_trusted_key(alice).await.unwrap(),
        Some(pinned(0xA2))
    );
    assert_eq!(
        store.load_trusted_key(bob).await.unwrap(),
        Some(pinned(0xB1))
    );
}

/// Holds `SYNC-238` and `SYNC-239` at rest. A kept inviter reads back
/// on a later open of the store. A second pin for the same document
/// leaves the first, and the copy leaving the store leaves the pin.
#[wasm_bindgen_test]
async fn a_kept_inviter_outlives_the_page_and_is_never_replaced() {
    let name = "ambre-test-inviters";
    delete_db(name).await;
    let open = || async {
        PersistenceStore::open_named(DbName(name))
            .await
            .expect("channel")
            .expect("store opens")
    };
    let store = open().await;
    let me = Id::<User>::from_bytes([0x44; 16]);
    assert_eq!(store.load_inviters(me).await.unwrap(), Vec::new());
    let (doc, other) = (
        Id::<Document>::from_bytes([0x11; 16]),
        Id::<Document>::from_bytes([0x22; 16]),
    );
    let pin = FixedBytes::<ambre_core::InviterPin>::from_array;
    store.save_inviter(me, doc, &pin([0xA1; 32]));
    store.save_inviter(me, other, &pin([0xB1; 32]));
    store.save_inviter(me, doc, &pin([0xA2; 32]));
    store.delete_snapshot(doc);
    // A user's pin beside them is no inviter.
    let user = Id::<User>::from_bytes([0x33; 16]);
    store.save_trusted_key(user, &pinned(0xC1));
    // A later page opens the store afresh.
    let later = open().await;
    let mut kept = later.load_inviters(me).await.unwrap();
    kept.sort_by_key(|(id, _)| *id.as_bytes());
    assert_eq!(kept, vec![(doc, pin([0xA1; 32])), (other, pin([0xB1; 32]))]);
}

/// `SETTINGS-031` at rest: the settings document a user opened reads back
/// on a later open of the store. A second one never replaces it, and
/// another user reads none.
#[wasm_bindgen_test]
async fn a_kept_settings_document_outlives_the_page_and_is_never_replaced() {
    let name = "ambre-test-settings-document";
    delete_db(name).await;
    let open = || async {
        PersistenceStore::open_named(DbName(name))
            .await
            .expect("channel")
            .expect("store opens")
    };
    let store = open().await;
    let (me, other) = (
        Id::<User>::from_bytes([0x44; 16]),
        Id::<User>::from_bytes([0x55; 16]),
    );
    assert_eq!(store.load_settings_document(me).await.unwrap(), None);
    let (first, second) = (
        Id::<Document>::from_bytes([0x11; 16]),
        Id::<Document>::from_bytes([0x22; 16]),
    );
    store.save_settings_document(me, first);
    store.save_settings_document(me, second);
    store.delete_snapshot(first);
    let later = open().await;
    assert_eq!(later.load_settings_document(me).await.unwrap(), Some(first));
    assert_eq!(later.load_settings_document(other).await.unwrap(), None);
}

/// Holds `SYNC-290` at rest. A kept log reads back for its user alone,
/// and a later head replaces the row. No pin of the same user reads as a
/// log.
#[wasm_bindgen_test]
async fn a_kept_log_reads_back_for_its_user_and_a_later_head_replaces_it() {
    let name = "ambre-test-kept-logs";
    delete_db(name).await;
    let store = PersistenceStore::open_named(DbName(name))
        .await
        .expect("channel")
        .expect("store opens");
    let (me, other) = (
        Id::<User>::from_bytes([0x01; 16]),
        Id::<User>::from_bytes([0x02; 16]),
    );
    let doc = Id::<Document>::from_bytes([0x11; 16]);
    let kept = |position: u64| ambre_bus::KeptLog {
        anchor: FixedBytes::from_array([0xA1; 32]),
        head: ambre_bus::LogHead {
            position: ambre_core::Seq::new(position),
            previous: Some(FixedBytes::from_array([0xA2; 32])),
        },
        key: FixedBytes::from_array([0xA3; 16]),
        links: Vec::new(),
        writers: Vec::new(),
    };
    store.save_inviter(me, doc, &FixedBytes::from_array([0xB1; 32]));
    store.save_kept_log(me, doc, &kept(2));
    store.save_kept_log(me, doc, &kept(5));
    assert_eq!(
        store.load_kept_logs(me).await.unwrap(),
        vec![(doc, kept(5))]
    );
    assert_eq!(store.load_kept_logs(other).await.unwrap(), Vec::new());
    assert_eq!(store.load_inviters(me).await.unwrap().len(), 1);
}

/// Holds `SYNC-244` at rest. Two accounts of one browser share the
/// store, and each reads back its own pins alone. The second account
/// keeps its own pin for a document the first one pinned. A row keyed by
/// the document alone reads back for neither.
#[wasm_bindgen_test]
async fn a_second_account_reads_none_of_the_first_accounts_inviters() {
    let name = "ambre-test-inviters-per-account";
    delete_db(name).await;
    let store = PersistenceStore::open_named(DbName(name))
        .await
        .expect("channel")
        .expect("store opens");
    let (first, second) = (
        Id::<User>::from_bytes([0x01; 16]),
        Id::<User>::from_bytes([0x02; 16]),
    );
    let (doc, own) = (
        Id::<Document>::from_bytes([0x11; 16]),
        Id::<Document>::from_bytes([0x22; 16]),
    );
    let pin = FixedBytes::<ambre_core::InviterPin>::from_array;
    store.save_inviter(first, doc, &pin([0xA1; 32]));
    assert_eq!(store.load_inviters(second).await.unwrap(), Vec::new());
    // A row an older build keyed by the document alone.
    let txn = store
        .db
        .transaction_with_str_and_mode(IdbStore::TrustedKeys.name(), IdbTransactionMode::Readwrite)
        .expect("transaction");
    txn.object_store(IdbStore::TrustedKeys.name())
        .expect("object store")
        .put_with_key(
            Uint8Array::from(pin([0xD1; 32]).as_slice()).as_ref(),
            &JsValue::from_str(&format!("inviter:{}", IdbKey::document(own))),
        )
        .expect("put");
    store.save_inviter(second, doc, &pin([0xB1; 32]));
    assert_eq!(
        store.load_inviters(first).await.unwrap(),
        vec![(doc, pin([0xA1; 32]))]
    );
    assert_eq!(
        store.load_inviters(second).await.unwrap(),
        vec![(doc, pin([0xB1; 32]))]
    );
}

#[wasm_bindgen_test]
async fn an_upgrade_adds_trusted_keys_and_keeps_snapshots() {
    let name = "ambre-test-migration-trusted-keys";
    delete_db(name).await;

    let doc = Id::<Document>::from_bytes([3; 16]);
    let snapshot = vec![1u8, 2, 3, 4, 5];
    seed_snapshots_only(name, doc, &snapshot).await;

    // Open at the next version: the guarded onupgradeneeded must add
    // `trusted_keys` without throwing ConstraintError on `snapshots`.
    let store = PersistenceStore::open_at(DbName(name), DB_VERSION.next())
        .await
        .expect("channel")
        .expect("the database upgrades to the next version cleanly");

    // The pre-existing snapshot survived the upgrade untouched.
    assert_eq!(
        store.load_snapshot(doc).await.unwrap(),
        Some(row(&snapshot))
    );

    // The new store is usable after the upgrade.
    let user = Id::<User>::from_bytes([4; 16]);
    store.save_trusted_key(user, &pinned(0x5A));
    assert_eq!(
        store.load_trusted_key(user).await.unwrap(),
        Some(pinned(0x5A))
    );
}

#[wasm_bindgen_test]
async fn deltas_log_until_a_snapshot_folds_them() {
    let name = "ambre-test-deltas";
    delete_db(name).await;
    let store = PersistenceStore::open_named(DbName(name))
        .await
        .expect("channel")
        .expect("store opens");
    let doc = Id::<Document>::from_bytes([5; 16]);
    let other = Id::<Document>::from_bytes([6; 16]);
    assert!(store.load_deltas(doc).await.unwrap().is_empty());

    assert_eq!(store.save_delta(doc, &row(&[1])).await, Ok(Stored::Done));
    assert_eq!(store.save_delta(doc, &row(&[2])).await, Ok(Stored::Done));
    assert_eq!(store.save_delta(other, &row(&[9])).await, Ok(Stored::Done));
    let mut deltas = store.load_deltas(doc).await.unwrap();
    deltas.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    assert_eq!(
        deltas,
        vec![row(&[1]), row(&[2])],
        "each document reads its own"
    );

    // A snapshot holds every delta before it, so it drops them.
    assert_eq!(
        store.save_snapshot(doc, &row(&[7, 7])).await,
        Ok(Stored::Done)
    );
    assert!(store.load_deltas(doc).await.unwrap().is_empty());
    assert_eq!(store.load_snapshot(doc).await.unwrap(), Some(row(&[7, 7])));
    assert_eq!(store.load_deltas(other).await.unwrap(), vec![row(&[9])]);

    // A delete takes both.
    assert_eq!(store.save_delta(doc, &row(&[3])).await, Ok(Stored::Done));
    store.delete_snapshot(doc);
    assert!(store.load_deltas(doc).await.unwrap().is_empty());
    assert_eq!(store.load_snapshot(doc).await.unwrap(), None);
}

/// The eviction of a document leaves every draft, even one
/// whose key starts with the document's. A range takes its own rows
/// alone, and a clear takes them all.
#[wasm_bindgen_test]
async fn drafts_outlive_an_eviction() {
    let name = "ambre-test-drafts";
    delete_db(name).await;
    let store = PersistenceStore::open_named(DbName(name))
        .await
        .expect("channel")
        .expect("store opens");
    let doc = Id::<Document>::from_bytes([8; 16]);
    let hex = IdbKey::document(doc);
    let (mine, theirs) = (
        DraftKey::new(format!("{hex}:a")),
        DraftKey::new("z/b".to_owned()),
    );
    assert_eq!(store.save_snapshot(doc, &row(&[1])).await, Ok(Stored::Done));
    assert_eq!(store.save_delta(doc, &row(&[2])).await, Ok(Stored::Done));
    store.save_draft(&mine, &row(b"one"));
    store.save_draft(&theirs, &row(b"two"));
    store.delete_snapshot(doc);
    let (first, last) = DraftKey::every();
    let every = || store.load_drafts(&first, &last);
    let rows = every().await.unwrap();
    assert_eq!(
        rows,
        [(mine.clone(), row(b"one")), (theirs.clone(), row(b"two"))]
    );

    store.save_draft(&mine, &row(b"one again"));
    store.delete_drafts(
        &DraftKey::new("z/".to_owned()),
        &DraftKey::new("z/\u{10FFFF}".to_owned()),
    );
    assert_eq!(every().await.unwrap(), [(mine.clone(), row(b"one again"))]);
    store.delete_draft(&mine);
    assert!(every().await.unwrap().is_empty());

    store.save_draft(&mine, &row(b"one"));
    store.save_draft(&theirs, &row(b"two"));
    store.clear_drafts();
    assert!(every().await.unwrap().is_empty());
}

/// `RESID-008`: the ledger rows come back at boot, each with its
/// document, and leave with the copy.
#[wasm_bindgen_test]
async fn ledger_rows_come_back_until_the_copy_leaves() {
    use crate::store_ledger::{Meta, StoreLedger};
    let name = "ambre-test-meta";
    delete_db(name).await;
    let store = PersistenceStore::open_named(DbName(name))
        .await
        .expect("channel")
        .expect("store opens");
    let (doc, other) = (
        Id::<Document>::from_bytes([9; 16]),
        Id::<Document>::from_bytes([10; 16]),
    );
    let mut ledger = StoreLedger::default();
    ledger.observe(doc, &crate::SealedWrite::Shown);
    ledger.observe(
        doc,
        &crate::SealedWrite::Snapshot(ambre_core::Payload::<ambre_core::SealedRowBytes>::new(
            vec![1; 40],
        )),
    );
    let meta = ledger.meta(doc).expect("held");
    store.save_meta(doc, &meta);
    store.save_meta(other, &meta);
    let rows = store.load_meta().await.unwrap();
    assert_eq!(rows, vec![(doc, meta), (other, meta)]);
    store.delete_snapshot(doc);
    let rows: Vec<(Id<Document>, Meta)> = store.load_meta().await.unwrap();
    assert_eq!(rows, vec![(other, meta)]);
}

/// `AUTHOR-028`: a session saved is read back with its nonce, per
/// document, until it is forgotten or the document is deleted.
#[wasm_bindgen_test]
async fn sessions_are_kept_until_forgotten() {
    let name = "ambre-test-sessions";
    delete_db(name).await;
    let store = PersistenceStore::open_named(DbName(name))
        .await
        .expect("channel")
        .expect("store opens");
    let doc = Id::<Document>::from_bytes([7; 16]);
    let other = Id::<Document>::from_bytes([8; 16]);
    let (one, two) = (
        FixedBytes::<SessionNonce>::from_array([1; 16]),
        FixedBytes::<SessionNonce>::from_array([2; 16]),
    );

    store.save_session(doc, PeerId::new(11), one);
    store.save_session(doc, PeerId::new(22), two);
    store.save_session(other, PeerId::new(33), one);
    let mut sessions = store.load_sessions(doc).await.unwrap();
    sessions.sort_by_key(|(peer, _)| *peer);
    assert_eq!(
        sessions,
        vec![(PeerId::new(11), one), (PeerId::new(22), two)]
    );

    store.forget_session(doc, PeerId::new(11));
    assert_eq!(
        store.load_sessions(doc).await.unwrap(),
        vec![(PeerId::new(22), two)]
    );

    store.delete_snapshot(doc);
    assert!(store.load_sessions(doc).await.unwrap().is_empty());
    assert_eq!(
        store.load_sessions(other).await.unwrap(),
        vec![(PeerId::new(33), one)]
    );
}

#[wasm_bindgen_test]
async fn an_upgrade_adds_deltas_and_sessions() {
    let name = "ambre-test-migration-deltas";
    delete_db(name).await;
    let doc = Id::<Document>::from_bytes([8; 16]);
    seed_snapshots_only(name, doc, &[1, 2]).await;
    let store = PersistenceStore::open_at(DbName(name), DB_VERSION.next())
        .await
        .expect("channel")
        .expect("the database upgrades cleanly");
    assert_eq!(store.load_snapshot(doc).await.unwrap(), Some(row(&[1, 2])));
    assert_eq!(store.save_delta(doc, &row(&[4])).await, Ok(Stored::Done));
    assert_eq!(store.load_deltas(doc).await.unwrap(), vec![row(&[4])]);
    let nonce = FixedBytes::<SessionNonce>::from_array([3; 16]);
    store.save_session(doc, PeerId::new(5), nonce);
    assert_eq!(
        store.load_sessions(doc).await.unwrap(),
        vec![(PeerId::new(5), nonce)]
    );
}
