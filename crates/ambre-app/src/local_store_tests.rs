use ambre_bus::conduit::{self, Receiver};
use ambre_bus::{Confidential, Plaintext, RecipientKeys, Request, RestCommand, RestEvent};
use ambre_core::Seq;
use ambre_core::{Payload, SealedRowBytes};
use leptos::prelude::WithUntracked as _;
use wasm_bindgen::JsCast;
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

/// The next service request that is neither a tag nor the seal of a
/// record. Those the fake worker answers on the way.
async fn content_request(
    vault: &Vault,
    rx: &Receiver<LogicCommand>,
) -> (Seq<Request>, RestCommand) {
    loop {
        let (id, cmd) = request(rx).await;
        match cmd {
            RestCommand::TagLocalRows { .. }
            | RestCommand::SealLocalRow {
                place: RowPlace::Record(..),
                ..
            } => work(vault, id, cmd),
            cmd => return (id, cmd),
        }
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

/// What the fake worker sealed, by the sealed bytes: the place and the
/// plaintext of each row.
type Sealed = HashMap<Vec<u8>, (RowPlace, Vec<u8>)>;

thread_local! {
    static RELOADS: Cell<u32> = const { Cell::new(0) };
    // The store under test, whose writes in flight a reload reads.
    static UNDER_TEST: std::cell::RefCell<Option<LocalStore>> = const { std::cell::RefCell::new(None) };
    // What the fake worker sealed: each sealed row, with its place and its
    // plaintext.
    static SEALED: RefCell<Sealed> = RefCell::new(HashMap::new());
    static SEALS: Cell<u32> = const { Cell::new(0) };
}

/// The tag the fake worker gives `label`: alike for one label, apart for two.
fn fake_tag(label: &RowLabel) -> FixedBytes<RowTag> {
    let (mask, bytes) = match label {
        RowLabel::User => (0x75, [0; 16]),
        RowLabel::Document(id) => (0x5A, *id.as_bytes()),
        RowLabel::Contact(id) => (0xA5, *id.as_bytes()),
        RowLabel::Draft(key) => {
            let mut folded = [0u8; 16];
            for (at, byte) in key.as_str().bytes().enumerate() {
                folded[at % 16] = folded[at % 16].rotate_left(3) ^ byte;
            }
            (0x3C, folded)
        }
        RowLabel::Session(id, peer) => {
            let mut folded = *id.as_bytes();
            for (at, byte) in peer.get().to_le_bytes().into_iter().enumerate() {
                folded[at] ^= byte;
            }
            (0xC3, folded)
        }
    };
    FixedBytes::from_array(bytes.map(|byte| byte ^ mask))
}

/// Answer one request as the Sync worker would. A seal hands back bytes
/// that name nothing, and an open takes a row back at its own place alone.
fn work(vault: &Vault, id: Seq<Request>, cmd: RestCommand) {
    let evt = match cmd {
        RestCommand::TagLocalRows { labels } => RestEvent::LocalRowsTagged {
            tags: labels.iter().map(fake_tag).collect(),
        },
        RestCommand::SealLocalRow { place, plaintext } => {
            let count = SEALS.with(|seals| {
                seals.set(seals.get() + 1);
                seals.get()
            });
            let sealed = format!("sealed row {count}").into_bytes();
            let plain = plaintext.into_plaintext();
            SEALED.with(|rows| rows.borrow_mut().insert(sealed.clone(), (place, plain)));
            RestEvent::LocalRowSealed {
                sealed: Payload::<SealedRowBytes>::new(sealed),
            }
        }
        RestCommand::OpenLocalRows { rows } => RestEvent::LocalRowsOpened {
            rows: rows
                .into_iter()
                .map(|row| {
                    SEALED.with(|sealed| {
                        sealed
                            .borrow()
                            .get(row.sealed.as_bytes())
                            .filter(|(place, _)| *place == row.place)
                            .map(|(_, plain)| Confidential::<Plaintext>::new(plain.clone()))
                    })
                })
                .collect(),
        },
        other => panic!("the store asked the worker for {other:?}"),
    };
    let _ = vault.answer(Some(id), evt);
}

/// Answer every request on `rx` as the Sync worker would, for a few
/// seconds.
fn serve(vault: Vault, rx: Receiver<LogicCommand>) {
    wasm_bindgen_futures::spawn_local(async move {
        for _ in 0..400 {
            while let Ok(cmd) = rx.try_recv() {
                if let LogicCommand::Rest { id, cmd } = cmd {
                    work(&vault, id, cmd);
                }
            }
            sleep(10).await;
        }
    });
}

/// A channel of eight slots.
fn channel() -> (
    ambre_bus::conduit::Sender<LogicCommand>,
    Receiver<LogicCommand>,
) {
    conduit::local(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<8>())
}

/// The name of the database of the user tagged `user`.
fn database_of(user: &FixedBytes<RowTag>) -> String {
    format!("ambre-store-{}", user.to_hex())
}

/// The value `request` resolves to, once it settles.
async fn settled(request: &web_sys::IdbRequest) -> wasm_bindgen::JsValue {
    let done = js_sys::Promise::new(&mut |resolve, _| {
        let call = resolve.clone();
        let fire = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(
            move |_: web_sys::Event| {
                let _ = call.call0(&wasm_bindgen::JsValue::NULL);
            },
        );
        request.set_onsuccess(Some(fire.as_ref().unchecked_ref()));
        request.set_onerror(Some(fire.as_ref().unchecked_ref()));
        fire.forget();
    });
    let _ = wasm_bindgen_futures::JsFuture::from(done).await;
    request.result().unwrap_or(wasm_bindgen::JsValue::UNDEFINED)
}

/// Delete the database of the user tagged `user`, so a test starts clean.
async fn forget_database(user: &FixedBytes<RowTag>) {
    let factory = web_sys::window().unwrap().indexed_db().unwrap().unwrap();
    let request = factory.delete_database(&database_of(user)).unwrap();
    let _ = settled(&request).await;
}

/// Every row of the database of the user tagged `user`, store by store:
/// its key as text and its value as bytes.
async fn every_row(user: &FixedBytes<RowTag>) -> Vec<(String, Vec<u8>)> {
    let factory = web_sys::window().unwrap().indexed_db().unwrap().unwrap();
    let request = factory.open(&database_of(user)).unwrap();
    let db: web_sys::IdbDatabase = settled(&request).await.dyn_into().unwrap();
    let mut rows = Vec::new();
    for name in [
        "snapshots",
        "deltas",
        "sessions",
        "trusted_keys",
        "meta",
        "drafts",
    ] {
        let store = db
            .transaction_with_str(name)
            .unwrap()
            .object_store(name)
            .unwrap();
        let keys: js_sys::Array = settled(&store.get_all_keys().unwrap())
            .await
            .dyn_into()
            .unwrap();
        let values: js_sys::Array = settled(&store.get_all().unwrap()).await.dyn_into().unwrap();
        for (key, value) in keys.iter().zip(values.iter()) {
            let value = value
                .dyn_into::<js_sys::Uint8Array>()
                .map(|bytes| bytes.to_vec())
                .unwrap_or_default();
            rows.push((key.as_string().unwrap(), value));
        }
    }
    db.close();
    rows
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
    let user = FixedBytes::<RowTag>::from_array([0xC1; 16]);
    forget_database(&user).await;
    let store = PersistenceStore::open(&user).await.unwrap().unwrap();
    let (logic_tx, _logic_rx) = channel();
    let (vault_tx, vault_rx) = channel();
    let local = LocalStore::open(
        store.clone(),
        crate::outbox::ShellOutbox::new(logic_tx),
        Vault::new(crate::outbox::ShellOutbox::new(vault_tx.clone())),
        user,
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
    let (seal, _) = content_request(&vault, &vault_rx).await;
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
    let tag = fake_tag(&RowLabel::Document(doc));
    assert_eq!(
        store.load_snapshot(&tag).await.unwrap(),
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
    let user = FixedBytes::<RowTag>::from_array([0xC2; 16]);
    forget_database(&user).await;
    let store = PersistenceStore::open(&user).await.unwrap().unwrap();
    let (logic_tx, logic_rx) = channel();
    let (vault_tx, vault_rx) = channel();
    let local = LocalStore::open(
        store.clone(),
        crate::outbox::ShellOutbox::new(logic_tx),
        Vault::new(crate::outbox::ShellOutbox::new(vault_tx.clone())),
        user,
        None,
        RwSignal::new(HashSet::new()),
    )
    .await;
    local.signed_in(Id::<User>::mint());
    // The answers reach the vault as the switchboard hands them.
    let vault = local.inner.vault.clone();
    let copies = local.inner.copies;
    let doc = Id::<Document>::mint();
    let tag = fake_tag(&RowLabel::Document(doc));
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
    let (first, cmd) = content_request(&vault, &vault_rx).await;
    let RestCommand::SealLocalRow { place, plaintext } = cmd else {
        panic!("expected a seal");
    };
    assert_eq!(
        place,
        RowPlace::Document(doc, ambre_bus::DocumentRow::Snapshot)
    );
    assert_eq!(plaintext.into_plaintext(), b"the document");
    let (second, cmd) = content_request(&vault, &vault_rx).await;
    // The seal of a delta binds its kind (`RESID-033`).
    assert!(matches!(
        cmd,
        RestCommand::SealLocalRow {
            place: RowPlace::Document(_, ambre_bus::DocumentRow::Delta),
            ..
        }
    ));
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
        store.load_snapshot(&tag).await.unwrap(),
        Some(Payload::<SealedRowBytes>::new(b"sealed document".to_vec()))
    );
    assert_eq!(
        store.load_deltas(&tag).await.unwrap(),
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
    let (id, cmd) = content_request(&vault, &vault_rx).await;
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
    let (id, _) = content_request(&vault, &vault_rx).await;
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
    assert_eq!(store.load_snapshot(&tag).await.unwrap(), None);
    assert!(store.load_deltas(&tag).await.unwrap().is_empty());
    assert!(
        !copies.with_untracked(|held| held.contains(&doc)),
        "the home reads a copy that left"
    );
    drop(vault_tx);
}

/// `RESID-055`: the launcher creates a document. The answer that opens it
/// comes once the store holds its session row, so the page that opens next can
/// send what that session wrote.
#[wasm_bindgen_test]
async fn a_created_document_is_answered_once_its_session_row_landed() {
    let user = FixedBytes::<RowTag>::from_array([0xC7; 16]);
    forget_database(&user).await;
    let store = PersistenceStore::open(&user).await.unwrap().unwrap();
    let (logic_tx, logic_rx) = channel();
    let (vault_tx, vault_rx) = channel();
    let local = LocalStore::open(
        store.clone(),
        crate::outbox::ShellOutbox::new(logic_tx),
        Vault::new(crate::outbox::ShellOutbox::new(vault_tx.clone())),
        user,
        None,
        RwSignal::new(HashSet::new()),
    )
    .await;
    let vault = local.inner.vault.clone();
    let doc = Id::<Document>::mint();
    let tag = fake_tag(&RowLabel::Document(doc));
    local.apply(
        doc,
        PersistWrite::Session {
            peer: ambre_core::PeerId::new(11),
            nonce: FixedBytes::from_array([3; 16]),
        },
    );
    local.apply(
        doc,
        PersistWrite::Snapshot(Payload::<ambre_core::SnapshotBytes>::new(b"new".to_vec())),
    );
    local.apply(doc, PersistWrite::Ack);

    // The worker answers all but the seal of the session row.
    let mut held = None;
    for _ in 0..30 {
        while let Ok(LogicCommand::Rest { id, cmd }) = vault_rx.try_recv() {
            if matches!(
                cmd,
                RestCommand::SealLocalRow {
                    place: RowPlace::Record(RecordRow::Session, _),
                    ..
                }
            ) {
                held = Some((id, cmd));
            } else {
                work(&vault, id, cmd);
            }
        }
        sleep(10).await;
    }
    assert!(logic_rx.try_recv().is_err(), "answered with no session row");
    assert_eq!(store.load_snapshot(&tag).await.unwrap(), None);

    let (id, cmd) = held.expect("the session row is sealed");
    work(&vault, id, cmd);
    serve(vault, vault_rx);
    match next(&logic_rx).await {
        LogicCommand::Stored { outcome, .. } => {
            assert_eq!(outcome, ambre_bus::StoreOutcome::Landed);
        }
        other => panic!("expected the answer, got {other:?}"),
    }
    assert_eq!(store.load_sessions(&tag).await.unwrap().len(), 1);
    drop(vault_tx);
}

/// Open the database of the user tagged `tag`, as a page of `user` does.
/// Land one sealed copy of `doc` when one is given. A
/// read back of `read` follows, when one is given. Returns the documents
/// the home counts as held, and what Logic received.
async fn a_page_of(
    tag: FixedBytes<RowTag>,
    user: Id<User>,
    doc: Option<Id<Document>>,
    read: Option<Id<Document>>,
) -> (HashSet<Id<Document>>, Receiver<LogicCommand>) {
    let store = PersistenceStore::open(&tag).await.unwrap().unwrap();
    let (logic_tx, logic_rx) = channel();
    let (vault_tx, vault_rx) = channel();
    let vault = Vault::new(crate::outbox::ShellOutbox::new(vault_tx.clone()));
    serve(vault.clone(), vault_rx);
    let copies = RwSignal::new(HashSet::new());
    let local = LocalStore::open(
        store,
        crate::outbox::ShellOutbox::new(logic_tx),
        vault,
        tag,
        None,
        copies,
    )
    .await;
    local.signed_in(user);
    if let Some(doc) = doc {
        local.apply(
            doc,
            PersistWrite::Snapshot(Payload::<ambre_core::SnapshotBytes>::new(
                b"a copy".to_vec(),
            )),
        );
    }
    if let Some(read) = read {
        local.apply(
            read,
            PersistWrite::ReadBack {
                doc_type: DocType::Prose,
            },
        );
    }
    // The copy and its ledger row reach the browser before the next page
    // reads them.
    sleep(150).await;
    drop(vault_tx);
    (copies.with_untracked(Clone::clone), logic_rx)
}

/// `CHROME-529` and `RESID-041`: a browser two accounts sign in to in turn
/// keeps the copies of both. Each sign-in resumes the copies of its own
/// account alone.
#[wasm_bindgen_test]
async fn the_home_counts_only_the_copies_of_the_account_signed_in() {
    let (first, second) = (
        FixedBytes::<RowTag>::from_array([0xD1; 16]),
        FixedBytes::<RowTag>::from_array([0xD2; 16]),
    );
    for user in [first, second] {
        forget_database(&user).await;
    }
    let (alice, bob) = (Id::<User>::mint(), Id::<User>::mint());
    let (mine, theirs) = (Id::<Document>::mint(), Id::<Document>::mint());
    assert_eq!(
        a_page_of(first, alice, Some(mine), None).await.0,
        [mine].into()
    );
    let held = a_page_of(second, bob, Some(theirs), None).await.0;
    assert_eq!(held, [theirs].into(), "the copy of the first account");
    assert_eq!(a_page_of(first, alice, None, None).await.0, [mine].into());
    assert_eq!(a_page_of(second, bob, None, None).await.0, [theirs].into());
}

/// `RESID-040`, audit `W417`: a second account opens a document the
/// first holds a copy of. Its read finds no copy in its own database, and
/// the first's copy stays whole, its ledger row with it.
#[wasm_bindgen_test]
async fn a_second_account_that_opens_a_shared_document_leaves_the_firsts_copy() {
    let (first, second) = (
        FixedBytes::<RowTag>::from_array([0xE1; 16]),
        FixedBytes::<RowTag>::from_array([0xE2; 16]),
    );
    for user in [first, second] {
        forget_database(&user).await;
    }
    let shared = Id::<Document>::mint();
    let _ = a_page_of(first, Id::<User>::mint(), Some(shared), None).await;
    let before = every_row(&first).await;
    let (held, logic) = a_page_of(second, Id::<User>::mint(), None, Some(shared)).await;
    assert!(
        held.is_empty(),
        "the second account counts the first's copy"
    );
    assert_eq!(restored(&logic).await, (None, Vec::new()));
    assert_eq!(every_row(&first).await, before, "the first's rows moved");
    let tag = fake_tag(&RowLabel::Document(shared)).to_hex();
    assert!(
        before.iter().any(|(key, _)| *key == tag),
        "the first's copy is not there"
    );
}

/// `RESID-036`, `RESID-038` and `CHROME-052`: a page writes a copy, a
/// session, an inviter, a log, the settings document, a pin and a draft. No
/// key of the user's database names the document, the user or the contact,
/// and each record is sealed. The pin sits under the tag of its contact, and
/// answers once its row committed.
#[wasm_bindgen_test]
async fn no_row_key_names_a_document_a_user_or_a_contact() {
    let user_tag = FixedBytes::<RowTag>::from_array([0xF1; 16]);
    forget_database(&user_tag).await;
    let store = PersistenceStore::open(&user_tag).await.unwrap().unwrap();
    let (logic_tx, _logic_rx) = channel();
    let (vault_tx, vault_rx) = channel();
    let vault = Vault::new(crate::outbox::ShellOutbox::new(vault_tx.clone()));
    serve(vault.clone(), vault_rx);
    let (user, contact, doc) = (
        Id::<User>::mint(),
        Id::<User>::mint(),
        Id::<Document>::mint(),
    );
    let channel_id = Id::<ambre_core::id::Channel>::mint();
    let local = LocalStore::open(
        store.clone(),
        crate::outbox::ShellOutbox::new(logic_tx),
        vault.clone(),
        user_tag,
        None,
        RwSignal::new(HashSet::new()),
    )
    .await;
    local.signed_in(user);
    let writes = [
        PersistWrite::Snapshot(Payload::<ambre_core::SnapshotBytes>::new(b"copy".to_vec())),
        PersistWrite::Delta(Payload::<ambre_core::DeltaBytes>::new(b"edit".to_vec())),
        PersistWrite::Session {
            peer: ambre_core::PeerId::new(7),
            nonce: FixedBytes::from_array([1; 16]),
        },
        PersistWrite::KeepInviter(FixedBytes::from_array([0xA1; 32])),
        PersistWrite::KeepLog(ambre_bus::KeptLog {
            anchor: FixedBytes::from_array([0xA1; 32]),
            head: ambre_bus::LogHead {
                position: Seq::new(2),
                previous: None,
            },
            key: FixedBytes::from_array([0xA3; 16]),
            links: Vec::new(),
            writers: Vec::new(),
        }),
        PersistWrite::KeepSettings,
        PersistWrite::Shown,
    ];
    for write in writes {
        local.apply(doc, write);
    }
    let keys = RecipientKeys {
        exchange: FixedBytes::from_array([0x5A; 32]),
        signing: FixedBytes::from_array([0xDA; 32]),
    };
    local.save_pin(contact, &keys).await;
    let shelf = ambre_murmure::ui::drafts::DraftShelf::default();
    let keeper = crate::host::DraftKeeper::new(shelf.clone(), vault);
    keeper.store_opened(store);
    keeper.signed_in(user);
    sleep(100).await;
    shelf.put(
        ambre_murmure::ui::composer::DraftOf::Channel(channel_id),
        Some(ambre_murmure::message::MessageDraft {
            text: "unsent".to_owned(),
            mentions: Vec::new(),
            styles: Vec::new(),
        }),
    );
    sleep(150).await;
    drop(vault_tx);

    let rows = every_row(&user_tag).await;
    assert!(rows.len() >= 9, "a write did not land: {}", rows.len());
    let named = [
        doc.to_simple(),
        user.to_simple(),
        contact.to_simple(),
        channel_id.to_simple(),
    ];
    for (key, value) in &rows {
        for id in &named {
            assert!(!key.contains(id.as_str()), "a key names an identifier");
        }
        for id in [doc.as_bytes(), user.as_bytes(), contact.as_bytes()] {
            assert!(
                !value.windows(16).any(|w| w == id),
                "a row holds an identifier in the clear"
            );
        }
    }
    let pin_key = format!("pin:{}", fake_tag(&RowLabel::Contact(contact)).to_hex());
    let pin = rows
        .iter()
        .find(|(key, _)| *key == pin_key)
        .expect("the pin");
    assert!(
        !pin.1.windows(32).any(|w| w == keys.exchange.as_slice()),
        "the pin is in the clear"
    );
}
