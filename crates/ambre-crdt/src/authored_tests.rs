use super::{Binder, Claim, ContainerWriters, Signers, written_by};
use crate::Fields;
use ambre_core::FixedBytes;
use ambre_core::PeerId;
use ambre_core::authorship::{PeerEntry, SessionNonce};
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Id, User};
use loro::{Container, ExportMode, LoroDoc, LoroMap, LoroText};

ambre_core::crdt_names! {
    /// The authored keys of a test message.
    enum Key: FieldKey {
        Author = "author",
        Body = "body",
    }
}

/// The authored keys of a test message, as an application lists them.
const KEYS: [Key; 2] = [Key::Author, Key::Body];

const ALICE: PeerId = PeerId::new(1);
const BOB: PeerId = PeerId::new(2);
const MALLORY: PeerId = PeerId::new(3);

fn user(byte: u8) -> Id<User> {
    Id::<User>::from_bytes([byte; 16])
}

fn nonce(byte: u8) -> FixedBytes<SessionNonce> {
    FixedBytes::from_array([byte; 16])
}

/// A document written under `peer`.
fn doc(peer: PeerId) -> LoroDoc {
    let doc = LoroDoc::new();
    assert!(doc.set_peer_id(peer.get()).is_ok());
    doc
}

/// Bring every operation `from` holds into `to`.
fn sync(from: &LoroDoc, to: &LoroDoc) {
    let bytes = from.export(ExportMode::all_updates()).expect("an export");
    assert!(to.import(&bytes).is_ok());
}

/// Write the registry entry of `key` naming `named`, from `writer`.
fn register(writer: &LoroDoc, key: PeerId, named: Id<User>) {
    let entry = PeerEntry {
        user: named,
        nonce: nonce(9),
        signature: FixedBytes::from_array([0; 64]),
    };
    let registry = writer.get_map(ambre_core::crdt::FoundationRoot::Peers.as_str());
    assert!(
        registry
            .insert(ambre_core::PeerKey::of(key).as_str(), entry.to_bytes())
            .is_ok()
    );
    writer.commit();
}

/// A message map with an author key and a text body, pushed by `writer`.
fn message(writer: &LoroDoc, author: Id<User>, body: &str) -> LoroMap {
    let list = writer.get_list("messages");
    let map = list.push_container(LoroMap::new()).expect("a map");
    assert!(map.insert("author", author.to_string()).is_ok());
    let text = map
        .insert_container("body", LoroText::new())
        .expect("a text");
    assert!(text.insert(0, body).is_ok());
    writer.commit();
    map
}

/// The message map at `at` as `reader` holds it.
fn message_at(reader: &LoroDoc, at: usize) -> LoroMap {
    match reader.get_list("messages").get(at) {
        Some(loro::ValueOrContainer::Container(Container::Map(map))) => map,
        _ => panic!("a message map"),
    }
}

/// Bob, who received the deltas of Alice and Mallory, each signed.
/// An index of the writers of each container, for one binder.
fn touched() -> &'static ContainerWriters {
    Box::leak(Box::default())
}

fn signers() -> Signers {
    let mut signers = Signers::default();
    signers.admit(ALICE, Some(user(1)), nonce(1));
    signers.admit(MALLORY, Some(user(3)), nonce(3));
    signers
}

/// A message binds to the user who created it (`AUTHOR-039`). It binds to
/// nobody once another user rewrites a key of it or types inside its body.
#[test]
fn a_message_binds_to_its_creator_until_another_user_writes_inside() {
    let alice = doc(ALICE);
    message(&alice, user(1), "hello");
    let bob = doc(BOB);
    sync(&alice, &bob);
    let signers = signers();
    let binder = Binder::new(&bob, Some(user(2)), &signers, touched());
    assert_eq!(
        binder.author(&Fields::new(message_at(&bob, 0)), &KEYS),
        Some(user(1))
    );

    // Mallory types into the body of Alice's message.
    let typed = doc(MALLORY);
    sync(&alice, &typed);
    let Some(loro::ValueOrContainer::Container(Container::Text(body))) =
        message_at(&typed, 0).get("body")
    else {
        panic!("a text body");
    };
    assert!(body.insert(0, "not ").is_ok());
    typed.commit();
    let typed_reader = doc(BOB);
    sync(&typed, &typed_reader);
    let binder = Binder::new(&typed_reader, Some(user(2)), &signers, touched());
    assert_eq!(
        binder.author(&Fields::new(message_at(&typed_reader, 0)), &KEYS),
        None
    );

    // Mallory rewrites the author key of Alice's message.
    let rewrote = doc(MALLORY);
    sync(&alice, &rewrote);
    assert!(
        message_at(&rewrote, 0)
            .insert("author", user(3).to_string())
            .is_ok()
    );
    rewrote.commit();
    let rewrote_reader = doc(BOB);
    sync(&rewrote, &rewrote_reader);
    let binder = Binder::new(&rewrote_reader, Some(user(2)), &signers, touched());
    assert_eq!(
        binder.author(&Fields::new(message_at(&rewrote_reader, 0)), &KEYS),
        None
    );
}

