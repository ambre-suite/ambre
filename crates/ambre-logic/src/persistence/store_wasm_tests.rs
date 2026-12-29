use super::store::{IdbKey, SHARED_DB, drop_database, request_database};
use super::*;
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
async fn seed_snapshots_only(name: &str, doc: FixedBytes<RowTag>, bytes: &[u8]) {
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

    let key = IdbKey::tagged(&doc);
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

/// The tag of `byte`, as the Sync worker would answer it.
fn tag(byte: u8) -> FixedBytes<RowTag> {
    FixedBytes::from_array([byte; 16])
}

/// A sealed record that holds `byte`.
fn sealed(byte: u8) -> Payload<SealedRowBytes> {
    row(&[byte; 8])
}

/// Open the database `name`, deleted first so the test starts clean.
async fn fresh(name: &str) -> PersistenceStore {
    delete_db(name).await;
    PersistenceStore::open_named(DbName(name))
        .await
        .expect("channel")
        .expect("store opens")
}

/// A key holds the tag of its row, as 32 hex digits, and a record's key
/// opens on the word of its kind.
#[wasm_bindgen_test]
fn a_key_holds_the_tag_of_its_row() {
    let doc = tag(0xab);
    assert_eq!(IdbKey::tagged(&doc).to_string(), "ab".repeat(16));
    assert_eq!(
        IdbKey::record(RecordRow::Pin, &doc).to_string(),
        format!("pin:{}", "ab".repeat(16))
    );
    assert_eq!(
        IdbKey::record(RecordRow::Ledger, &doc),
        IdbKey::tagged(&doc),
        "a ledger row sits under the tag of its document, as its snapshot"
    );
}

/// `CHROME-053`: a pin reads back under the tag of its contact, and
/// another contact's tag holds none.
#[wasm_bindgen_test]
async fn a_pin_roundtrips_under_its_contact_and_absent_is_none() {
    let store = fresh("ambre-test-trusted-roundtrip").await;
    let contact = tag(7);
    assert_eq!(
        store.load_record(RecordRow::Pin, &contact).await.unwrap(),
        None
    );
    store.put_record(RecordRow::Pin, &contact, &sealed(0xAB), Keep::Latest);
    assert_eq!(
        store.load_record(RecordRow::Pin, &contact).await.unwrap(),
        Some(sealed(0xAB))
    );
    assert_eq!(
        store.load_record(RecordRow::Pin, &tag(9)).await.unwrap(),
        None
    );
}

/// Confirming a key again moves that recipient's pin and no other
/// (`CHROME-078`).
#[wasm_bindgen_test]
async fn a_repin_leaves_every_other_pin_as_it_was() {
    let store = fresh("ambre-test-trusted-repin").await;
    let (alice, bob) = (tag(1), tag(2));
    store.put_record(RecordRow::Pin, &alice, &sealed(0xA1), Keep::Latest);
    store.put_record(RecordRow::Pin, &bob, &sealed(0xB1), Keep::Latest);
    store.put_record(RecordRow::Pin, &alice, &sealed(0xA2), Keep::Latest);
    assert_eq!(
        store.load_record(RecordRow::Pin, &alice).await.unwrap(),
        Some(sealed(0xA2))
    );
    assert_eq!(
        store.load_record(RecordRow::Pin, &bob).await.unwrap(),
        Some(sealed(0xB1))
    );
}

/// Holds `SYNC-238` and `SYNC-239` at rest. A kept inviter reads back
/// on a later open of the store. A second pin for the same document
/// leaves the first, and the copy leaving the store leaves the pin. A pin
/// of a contact beside them is no inviter.
#[wasm_bindgen_test]
async fn a_kept_inviter_outlives_the_page_and_is_never_replaced() {
    let name = "ambre-test-inviters";
    let store = fresh(name).await;
    assert!(
        store
            .load_records(RecordRow::Inviter)
            .await
            .unwrap()
            .is_empty()
    );
    let (doc, other) = (tag(0x11), tag(0x22));
    store.put_record(RecordRow::Inviter, &doc, &sealed(0xA1), Keep::First);
    store.put_record(RecordRow::Inviter, &other, &sealed(0xB1), Keep::First);
    store.put_record(RecordRow::Inviter, &doc, &sealed(0xA2), Keep::First);
    store.delete_snapshot(&doc);
    store.put_record(RecordRow::Pin, &tag(0x33), &sealed(0xC1), Keep::Latest);
    let later = PersistenceStore::open_named(DbName(name))
        .await
        .expect("channel")
        .expect("store opens");
    assert_eq!(
        later.load_records(RecordRow::Inviter).await.unwrap(),
        vec![(doc, sealed(0xA1)), (other, sealed(0xB1))]
    );
}

/// `SETTINGS-031` at rest: the settings record reads back on a later open
/// of the store, and a second one never replaces it.
#[wasm_bindgen_test]
async fn a_kept_settings_document_outlives_the_page_and_is_never_replaced() {
    let name = "ambre-test-settings-document";
    let store = fresh(name).await;
    let me = tag(0x44);
    assert_eq!(
        store.load_record(RecordRow::Settings, &me).await.unwrap(),
        None
    );
    store.put_record(RecordRow::Settings, &me, &sealed(1), Keep::First);
    store.put_record(RecordRow::Settings, &me, &sealed(2), Keep::First);
    store.delete_snapshot(&tag(1));
    let later = PersistenceStore::open_named(DbName(name))
        .await
        .expect("channel")
        .expect("store opens");
    assert_eq!(
        later.load_record(RecordRow::Settings, &me).await.unwrap(),
        Some(sealed(1))
    );
}

/// Holds `SYNC-290` at rest. A kept log reads back, and a later head
/// replaces the row. No inviter of the same document reads as a log.
#[wasm_bindgen_test]
async fn a_kept_log_reads_back_and_a_later_head_replaces_it() {
    let store = fresh("ambre-test-kept-logs").await;
    let doc = tag(0x11);
    store.put_record(RecordRow::Inviter, &doc, &sealed(0xB1), Keep::First);
    store.put_record(RecordRow::KeptLog, &doc, &sealed(2), Keep::Latest);
    store.put_record(RecordRow::KeptLog, &doc, &sealed(5), Keep::Latest);
    assert_eq!(
        store.load_records(RecordRow::KeptLog).await.unwrap(),
        vec![(doc, sealed(5))]
    );
    assert_eq!(
        store.load_records(RecordRow::Inviter).await.unwrap().len(),
        1
    );
}

/// `RESID-040` at rest: each user opens the database of its own tag. The
/// second reads none of the first's rows, and its delete leaves them.
#[wasm_bindgen_test]
async fn a_second_account_reads_and_deletes_none_of_the_firsts_rows() {
    let (first, second) = (tag(0x01), tag(0x02));
    for user in [first, second] {
        delete_db(&format!("ambre-store-{}", user.to_hex())).await;
    }
    let doc = tag(0x11);
    let mine = PersistenceStore::open(&first)
        .await
        .expect("channel")
        .expect("store opens");
    assert_eq!(mine.save_snapshot(&doc, &row(&[1])).await, Ok(Stored::Done));
    mine.put_record(RecordRow::Inviter, &doc, &sealed(0xA1), Keep::First);
    mine.put_record(RecordRow::Ledger, &doc, &sealed(0xA2), Keep::Latest);

    let theirs = PersistenceStore::open(&second)
        .await
        .expect("channel")
        .expect("store opens");
    assert_eq!(theirs.load_snapshot(&doc).await.unwrap(), None);
    assert!(
        theirs
            .load_records(RecordRow::Inviter)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        theirs
            .load_records(RecordRow::Ledger)
            .await
            .unwrap()
            .is_empty()
    );
    theirs.delete_snapshot(&doc);
    assert!(
        theirs
            .load_records(RecordRow::Ledger)
            .await
            .unwrap()
            .is_empty()
    );

    let again = PersistenceStore::open(&first)
        .await
        .expect("channel")
        .expect("store opens");
    assert_eq!(again.load_snapshot(&doc).await.unwrap(), Some(row(&[1])));
    assert_eq!(
        again.load_records(RecordRow::Ledger).await.unwrap(),
        vec![(doc, sealed(0xA2))]
    );
}

/// `RESID-039`: the open of a user's database deletes the database every
/// user shared before, with its rows keyed by identifier.
#[wasm_bindgen_test]
async fn the_shared_database_of_the_earlier_build_is_dropped_at_the_open() {
    delete_db("ambre-persistence").await;
    seed_snapshots_only("ambre-persistence", tag(0x5E), &[1, 2, 3]).await;
    let user = tag(0x03);
    delete_db(&format!("ambre-store-{}", user.to_hex())).await;
    let _store = PersistenceStore::open(&user)
        .await
        .expect("channel")
        .expect("store opens");
    // The browser runs the delete before this open of the same name, so
    // the open finds a database with no store and no row.
    let shared = PersistenceStore::open_at(SHARED_DB, Version::new(1))
        .await
        .expect("channel")
        .expect("the shared database opens afresh");
    assert_eq!(shared.load_snapshot(&tag(0x5E)).await.unwrap(), None);
    shared.db.close();
    drop_database(SHARED_DB);
}

#[wasm_bindgen_test]
async fn an_upgrade_adds_trusted_keys_and_keeps_snapshots() {
    let name = "ambre-test-migration-trusted-keys";
    delete_db(name).await;

    let doc = tag(3);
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
        store.load_snapshot(&doc).await.unwrap(),
        Some(row(&snapshot))
    );

    // The new store is usable after the upgrade.
    store.put_record(RecordRow::Pin, &tag(4), &sealed(0x5A), Keep::Latest);
    assert_eq!(
        store.load_record(RecordRow::Pin, &tag(4)).await.unwrap(),
        Some(sealed(0x5A))
    );
}

