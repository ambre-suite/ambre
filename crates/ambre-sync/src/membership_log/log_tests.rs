use super::*;
use ambre_core::{ExchangePublicKey, Seq};
use ambre_protocol::Elsewhere::Uncapped;
use ambre_protocol::LogPlaces;

/// One user of a test log: an identity and a signing key.
pub(crate) struct Person {
    pub id: Id<User>,
    pub key: SigningKey,
}

impl Person {
    pub(crate) fn new(seed: u8) -> Self {
        Self {
            id: Id::<User>::from_bytes([seed; 16]),
            key: SigningKey::from_bytes(&[seed; 32]),
        }
    }

    pub(crate) fn public(&self) -> FixedBytes<PublicKey> {
        FixedBytes::from_array(self.key.verifying_key().to_bytes())
    }

    /// The exchange key of this person, from the same seed.
    pub(crate) fn exchange(&self) -> FixedBytes<ExchangePublicKey> {
        let secret = x25519_dalek::StaticSecret::from(*self.key.as_bytes());
        FixedBytes::from_array(x25519_dalek::PublicKey::from(&secret).to_bytes())
    }

    /// The ML-DSA-65 key and the account keys of this person, as a call join names them
    /// (`CALL-169`). They derive from the Master Seed of the seed byte of this person, as a
    /// worker of that seed derives them ([`Person::seed`]).
    pub(crate) fn account(&self) -> (ambre_crypto::MlDsaKey, ambre_crypto::call::AccountKeys) {
        let seed = self.seed();
        let pq = seed.derive_mldsa_key();
        let keys = crate::call::account_keys(&seed, &pq);
        (pq, keys)
    }

    /// The Master Seed of the seed byte of this person.
    pub(crate) fn seed(&self) -> ambre_crypto::MasterSeed {
        ambre_crypto::MasterSeed::from_array([self.id.as_bytes()[0]; 32])
    }

    /// The digest of [`Person::account`] that a membership entry names (`SYNC-369`).
    pub(crate) fn keys_digest(&self) -> FixedBytes<ambre_core::MemberKeysDigest> {
        let (_, keys) = self.account();
        ambre_protocol::member_keys_digest(&keys.exchange, &keys.xwing, &keys.mldsa)
    }
}

/// As [`append`], with the digest of the real account keys of `member`, which a call join
/// names (`CALL-169`).
pub(crate) fn append_account(
    log: &mut Vec<MembershipEntry>,
    by: &Person,
    member: &Person,
    act: MembershipAct,
    role: Role,
) {
    let next = LogHead {
        position: place_after(log.len()),
        previous: log.last().and_then(digest),
    };
    let draft = Draft {
        document: DOC,
        member: member.id,
        member_key: member.public(),
        member_keys: member.keys_digest(),
        act,
        role,
        key: Some(FixedBytes::from_array([log.len() as u8; 16])),
        wrap: None,
    };
    log.push(sign(draft, next, by.id, &by.key).unwrap());
}

pub(crate) const DOC: Id<Document> = Id::<Document>::from_bytes([7; 16]);

/// Appends the entry `by` signs about `member` to `log`.
pub(crate) fn append(
    log: &mut Vec<MembershipEntry>,
    by: &Person,
    member: &Person,
    act: MembershipAct,
    role: Role,
) {
    let next = LogHead {
        position: place_after(log.len()),
        previous: log.last().and_then(digest),
    };
    let draft = Draft {
        document: DOC,
        member: member.id,
        member_key: member.public(),
        member_keys: crate::sharing::test_member_keys(&member.exchange()),
        wrap: None,
        act,
        role,
        key: Some(FixedBytes::from_array([log.len() as u8; 16])),
    };
    log.push(sign(draft, next, by.id, &by.key).unwrap());
}

/// A walked log whose owner, seed 99, invites each of `members` as an
/// editor. Each comes under the exchange key given beside it. The signing
/// key and the post-quantum keys are the ones a test derives from it. A
/// rotation reads those keys as the ones the log signs (`SYNC-198`,
/// `SYNC-369`).
pub(crate) fn signing(members: &[(Id<User>, FixedBytes<ExchangePublicKey>)]) -> Log {
    let owner = Person::new(99);
    let mut log = Vec::new();
    append(&mut log, &owner, &owner, MembershipAct::Create, Role::Owner);
    for (member, exchange) in members {
        let next = LogHead {
            position: place_after(log.len()),
            previous: log.last().and_then(digest),
        };
        // A key binds one member alone (audit `P58`).
        let draft = Draft {
            document: DOC,
            member: *member,
            member_key: crate::sharing::test_signing(exchange),
            member_keys: crate::sharing::test_member_keys(exchange),
            wrap: None,
            act: MembershipAct::Invite,
            role: Role::Editor,
            key: None,
        };
        log.push(sign(draft, next, owner.id, &owner.key).unwrap());
    }
    Log::walk(DOC, anchor(&log), &log, no_self_join)
}

/// A log Alice created, where she invited Bob as an editor.
pub(crate) fn created(alice: &Person, bob: &Person) -> Vec<MembershipEntry> {
    let mut log = Vec::new();
    append(&mut log, alice, alice, MembershipAct::Create, Role::Owner);
    append(&mut log, alice, bob, MembershipAct::Invite, Role::Editor);
    log
}

/// The bytes one entry signs, and its signature, as version 6 of the
/// entry writes them. The digest of keys, the digest of the wrap and the cap
/// are among them. A change of either breaks every log a relay stores.
#[test]
fn the_signed_bytes_and_the_signature_of_an_entry_stay_pinned() {
    let alice = Person::new(1);
    let log = created(&alice, &Person::new(2));
    let first = log.first().unwrap();
    let transcript = first.signed_bytes().unwrap();
    assert_eq!(
        hex::encode(transcript.as_bytes()),
        "616d6272652d6d656d626572736869702d656e7472792d763607070707070707\
         07070707070707070700010101010101010101010101010101018a88e3dd7409\
         f195fd52db2d3cba5d72ca6709bf1d94121bf3748801b40f6f5c3fbf78347036\
         c0af03dfb47f12f578734b6b0eba9374bc60a3f0945e32c9445a000001000000\
         0000000000000000000000000000000101010101010101010101010101010100"
    );
    assert_eq!(
        hex::encode(first.signature.as_slice()),
        "8c062504777ce38e21c66ae91eb1a57c4144290c45f0a76f58c92e47a2613bae\
         a07a8f6e21b94db71384b43b73535a2b28d96525b0b35e6ed6e420a4f74e4402"
    );
    assert!(signed_by(first, &alice.public()));
}

fn anchor(log: &[MembershipEntry]) -> Option<FixedBytes<EntryDigest>> {
    log.first().and_then(digest)
}

/// The walk of `log`, a log of [`DOC`] rooted at its own first entry.
pub(crate) fn walk(log: &[MembershipEntry]) -> Log {
    Log::walk(DOC, anchor(log), log, no_self_join)
}

/// `AUTHOR-030`: an anchored log grants the confirmation of a snapshot
/// to the keys it bound to a member, and to no other key. A log with no
/// anchor checks no confirmer.
#[test]
fn an_anchored_log_grants_confirmation_to_its_members_alone() {
    let (alice, bob, stranger) = (Person::new(1), Person::new(2), Person::new(9));
    let entries = created(&alice, &bob);
    let granted = Confirmers::of(&walk(&entries));
    // The author is a member who bound no one.
    let author = Person::new(5).public();
    assert!(granted.admits(&alice.public(), &author, None));
    assert!(granted.admits(&bob.public(), &author, None));
    assert!(!granted.admits(&stranger.public(), &author, None));
    let unanchored = Confirmers::of(&Log::walk(DOC, None, &entries, no_self_join));
    assert_eq!(unanchored, Confirmers::Unchecked);
}

/// `SYNC-282`, audit `P58`: an editor signs an invite of a third user
/// under the signing key of Alice. The walk stops at the entry, so
/// Alice's key stays bound to Alice, and an invite under a key of its
/// own still walks.
#[test]
fn a_key_bound_to_one_member_binds_no_other() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let entries = created(&alice, &bob);
    let mut stolen = entries.clone();
    let next = LogHead {
        position: place_after(stolen.len()),
        previous: stolen.last().and_then(digest),
    };
    let draft = Draft {
        document: DOC,
        member: carol.id,
        member_key: alice.public(),
        member_keys: crate::sharing::test_member_keys(&(FixedBytes::from_array([3; 32]))),
        wrap: None,
        act: MembershipAct::Invite,
        role: Role::Viewer,
        key: None,
    };
    stolen.push(sign(draft, next, bob.id, &bob.key).unwrap());
    let log = walk(&stolen);
    assert_eq!(
        log.walked_head(),
        walk(&entries).walked_head(),
        "the walk stops"
    );
    assert!(log.binds_elsewhere(carol.id, &alice.public()));
    assert!(!log.binds_elsewhere(alice.id, &alice.public()));
    let mut honest = entries;
    append(
        &mut honest,
        &bob,
        &carol,
        MembershipAct::Invite,
        Role::Viewer,
    );
    assert_ne!(
        walk(&honest).walked_head(),
        log.walked_head(),
        "carol's own key walks"
    );
}

/// `AUTHOR-034`, audit `W203`: Mallory, an editor, invites a second
/// account of hers. Its key confirms no snapshot Mallory authored, and
/// still confirms one Alice authored.
#[test]
fn a_confirmer_the_author_bound_does_not_count_for_that_author() {
    let (alice, bob, mallory, guest) = (
        Person::new(1),
        Person::new(2),
        Person::new(3),
        Person::new(4),
    );
    let mut entries = created(&alice, &bob);
    append(
        &mut entries,
        &alice,
        &mallory,
        MembershipAct::Invite,
        Role::Editor,
    );
    append(
        &mut entries,
        &mallory,
        &guest,
        MembershipAct::Invite,
        Role::Viewer,
    );
    let granted = Confirmers::of(&walk(&entries));
    assert!(!granted.admits(&guest.public(), &mallory.public(), None));
    assert!(granted.admits(&guest.public(), &alice.public(), None));
    assert!(granted.admits(&bob.public(), &mallory.public(), None));
}