/// A message whose body another user cut binds to nobody, though every
/// character left is its author's (audit `W703`). The index reads only the
/// operations written since its last read.
#[test]
fn a_message_another_user_cut_binds_to_nobody() {
    let alice = doc(ALICE);
    message(&alice, user(1), "Do not sign this");
    let reader = doc(BOB);
    sync(&alice, &reader);
    let signers = signers();
    let writers = touched();
    let binder = Binder::new(&reader, Some(user(2)), &signers, writers);
    assert_eq!(
        binder.author(&Fields::new(message_at(&reader, 0)), &KEYS),
        Some(user(1))
    );
    let cut = doc(MALLORY);
    sync(&alice, &cut);
    let Some(loro::ValueOrContainer::Container(Container::Text(body))) =
        message_at(&cut, 0).get("body")
    else {
        panic!("a text body");
    };
    assert!(body.delete(3, 4).is_ok());
    cut.commit();
    sync(&cut, &reader);
    let Some(loro::ValueOrContainer::Container(Container::Text(body))) =
        message_at(&reader, 0).get("body")
    else {
        panic!("a text body");
    };
    assert_eq!(body.to_string(), "Do sign this");
    let binder = Binder::new(&reader, Some(user(2)), &signers, writers);
    assert_eq!(
        binder.author(&Fields::new(message_at(&reader, 0)), &KEYS),
        None
    );
}

/// A message Mallory creates under the identifier of Alice binds to
/// Mallory, so a reader that compares it with the stored author drops it.
#[test]
fn a_message_under_another_name_binds_to_its_writer() {
    let mallory = doc(MALLORY);
    message(&mallory, user(1), "I agree");
    let bob = doc(BOB);
    sync(&mallory, &bob);
    let signers = signers();
    let binder = Binder::new(&bob, Some(user(2)), &signers, touched());
    assert_eq!(
        binder.author(&Fields::new(message_at(&bob, 0)), &KEYS),
        Some(user(3))
    );
}

/// The own session resolves to its user, with no registry entry.
#[test]
fn the_own_session_resolves_to_its_user() {
    let alice = doc(ALICE);
    let map = message(&alice, user(1), "mine");
    let signers = Signers::default();
    let binder = Binder::new(&alice, Some(user(1)), &signers, touched());
    assert_eq!(binder.author(&Fields::new(map), &KEYS), Some(user(1)));
}

/// A registry entry resolves nobody until a signer answers for it
/// (`AUTHOR-043`, audit `W700`). [`Signers::unvouched`] lists the entries the
/// Sync worker checks: those the session of their own PeerID wrote.
#[test]
fn a_registry_entry_resolves_nobody_until_the_sync_worker_vouches_for_it() {
    let alice = doc(ALICE);
    register(&alice, ALICE, user(1));
    let mallory = doc(MALLORY);
    sync(&alice, &mallory);
    // Mallory plants an entry for Bob's PeerID, and one of her own naming
    // Alice.
    register(&mallory, BOB, user(1));
    register(&mallory, MALLORY, user(1));
    let reader = doc(PeerId::new(4));
    sync(&mallory, &reader);
    let none = Signers::default();
    let binder = Binder::new(&reader, None, &none, touched());
    assert_eq!(binder.user_of(ALICE), None);
    assert_eq!(binder.user_of(BOB), None);
    assert_eq!(binder.user_of(MALLORY), None);
    // The entries to check are Alice's and Mallory's own; Bob's was planted.
    let mut listed: Vec<PeerId> = none
        .unvouched(&reader)
        .into_iter()
        .map(|(peer, _)| peer)
        .collect();
    listed.sort_by_key(|peer| peer.get());
    let mut expected = vec![ALICE, MALLORY];
    expected.sort_by_key(|peer| peer.get());
    assert_eq!(listed, expected);
    // The signer the Sync worker verified answers, and leaves the list.
    let signers = signers();
    let binder = Binder::new(&reader, None, &signers, touched());
    assert_eq!(binder.user_of(MALLORY), Some(user(3)));
    assert!(
        signers
            .unvouched(&reader)
            .iter()
            .all(|(peer, _)| *peer != MALLORY)
    );
}