#[wasm_bindgen_test]
async fn deltas_log_until_a_snapshot_folds_them() {
    let store = fresh("ambre-test-deltas").await;
    let (doc, other) = (tag(5), tag(6));
    assert!(store.load_deltas(&doc).await.unwrap().is_empty());

    assert_eq!(store.save_delta(&doc, &row(&[1])).await, Ok(Stored::Done));
    assert_eq!(store.save_delta(&doc, &row(&[2])).await, Ok(Stored::Done));
    assert_eq!(store.save_delta(&other, &row(&[9])).await, Ok(Stored::Done));
    let mut deltas = store.load_deltas(&doc).await.unwrap();
    deltas.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    assert_eq!(
        deltas,
        vec![row(&[1]), row(&[2])],
        "each document reads its own"
    );

    // A snapshot holds every delta before it, so it drops them.
    assert_eq!(
        store.save_snapshot(&doc, &row(&[7, 7])).await,
        Ok(Stored::Done)
    );
    assert!(store.load_deltas(&doc).await.unwrap().is_empty());
    assert_eq!(store.load_snapshot(&doc).await.unwrap(), Some(row(&[7, 7])));
    assert_eq!(store.load_deltas(&other).await.unwrap(), vec![row(&[9])]);

    // A delete takes both.
    assert_eq!(store.save_delta(&doc, &row(&[3])).await, Ok(Stored::Done));
    store.delete_snapshot(&doc);
    assert!(store.load_deltas(&doc).await.unwrap().is_empty());
    assert_eq!(store.load_snapshot(&doc).await.unwrap(), None);
}