/// `AUTHOR-041`, audit `W607`: Mallory, an editor, invites a second account
/// M2, which invites a third, M3. No pair along that chain counts for the
/// other, in either direction. Bob, whom the owner invited, counts for each.
#[test]
fn no_pair_along_a_chain_of_bindings_confirms_for_the_other() {
    let (alice, bob, mallory, m2, m3) = (
        Person::new(1),
        Person::new(2),
        Person::new(3),
        Person::new(4),
        Person::new(5),
    );
    let mut entries = created(&alice, &bob);
    append(
        &mut entries,
        &alice,
        &mallory,
        MembershipAct::Invite,
        Role::Editor,
    );
    append(
        &mut entries,
        &mallory,
        &m2,
        MembershipAct::Invite,
        Role::Editor,
    );
    append(&mut entries, &m2, &m3, MembershipAct::Invite, Role::Editor);
    let granted = Confirmers::of(&walk(&entries));
    for (confirmer, author) in [
        (&mallory, &m2),
        (&mallory, &m3),
        (&m2, &m3),
        (&m2, &mallory),
        (&m3, &mallory),
        (&m3, &m2),
    ] {
        assert!(
            !granted.admits(&confirmer.public(), &author.public(), None),
            "a chain of bindings joins the pair"
        );
    }
    for author in [&mallory, &m2, &m3] {
        assert!(granted.admits(&bob.public(), &author.public(), None));
    }
    assert!(granted.admits(&m3.public(), &bob.public(), None));
}

/// Holds `AUTHOR-041` once the first owner is gone. Alice invites Bob and
/// Carol as editors and names Dan an owner. Then she leaves, Dan demotes her,
/// or she demotes herself. Bob counts for Carol in each case.
///
/// The demotion Dan signed stands for Alice, and for Eve whom she invites
/// after it. The one Alice signed herself roots neither. No role change makes
/// Dan the one who bound Alice, so her guests count for his snapshot.
#[test]
fn the_members_a_past_owner_invited_still_confirm_for_each_other() {
    let [alice, bob, carol, dan, eve] = [1, 2, 3, 4, 5].map(Person::new);
    let mut named = created(&alice, &bob);
    append(
        &mut named,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Editor,
    );
    append(
        &mut named,
        &alice,
        &dan,
        MembershipAct::Invite,
        Role::Editor,
    );
    append(
        &mut named,
        &alice,
        &dan,
        MembershipAct::ChangeRole,
        Role::Owner,
    );
    let mut left = named.clone();
    append(
        &mut left,
        &alice,
        &alice,
        MembershipAct::Revoke,
        Role::Owner,
    );
    let demoted_by = |by: &Person| {
        let mut log = named.clone();
        append(
            &mut log,
            by,
            &alice,
            MembershipAct::ChangeRole,
            Role::Editor,
        );
        append(&mut log, &alice, &eve, MembershipAct::Invite, Role::Editor);
        log
    };
    let by_dan = demoted_by(&dan);
    let by_herself = demoted_by(&alice);
    let counts = |log: &[MembershipEntry], confirmer: &Person, author: &Person| {
        let walked = walk(log);
        assert_eq!(walked.walked_head().position, place_after(log.len()));
        Confirmers::of(&walked).admits(&confirmer.public(), &author.public(), None)
    };
    for log in [&left, &by_dan, &by_herself] {
        assert!(counts(log, &bob, &carol));
        // She bound him herself, so the pair joins as before.
        assert!(!counts(log, &bob, &alice));
    }
    assert!(counts(&by_dan, &eve, &carol));
    assert!(!counts(&by_herself, &eve, &carol));
    // Dan loses the role in his turn, to Bob, who then leaves.
    let mut after = by_dan.clone();
    append(
        &mut after,
        &dan,
        &bob,
        MembershipAct::ChangeRole,
        Role::Owner,
    );
    append(
        &mut after,
        &bob,
        &dan,
        MembershipAct::ChangeRole,
        Role::Editor,
    );
    append(&mut after, &bob, &bob, MembershipAct::Revoke, Role::Owner);
    assert!(counts(&after, &eve, &carol));
    assert!(counts(&after, &carol, &dan), "a demotion binds nobody");
    assert!(!counts(&after, &eve, &dan), "her only root is the author");
}

/// `AUTHOR-036`, the owner's ruling of 2026-11-19: Alice, the owner,
/// invited Bob, and Bob's key confirms a snapshot Alice authored. An
/// owner demoted to editor loses the exemption.
#[test]
fn an_owner_counts_the_confirmers_the_owner_invited() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let mut entries = created(&alice, &bob);
    append(
        &mut entries,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Owner,
    );
    assert!(Confirmers::of(&walk(&entries)).admits(&bob.public(), &alice.public(), None));
    append(
        &mut entries,
        &carol,
        &alice,
        MembershipAct::ChangeRole,
        Role::Editor,
    );
    let demoted = Confirmers::of(&walk(&entries));
    assert_eq!(walk(&entries).walked_head().position, place_after(4));
    assert!(
        !demoted.admits(&bob.public(), &alice.public(), None),
        "Alice, an editor now, bound Bob"
    );
    assert!(demoted.admits(&bob.public(), &carol.public(), None));
}

/// `AUTHOR-035`: a member the log removed confirms no snapshot, whoever
/// authored it. A member still present does.
#[test]
fn a_removed_member_confirms_nothing() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let mut entries = created(&alice, &bob);
    append(
        &mut entries,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Editor,
    );
    append(
        &mut entries,
        &alice,
        &bob,
        MembershipAct::Revoke,
        Role::Editor,
    );
    let log = walk(&entries);
    assert_eq!(
        log.walked_head().position,
        place_after(4),
        "the revoke walks"
    );
    let granted = Confirmers::of(&log);
    assert!(!granted.admits(&bob.public(), &carol.public(), None));
    assert!(granted.admits(&carol.public(), &alice.public(), None));
}

/// A present space writer signs a key link of a channel at each head the
/// walk passes through, at no head past the walk. The empty head before
/// the first entry counts as one.
#[test]
fn a_space_writer_signs_a_link_at_each_head_of_the_walk() {
    let (alice, bob, governor) = (Person::new(1), Person::new(2), Person::new(9));
    let entries = created(&alice, &bob);
    let mut word = SpaceWord::default();
    word.writers.insert(governor.public());
    word.writing.insert(governor.public());
    let rule = LogRule {
        space: Some(word),
        ..LogRule::document()
    };
    let log = Log::walk_under(DOC, anchor(&entries), &entries, &rule);
    let signers = log.link_signers();
    assert!(signers.signs(&governor.public(), LogHead::EMPTY));
    assert!(signers.signs(&governor.public(), log.next()));
    let past = LogHead {
        position: log.next().position.next(),
        previous: log.next().previous,
    };
    assert!(!signers.signs(&governor.public(), past));
    assert!(!signers.signs(&bob.public(), LogHead::EMPTY));
    assert_eq!(
        signers.standing(&governor.public()),
        LinkStanding::InForce,
        "his stretch is open"
    );
}

/// Holds `SYNC-103`: a row counts as verified only when valid entries
/// link it to the first. A log rooted elsewhere, or one whose link is
/// broken, leaves every row past the break unverified.
#[test]
fn a_row_is_verified_only_through_a_chain_to_the_first_entry() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let mut log = created(&alice, &bob);
    append(&mut log, &bob, &carol, MembershipAct::Invite, Role::Viewer);
    let view = walk(&log);
    for member in [alice.id, bob.id, carol.id] {
        assert_eq!(view.standing(member).0, MemberStanding::Verified);
    }
    // Rooted at a creator the relay made: the anchor does not match.
    let mallory = Person::new(9);
    let forged = created(&mallory, &bob);
    let view = Log::walk(DOC, anchor(&log), &forged, no_self_join);
    assert_eq!(view.standing(bob.id).0, MemberStanding::Unverified);
    // An entry whose previous digest is not the one before it.
    let mut broken = log.clone();
    if let Some(entry) = broken.get_mut(2) {
        entry.previous = Some(FixedBytes::from_array([0; 32]));
    }
    let view = walk(&broken);
    assert_eq!(view.standing(bob.id).0, MemberStanding::Verified);
    assert_eq!(view.standing(carol.id).0, MemberStanding::Unverified);
    // No anchor at all: nothing verifies.
    let view = Log::walk(DOC, None, &log, no_self_join);
    assert_eq!(view.standing(alice.id).0, MemberStanding::Unverified);
}

/// Appends the entry `by` signs over `draft`, at the next place of `log`.
fn append_draft(log: &mut Vec<MembershipEntry>, by: &Person, draft: Draft) {
    let next = LogHead {
        position: place_after(log.len()),
        previous: log.last().and_then(digest),
    };
    log.push(sign(draft, next, by.id, &by.key).unwrap());
}

/// The draft of `act` about `member` at `role`, in the test document.
fn draft(member: &Person, act: MembershipAct, role: Role) -> Draft {
    Draft {
        document: DOC,
        member: member.id,
        member_key: member.public(),
        member_keys: crate::sharing::test_member_keys(&member.exchange()),
        wrap: None,
        act,
        role,
        key: Some(FixedBytes::from_array([0; 16])),
    }
}

/// Holds `SYNC-103` at the first entry: only an owner creating the log
/// for themselves, under their own key, roots it. Any other first entry
/// verifies nothing, its own member included.
#[test]
fn only_an_owner_creating_for_themselves_roots_the_log() {
    let (alice, bob) = (Person::new(1), Person::new(2));
    let firsts = [
        // Not a creation.
        draft(&alice, MembershipAct::Invite, Role::Owner),
        // Below the owning role.
        draft(&alice, MembershipAct::Create, Role::Editor),
        // For another member.
        draft(&bob, MembershipAct::Create, Role::Owner),
        // Under a key that is not the creator's.
        Draft {
            member_key: bob.public(),
            ..draft(&alice, MembershipAct::Create, Role::Owner)
        },
    ];
    for first in firsts {
        let mut log = Vec::new();
        append_draft(&mut log, &alice, first);
        let view = walk(&log);
        for member in [alice.id, bob.id] {
            assert_eq!(view.standing(member).0, MemberStanding::Unverified);
        }
    }
}

/// Holds `SYNC-376` at the walk. A creation commits to no copy. The seal
/// after it commits to the creator's own copy of the key the creation names.
/// A seal of another key, or under keys the creation did not bind, ends the
/// chain and commits to nothing.
#[test]
fn a_seal_commits_to_the_creators_own_copy_and_nothing_else() {
    let (alice, bob) = (Person::new(1), Person::new(2));
    let wrap = FixedBytes::from_array([0x5e; 32]);
    let seal = |draft: Draft| Draft {
        wrap: Some(wrap),
        ..draft
    };
    let mut log = Vec::new();
    append_draft(
        &mut log,
        &alice,
        draft(&alice, MembershipAct::Create, Role::Owner),
    );
    assert!(
        walk(&log).copies().is_empty(),
        "a creation commits to no copy"
    );
    append_draft(
        &mut log,
        &alice,
        seal(draft(&alice, MembershipAct::Seal, Role::Owner)),
    );
    let view = walk(&log);
    assert_eq!(
        view.copies(),
        [crate::membership_log::CommittedCopy {
            member: alice.id,
            key: FixedBytes::from_array([0; 16]),
            wrap,
        }]
    );
    assert_eq!(
        view.standing(alice.id),
        (MemberStanding::Verified, Some(Role::Owner))
    );

    let broken = [
        // Of another key than the creation names.
        Draft {
            key: Some(FixedBytes::from_array([1; 16])),
            ..seal(draft(&alice, MembershipAct::Seal, Role::Owner))
        },
        // Under keys the creation did not bind.
        Draft {
            member_keys: crate::sharing::test_member_keys(&bob.exchange()),
            ..seal(draft(&alice, MembershipAct::Seal, Role::Owner))
        },
    ];
    for broken in broken {
        let mut log = Vec::new();
        append_draft(
            &mut log,
            &alice,
            draft(&alice, MembershipAct::Create, Role::Owner),
        );
        append_draft(&mut log, &alice, broken);
        append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
        let view = walk(&log);
        assert!(view.copies().is_empty());
        assert_eq!(view.standing(bob.id).0, MemberStanding::Unverified);
    }
}