/// The first accepted session keeps a PeerID, whatever comes after
/// (`AUTHOR-040`).
#[test]
fn the_first_accepted_session_keeps_its_peer_id() {
    let mut signers = Signers::default();
    assert_eq!(signers.claim(ALICE, &nonce(1)), Claim::Free);
    signers.admit(ALICE, Some(user(1)), nonce(1));
    assert_eq!(signers.claim(ALICE, &nonce(1)), Claim::Same);
    assert_eq!(signers.claim(ALICE, &nonce(2)), Claim::Taken);
    signers.admit(ALICE, Some(user(3)), nonce(2));
    assert_eq!(signers.claim(ALICE, &nonce(1)), Claim::Same);
    let doc = doc(BOB);
    let binder = Binder::new(&doc, None, &signers, touched());
    assert_eq!(binder.user_of(ALICE), Some(user(1)));
}

/// A container holding a write of another peer is not written by this one
/// alone, and a tree proves nothing unless empty (`UNDO-026`).
#[test]
fn a_container_with_a_write_of_another_peer_is_not_its_creators_alone() {
    let alice = doc(ALICE);
    let map = message(&alice, user(1), "hi");
    let mine = |peer: PeerId| peer == ALICE;
    assert!(written_by(&Container::Map(map), &mine));
    let bob = doc(BOB);
    sync(&alice, &bob);
    let Some(loro::ValueOrContainer::Container(Container::Text(body))) =
        message_at(&bob, 0).get("body")
    else {
        panic!("a text body");
    };
    assert!(body.insert(2, "!").is_ok());
    bob.commit();
    sync(&bob, &alice);
    assert!(!written_by(&Container::Map(message_at(&alice, 0)), &mine));

    let tree = alice
        .get_map("trees")
        .insert_container("t", loro::LoroTree::new())
        .expect("a tree");
    assert!(written_by(&Container::Tree(tree.clone()), &mine));
    assert!(tree.create(None).is_ok());
    assert!(!written_by(&Container::Tree(tree), &mine));
}

/// `AUTHOR-045`: a message of the file this reader opened, by a PeerID
/// nothing resolves, binds as not verified and to no user. Without the
/// history of that file it binds to nobody, as a shared document reads it. A write
/// past the history, by the file's own PeerID or another, takes the mark
/// away: it binds to nobody again, and is never verified.
#[test]
fn a_message_of_an_opened_file_binds_as_not_verified_and_to_no_one() {
    let file = doc(MALLORY);
    message(&file, user(1), "from the file");
    let reader = doc(BOB);
    sync(&file, &reader);
    let history = reader.oplog_vv();
    let none = Signers::default();
    let read = |history: Option<loro::VersionVector>| {
        Binder::new(&reader, Some(user(2)), &none, touched())
            .with_file_history(history)
            .bound(&Fields::new(message_at(&reader, 0)), &KEYS)
    };
    assert_eq!(
        read(None),
        super::Bound::Nobody,
        "a shared document hides it"
    );
    assert_eq!(read(Some(history.clone())), super::Bound::Unverified);
    assert_eq!(
        Binder::new(&reader, Some(user(2)), &none, touched())
            .with_file_history(Some(history.clone()))
            .author(&Fields::new(message_at(&reader, 0)), &KEYS),
        None,
        "a message of the file is no one's"
    );

    // The file's PeerID writes again after the file: the mark goes.
    let Some(loro::ValueOrContainer::Container(Container::Text(body))) =
        message_at(&file, 0).get("body")
    else {
        panic!("a text body");
    };
    assert!(body.insert(0, "later ").is_ok());
    file.commit();
    sync(&file, &reader);
    assert_eq!(read(Some(history.clone())), super::Bound::Nobody);

    // A later writer reuses the file's PeerID past its history. Its new
    // message, in a copy that holds the file, is not taken for the file's.
    let reused = doc(BOB);
    sync(&file, &reused);
    let forger = doc(MALLORY);
    sync(&reused, &forger);
    message(&forger, user(1), "forged under the file's peer");
    let shared = doc(BOB);
    sync(&forger, &shared);
    let bound = |at| {
        Binder::new(&shared, Some(user(2)), &none, touched())
            .with_file_history(Some(history.clone()))
            .bound(&Fields::new(message_at(&shared, at)), &KEYS)
    };
    assert_eq!(
        bound(1),
        super::Bound::Nobody,
        "a reused PeerID is no file's"
    );
    assert_eq!(bound(0), super::Bound::Nobody);

    // A vouched member's message keeps its verdict whatever the history.
    let alice = doc(ALICE);
    message(&alice, user(1), "signed");
    let held = doc(BOB);
    sync(&alice, &held);
    let signers = signers();
    assert_eq!(
        Binder::new(&held, Some(user(2)), &signers, touched())
            .with_file_history(Some(held.oplog_vv()))
            .bound(&Fields::new(message_at(&held, 0)), &KEYS),
        super::Bound::Verified(user(1))
    );
}