/// The eviction of a document leaves every draft, even one
/// whose key starts with the document's. A range takes its own rows
/// alone, and a clear takes them all.
#[wasm_bindgen_test]
async fn drafts_outlive_an_eviction() {
    let store = fresh("ambre-test-drafts").await;
    let doc = tag(8);
    let hex = IdbKey::tagged(&doc);
    let (mine, theirs) = (
        DraftKey::new(format!("{hex}:a")),
        DraftKey::new("z/b".to_owned()),
    );
    assert_eq!(
        store.save_snapshot(&doc, &row(&[1])).await,
        Ok(Stored::Done)
    );
    assert_eq!(store.save_delta(&doc, &row(&[2])).await, Ok(Stored::Done));
    store.save_draft(&mine, &row(b"one"));
    store.save_draft(&theirs, &row(b"two"));
    store.delete_snapshot(&doc);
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
}

/// `RESID-008`: the ledger rows come back at boot, each with the tag of its
/// document, and leave with the copy.
#[wasm_bindgen_test]
async fn ledger_rows_come_back_until_the_copy_leaves() {
    let store = fresh("ambre-test-meta").await;
    let (doc, other) = (tag(9), tag(10));
    store.put_record(RecordRow::Ledger, &doc, &sealed(1), Keep::Latest);
    store.put_record(RecordRow::Ledger, &other, &sealed(2), Keep::Latest);
    assert_eq!(
        store.load_records(RecordRow::Ledger).await.unwrap(),
        vec![(doc, sealed(1)), (other, sealed(2))]
    );
    store.delete_snapshot(&doc);
    assert_eq!(
        store.load_records(RecordRow::Ledger).await.unwrap(),
        vec![(other, sealed(2))]
    );
}