/// Holds `SYNC-103` past the first entry: an entry signed for another
/// document ends the chain, even at the right place and link.
#[test]
fn an_entry_signed_for_another_document_ends_the_chain() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let mut log = created(&alice, &bob);
    append_draft(
        &mut log,
        &alice,
        Draft {
            document: Id::<Document>::from_bytes([8; 16]),
            ..draft(&carol, MembershipAct::Invite, Role::Viewer)
        },
    );
    assert_eq!(walk(&log).standing(carol.id).0, MemberStanding::Unverified);
}

/// Holds `SYNC-108` at the walk. An editor touches no member above their
/// own rank. An owner revokes no one who is not a member. Each such entry
/// ends the chain.
#[test]
fn an_entry_beyond_its_authors_standing_ends_the_chain() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let mut log = created(&alice, &bob);
    append(&mut log, &bob, &alice, MembershipAct::Invite, Role::Viewer);
    assert_eq!(
        walk(&log).standing(alice.id),
        (MemberStanding::Verified, Some(Role::Owner)),
        "the owner keeps the owning role"
    );
    let mut log = created(&alice, &bob);
    append(
        &mut log,
        &alice,
        &carol,
        MembershipAct::Revoke,
        Role::Viewer,
    );
    append(
        &mut log,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Viewer,
    );
    assert_eq!(walk(&log).standing(carol.id).0, MemberStanding::Unverified);
}

/// Holds `SYNC-106` for a public channel: a member joins alone at no role
/// above editor.
#[test]
fn a_public_channel_admits_a_self_join_up_to_editor() {
    let dave = Person::new(4);
    let joins = |role| public_channel_self_join(&draft_entry(&dave, role));
    assert!(joins(Role::Viewer));
    assert!(joins(Role::Editor));
    assert!(!joins(Role::Owner));
    assert!(!joins(Role::Admin));
}

/// The self-join `member` signs at `role`, as the first entry of a log.
fn draft_entry(member: &Person, role: Role) -> MembershipEntry {
    let mut log = Vec::new();
    append_draft(
        &mut log,
        member,
        draft(member, MembershipAct::SelfJoin, role),
    );
    log.remove(0)
}

/// Holds `SYNC-108` at the walk. An entry another key signed, or that the
/// author's rank does not allow, ends the chain. The row it would add is
/// then unverified.
#[test]
fn an_entry_its_author_did_not_sign_or_may_not_make_verifies_nothing() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let mut log = created(&alice, &bob);
    append(&mut log, &bob, &carol, MembershipAct::Invite, Role::Viewer);
    if let Some(entry) = log.get_mut(2) {
        entry.author = alice.id;
    }
    assert_eq!(walk(&log).standing(carol.id).0, MemberStanding::Unverified);

    // An editor may not grant the owning role.
    let mut log = created(&alice, &bob);
    append(&mut log, &bob, &carol, MembershipAct::Invite, Role::Owner);
    assert_eq!(walk(&log).standing(carol.id).0, MemberStanding::Unverified);

    // A viewer may not invite at all.
    let mut log = Vec::new();
    append(&mut log, &alice, &alice, MembershipAct::Create, Role::Owner);
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Viewer);
    append(&mut log, &bob, &carol, MembershipAct::Invite, Role::Viewer);
    assert_eq!(walk(&log).standing(carol.id).0, MemberStanding::Unverified);
}

/// Holds `SYNC-106`: an entry a member signs to add themselves counts only
/// under a rule of the owning application. Documents have none.
#[test]
fn a_self_join_counts_only_under_the_applications_rule() {
    let (alice, bob, dave) = (Person::new(1), Person::new(2), Person::new(4));
    let mut log = created(&alice, &bob);
    append(
        &mut log,
        &dave,
        &dave,
        MembershipAct::SelfJoin,
        Role::Viewer,
    );
    assert_eq!(walk(&log).standing(dave.id).0, MemberStanding::Unverified);
    let view = Log::walk(DOC, anchor(&log), &log, |_| true);
    assert_eq!(view.standing(dave.id).0, MemberStanding::Verified);
}

/// Holds `SYNC-200` in the log. A creation and an invite name their key,
/// as their authors write. A self-join and a reader's own departure name
/// none, and neither does an unanchored log.
#[test]
fn only_a_writers_entry_names_a_key() {
    let (alice, bob, carol, dave) = (
        Person::new(1),
        Person::new(2),
        Person::new(3),
        Person::new(4),
    );
    let mut log = created(&alice, &bob);
    append(&mut log, &bob, &carol, MembershipAct::Invite, Role::Viewer);
    append(
        &mut log,
        &dave,
        &dave,
        MembershipAct::SelfJoin,
        Role::Viewer,
    );
    append(
        &mut log,
        &carol,
        &carol,
        MembershipAct::Revoke,
        Role::Viewer,
    );
    let view = Log::walk(DOC, anchor(&log), &log, |_| true);
    assert_eq!(view.standing(carol.id).0, MemberStanding::Revoked);
    let named: HashSet<_> = [0u8, 1, 2]
        .into_iter()
        .map(|n| FixedBytes::<KeyId>::from_array([n; 16]))
        .collect();
    let walked: Option<HashSet<_>> = view
        .named_at()
        .map(|named| named.iter().map(|n| n.key).collect());
    assert_eq!(walked, Some(named));
    assert_eq!(Log::walk(DOC, None, &log, |_| true).named_at(), None);
}

/// The owner leaves last and the log holds no member. A newcomer's
/// self-join then extends it and counts, where the application allows
/// one.
#[test]
fn a_log_its_last_member_left_admits_the_next_self_join() {
    let (alice, dave) = (Person::new(1), Person::new(4));
    let mut log = Vec::new();
    append(&mut log, &alice, &alice, MembershipAct::Create, Role::Owner);
    append(&mut log, &alice, &alice, MembershipAct::Revoke, Role::Owner);
    append(
        &mut log,
        &dave,
        &dave,
        MembershipAct::SelfJoin,
        Role::Editor,
    );
    let view = Log::walk(DOC, anchor(&log), &log, |_| true);
    assert_eq!(
        view.standing(dave.id),
        (MemberStanding::Verified, Some(Role::Editor))
    );
    assert_eq!(view.standing(alice.id).0, MemberStanding::Revoked);
}

/// Holds `SYNC-109`: an invite served again after a revoke of the same
/// member changes nothing. Appended at the end, it does not link, and the
/// member stays revoked.
#[test]
fn an_invite_replayed_after_a_revoke_leaves_the_member_revoked() {
    let (alice, bob) = (Person::new(1), Person::new(2));
    let mut log = created(&alice, &bob);
    append(&mut log, &alice, &bob, MembershipAct::Revoke, Role::Editor);
    assert_eq!(walk(&log).standing(bob.id), (MemberStanding::Revoked, None));
    let replayed = log.get(1).cloned().unwrap();
    log.push(replayed);
    assert_eq!(walk(&log).standing(bob.id), (MemberStanding::Revoked, None));
    // A member who leaves signs their own revoke.
    let mut log = created(&alice, &bob);
    append(&mut log, &bob, &bob, MembershipAct::Revoke, Role::Editor);
    assert_eq!(walk(&log).standing(bob.id).0, MemberStanding::Revoked);
}

/// Holds `SYNC-197` at the walk. The digest of the keys a member holds, the
/// exchange key among them, is the one the entry that added them signs.
/// A role change keeps it, a revoke drops it, and an entry with a swapped
/// digest no longer checks.
#[test]
fn the_exchange_key_is_the_one_the_adding_entry_signs() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let digest = |p: &Person| Some(crate::sharing::test_member_keys(&p.exchange()));
    let mut log = created(&alice, &bob);
    let view = walk(&log);
    assert_eq!(view.present_keys_digest(alice.id), digest(&alice));
    assert_eq!(view.present_keys_digest(bob.id), digest(&bob));
    assert_eq!(
        view.present_keys_digest(carol.id),
        None,
        "a member never added"
    );
    append_draft(
        &mut log,
        &alice,
        Draft {
            member_keys: crate::sharing::test_member_keys(&carol.exchange()),
            wrap: None,
            ..draft(&bob, MembershipAct::ChangeRole, Role::Viewer)
        },
    );
    assert_eq!(walk(&log).present_keys_digest(bob.id), digest(&bob));
    append(&mut log, &alice, &bob, MembershipAct::Revoke, Role::Viewer);
    assert_eq!(walk(&log).present_keys_digest(bob.id), None);
    // The digest is under the signature: swapping it ends the chain there.
    let mut swapped = created(&alice, &bob);
    if let Some(entry) = swapped.get_mut(1) {
        entry.member_keys = crate::sharing::test_member_keys(&carol.exchange());
    }
    assert_eq!(walk(&swapped).present_keys_digest(bob.id), None);
}

/// `SYNC-373` at the walk: a present owner removes a catalogue entry. An
/// owner the log revoked, an editor and a viewer do not.
#[test]
fn only_a_present_owner_holds_a_removal_key() {
    let (alice, bob, carol, dave) = (
        Person::new(1),
        Person::new(2),
        Person::new(3),
        Person::new(4),
    );
    let mut log = created(&alice, &bob);
    append(&mut log, &alice, &carol, MembershipAct::Invite, Role::Owner);
    append(&mut log, &alice, &dave, MembershipAct::Invite, Role::Viewer);
    let both = HashSet::from([alice.public(), carol.public()]);
    assert_eq!(walk(&log).removal_keys(), both, "two owners");
    revoke_capped(&mut log, &alice, &carol, 0);
    let one = HashSet::from([alice.public()]);
    assert_eq!(walk(&log).removal_keys(), one, "a revoked owner");
}

