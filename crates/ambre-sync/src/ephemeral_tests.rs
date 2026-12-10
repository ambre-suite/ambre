use super::*;

/// The session nonce of the one open these tests read.
const SESSION: FixedBytes<SessionNonce> = FixedBytes::from_array([7; 16]);

fn doc_state() -> SyncDocumentState {
    SyncDocumentState::new(
        Id::<Document>::mint(),
        DocumentKey::generate(),
        DocType::Prose,
        crate::Existence::LocalOnly,
    )
}

#[test]
fn monotonic_counter_accepted_replay_dropped() {
    let mut d = doc_state();
    let author = FixedBytes::from_array([1u8; 32]);
    assert!(d.accept_ephemeral_counter(&author, &SESSION, Seq::<Ephemerals>::new(1)));
    assert!(d.accept_ephemeral_counter(&author, &SESSION, Seq::<Ephemerals>::new(2)));
    // Replay / stale counters are dropped.
    assert!(!d.accept_ephemeral_counter(&author, &SESSION, Seq::<Ephemerals>::new(2)));
    assert!(!d.accept_ephemeral_counter(&author, &SESSION, Seq::<Ephemerals>::new(1)));
    // Forward progress resumes.
    assert!(d.accept_ephemeral_counter(&author, &SESSION, Seq::<Ephemerals>::new(3)));
}

/// `SYNC-287`, audit `P22`: Alice reopens the document, and her new
/// open counts from 1 again. A peer that stayed open takes it, and still
/// refuses a replay of her former open. Before the fix, the guard read
/// her key alone and dropped her samples until the new counter passed
/// the old one.
#[test]
fn a_reopened_author_counts_from_one_again() {
    let mut d = doc_state();
    let alice = FixedBytes::from_array([1u8; 32]);
    let reopened = FixedBytes::<SessionNonce>::from_array([8; 16]);
    assert!(d.accept_ephemeral_counter(&alice, &SESSION, Seq::<Ephemerals>::new(40)));
    assert!(d.accept_ephemeral_counter(&alice, &reopened, Seq::<Ephemerals>::new(1)));
    assert!(!d.accept_ephemeral_counter(&alice, &reopened, Seq::<Ephemerals>::new(1)));
    assert!(!d.accept_ephemeral_counter(&alice, &SESSION, Seq::<Ephemerals>::new(40)));
    assert!(d.accept_ephemeral_counter(&alice, &reopened, Seq::<Ephemerals>::new(2)));
}

#[test]
fn author_map_is_bounded() {
    let mut d = doc_state();
    // Insert well past the cap, each a distinct author.
    for i in 0..(u64::from(MAX_EPHEMERAL_REMOTE_AUTHORS.get()) + 100) {
        let mut author = [0u8; 32];
        author[..8].copy_from_slice(&i.to_le_bytes());
        let author = FixedBytes::from_array(author);
        assert!(d.accept_ephemeral_counter(&author, &SESSION, Seq::<Ephemerals>::new(1)));
    }
    assert!(d.ephemeral_remote_counters.len() <= MAX_EPHEMERAL_REMOTE_AUTHORS.get() as usize);
}

/// The signing key of author `i`, distinct for each `i`.
fn author(i: u64) -> FixedBytes<PublicKey> {
    let mut bytes = [0u8; 32];
    bytes[..8].copy_from_slice(&i.to_le_bytes());
    FixedBytes::from_array(bytes)
}

/// Below the cap, a new author evicts nobody: each author keeps the
/// baseline its replay is refused against.
#[test]
fn below_the_cap_each_author_keeps_its_counter() {
    let mut d = doc_state();
    assert!(d.accept_ephemeral_counter(&author(0), &SESSION, Seq::<Ephemerals>::new(1)));
    assert!(d.accept_ephemeral_counter(&author(1), &SESSION, Seq::<Ephemerals>::new(1)));
    assert!(!d.accept_ephemeral_counter(&author(0), &SESSION, Seq::<Ephemerals>::new(1)));
    assert!(!d.accept_ephemeral_counter(&author(1), &SESSION, Seq::<Ephemerals>::new(1)));
}

/// At the cap, a known author's next counter evicts nobody: only a new
/// author makes room.
#[test]
fn at_the_cap_a_known_author_evicts_nobody() {
    let mut d = doc_state();
    let cap = u64::from(MAX_EPHEMERAL_REMOTE_AUTHORS.get());
    for i in 0..cap {
        assert!(d.accept_ephemeral_counter(&author(i), &SESSION, Seq::<Ephemerals>::new(i + 1)));
    }
    assert!(d.accept_ephemeral_counter(
        &author(cap - 1),
        &SESSION,
        Seq::<Ephemerals>::new(cap + 1)
    ));
    assert!(
        !d.accept_ephemeral_counter(&author(0), &SESSION, Seq::<Ephemerals>::new(1)),
        "the least active author is still known"
    );
}

// -- Presence identity resolution (`sync`, "Presence identity") ------------

/// The signing key whose 32 bytes all read `byte`.
fn key(byte: u8) -> FixedBytes<PublicKey> {
    FixedBytes::from_array([byte; 32])
}

#[test]
fn author_resolves_to_the_member_behind_the_signing_key() {
    let mut d = doc_state();
    let alice = Id::<User>::mint();
    d.set_signing_keys([(key(7), alice)]);

    assert_eq!(d.resolve_ephemeral_author(&key(7)), Some(alice));
}

#[test]
fn unknown_author_key_is_not_resolved() {
    let mut d = doc_state();
    d.set_signing_keys([(key(7), Id::<User>::mint())]);

    // A non-member (or a document whose directory is not filled yet) must not
    // be attributed to anyone. The caller drops the sample rather than showing
    // a cursor under a guessed identity.
    assert_eq!(d.resolve_ephemeral_author(&key(9)), None);
    assert_eq!(doc_state().resolve_ephemeral_author(&key(7)), None);
}

#[test]
fn refreshing_the_directory_drops_revoked_members() {
    let mut d = doc_state();
    let revoked = Id::<User>::mint();
    let kept = Id::<User>::mint();
    d.set_signing_keys([(key(1), revoked), (key(2), kept)]);
    assert_eq!(d.resolve_ephemeral_author(&key(1)), Some(revoked));

    // A membership change replaces the directory wholesale, so a revoked
    // member stops resolving instead of lingering.
    d.set_signing_keys([(key(2), kept)]);
    assert_eq!(d.resolve_ephemeral_author(&key(1)), None);
    assert_eq!(d.resolve_ephemeral_author(&key(2)), Some(kept));
}