/// `AUTHOR-028`, `RESID-044`: a session row is kept sealed under the tags of
/// its document and of its session. It reads back per document until it is
/// forgotten or the document is deleted. Its key holds no PeerID.
#[wasm_bindgen_test]
async fn sessions_are_kept_until_forgotten() {
    let store = fresh("ambre-test-sessions").await;
    let (doc, other) = (tag(7), tag(8));
    let (eleven, twenty_two, thirty_three) = (tag(11), tag(22), tag(33));
    assert_eq!(
        store.save_session(&doc, &eleven, &row(b"one")).await,
        Ok(Commit::Landed)
    );
    assert_eq!(
        store.save_session(&doc, &twenty_two, &row(b"two")).await,
        Ok(Commit::Landed)
    );
    assert_eq!(
        store
            .save_session(&other, &thirty_three, &row(b"one"))
            .await,
        Ok(Commit::Landed)
    );
    let mut sessions = store.load_sessions(&doc).await.unwrap();
    sessions.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    assert_eq!(sessions, vec![row(b"one"), row(b"two")]);

    store.forget_session(&doc, &eleven);
    assert_eq!(store.load_sessions(&doc).await.unwrap(), vec![row(b"two")]);

    store.delete_snapshot(&doc);
    assert!(store.load_sessions(&doc).await.unwrap().is_empty());
    assert_eq!(
        store.load_sessions(&other).await.unwrap(),
        vec![row(b"one")]
    );
}

#[wasm_bindgen_test]
async fn an_upgrade_adds_deltas_and_sessions() {
    let name = "ambre-test-migration-deltas";
    delete_db(name).await;
    let doc = tag(8);
    seed_snapshots_only(name, doc, &[1, 2]).await;
    let store = PersistenceStore::open_at(DbName(name), DB_VERSION.next())
        .await
        .expect("channel")
        .expect("the database upgrades cleanly");
    assert_eq!(store.load_snapshot(&doc).await.unwrap(), Some(row(&[1, 2])));
    assert_eq!(store.save_delta(&doc, &row(&[4])).await, Ok(Stored::Done));
    assert_eq!(store.load_deltas(&doc).await.unwrap(), vec![row(&[4])]);
    assert_eq!(
        store.save_session(&doc, &tag(5), &row(b"session")).await,
        Ok(Commit::Landed)
    );
    assert_eq!(
        store.load_sessions(&doc).await.unwrap(),
        vec![row(b"session")]
    );
}

/// `RESID-051`: the erase of a deleted account empties the database of its
/// user, even while another tab holds it open, and leaves every other one.
#[wasm_bindgen_test]
async fn the_store_of_a_deleted_account_is_erased() {
    let (gone, kept) = (
        FixedBytes::<RowTag>::from_array([0xd1; 16]),
        FixedBytes::<RowTag>::from_array([0xd2; 16]),
    );
    let doc = FixedBytes::<RowTag>::from_array([0xd3; 16]);
    let mut stores = Vec::new();
    for user in [&gone, &kept] {
        let store = PersistenceStore::open(user).await.unwrap().unwrap();
        let commit = store.save_snapshot_committed(&doc, row(b"sealed")).await;
        assert_eq!(commit, Ok(Commit::Landed));
        stores.push(store);
    }
    PersistenceStore::erase(&gone).await;
    assert!(stores[0].load_snapshot(&doc).await.unwrap().is_none());
    assert!(stores[1].load_snapshot(&doc).await.unwrap().is_some());
    PersistenceStore::erase(&kept).await;
}