/// The entry `by` signs revoking `member`, capped at `cap`.
pub(crate) fn revoke_capped(
    log: &mut Vec<MembershipEntry>,
    by: &Person,
    member: &Person,
    cap: u64,
) {
    let next = LogHead {
        position: place_after(log.len()),
        previous: log.last().and_then(digest),
    };
    let draft = Draft {
        document: DOC,
        member: member.id,
        member_key: member.public(),
        member_keys: crate::sharing::test_member_keys(&member.exchange()),
        wrap: None,
        act: MembershipAct::Revoke,
        role: Role::Editor,
        key: Some(FixedBytes::from_array([log.len() as u8; 16])),
    };
    let cap = Some(Seq::<DeltaAuthor>::new(cap));
    log.push(sign_capped(draft, cap, next, by.id, &by.key).unwrap());
}

/// The entry by which `by` removes `member`, with `marks`, after `log`.
pub(crate) fn revoke_marked(
    log: &[MembershipEntry],
    by: &Person,
    member: &Person,
    marks: Marks,
) -> Vec<MembershipEntry> {
    let next = LogHead {
        position: place_after(log.len()),
        previous: log.last().and_then(digest),
    };
    let draft = draft(member, MembershipAct::Revoke, Role::Editor);
    sign_channel_capped(draft, marks, next, by.id, &by.key).unwrap()
}

/// Holds `SYNC-401` at the walk. The removal of Bob names one snapshot of a
/// document as standing. His word counts for that digest in that document, as
/// its author and as its confirmer, and for nothing else. A demoted owner who
/// left keeps no owner's word, and one who left as owner does. A later invite
/// takes no name away.
#[test]
fn a_removal_names_the_snapshots_of_its_member_that_stand() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let segment = Id::<Document>::from_bytes([0xd0; 16]);
    let blob = |byte: u8| FixedBytes::<SnapshotDigest>::from_array([byte; 32]);
    let name = |document, byte| ambre_protocol::StandingSnapshot {
        document,
        blob: blob(byte),
    };
    let marks = || Marks {
        standing: vec![name(DOC, 7), name(segment, 8)],
        ..Marks::default()
    };
    let mut log = created(&alice, &bob);
    append(
        &mut log,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Editor,
    );
    let before = log.clone();
    for by in [&alice, &bob] {
        let mut log = before.clone();
        log.extend(revoke_marked(&log, by, &bob, marks()));
        let walked = walk(&log);
        assert_eq!(walked.walked_head().position, place_after(log.len()));
        for (document, named) in [(DOC, 7), (segment, 8)] {
            let writers = Writers::of_in(&walked, document);
            let confirmers = Confirmers::of_in(&walked, document);
            for byte in [7, 8, 9] {
                let stands = byte == named;
                assert_eq!(writers.names_standing(&bob.public(), &blob(byte)), stands);
                assert!(!writers.names_standing(&carol.public(), &blob(byte)));
                let counts = |confirmer: &Person, author: &Person| {
                    confirmers.admits(&confirmer.public(), &author.public(), Some(&blob(byte)))
                };
                assert_eq!(counts(&bob, &alice), stands);
                assert_eq!(counts(&bob, &carol), stands);
            }
            assert!(
                !confirmers.admits(&bob.public(), &alice.public(), None),
                "no digest served"
            );
        }
        append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
        let back = Writers::of(&walk(&log));
        assert!(back.names_standing(&bob.public(), &blob(7)));
    }

    // Bob invited Dave. Dave's word counts for Bob's snapshot only while Bob
    // is an owner (`AUTHOR-036`), and his departure keeps what he was.
    let dave = Person::new(4);
    for role in [Role::Owner, Role::Editor] {
        let mut log = created(&alice, &bob);
        append(&mut log, &alice, &bob, MembershipAct::ChangeRole, role);
        append(&mut log, &bob, &dave, MembershipAct::Invite, Role::Editor);
        let counts = |log: &[MembershipEntry]| {
            Confirmers::of(&walk(log)).admits(&dave.public(), &bob.public(), Some(&blob(7)))
        };
        let owner = role == Role::Owner;
        assert_eq!(counts(&log), owner, "{role:?} before");
        let mut unnamed = log.clone();
        unnamed.extend(revoke_marked(&log, &bob, &bob, Marks::default()));
        assert!(!counts(&unnamed), "{role:?} with no name");
        log.extend(revoke_marked(&log, &bob, &bob, marks()));
        assert_eq!(counts(&log), owner, "{role:?} after");
    }
}

/// Holds `SYNC-401` past one entry. Twenty names take three entries, and each
/// one counts. A continuation that names a snapshot for another member stops
/// the walk.
#[test]
fn a_run_of_continuations_names_every_standing_snapshot() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let blob = |byte: u8| FixedBytes::<SnapshotDigest>::from_array([byte; 32]);
    let marks = |names: std::ops::Range<u8>| Marks {
        standing: names
            .rev()
            .map(|byte| ambre_protocol::StandingSnapshot {
                document: DOC,
                blob: blob(byte),
            })
            .collect(),
        ..Marks::default()
    };
    let mut log = created(&alice, &bob);
    append(
        &mut log,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Editor,
    );
    let run = revoke_marked(&log, &alice, &bob, marks(0..20));
    assert_eq!(run.len(), 3, "8, 8, then 4 names");
    log.extend(run);
    let walked = walk(&log);
    assert_eq!(walked.walked_head().position, place_after(log.len()));
    let writers = Writers::of(&walked);
    assert!((0..20).all(|byte| writers.names_standing(&bob.public(), &blob(byte))));
    let more = revoke_marked(&log, &alice, &bob, marks(30..31));
    let mut forged = log.clone();
    forged.extend(more.into_iter().map(|mut entry| {
        entry.member = carol.id;
        entry
    }));
    assert_eq!(walk(&forged).walked_head().position, place_after(log.len()));
}

/// Holds `SYNC-300` at the walk. A revoke another member signed caps the
/// key it ends. A delta of it at the cap counts and one past it does not.
/// A snapshot of it counts nowhere. A later invite lifts the cap.
#[test]
fn a_revoke_caps_the_clock_of_the_writer_it_ends() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let mut log = created(&alice, &bob);
    append(
        &mut log,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Editor,
    );
    revoke_capped(&mut log, &alice, &bob, 4);
    let writers = Writers::of(&walk(&log));
    let at = Seq::<DeltaAuthor>::new;
    let head = walk(&log).walked_head();
    assert!(
        writers.admits_delta(&bob.public(), at(4), head),
        "at the cap"
    );
    assert!(
        !writers.admits_delta(&bob.public(), at(5), head),
        "past the cap"
    );
    assert!(!writers.admits_snapshot(&bob.public()));
    assert!(
        writers.admits_delta(&alice.public(), at(99), head),
        "no cap on Alice"
    );
    assert!(writers.admits_snapshot(&alice.public()));

    // Bob is invited back: his deltas count again from the invite on.
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    let back = Writers::of(&walk(&log));
    let head = walk(&log).walked_head();
    assert!(back.admits_delta(&bob.public(), at(9), head));
    assert_eq!(back.cap(&bob.public()), None);
}

/// Holds `SYNC-328` at the walk. Alice signs a change of Bob's role
/// that carries a cap, which no client posts, then gives him his
/// writing role back. The capped entry is malformed: the walk stops
/// before it and takes nothing after it. The same two changes with no
/// cap walk whole.
#[test]
fn a_cap_on_another_act_stops_the_walk() {
    let (alice, bob) = (Person::new(1), Person::new(2));
    let mut log = created(&alice, &bob);
    let before = log.len();
    let next = LogHead {
        position: place_after(log.len()),
        previous: log.last().and_then(digest),
    };
    let draft = Draft {
        document: DOC,
        member: bob.id,
        member_key: bob.public(),
        member_keys: crate::sharing::test_member_keys(&bob.exchange()),
        wrap: None,
        act: MembershipAct::ChangeRole,
        role: Role::Viewer,
        key: None,
    };
    let cap = Some(Seq::<DeltaAuthor>::new(2));
    log.push(sign_capped(draft, cap, next, alice.id, &alice.key).unwrap());
    let back = |log: &mut Vec<MembershipEntry>| {
        append(log, &alice, &bob, MembershipAct::ChangeRole, Role::Editor);
    };
    back(&mut log);
    assert_eq!(walk(&log).walked_head().position, place_after(before));

    let mut uncapped = created(&alice, &bob);
    append(
        &mut uncapped,
        &alice,
        &bob,
        MembershipAct::ChangeRole,
        Role::Viewer,
    );
    back(&mut uncapped);
    let walked = walk(&uncapped);
    assert_eq!(walked.walked_head().position, place_after(uncapped.len()));
}

/// Holds `SYNC-306` at the walk. Carol leaves on her own and names her
/// last clock, 3, under her signature. A delta of hers at or below it
/// counts, one past it does not, and her snapshot stands nowhere. A cap
/// rewritten in transit breaks her signature, so the walk stops before
/// the departure. A later invite readmits her from its own entry alone,
/// as it readmits a revoked writer.
#[test]
fn a_departure_caps_the_clock_of_its_leaver() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let at = Seq::<DeltaAuthor>::new;
    let mut log = created(&alice, &bob);
    append(
        &mut log,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Editor,
    );
    let next = LogHead {
        position: place_after(log.len()),
        previous: log.last().and_then(digest),
    };
    let draft = Draft {
        document: DOC,
        member: carol.id,
        member_key: carol.public(),
        member_keys: crate::sharing::test_member_keys(&carol.exchange()),
        wrap: None,
        act: MembershipAct::Revoke,
        role: Role::Editor,
        key: None,
    };
    log.push(sign_capped(draft, Some(at(3)), next, carol.id, &carol.key).unwrap());
    let walked = walk(&log);
    assert_eq!(walked.departed_at(), Some(next.position), "a departure");
    let left = walked.walked_head();
    let writers = Writers::of(&walked);
    assert!(
        writers.admits_delta(&carol.public(), at(3), left),
        "at the cap"
    );
    assert!(
        writers.admits_delta(&carol.public(), at(1), LogHead::EMPTY),
        "under the cap"
    );
    assert!(
        !writers.admits_delta(&carol.public(), at(4), left),
        "past the cap"
    );
    assert!(!writers.admits_snapshot(&carol.public()));
    assert_eq!(writers.cap(&carol.public()), Some(at(3)));
    assert!(
        writers.admits_delta(&bob.public(), at(99), left),
        "the departure caps its leaver alone"
    );

    // The relay raises the cap of the departure: the signature fails.
    let mut raised = log.clone();
    if let Some(entry) = raised.last_mut() {
        entry.cap = Some(at(99));
    }
    assert_eq!(
        walk(&raised).walked_head(),
        next,
        "the walk stops before it"
    );

    // Carol is invited back: only a write past the invite counts.
    append(
        &mut log,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Editor,
    );
    let back = walk(&log).walked_head();
    let writers = Writers::of(&walk(&log));
    assert!(writers.readmits(&carol.public(), at(3), LogHead::EMPTY));
    assert!(!writers.readmits(&carol.public(), at(4), left));
    assert!(writers.admits_delta(&carol.public(), at(4), back));
    assert!(!writers.admits_delta(&carol.public(), at(4), left));
    assert!(!writers.admits_snapshot(&carol.public()));
}

/// Holds `SYNC-311` at the walk. A revoke on the log of a channel's
/// `meta` caps Bob in the `meta` and in each document it names, each at
/// its own clock. A later invite readmits him in each document past its
/// own cap alone. A document cap on another act, or one naming the
/// document of the log, stops the walk, and a raised one breaks the
/// signature.
#[test]
fn a_channel_revoke_caps_each_document_at_its_own_clock() {
    let (alice, bob) = (Person::new(1), Person::new(2));
    let at = Seq::<DeltaAuthor>::new;
    let (segment, thread) = (
        Id::<Document>::from_bytes([0xd0; 16]),
        Id::<Document>::from_bytes([0x10; 16]),
    );
    let named = |document, clock| ambre_protocol::DocumentCap {
        document,
        cap: at(clock),
    };
    let mut log = created(&alice, &bob);
    let next = |log: &[MembershipEntry]| LogHead {
        position: place_after(log.len()),
        previous: log.last().and_then(digest),
    };
    let revoke = Draft {
        key: Some(FixedBytes::from_array([9; 16])),
        ..draft(&bob, MembershipAct::Revoke, Role::Editor)
    };
    let caps = vec![named(segment, 30), named(thread, 0)];
    let head = next(&log);
    log.push(
        sign_channel_capped(
            revoke,
            Marks::caps(Some(at(4)), Uncapped, caps),
            head,
            alice.id,
            &alice.key,
        )
        .unwrap()
        .remove(0),
    );
    assert_eq!(walk(&log).walked_head().position, place_after(3), "walks");
    let excluded = walk(&log).walked_head();
    let admits = |log: &[MembershipEntry], document, clock, head| {
        Writers::of_in(&walk(log), document).admits_delta(&bob.public(), at(clock), head)
    };
    assert!(admits(&log, DOC, 4, excluded) && !admits(&log, DOC, 5, excluded));
    assert!(admits(&log, segment, 30, excluded) && !admits(&log, segment, 31, excluded));
    assert!(
        !admits(&log, thread, 1, excluded),
        "no write past a zero cap"
    );
    assert!(!Writers::of_in(&walk(&log), segment).admits_snapshot(&bob.public()));

    // A raised cap no longer verifies: the walk stops before it.
    let mut raised = log.clone();
    if let Some(entry) = raised.last_mut() {
        entry.document_caps[1].cap = at(99);
    }
    assert!(admits(&raised, segment, 99, excluded), "no revoke stands");
    assert_eq!(walk(&raised).walked_head().position, place_after(2));

    // Alice invites Bob back: each document readmits past its own cap.
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    let back = walk(&log).walked_head();
    assert!(admits(&log, segment, 30, LogHead::EMPTY), "history");
    assert!(
        !admits(&log, segment, 31, excluded),
        "a write of the exclusion"
    );
    assert!(admits(&log, segment, 31, back), "a write past the invite");
    assert!(!admits(&log, thread, 1, excluded) && admits(&log, thread, 1, back));

    // A document cap on an invite, or one naming the log's own document,
    // makes an entry no log holds.
    for (act, document) in [
        (MembershipAct::Invite, segment),
        (MembershipAct::Revoke, DOC),
    ] {
        let mut bad = created(&alice, &bob);
        let head = next(&bad);
        let draft = Draft {
            key: Some(FixedBytes::from_array([9; 16])),
            ..draft(&bob, act, Role::Editor)
        };
        let caps = vec![named(document, 1)];
        bad.extend(
            sign_channel_capped(
                draft,
                Marks::caps(None, Uncapped, caps),
                head,
                alice.id,
                &alice.key,
            )
            .unwrap(),
        );
        assert_eq!(walk(&bad).walked_head().position, place_after(2), "{act:?}");
    }
}

/// Holds `SYNC-315` at the walk. A floored revoke caps Bob at zero in
/// each document of the channel it names no cap for. A named document
/// keeps its own cap. A revoke with no floor leaves such a document
/// uncapped. A later invite readmits Bob past the floor alone.
#[test]
fn a_floored_revoke_caps_every_unnamed_document_at_zero() {
    let (alice, bob) = (Person::new(1), Person::new(2));
    let at = Seq::<DeltaAuthor>::new;
    let (named, hidden) = (
        Id::<Document>::from_bytes([0xd0; 16]),
        Id::<Document>::from_bytes([0x10; 16]),
    );
    let caps = vec![ambre_protocol::DocumentCap {
        document: named,
        cap: at(30),
    }];
    let revoked = |elsewhere| {
        let mut log = created(&alice, &bob);
        let head = LogHead {
            position: place_after(log.len()),
            previous: log.last().and_then(digest),
        };
        let revoke = Draft {
            key: Some(FixedBytes::from_array([9; 16])),
            ..draft(&bob, MembershipAct::Revoke, Role::Editor)
        };
        log.extend(
            sign_channel_capped(
                revoke,
                Marks::caps(Some(at(4)), elsewhere, caps.clone()),
                head,
                alice.id,
                &alice.key,
            )
            .unwrap(),
        );
        log
    };
    let mut log = revoked(ambre_protocol::Elsewhere::Zero);
    let excluded = walk(&log).walked_head();
    let admits = |log: &[MembershipEntry], document, clock, head| {
        Writers::of_in(&walk(log), document).admits_delta(&bob.public(), at(clock), head)
    };
    assert!(
        admits(&log, DOC, 4, excluded) && !admits(&log, DOC, 5, excluded),
        "the meta"
    );
    assert!(admits(&log, named, 30, excluded) && !admits(&log, named, 31, excluded));
    assert!(
        !admits(&log, hidden, 1, excluded),
        "a document the census missed"
    );
    let open = revoked(Uncapped);
    assert!(admits(&open, hidden, 99, excluded), "no floor, no cap");

    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    let back = walk(&log).walked_head();
    assert!(
        !admits(&log, hidden, 1, excluded),
        "a write of the exclusion"
    );
    assert!(admits(&log, hidden, 1, back), "a write past the invite");
}

/// Holds `SYNC-319` at the walk. A revoke past the caps of one entry
/// takes continuations, and the walk caps Bob in each document of every
/// run. Each of these continuations stops the walk:
/// * one another member signs, or one that names another member;
/// * one with a key or a cap of its own, or with no document cap;
/// * one after an entry that is no capped revoke.
#[test]
fn a_run_of_continuations_caps_every_document_and_nothing_else_continues() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let at = Seq::<DeltaAuthor>::new;
    let documents: Vec<Id<Document>> = (0..40u8)
        .map(|n| Id::<Document>::from_bytes([n.wrapping_add(0x40); 16]))
        .collect();
    let caps: Vec<ambre_protocol::DocumentCap> = documents
        .iter()
        .zip(1u64..)
        .map(|(document, clock)| ambre_protocol::DocumentCap {
            document: *document,
            cap: at(clock),
        })
        .collect();
    let mut base = created(&alice, &bob);
    append(
        &mut base,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Editor,
    );
    let head = |log: &[MembershipEntry]| LogHead {
        position: place_after(log.len()),
        previous: log.last().and_then(digest),
    };
    let revoke = Draft {
        key: Some(FixedBytes::from_array([9; 16])),
        ..draft(&bob, MembershipAct::Revoke, Role::Editor)
    };
    let run = sign_channel_capped(
        revoke.clone(),
        Marks::caps(Some(at(4)), Uncapped, caps),
        head(&base),
        alice.id,
        &alice.key,
    )
    .unwrap();
    assert_eq!(run.len(), 3, "16, 16, then 8 caps");
    let mut log = base.clone();
    log.extend(run.iter().cloned());
    assert_eq!(
        walk(&log).walked_head().position,
        place_after(log.len()),
        "walks"
    );
    let excluded = walk(&log).walked_head();
    let admits = |log: &[MembershipEntry], document, clock| {
        Writers::of_in(&walk(log), document).admits_delta(&bob.public(), at(clock), excluded)
    };
    for (document, clock) in documents.iter().zip(1u64..) {
        assert!(admits(&log, *document, clock) && !admits(&log, *document, clock + 1));
    }

    // Each refused continuation, signed after the revoke alone.
    let one_cap = vec![ambre_protocol::DocumentCap {
        document: Id::<Document>::from_bytes([0xee; 16]),
        cap: at(1),
    }];
    let after = |log: &[MembershipEntry], by: &Person, draft: Draft, cap| {
        let mut log = log.to_vec();
        let entry = sign_one(
            &draft,
            Marks::caps(cap, Uncapped, one_cap.clone()),
            head(&log),
            by.id,
            &by.key,
        )
        .unwrap();
        log.push(entry);
        walk(&log).walked_head().position == place_after(log.len())
    };
    let first = base
        .iter()
        .cloned()
        .chain(run.first().cloned())
        .collect::<Vec<_>>();
    let plain = Draft {
        key: None,
        ..revoke.clone()
    };
    assert!(
        after(&first, &alice, plain.clone(), None),
        "a continuation walks"
    );
    assert!(
        !after(&first, &carol, plain.clone(), None),
        "another author"
    );
    // Dave never joined: only a continuation could stand for him.
    let dave = Person::new(4);
    let other = Draft {
        member: dave.id,
        member_key: dave.public(),
        member_keys: crate::sharing::test_member_keys(&dave.exchange()),
        wrap: None,
        ..plain.clone()
    };
    assert!(!after(&first, &alice, other, None), "another member");
    assert!(
        !after(&first, &alice, revoke.clone(), None),
        "a key of its own"
    );
    assert!(
        !after(&first, &alice, plain.clone(), Some(at(9))),
        "a cap of its own"
    );
    let mut empty = first.clone();
    empty.push(sign_one(&plain, Marks::default(), head(&first), alice.id, &alice.key).unwrap());
    assert_eq!(
        walk(&empty).walked_head().position,
        place_after(first.len()),
        "no cap"
    );
    // After a revoke with no document cap, nothing continues.
    let mut bare = base.clone();
    revoke_capped(&mut bare, &alice, &bob, 4);
    assert!(
        !after(&bare, &alice, plain, None),
        "no capped revoke before it"
    );
}

/// Holds `SYNC-301` at the walk. Alice revokes Bob at cap 4, then
/// invites him back. A delta at or below the cap counts under any head.
/// A delta past it counts only under a head of the walk at or past the
/// invite. A head of the exclusion refuses it, and so do a head the walk
/// never passed and a head with a forged digest. A second exclusion stacks on
/// the first, so each readmission holds on its own.
#[test]
fn a_re_invite_admits_only_the_writes_past_its_own_entry() {
    let (alice, bob) = (Person::new(1), Person::new(2));
    let at = Seq::<DeltaAuthor>::new;
    let mut log = created(&alice, &bob);
    revoke_capped(&mut log, &alice, &bob, 4);
    let excluded = walk(&log).walked_head();
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    let back = walk(&log).walked_head();
    let writers = Writers::of(&walk(&log));
    let admits = |writers: &Writers, clock: u64, head: LogHead| {
        writers.admits_delta(&bob.public(), at(clock), head)
    };
    assert!(admits(&writers, 4, LogHead::EMPTY), "history under the cap");
    assert!(
        !admits(&writers, 5, excluded),
        "a write of the exclusion counts nowhere"
    );
    assert!(!admits(&writers, 5, LogHead::EMPTY));
    assert!(admits(&writers, 5, back), "a write past the invite counts");
    let forged = LogHead {
        position: back.position,
        previous: Some(FixedBytes::from_array([0xEE; 32])),
    };
    assert!(!admits(&writers, 5, forged), "a forged digest");
    let beyond = LogHead {
        position: back.position.next(),
        previous: back.previous,
    };
    assert!(!admits(&writers, 5, beyond), "a head the walk never passed");
    assert!(
        writers.admits_delta(&alice.public(), at(99), LogHead::EMPTY),
        "no readmission binds Alice"
    );

    // A second exclusion at cap 7, then a second invite.
    revoke_capped(&mut log, &alice, &bob, 7);
    let again = walk(&log).walked_head();
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    let back_again = walk(&log).walked_head();
    let writers = Writers::of(&walk(&log));
    assert!(admits(&writers, 7, back), "under the second cap");
    assert!(!admits(&writers, 8, back), "past the second cap, before it");
    assert!(!admits(&writers, 8, again));
    assert!(admits(&writers, 8, back_again));
    assert!(!admits(&writers, 5, excluded), "the first exclusion holds");
    assert!(
        !writers.admits_snapshot(&bob.public()),
        "a snapshot names no head"
    );
    assert!(writers.admits_snapshot(&alice.public()));
}

/// Holds `SYNC-316` at the walk. A snapshot folds a clock of each author
/// with no head. After two exclusions of Bob, at caps 4 and 7, each
/// lifted by an invite, a fold of Bob counts at or below 4 alone. Every
/// lifted cap holds, not the latest one alone, and Alice is bound by none.
#[test]
fn a_fold_past_any_lifted_cap_of_its_author_is_past_a_cap() {
    let (alice, bob) = (Person::new(3), Person::new(4));
    let at = Seq::<DeltaAuthor>::new;
    let mut log = created(&alice, &bob);
    revoke_capped(&mut log, &alice, &bob, 4);
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    revoke_capped(&mut log, &alice, &bob, 7);
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    let writers = Writers::of(&walk(&log));
    assert_eq!(
        writers.cap(&bob.public()),
        None,
        "each invite lifts its cap"
    );
    let folds = |clock: u64| writers.folds_past_cap(&[(bob.public(), at(clock))]);
    assert!(!folds(4), "under every lifted cap");
    assert!(folds(5), "past the first lifted cap, under the second");
    assert!(folds(8), "past both lifted caps");
    assert!(!writers.folds_past_cap(&[(alice.public(), at(99))]));
    assert!(!Writers::Unchecked.folds_past_cap(&[(bob.public(), at(99))]));
}

/// Holds `SYNC-317` at the walk. An invite lifts the cap 4 of Bob's
/// exclusion. A fold of his clock 9 then stands under a confirmed head
/// at or past the invite alone. The head of the exclusion, a head
/// the walk never passed and no head leave it past the cap. A standing
/// cap holds under any head. A walk that readmits nobody names no head
/// to sign (`AUTHOR-038`).
#[test]
fn a_confirmed_head_past_the_grant_proves_a_fold_past_its_lifted_cap() {
    let (alice, bob) = (Person::new(3), Person::new(4));
    let at = Seq::<DeltaAuthor>::new;
    let mut log = created(&alice, &bob);
    assert_eq!(Writers::of(&walk(&log)).proof_head(), None);
    revoke_capped(&mut log, &alice, &bob, 4);
    let excluded = walk(&log).walked_head();
    assert_eq!(Writers::of(&walk(&log)).proof_head(), None);
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    let walked = walk(&log);
    let readmitted = walked.walked_head();
    let writers = Writers::of(&walked);
    assert_eq!(writers.proof_head(), Some(readmitted));
    let folded = [(bob.public(), at(9))];
    let forged = LogHead {
        previous: Some(FixedBytes::from_array([9; 32])),
        ..readmitted
    };
    assert!(!writers.folds_past_cap_under(&folded, Some(readmitted)));
    assert!(writers.folds_past_cap_under(&folded, Some(excluded)));
    assert!(writers.folds_past_cap_under(&folded, Some(forged)));
    assert!(writers.folds_past_cap_under(&folded, None));
    assert!(!writers.folds_past_cap_under(&[(bob.public(), at(4))], Some(excluded)));

    revoke_capped(&mut log, &alice, &bob, 9);
    let walked = walk(&log);
    let standing = Writers::of(&walked);
    let head = walked.walked_head();
    assert!(standing.folds_past_cap_under(&[(bob.public(), at(10))], Some(head)));
    assert!(!standing.folds_past_cap_under(&folded, Some(head)));
}

/// Holds `SYNC-211` at the walk: the writers are the keys a valid entry
/// granted a writing role, at any point. A viewer never is one, a writer
/// removed or demoted stays one, and a log with no anchor checks nobody.
#[test]
fn a_writer_once_granted_stays_a_writer_and_a_viewer_never_is() {
    let (alice, bob, carol, dave) = (
        Person::new(1),
        Person::new(2),
        Person::new(3),
        Person::new(4),
    );
    let mut log = created(&alice, &bob);
    append(
        &mut log,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Viewer,
    );
    append(
        &mut log,
        &alice,
        &bob,
        MembershipAct::ChangeRole,
        Role::Viewer,
    );
    append(&mut log, &alice, &bob, MembershipAct::Revoke, Role::Viewer);
    let writers = Writers::of(&walk(&log));
    assert!(writers.admits(&alice.public()), "the owner");
    assert!(
        writers.admits(&bob.public()),
        "a writer demoted, then removed"
    );
    assert!(!writers.admits(&carol.public()), "a viewer");
    assert!(!writers.admits(&dave.public()), "a key the log never named");
    // An entry the walk refuses grants nothing: a viewer cannot raise
    // themselves.
    append(
        &mut log,
        &carol,
        &carol,
        MembershipAct::ChangeRole,
        Role::Editor,
    );
    assert!(!Writers::of(&walk(&log)).admits(&carol.public()));
    let unanchored = Log::walk(DOC, None, &log, no_self_join);
    assert_eq!(Writers::of(&unanchored), Writers::Unchecked);
    assert!(Writers::Unchecked.admits(&dave.public()));
}

/// Holds `SYNC-110`: the role shown is the one the latest valid entry
/// gives, whatever the relay's row says.
#[test]
fn the_role_is_the_latest_valid_entrys() {
    let (alice, bob) = (Person::new(1), Person::new(2));
    let mut log = created(&alice, &bob);
    assert_eq!(walk(&log).standing(bob.id).1, Some(Role::Editor));
    append(
        &mut log,
        &alice,
        &bob,
        MembershipAct::ChangeRole,
        Role::Viewer,
    );
    assert_eq!(walk(&log).standing(bob.id).1, Some(Role::Viewer));
    // An editor may not change a role: the entry ends the chain.
    append(&mut log, &bob, &bob, MembershipAct::ChangeRole, Role::Owner);
    assert_eq!(walk(&log).standing(bob.id).1, Some(Role::Viewer));
}

/// The next entry follows every entry served, and the signers are the
/// keys the log granted a writing role.
#[test]
fn the_next_entry_follows_the_served_log_and_writers_sign_links() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let mut log = created(&alice, &bob);
    append(
        &mut log,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Viewer,
    );
    let view = walk(&log);
    assert_eq!(
        view.next(),
        LogHead {
            position: Seq::<LogPlaces>::new(3),
            previous: log.last().and_then(digest),
        }
    );
    let signers = view.signers().unwrap();
    assert!(signers.contains(&alice.public()) && signers.contains(&bob.public()));
    assert!(!signers.contains(&carol.public()));
    assert_eq!(view.wraps(bob.id), Some(FixedBytes::from_array([1; 16])));
    assert!(Log::walk(DOC, None, &log, no_self_join).signers().is_none());
    // The entries travel through their request form.
    let texts: Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>> =
        log.iter().map(|e| encode(e).unwrap()).collect();
    assert_eq!(decode(&texts), log);
}

/// A channel's log heeds its space (the Murmure spaces spec). A writer of
/// the space signs a link of the channel without an entry in it. A member
/// the space removed reads as removed in the channel.
#[test]
fn a_channel_log_heeds_the_word_of_its_space() {
    let (alice, bob, carol) = (Person::new(1), Person::new(2), Person::new(3));
    let mut space = created(&alice, &bob);
    append(&mut space, &bob, &bob, MembershipAct::Revoke, Role::Editor);
    let word = SpaceWord::of(&walk(&space));
    assert!(word.writers.contains(&alice.public()));
    assert!(word.removed.keys().eq([&bob.id]));
    let unanchored = Log::walk(DOC, None, &space, no_self_join);
    assert_eq!(
        SpaceWord::of(&unanchored),
        SpaceWord::default(),
        "it says nothing"
    );

    let channel = created(&carol, &bob);
    let rule = LogRule {
        self_join: public_channel_self_join,
        space: Some(word),
    };
    let view = Log::walk_under(DOC, anchor(&channel), &channel, &rule);
    assert_eq!(view.standing(bob.id).0, MemberStanding::Revoked);
    assert_eq!(view.standing(carol.id).0, MemberStanding::Verified);
    assert!(view.signers().unwrap().contains(&alice.public()));
    let alone = Log::walk_under(DOC, anchor(&channel), &channel, &LogRule::document());
    assert_eq!(alone.standing(bob.id).0, MemberStanding::Verified);
    assert!(!alone.signers().unwrap().contains(&alice.public()));
}

/// The space speaks from its latest entries (the Murmure spaces spec). A
/// removal a later join undid removes no one from a channel. A member of
/// the space alone stays unverified in a channel that holds no entry of
/// theirs.
#[test]
fn a_space_word_follows_its_latest_entries_and_adds_no_member() {
    let (alice, bob, carol, dave) = (
        Person::new(1),
        Person::new(2),
        Person::new(3),
        Person::new(4),
    );
    let mut space = created(&alice, &bob);
    append(
        &mut space,
        &alice,
        &bob,
        MembershipAct::Revoke,
        Role::Editor,
    );
    append(
        &mut space,
        &alice,
        &bob,
        MembershipAct::Invite,
        Role::Viewer,
    );
    append(
        &mut space,
        &alice,
        &dave,
        MembershipAct::Invite,
        Role::Editor,
    );
    let word = SpaceWord::of(&walk(&space));
    assert!(word.removed.is_empty(), "the join undid the removal");

    let channel = created(&carol, &bob);
    let rule = LogRule {
        self_join: public_channel_self_join,
        space: Some(word),
    };
    let view = Log::walk_under(DOC, anchor(&channel), &channel, &rule);
    assert_eq!(view.standing(bob.id).0, MemberStanding::Verified);
    assert_eq!(view.standing(alice.id).0, MemberStanding::Unverified);
    assert_eq!(view.standing(dave.id), (MemberStanding::Unverified, None));
}

/// Holds `SYNC-227` (audit `N24`). A channel self-join counts only for a
/// member the space holds or held, under the signing key and the exchange
/// key the space log binds. The relay can append a self-join under a key
/// of its own. That self-join stops the walk: no rotation wraps for it,
/// no call admits it, and the entries after it verify nothing.
#[test]
fn a_self_join_counts_only_for_a_member_of_the_space_under_its_keys() {
    let (alice, bob, carol, dave, mallory) = (
        Person::new(1),
        Person::new(2),
        Person::new(3),
        Person::new(4),
        Person::new(9),
    );
    // The space: Alice created it, invited Dave and Bob, then removed Bob.
    let mut space = Vec::new();
    append(
        &mut space,
        &alice,
        &alice,
        MembershipAct::Create,
        Role::Owner,
    );
    append(
        &mut space,
        &alice,
        &dave,
        MembershipAct::Invite,
        Role::Viewer,
    );
    append(
        &mut space,
        &alice,
        &bob,
        MembershipAct::Invite,
        Role::Viewer,
    );
    append(
        &mut space,
        &alice,
        &bob,
        MembershipAct::Revoke,
        Role::Viewer,
    );
    let word = SpaceWord::of(&walk(&space));
    let rule = |space: Option<SpaceWord>| LogRule {
        self_join: public_channel_self_join,
        space,
    };
    // The channel: Carol created it, `member` joins under `keys`, signed
    // by `signer`, then Carol invites Eve, whose row stands past the join.
    let eve = Person::new(5);
    let channel = |member: &Person, keys: MemberKeys, signer: &Person| {
        let mut log = Vec::new();
        append(&mut log, &carol, &carol, MembershipAct::Create, Role::Owner);
        let mut joined = draft(member, MembershipAct::SelfJoin, Role::Editor);
        joined.member_key = keys.key;
        joined.member_keys = keys.keys;
        let next = LogHead {
            position: place_after(log.len()),
            previous: log.last().and_then(digest),
        };
        log.push(sign(joined, next, member.id, &signer.key).unwrap());
        append(&mut log, &carol, &eve, MembershipAct::Invite, Role::Viewer);
        log
    };
    let own = |p: &Person| MemberKeys {
        key: p.public(),
        keys: crate::sharing::test_member_keys(&p.exchange()),
    };

    // Dave, present in the space under his own keys, joins.
    let genuine = channel(&dave, own(&dave), &dave);
    let view = Log::walk_under(DOC, anchor(&genuine), &genuine, &rule(Some(word.clone())));
    assert_eq!(view.present_key(dave.id), Some(dave.public()));
    assert_eq!(
        view.present_keys_digest(dave.id),
        Some(crate::sharing::test_member_keys(&dave.exchange()))
    );
    assert_eq!(view.standing(eve.id).0, MemberStanding::Verified);

    let refused = [
        // The relay names Dave under its own keys.
        (
            "a key of the relay",
            channel(&dave, own(&mallory), &mallory),
            Some(word.clone()),
            dave.id,
        ),
        // Dave's signing key, the relay's exchange key.
        (
            "a swapped exchange key",
            channel(
                &dave,
                MemberKeys {
                    key: dave.public(),
                    keys: crate::sharing::test_member_keys(&mallory.exchange()),
                },
                &dave,
            ),
            Some(word.clone()),
            dave.id,
        ),
        // A member of the relay's choice, whom the space never held.
        (
            "no member of the space",
            channel(&mallory, own(&mallory), &mallory),
            Some(word.clone()),
            mallory.id,
        ),
        // Bob, whom the space removed, under the keys of the relay.
        (
            "a removed member under other keys",
            channel(&bob, own(&mallory), &mallory),
            Some(word.clone()),
            bob.id,
        ),
        // No space word at hand: the check fails closed.
        ("no space word", genuine.clone(), None, dave.id),
    ];
    for (case, log, space, member) in refused {
        let view = Log::walk_under(DOC, anchor(&log), &log, &rule(space));
        assert_eq!(
            view.standing(member).0,
            MemberStanding::Unverified,
            "{case}"
        );
        assert_eq!(view.present_key(member), None, "{case}: no call admits it");
        assert_eq!(
            view.present_keys_digest(member),
            None,
            "{case}: no rotation wraps for it"
        );
        assert_eq!(
            view.standing(eve.id).0,
            MemberStanding::Unverified,
            "{case}"
        );
        // The relay appends at its own end, past every entry served.
        assert_eq!(
            view.next(),
            Log::walk(DOC, anchor(&log), &log, no_self_join).next(),
            "{case}"
        );
        assert!(view.heads().holds(view.next()), "{case}");
    }
}

/// The space of the tests below. Alice created it with Carol, Dave and Bob,
/// who only reads it. Bob is out of it unless `back`.
fn space_bob_left(back: bool) -> LogRule {
    let [alice, bob, carol, dave] = [1, 2, 3, 4].map(Person::new);
    let mut space = Vec::new();
    append(
        &mut space,
        &alice,
        &alice,
        MembershipAct::Create,
        Role::Owner,
    );
    for (member, role) in [
        (&carol, Role::Editor),
        (&dave, Role::Editor),
        (&bob, Role::Viewer),
    ] {
        append(&mut space, &alice, member, MembershipAct::Invite, role);
    }
    append(
        &mut space,
        &alice,
        &bob,
        MembershipAct::Revoke,
        Role::Viewer,
    );
    if back {
        append(
            &mut space,
            &alice,
            &bob,
            MembershipAct::Invite,
            Role::Viewer,
        );
    }
    LogRule {
        self_join: public_channel_self_join,
        space: Some(SpaceWord::of(&walk(&space))),
    }
}

/// Holds `SYNC-227` for a member who joined a channel alone and is out of
/// its space. The entries after their join still count, so the channel opens
/// for a newcomer, and the words they wrote stay readable. They hold no
/// standing: no wrap, no place among the members, no confirmation. They
/// take it again when the space holds them again.
#[test]
fn a_member_gone_from_the_space_keeps_their_words_and_no_standing() {
    let [bob, carol, dave] = [2, 3, 4].map(Person::new);
    for signed in [true, false] {
        let mut channel = Vec::new();
        append(
            &mut channel,
            &carol,
            &carol,
            MembershipAct::Create,
            Role::Owner,
        );
        append(
            &mut channel,
            &bob,
            &bob,
            MembershipAct::SelfJoin,
            Role::Editor,
        );
        if signed {
            append(
                &mut channel,
                &bob,
                &bob,
                MembershipAct::Revoke,
                Role::Editor,
            );
        }
        append(
            &mut channel,
            &carol,
            &dave,
            MembershipAct::Invite,
            Role::Editor,
        );
        let view = Log::walk_under(DOC, anchor(&channel), &channel, &space_bob_left(false));
        assert_eq!(
            view.standing(dave.id).0,
            MemberStanding::Verified,
            "{signed}"
        );
        assert_eq!(view.standing(bob.id).0, MemberStanding::Revoked, "{signed}");
        assert_eq!(view.present_key(bob.id), None, "{signed}");
        assert_eq!(view.present_keys_digest(bob.id), None, "{signed}");
        assert!(Writers::of(&view).admits(&bob.public()), "{signed}");
        let confirmers = Confirmers::of(&view);
        assert!(!confirmers.admits(&bob.public(), &carol.public(), None));

        let back = Log::walk_under(DOC, anchor(&channel), &channel, &space_bob_left(true));
        let standing = if signed {
            MemberStanding::Revoked
        } else {
            MemberStanding::Verified
        };
        assert_eq!(back.standing(bob.id).0, standing, "{signed}");
    }
}

/// Holds `SYNC-407`, for a self-join signed after a departure, which a relay
/// can append. Carol removed Bob from the channel under a cap, and the space
/// holds him no more. His self-join lifts no cap, gives no right to write
/// where he had none, and his next departure still counts. An invite of him
/// by Dave does no more once Dave is out of the space too. A cap Bob signed
/// himself falls with his own join.
#[test]
fn a_late_self_join_lifts_no_cap_another_member_signed() {
    let [bob, carol, dave] = [2, 3, 4].map(Person::new);
    let clock = Seq::<DeltaAuthor>::new;
    let channel = |by: &Person, role: Role| {
        let mut log = Vec::new();
        append(&mut log, &carol, &carol, MembershipAct::Create, Role::Owner);
        append(&mut log, &carol, &dave, MembershipAct::Invite, Role::Editor);
        append(&mut log, &bob, &bob, MembershipAct::SelfJoin, role);
        let next = LogHead {
            position: place_after(log.len()),
            previous: log.last().and_then(digest),
        };
        let out = draft(&bob, MembershipAct::Revoke, role);
        log.push(sign_capped(out, Some(clock(5)), next, by.id, &by.key).unwrap());
        log
    };
    let cap = |log: &[MembershipEntry], rule: &LogRule| {
        let view = Log::walk_under(DOC, anchor(log), log, rule);
        Writers::of(&view).cap(&bob.public())
    };
    let gone = space_bob_left(false);

    let mut late = channel(&carol, Role::Editor);
    append(&mut late, &bob, &bob, MembershipAct::SelfJoin, Role::Editor);
    assert_eq!(cap(&late, &gone), Some(clock(5)));
    assert_eq!(
        cap(&late, &space_bob_left(true)),
        None,
        "the space holds him"
    );
    append(&mut late, &bob, &bob, MembershipAct::Revoke, Role::Editor);
    append(
        &mut late,
        &carol,
        &dave,
        MembershipAct::ChangeRole,
        Role::Viewer,
    );
    let view = Log::walk_under(DOC, anchor(&late), &late, &gone);
    assert_eq!(view.standing(dave.id).1, Some(Role::Viewer));
    assert_eq!(cap(&late, &gone), Some(clock(5)));

    let mut reader = channel(&carol, Role::Viewer);
    append(
        &mut reader,
        &bob,
        &bob,
        MembershipAct::SelfJoin,
        Role::Editor,
    );
    let view = Log::walk_under(DOC, anchor(&reader), &reader, &gone);
    assert!(!Writers::of(&view).admits(&bob.public()));

    let mut invited = channel(&carol, Role::Editor);
    append(
        &mut invited,
        &dave,
        &bob,
        MembershipAct::Invite,
        Role::Editor,
    );
    assert_eq!(cap(&invited, &gone), None, "the space holds Dave");
    let mut both = gone.clone();
    let word = both.space.as_mut().unwrap();
    let keys = word.present.remove(&dave.id).unwrap();
    word.removed.insert(dave.id, keys);
    append(
        &mut invited,
        &bob,
        &bob,
        MembershipAct::Revoke,
        Role::Editor,
    );
    append(
        &mut invited,
        &bob,
        &bob,
        MembershipAct::SelfJoin,
        Role::Editor,
    );
    assert_eq!(cap(&invited, &both), Some(clock(5)));
    let mut held = both.clone();
    let word = held.space.as_mut().unwrap();
    let keys = word.removed.remove(&bob.id).unwrap();
    word.present.insert(bob.id, keys);
    assert_eq!(cap(&invited[..5], &held), None, "the space holds Bob");

    // Carol invited him back, so his next join is his own to make.
    let mut forgiven = channel(&carol, Role::Editor);
    append(
        &mut forgiven,
        &carol,
        &bob,
        MembershipAct::Invite,
        Role::Viewer,
    );
    append(
        &mut forgiven,
        &bob,
        &bob,
        MembershipAct::Revoke,
        Role::Viewer,
    );
    append(
        &mut forgiven,
        &bob,
        &bob,
        MembershipAct::SelfJoin,
        Role::Editor,
    );
    assert_eq!(cap(&forgiven, &gone), None);

    let mut own = channel(&bob, Role::Editor);
    assert_eq!(cap(&own, &gone), Some(clock(5)));
    append(&mut own, &bob, &bob, MembershipAct::SelfJoin, Role::Editor);
    assert_eq!(cap(&own, &gone), None);
}

/// Holds `SYNC-227` for who a member gone from the space invites. An account
/// the space never held gets no standing and writes nothing, nor does the
/// one it invites next. A member the space holds keeps theirs, and so does a
/// guest a present member invited.
#[test]
fn a_member_gone_from_the_space_brings_no_stranger_in() {
    let [bob, carol, dave, mallory, second, guest] = [2, 3, 4, 9, 10, 11].map(Person::new);
    let mut channel = Vec::new();
    append(
        &mut channel,
        &carol,
        &carol,
        MembershipAct::Create,
        Role::Owner,
    );
    append(
        &mut channel,
        &bob,
        &bob,
        MembershipAct::SelfJoin,
        Role::Editor,
    );
    for (by, member) in [
        (&bob, &mallory),
        (&mallory, &second),
        (&bob, &dave),
        (&carol, &guest),
    ] {
        append(
            &mut channel,
            by,
            member,
            MembershipAct::Invite,
            Role::Editor,
        );
    }
    let view = Log::walk_under(DOC, anchor(&channel), &channel, &space_bob_left(false));
    let writers = Writers::of(&view);
    for (member, stands) in [
        (&mallory, false),
        (&second, false),
        (&dave, true),
        (&guest, true),
    ] {
        assert_eq!(view.present_key(member.id).is_some(), stands);
        assert_eq!(writers.admits(&member.public()), stands);
    }
    assert!(!view.link_signers().signs(&mallory.public(), view.next()));
    append(
        &mut channel,
        &carol,
        &mallory,
        MembershipAct::Revoke,
        Role::Editor,
    );
    append(
        &mut channel,
        &carol,
        &mallory,
        MembershipAct::Invite,
        Role::Editor,
    );
    let view = Log::walk_under(DOC, anchor(&channel), &channel, &space_bob_left(false));
    assert!(
        view.present_key(mallory.id).is_some(),
        "Carol answers for them"
    );
}

/// Holds `SYNC-325`: a revoke keeps the pair the log last bound to its
/// member. Owner Alice revokes Bob. Each entry below adds Bob again under
/// another pair. These are four owner's re-invites, an editor's re-invite
/// and a self-join the rule admits. One re-invite keeps the pair under
/// another digest of keys (`SYNC-369`).
///
/// Each one stops the walk, and Bob stays revoked. An owner's re-invite
/// under the pair the log last bound lands.
#[test]
fn a_revoked_member_returns_under_the_pair_the_log_last_bound() {
    let (alice, bob, carol, mallory) = (
        Person::new(1),
        Person::new(2),
        Person::new(3),
        Person::new(9),
    );
    let mut base = created(&alice, &bob);
    append(
        &mut base,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Editor,
    );
    append(&mut base, &alice, &bob, MembershipAct::Revoke, Role::Editor);
    let re_invite = |by: &Person, key, exchange| {
        let mut log = base.clone();
        let mut swapped = draft(&bob, MembershipAct::Invite, Role::Editor);
        swapped.member_key = key;
        swapped.member_keys = crate::sharing::test_member_keys(&exchange);
        append_draft(&mut log, by, swapped);
        log
    };
    let mut joined = base.clone();
    let mut forged = draft(&bob, MembershipAct::SelfJoin, Role::Editor);
    forged.member_key = mallory.public();
    forged.member_keys = crate::sharing::test_member_keys(&mallory.exchange());
    let next = LogHead {
        position: place_after(joined.len()),
        previous: joined.last().and_then(digest),
    };
    joined.push(sign(forged, next, bob.id, &mallory.key).unwrap());
    // Bob's pair under the digest of keys of Mallory's: a wrap would go to
    // an X-Wing key Bob does not hold (`SYNC-369`).
    let mut other_keys = base.clone();
    let mut swapped = draft(&bob, MembershipAct::Invite, Role::Editor);
    swapped.member_keys = crate::sharing::test_member_keys(&mallory.exchange());
    append_draft(&mut other_keys, &alice, swapped);
    let refused = [
        (
            "an owner's re-invite under another pair",
            re_invite(&alice, mallory.public(), mallory.exchange()),
        ),
        (
            "an owner's re-invite under other post-quantum keys",
            other_keys,
        ),
        (
            "an owner's re-invite under another exchange key",
            re_invite(&alice, bob.public(), mallory.exchange()),
        ),
        (
            "an owner's re-invite under another signing key",
            re_invite(&alice, mallory.public(), bob.exchange()),
        ),
        (
            "an editor's re-invite under another pair",
            re_invite(&carol, mallory.public(), mallory.exchange()),
        ),
        ("a self-join under another pair", joined),
    ];
    for (case, log) in &refused {
        let view = Log::walk(DOC, anchor(log), log, |_| true);
        assert_eq!(
            view.walked_head().position,
            place_after(base.len()),
            "{case}: the walk stops"
        );
        assert_eq!(
            view.standing(bob.id).0,
            MemberStanding::Revoked,
            "{case}: Bob stays revoked"
        );
        assert!(
            view.holds_other_keys(
                bob.id,
                &mallory.public(),
                &crate::sharing::test_member_keys(&mallory.exchange()),
            ),
            "{case}"
        );
        assert!(
            !view.signers().unwrap().contains(&mallory.public()),
            "{case}"
        );
    }
    let kept = re_invite(&alice, bob.public(), bob.exchange());
    let view = walk(&kept);
    assert_eq!(
        view.walked_head().position,
        place_after(kept.len()),
        "the re-invite lands"
    );
    assert_eq!(view.present_key(bob.id), Some(bob.public()));
    assert_eq!(
        view.present_keys_digest(bob.id),
        Some(crate::sharing::test_member_keys(&bob.exchange()))
    );
    assert!(!view.holds_other_keys(
        bob.id,
        &bob.public(),
        &crate::sharing::test_member_keys(&bob.exchange()),
    ));
}

/// Holds `SYNC-217`: no entry replaces the keys of a present member.
/// Each entry below names another pair for present Bob: an editor's
/// re-invite, a self-join and an owner's re-invite. Each one stops the
/// walk, and Bob keeps the keys his invite named. An owner's re-invite
/// under those keys lands.
#[test]
fn no_entry_replaces_a_present_members_keys() {
    let (alice, bob, carol, mallory) = (
        Person::new(1),
        Person::new(2),
        Person::new(3),
        Person::new(9),
    );
    let mut base = created(&alice, &bob);
    append(
        &mut base,
        &alice,
        &carol,
        MembershipAct::Invite,
        Role::Editor,
    );
    let re_invite = |by: &Person, key, exchange| {
        let mut log = base.clone();
        let mut swapped = draft(&bob, MembershipAct::Invite, Role::Editor);
        swapped.member_key = key;
        swapped.member_keys = crate::sharing::test_member_keys(&exchange);
        append_draft(&mut log, by, swapped);
        log
    };
    // A self-join for Bob, signed under the key it names itself.
    let mut joined = base.clone();
    let mut forged = draft(&bob, MembershipAct::SelfJoin, Role::Editor);
    forged.member_key = mallory.public();
    forged.member_keys = crate::sharing::test_member_keys(&mallory.exchange());
    let next = LogHead {
        position: place_after(joined.len()),
        previous: joined.last().and_then(digest),
    };
    joined.push(sign(forged, next, bob.id, &mallory.key).unwrap());
    let refused = [
        (
            "an editor's re-invite",
            re_invite(&carol, mallory.public(), mallory.exchange()),
        ),
        ("a self-join", joined),
        (
            "an owner's re-invite under another pair",
            re_invite(&alice, mallory.public(), mallory.exchange()),
        ),
        (
            "an owner's re-invite under another exchange key",
            re_invite(&alice, bob.public(), mallory.exchange()),
        ),
        (
            "an owner's re-invite under another signing key",
            re_invite(&alice, mallory.public(), bob.exchange()),
        ),
    ];
    for (case, log) in &refused {
        let view = Log::walk(DOC, anchor(log), log, |_| true);
        assert_eq!(
            view.walked_head().position,
            place_after(base.len()),
            "{case}: the walk stops"
        );
        assert_eq!(view.present_key(bob.id), Some(bob.public()), "{case}");
        assert_eq!(
            view.present_keys_digest(bob.id),
            Some(crate::sharing::test_member_keys(&bob.exchange())),
            "{case}"
        );
        assert!(
            view.holds_other_keys(
                bob.id,
                &mallory.public(),
                &crate::sharing::test_member_keys(&mallory.exchange()),
            ),
            "{case}"
        );
        assert!(
            !view.signers().unwrap().contains(&mallory.public()),
            "{case}"
        );
    }
    let kept = re_invite(&alice, bob.public(), bob.exchange());
    let view = walk(&kept);
    assert_eq!(
        view.walked_head().position,
        place_after(kept.len()),
        "the re-invite lands"
    );
    assert_eq!(view.present_key(bob.id), Some(bob.public()));
    assert_eq!(
        view.present_keys_digest(bob.id),
        Some(crate::sharing::test_member_keys(&bob.exchange()))
    );
    assert!(!view.holds_other_keys(
        bob.id,
        &bob.public(),
        &crate::sharing::test_member_keys(&bob.exchange()),
    ));
}
