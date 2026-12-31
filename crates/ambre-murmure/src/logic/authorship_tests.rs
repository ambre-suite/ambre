//! The authorship check of a segment delta against its contract rows
//! (`features/ambre-spec-murmure-messages.md section 3`).
//!
//! Every member here writes under a registry entry that names its user. So a
//! later session of one author resolves to that user, as the relay serves it.

use crate::Receipt;
use ambre_core::Version;
use std::collections::HashMap;

use crate::message::{MessageDraft, MurmureEvent};
use ambre_bus::{Authored, Instant};
use ambre_core::authorship::PeerEntry;
use ambre_core::id::{Channel, Document, Id, User};
use ambre_core::{DeltaBytes, FixedBytes, Payload, PeerEntryBytes, Relay, Seq};
use loro::{Container, ExportMode, LoroDoc, LoroMap, LoroValue, ValueOrContainer, VersionVector};

use crate::logic::document::schema::{MessageKey, Root};
use crate::{
    ChannelState, ChannelType, JSON_SCHEMA_VERSION, JsonUpdate, MurmureError, Opening,
    OpeningChannel, Refusal, Signer,
};
use ambre_core::crdt::CrdtName as _;

const NOW: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);

pub(in crate::logic) fn draft(text: &str) -> MessageDraft {
    MessageDraft {
        text: text.to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
    }
}

/// A registry entry naming `user`. The signature is Sync's to check, so the
/// engine reads only the user.
pub(in crate::logic) fn entry(user: Id<User>) -> Payload<PeerEntryBytes> {
    Payload::<PeerEntryBytes>::from(&PeerEntry {
        user,
        nonce: crate::logic::delta::TEST_NONCE,
        signature: FixedBytes::from_array([9; 64]),
    })
}

/// One member of a channel, with the user its sessions write for.
pub(in crate::logic) struct Member {
    pub(in crate::logic) state: ChannelState,
    pub(in crate::logic) user: Id<User>,
}

impl Member {
    /// Take a fresh PeerID on every live document, as a new session does.
    fn new_session(&mut self) {
        for id in [
            self.state.meta_id().document_id(),
            self.state.active_id().document_id(),
        ] {
            let peer = crate::logic::session::next_peer();
            self.state
                .adopt_session(id, peer, entry(self.user))
                .expect("adopt");
        }
    }

    /// The active segment of the channel.
    pub(in crate::logic) fn segment(&self) -> Id<Document> {
        self.state.active_id().document_id()
    }

    pub(in crate::logic) fn doc(&self) -> &LoroDoc {
        self.state.doc(self.segment()).expect("segment")
    }

    /// Who signs what this member writes in the active segment.
    pub(in crate::logic) fn signer(&self) -> Signer {
        Signer {
            nonce: crate::logic::delta::TEST_NONCE,
            peer: self.state.peer(self.segment()).expect("a session"),
            user: Some(self.user),
        }
    }

    /// Every operation written since `before`, as a segment delta travels.
    fn json_since(&self, before: &VersionVector) -> Payload<DeltaBytes> {
        let doc = self.doc();
        doc.commit();
        crate::logic::delta::encode(
            &doc.export_json_updates_without_peer_compression(before, &doc.oplog_vv())
                .expect("export"),
        )
        .expect("encode")
    }

    /// What `write` makes of the segment as both this member and `to` hold
    /// it, under this member's PeerID, as one delta.
    fn forge(&self, to: &Member, write: impl FnOnce(&LoroDoc)) -> Payload<DeltaBytes> {
        crate::logic::delta::forged(self.doc(), to.doc(), write)
    }

    /// The first message of the active segment, to write into it.
    fn first_message(&self) -> crate::logic::document::schema::Fields<MessageKey> {
        message_at(self.doc(), 0)
    }

    /// Every document of the channel, as it reads now: its operations and its
    /// value. A root a read attached holds no operation, so no update carries
    /// it, and it stays out of the value.
    fn everything(&self) -> Vec<(loro::VersionVector, LoroValue)> {
        self.state
            .document_ids()
            .into_iter()
            .filter_map(|id| self.state.doc(id).map(written))
            .collect()
    }
}

/// Message `at` of the segment `doc`, to write into it.
pub(in crate::logic) fn message_at(
    doc: &LoroDoc,
    at: usize,
) -> crate::logic::document::schema::Fields<MessageKey> {
    let Some(message) = doc
        .get_list(Root::Messages.as_str())
        .get(at)
        .and_then(crate::logic::document::schema::fields_of)
    else {
        panic!("a message is a map container");
    };
    message
}

/// What `doc` holds that an update would carry: its operations, and its value
/// without the empty roots a read attaches with no operation.
fn written(doc: &LoroDoc) -> (loro::VersionVector, LoroValue) {
    doc.set_hide_empty_root_containers(true);
    (doc.oplog_vv(), doc.get_deep_value())
}

/// A channel just created by a member of its own.
pub(in crate::logic) fn founder(channel_type: ChannelType) -> Member {
    let mut founder = Member {
        state: ChannelState::create(Id::<Channel>::mint(), channel_type, None, NOW)
            .expect("create"),
        user: Id::<User>::mint(),
    };
    founder.new_session();
    founder
}

/// A second member, opened from the documents `of` holds now.
pub(in crate::logic) fn join(of: &Member) -> Member {
    let state = &of.state;
    let segments = HashMap::from([(
        state.active_id(),
        state.snapshot(of.segment()).expect("segment"),
    )]);
    let meta = state.snapshot(state.meta_id().document_id()).expect("meta");
    let mut member = Member {
        state: ChannelState::open(state.channel_id(), state.meta_id(), &meta, &segments)
            .expect("open"),
        user: Id::<User>::mint(),
    };
    member.new_session();
    member
}

fn refusal(result: Result<Vec<MurmureEvent>, MurmureError>) -> Option<Refusal> {
    match result {
        Err(MurmureError::Refused(refusal)) => Some(refusal),
        _ => None,
    }
}

// --- MURMURE-223, MURMURE-227 ---

#[test]
fn a_segment_delta_travels_as_a_json_update_of_the_pinned_version() {
    let mut alice = founder(ChannelType::Public);
    let sent = alice
        .state
        .send(&draft("hello"), alice.user, NOW)
        .expect("send");
    let update: serde_json::Value =
        serde_json::from_slice(sent.delta.as_bytes()).expect("a JSON update");
    assert_eq!(update["schema_version"], JSON_SCHEMA_VERSION.get());
    // The peers stay uncompressed, so each operation names its PeerID.
    assert!(update["peers"].is_null());

    // The first update of a segment created here is a delta like any other.
    let mut created = ChannelState::create(Id::<Channel>::mint(), ChannelType::Public, None, NOW)
        .expect("create");
    let active = created.active_id().document_id();
    let first = created
        .adopt_session(
            active,
            crate::logic::session::next_peer(),
            entry(Id::<User>::mint()),
        )
        .expect("adopt")
        .expect("the first update");
    let first: serde_json::Value = serde_json::from_slice(first.as_bytes()).expect("a JSON update");
    assert_eq!(first["schema_version"], JSON_SCHEMA_VERSION.get());
}

// --- MURMURE-224 ---

#[test]
fn a_binary_delta_on_a_segment_is_refused() {
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let before = alice.doc().oplog_vv();
    alice
        .state
        .send(&draft("binary"), alice.user, NOW)
        .expect("send");
    let binary = Payload::<DeltaBytes>::new(
        alice
            .doc()
            .export(ExportMode::updates(&before))
            .expect("export"),
    );
    let was = bob.everything();
    let segment = bob.segment();
    assert_eq!(
        refusal(
            bob.state
                .apply_signed(segment, Seq::<Relay>::new(1), &binary, alice.signer())
        ),
        Some(Refusal::Binary)
    );
    assert_eq!(bob.everything(), was);
    // A refused delta still counts as delivered.
    assert_eq!(bob.state.delivered(segment), Seq::<Relay>::new(1));
}

// --- MURMURE-228 ---

#[test]
fn a_json_update_of_another_version_is_refused_and_asks_an_update() {
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let sent = alice
        .state
        .send(&draft("from a newer build"), alice.user, NOW)
        .expect("send");
    let mut update: serde_json::Value =
        serde_json::from_slice(sent.delta.as_bytes()).expect("json");
    update["schema_version"] = serde_json::Value::from(JSON_SCHEMA_VERSION.get() + 1);
    let newer = Payload::<DeltaBytes>::new(serde_json::to_vec(&update).expect("bytes"));
    let was = bob.everything();
    let segment = bob.segment();
    let refused =
        refusal(
            bob.state
                .apply_signed(segment, Seq::<Relay>::new(1), &newer, alice.signer()),
        )
        .expect("refused");
    assert_eq!(
        refused,
        Refusal::Version(Version::<JsonUpdate>::new(JSON_SCHEMA_VERSION.get() + 1))
    );
    assert!(refused.asks_update());
    assert!(!Refusal::ForeignAuthor.asks_update());
    assert_eq!(bob.everything(), was);
}

// --- MURMURE-078, MURMURE-082 ---

#[test]
fn a_message_carries_the_author_who_signed_it_and_no_other() {
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let carol = Id::<User>::mint();
    let segment = bob.segment();
    // Written first, so no refused write below rides in its delta.
    let own = alice
        .state
        .send(&draft("mine"), alice.user, NOW)
        .expect("send");

    // A signer the directory does not name attributes nothing.
    let was = bob.everything();
    let unnamed = Signer {
        user: None,
        ..alice.signer()
    };
    assert_eq!(
        refusal(
            bob.state
                .apply_signed(segment, Seq::<Relay>::new(1), &own.delta, unnamed)
        ),
        Some(Refusal::Unattributed)
    );
    // Nor does an operation under another PeerID than the signer's.
    let elsewhere = Signer {
        peer: ambre_core::PeerId::new(alice.signer().peer.get() + 1),
        ..alice.signer()
    };
    assert_eq!(
        refusal(
            bob.state
                .apply_signed(segment, Seq::<Relay>::new(2), &own.delta, elsewhere)
        ),
        Some(Refusal::NotSigners)
    );
    assert_eq!(bob.everything(), was);

    bob.state
        .apply_signed(segment, Seq::<Relay>::new(3), &own.delta, alice.signer())
        .expect("accepted");
    let was = bob.everything();
    let forged = alice
        .state
        .send(&draft("as carol"), carol, NOW)
        .expect("send");
    assert_eq!(
        refusal(bob.state.apply_signed(
            segment,
            Seq::<Relay>::new(4),
            &forged.delta,
            alice.signer()
        )),
        Some(Refusal::ForeignAuthor)
    );
    assert_eq!(bob.everything(), was);

    // A message with no author names nobody, so it is no signer's either.
    let anonymous = alice.forge(&bob, |doc| {
        let map = doc
            .get_list(Root::Messages.as_str())
            .push_container(LoroMap::new())
            .expect("push");
        let id =
            crate::logic::document::schema::message_id(segment, &loro::ContainerTrait::id(&map))
                .expect("a map");
        crate::logic::document::schema::Fields::<MessageKey>::new(map)
            .insert(MessageKey::Id, id.to_string())
            .expect("insert");
    });
    assert_eq!(
        refusal(
            bob.state
                .apply_signed(segment, Seq::<Relay>::new(5), &anonymous, alice.signer())
        ),
        Some(Refusal::ForeignAuthor)
    );
    assert_eq!(bob.everything(), was);

    let messages = bob.state.messages(bob.state.active_id()).expect("messages");
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].author, alice.user);
}

// --- MURMURE-085, MURMURE-030 ---

#[test]
fn an_edit_of_another_authors_message_is_refused_and_changes_nothing() {
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let sent = alice
        .state
        .send(&draft("alice wrote this"), alice.user, NOW)
        .expect("send");
    let segment = bob.segment();
    bob.state
        .apply_signed(segment, Seq::<Relay>::new(1), &sent.delta, alice.signer())
        .expect("accepted");

    let edit = bob.forge(&alice, |doc| {
        let Some(ValueOrContainer::Container(Container::Text(content))) =
            message_at(doc, 0).get(MessageKey::Content)
        else {
            panic!("the content is a text");
        };
        content.insert(0, "bob: ").expect("type");
    });

    let was = alice.everything();
    assert_eq!(
        refusal(
            alice
                .state
                .apply_signed(segment, Seq::<Relay>::new(2), &edit, bob.signer())
        ),
        Some(Refusal::ForeignMessage)
    );
    assert_eq!(alice.everything(), was);
    assert_eq!(
        alice.state.messages(alice.state.active_id()).expect("read")[0].text,
        "alice wrote this"
    );
}

// --- MURMURE-089 ---

#[test]
fn a_delete_of_another_authors_message_is_refused() {
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let sent = alice
        .state
        .send(&draft("keep me"), alice.user, NOW)
        .expect("send");
    let segment = bob.segment();
    bob.state
        .apply_signed(segment, Seq::<Relay>::new(1), &sent.delta, alice.signer())
        .expect("accepted");
    let was = alice.everything();

    // A delete marks the message: a write into a map bob did not create.
    let marked = bob.forge(&alice, |doc| {
        message_at(doc, 0)
            .insert(MessageKey::Deleted, true)
            .expect("mark");
    });
    assert_eq!(
        refusal(
            alice
                .state
                .apply_signed(segment, Seq::<Relay>::new(2), &marked, bob.signer())
        ),
        Some(Refusal::ForeignMessage)
    );

    // Taking it out of the list is no delete at all.
    let removed = bob.forge(&alice, |doc| {
        doc.get_list(Root::Messages.as_str())
            .delete(0, 1)
            .expect("remove");
    });
    assert_eq!(
        refusal(
            alice
                .state
                .apply_signed(segment, Seq::<Relay>::new(3), &removed, bob.signer())
        ),
        Some(Refusal::Removed)
    );
    assert_eq!(alice.everything(), was);
}

// --- MURMURE-225 ---

#[test]
fn a_later_session_of_the_author_edits_its_own_message() {
    let mut alice = founder(ChannelType::Public);
    alice
        .state
        .send(&draft("draft"), alice.user, NOW)
        .expect("send");
    let mut carol = join(&alice);
    let segment = carol.segment();

    // A reload: the same user under a new PeerID, its entry riding along.
    alice.new_session();
    let before = carol.doc().oplog_vv();
    let Some(ValueOrContainer::Container(Container::Text(content))) =
        alice.first_message().get(MessageKey::Content)
    else {
        panic!("the content is a text");
    };
    content.insert(5, " final").expect("type");
    let edit = alice.json_since(&before);
    carol
        .state
        .apply_signed(segment, Seq::<Relay>::new(2), &edit, alice.signer())
        .expect("accepted");
    // What the check read is what landed: every operation of the session,
    // and the messages the author holds.
    let peer = alice.signer().peer;
    assert_eq!(
        carol.doc().oplog_vv().get(&peer.get()),
        alice.doc().oplog_vv().get(&peer.get())
    );
    assert_eq!(
        carol
            .doc()
            .get_list(Root::Messages.as_str())
            .get_deep_value(),
        alice
            .doc()
            .get_list(Root::Messages.as_str())
            .get_deep_value()
    );
    assert_eq!(
        carol.state.messages(carol.state.active_id()).expect("read")[0].text,
        "draft final"
    );
}

#[test]
fn a_registry_entry_its_signer_may_not_write_is_refused() {
    let alice = founder(ChannelType::Public);
    let bob = join(&alice);
    let mut dave = join(&alice);
    let segment = bob.segment();
    let peers = |doc: &LoroDoc| doc.get_map(ambre_core::crdt::FoundationRoot::Peers.as_str());

    // An entry under another PeerID would hand bob what alice created.
    let foreign_key = bob.forge(&dave, |doc| {
        peers(doc)
            .insert(
                ambre_core::PeerKey::of(alice.signer().peer).as_str(),
                entry(bob.user).into_bytes(),
            )
            .expect("insert");
    });
    // An entry under bob's own PeerID that names alice.
    let foreign_user = bob.forge(&dave, |doc| {
        peers(doc)
            .insert(
                ambre_core::PeerKey::of(bob.signer().peer).as_str(),
                entry(alice.user).into_bytes(),
            )
            .expect("insert");
    });

    let was = dave.everything();
    for (seq, delta) in [(1, &foreign_key), (2, &foreign_user)] {
        assert_eq!(
            refusal(
                dave.state
                    .apply_signed(segment, Seq::<Relay>::new(seq), delta, bob.signer())
            ),
            Some(Refusal::ForeignEntry)
        );
    }
    assert_eq!(dave.everything(), was);
}

// --- MURMURE-079 ---

#[test]
fn two_peers_accept_and_refuse_the_same_deltas() {
    let mut alice = founder(ChannelType::Public);
    let bob = join(&alice);
    let segment = alice.segment();
    let good = alice
        .state
        .send(&draft("first"), alice.user, NOW)
        .expect("send");
    let forged = alice
        .state
        .send(&draft("as bob"), bob.user, NOW)
        .expect("send");
    let own = alice
        .state
        .send(&draft("again"), alice.user, NOW)
        .expect("send");
    let deltas = [
        (&good.delta, alice.signer()),
        (&forged.delta, alice.signer()),
        (&own.delta, bob.signer()),
    ];

    let mut carol = join(&bob);
    let mut dave = join(&bob);
    let verdicts = |member: &mut Member| -> Vec<Option<Refusal>> {
        deltas
            .iter()
            .zip(1..)
            .map(|((delta, by), seq)| {
                refusal(
                    member
                        .state
                        .apply_signed(segment, Seq::<Relay>::new(seq), delta, *by),
                )
            })
            .collect()
    };
    let on_carol = verdicts(&mut carol);
    assert_eq!(on_carol, verdicts(&mut dave));
    assert_eq!(
        on_carol,
        [
            None,
            Some(Refusal::ForeignAuthor),
            Some(Refusal::NotSigners)
        ]
    );
    assert_eq!(
        carol
            .doc()
            .get_list(Root::Messages.as_str())
            .get_deep_value(),
        dave.doc()
            .get_list(Root::Messages.as_str())
            .get_deep_value()
    );
}

// --- MURMURE-029 ---

#[test]
fn a_delta_refused_while_the_channel_opens_is_left_out() {
    let mut alice = founder(ChannelType::Public);
    let bob = join(&alice);
    let state = &alice.state;
    let meta_id = state.meta_id();
    let segment = alice.segment();
    let meta = state.snapshot(meta_id.document_id()).expect("meta");
    let snapshot = state.snapshot(segment).expect("segment");
    let good = alice
        .state
        .send(&draft("kept"), alice.user, NOW)
        .expect("send");
    let forged = alice
        .state
        .send(&draft("as bob"), bob.user, NOW)
        .expect("send");

    let mut opening = OpeningChannel::new(alice.state.channel_id(), meta_id);
    assert_eq!(
        opening.receive(meta_id.document_id(), (&meta).into()),
        Receipt::Kept
    );
    assert!(matches!(
        opening.ready(meta_id.document_id()),
        Ok(Opening::OpenSegments(_))
    ));
    assert_eq!(opening.receive(segment, (&snapshot).into()), Receipt::Kept);
    opening
        .receive_signed(segment, Seq::<Relay>::new(1), &good.delta, alice.signer())
        .expect("kept until ready");
    opening
        .receive_signed(segment, Seq::<Relay>::new(2), &forged.delta, alice.signer())
        .expect("kept until ready");
    // Bytes that read as no update are refused on arrival.
    assert!(matches!(
        opening.receive_signed(
            segment,
            Seq::<Relay>::new(3),
            &Payload::<DeltaBytes>::new(b"loro".to_vec()),
            alice.signer()
        ),
        Err(MurmureError::Refused(Refusal::Binary))
    ));
    let Ok(Opening::Open(opened)) = opening.ready(segment) else {
        panic!("the channel opens");
    };
    let texts: Vec<String> = opened
        .messages(opened.active_id())
        .expect("read")
        .into_iter()
        .map(|m| m.text)
        .collect();
    assert_eq!(texts, ["kept"]);
    assert_eq!(opened.delivered(segment), Seq::<Relay>::new(3));
}

#[test]
fn a_meta_delta_under_another_peer_is_refused() {
    let mut alice = founder(ChannelType::Direct);
    let mut bob = join(&alice);
    let named = alice
        .state
        .name_direct(Some(&crate::logic::fit_name("us")))
        .expect("name");
    let meta = named.meta.document_id();
    let by = Signer {
        nonce: crate::logic::delta::TEST_NONCE,
        peer: alice.state.peer(meta).expect("a session"),
        user: Some(alice.user),
    };
    let elsewhere = Signer {
        peer: ambre_core::PeerId::new(by.peer.get() + 1),
        ..by
    };
    assert_eq!(
        refusal(
            bob.state
                .apply_signed(meta, Seq::<Relay>::new(1), &named.delta, elsewhere)
        ),
        Some(Refusal::NotSigners)
    );
    assert_eq!(bob.state.name(), None);
    bob.state
        .apply_signed(meta, Seq::<Relay>::new(2), &named.delta, by)
        .expect("accepted");
    assert_eq!(
        bob.state.name().as_ref().map(ambre_core::Validated::as_str),
        Some("us")
    );
}

// --- AUTHOR-033 ---

/// The nonce of another session, which a second preimage of a member's PeerID
/// would carry.
const OTHER_NONCE: ambre_core::FixedBytes<ambre_core::SessionNonce> =
    ambre_core::FixedBytes::from_array([8; 16]);

/// A segment delta under Alice's PeerID carries another nonce than her entry
/// registered. It is refused whole, and the document stays as it was. Her own
/// session's next delta lands.
#[test]
fn a_segment_delta_under_a_peer_id_another_session_registered_is_refused() {
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let segment = bob.segment();
    let first = alice
        .state
        .send(&draft("first"), alice.user, NOW)
        .expect("send");
    bob.state
        .apply_signed(segment, Seq::<Relay>::new(1), &first.delta, alice.signer())
        .expect("her session registers her PeerID");
    let second = alice
        .state
        .send(&draft("second"), alice.user, NOW)
        .expect("send");
    let claimed = Signer {
        nonce: OTHER_NONCE,
        ..alice.signer()
    };
    let was = bob.everything();
    assert_eq!(
        refusal(
            bob.state
                .apply_signed(segment, Seq::<Relay>::new(2), &second.delta, claimed)
        ),
        Some(Refusal::PeerClaimed)
    );
    assert_eq!(bob.everything(), was);
    bob.state
        .apply_signed(segment, Seq::<Relay>::new(3), &second.delta, alice.signer())
        .expect("her own session writes on");
}

/// A `meta` delta under Alice's PeerID, signed for another session, is
/// refused, and the name stays the one her session wrote.
#[test]
fn a_meta_delta_under_a_peer_id_another_session_registered_is_refused() {
    let mut alice = founder(ChannelType::Direct);
    let mut bob = join(&alice);
    let named = alice
        .state
        .name_direct(Some(&crate::logic::fit_name("us")))
        .expect("name");
    let meta = named.meta.document_id();
    let by = Signer {
        nonce: crate::logic::delta::TEST_NONCE,
        peer: alice.state.peer(meta).expect("a session"),
        user: Some(alice.user),
    };
    bob.state
        .apply_signed(meta, Seq::<Relay>::new(1), &named.delta, by)
        .expect("accepted");
    let renamed = alice
        .state
        .name_direct(Some(&crate::logic::fit_name("them")))
        .expect("name");
    let claimed = Signer {
        nonce: OTHER_NONCE,
        ..by
    };
    assert_eq!(
        refusal(
            bob.state
                .apply_signed(meta, Seq::<Relay>::new(2), &renamed.delta, claimed)
        ),
        Some(Refusal::PeerClaimed)
    );
    assert_eq!(
        bob.state.name().as_ref().map(ambre_core::Validated::as_str),
        Some("us")
    );
}

// --- AUTHOR-037 ---

/// A `meta` delta under Alice's PeerID reaches Bob while the channel opens,
/// signed for another session. The open leaves it out, and the name stays the
/// one her session wrote. The same delta under her own session lands.
#[test]
fn a_meta_delta_before_the_open_under_a_peer_id_another_session_registered_is_refused() {
    let mut alice = founder(ChannelType::Direct);
    let meta = alice.state.meta_id();
    let meta_snapshot = alice.state.snapshot(meta.document_id()).expect("meta");
    let segment = alice.state.snapshot(alice.segment()).expect("segment");
    let named = alice
        .state
        .name_direct(Some(&crate::logic::fit_name("us")))
        .expect("name");
    let renamed = alice
        .state
        .name_direct(Some(&crate::logic::fit_name("them")))
        .expect("name");
    let by = Signer {
        nonce: crate::logic::delta::TEST_NONCE,
        peer: alice.state.peer(meta.document_id()).expect("a session"),
        user: Some(alice.user),
    };
    // Bob opens the channel, and both deltas arrive before `meta` is ready.
    let open_with = |second: Signer| {
        let mut opening = OpeningChannel::new(alice.state.channel_id(), meta);
        let meta_id = meta.document_id();
        assert_eq!(
            opening.receive(meta_id, (&meta_snapshot).into()),
            Receipt::Kept
        );
        opening
            .receive_signed(meta_id, Seq::<Relay>::new(1), &named.delta, by)
            .expect("kept");
        opening
            .receive_signed(meta_id, Seq::<Relay>::new(2), &renamed.delta, second)
            .expect("kept until the open");
        assert!(matches!(
            opening.ready(meta_id),
            Ok(Opening::OpenSegments(_))
        ));
        let active = alice.segment();
        assert_eq!(opening.receive(active, (&segment).into()), Receipt::Kept);
        match opening.ready(active) {
            Ok(Opening::Open(state)) => state,
            other => panic!("the channel opens: {other:?}"),
        }
    };
    let name = |state: &ChannelState| state.name().map(|n| n.as_str().to_owned());
    let claimed = Signer {
        nonce: OTHER_NONCE,
        ..by
    };
    assert_eq!(name(&open_with(claimed)).as_deref(), Some("us"));
    assert_eq!(name(&open_with(by)).as_deref(), Some("them"));
}

// --- MURMURE-678 ---

/// The `id` of the first message map of `update`, rewritten to `id`.
fn with_id(update: &mut loro::json::JsonSchema, id: &str) {
    for op in update.changes.iter_mut().flat_map(|c| c.ops.iter_mut()) {
        if let loro::json::JsonOpContent::Map(loro::json::MapOp::Insert { key, value }) =
            &mut op.content
            && MessageKey::parse(key) == Some(MessageKey::Id)
        {
            *value = LoroValue::from(id);
            return;
        }
    }
    panic!("the update creates a message");
}

/// The check refuses a message under an identifier another message holds. It
/// refuses an identifier written later, and one identifier on two messages.
/// The echo of a sent message passes.
#[test]
fn a_message_identifier_another_message_holds_is_refused() {
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let segment = bob.segment();
    let sent = alice
        .state
        .send(&draft("alice wrote this"), alice.user, NOW)
        .expect("send");
    bob.state
        .apply_signed(segment, Seq::<Relay>::new(1), &sent.delta, alice.signer())
        .expect("accepted");
    // Her own delta, back from the relay, changes nothing and passes.
    alice
        .state
        .apply_signed(segment, Seq::<Relay>::new(1), &sent.delta, alice.signer())
        .expect("the echo");
    let held = alice.state.messages(alice.state.active_id()).expect("read")[0].id;
    let was = alice.everything();

    // A new message of bob's under alice's identifier.
    let mine = bob
        .state
        .send(&draft("mallory"), bob.user, NOW)
        .expect("send");
    let mut update = crate::logic::delta::read(&mine.delta).expect("read");
    with_id(&mut update, &held.to_string());
    let forged = crate::logic::delta::encode(&update).expect("encode");
    assert_eq!(
        refusal(
            alice
                .state
                .apply_signed(segment, Seq::<Relay>::new(2), &forged, bob.signer())
        ),
        Some(Refusal::MessageId)
    );
    assert_eq!(alice.everything(), was);

    // The same identifier, written later on bob's own message.
    alice
        .state
        .apply_signed(segment, Seq::<Relay>::new(3), &mine.delta, bob.signer())
        .expect("bob's own message");
    let was_with_bob = alice.everything();
    let renamed = bob.forge(&alice, |doc| {
        message_at(doc, 1)
            .insert(MessageKey::Id, held.to_string())
            .expect("rewrite");
    });
    assert_eq!(
        refusal(
            alice
                .state
                .apply_signed(segment, Seq::<Relay>::new(4), &renamed, bob.signer())
        ),
        Some(Refusal::MessageId)
    );
    assert_eq!(alice.everything(), was_with_bob);

    // Two new messages under one fresh identifier.
    let fresh = ambre_core::id::Id::<ambre_core::id::Message>::mint().to_string();
    let doubled = bob.forge(&alice, |doc| {
        for _ in 0..2 {
            let map = crate::logic::document::schema::Fields::<MessageKey>::new(
                doc.get_list(Root::Messages.as_str())
                    .push_container(LoroMap::new())
                    .expect("push"),
            );
            map.insert(MessageKey::Id, fresh.as_str()).expect("id");
            map.insert(MessageKey::Author, bob.user.to_string())
                .expect("author");
        }
    });
    assert_eq!(
        refusal(
            alice
                .state
                .apply_signed(segment, Seq::<Relay>::new(5), &doubled, bob.signer())
        ),
        Some(Refusal::MessageId)
    );
    assert_eq!(alice.everything(), was_with_bob);
    let messages = alice.state.messages(alice.state.active_id()).expect("read");
    assert_eq!(messages[0].author, alice.user);
    assert_eq!(messages[0].text, "alice wrote this");
}

// --- MURMURE-679 ---

/// Once the segment exists, the check refuses a write to its `header` or its
/// `meta` root. It refuses a write to a root a segment does not hold.
#[test]
fn a_write_to_the_header_or_another_root_of_a_segment_is_refused() {
    let mut alice = founder(ChannelType::Public);
    let bob = join(&alice);
    let segment = bob.segment();
    let was = alice.everything();
    let forgeries: [&dyn Fn(&LoroDoc); 4] = [
        &|doc: &LoroDoc| {
            crate::logic::document::schema::header(doc)
                .insert(
                    crate::logic::document::schema::HeaderKey::Channel,
                    Id::<Channel>::mint().to_string(),
                )
                .expect("forge");
        },
        &|doc: &LoroDoc| {
            crate::logic::document::schema::header(doc)
                .delete(crate::logic::document::schema::HeaderKey::Kind)
                .expect("forge");
        },
        &|doc: &LoroDoc| {
            doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 99_i64)
                .expect("forge");
        },
        &|doc: &LoroDoc| {
            doc.get_map("elsewhere")
                .insert("key", "value")
                .expect("forge");
        },
    ];
    for (forge, seq) in forgeries.iter().zip(1..) {
        let forged = bob.forge(&alice, forge);
        assert_eq!(
            refusal(alice.state.apply_signed(
                segment,
                Seq::<Relay>::new(seq),
                &forged,
                bob.signer()
            )),
            Some(Refusal::ForeignRoot)
        );
    }
    assert_eq!(alice.everything(), was);
}

// --- MURMURE-681 ---

/// The check refuses a new message or a new `reactions` map that names a
/// held container. No delta then reaches a held container through the rule
/// of a fresh one.
#[test]
fn a_created_container_that_names_another_operation_is_refused() {
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let segment = bob.segment();
    let sent = alice
        .state
        .send(&draft("alice wrote this"), alice.user, NOW)
        .expect("send");
    bob.state
        .apply_signed(segment, Seq::<Relay>::new(1), &sent.delta, alice.signer())
        .expect("accepted");
    let Some(ValueOrContainer::Container(Container::Map(held))) =
        bob.doc().get_list(Root::Messages.as_str()).get(0)
    else {
        panic!("a message is a map");
    };
    let held = loro::ContainerTrait::id(&held);
    let was = alice.everything();
    let mine = bob.state.send(&draft("mine"), bob.user, NOW).expect("send");

    let retarget = |key: Option<MessageKey>| {
        let mut update = crate::logic::delta::read(&mine.delta).expect("read");
        for op in update.changes.iter_mut().flat_map(|c| c.ops.iter_mut()) {
            match (&mut op.content, key) {
                (
                    loro::json::JsonOpContent::List(loro::json::ListOp::Insert { value, .. }),
                    None,
                ) => value[0] = LoroValue::Container(held.clone()),
                (
                    loro::json::JsonOpContent::Map(loro::json::MapOp::Insert { key: k, value }),
                    Some(wanted),
                ) if MessageKey::parse(k) == Some(wanted) => {
                    *value = LoroValue::Container(held.clone());
                }
                _ => {}
            }
        }
        crate::logic::delta::encode(&update).expect("encode")
    };
    assert_eq!(
        refusal(alice.state.apply_signed(
            segment,
            Seq::<Relay>::new(2),
            &retarget(Some(MessageKey::Reactions)),
            bob.signer()
        )),
        Some(Refusal::ForeignReaction)
    );
    assert_eq!(
        refusal(alice.state.apply_signed(
            segment,
            Seq::<Relay>::new(3),
            &retarget(None),
            bob.signer()
        )),
        Some(Refusal::Malformed)
    );
    assert_eq!(alice.everything(), was);
}

// --- MURMURE-680 ---

/// A delta the check passes and Loro refuses is left out of a document that
/// opens, and the rest of the document opens.
#[test]
fn a_delta_loro_refuses_is_left_out_of_an_opening_document() {
    let mut alice = founder(ChannelType::Public);
    let bob = join(&alice);
    let mine = alice
        .state
        .send(&draft("mine"), alice.user, NOW)
        .expect("send");
    // A container named inside a plain value: Loro refuses the update whole.
    let mut update = crate::logic::delta::read(&mine.delta).expect("read");
    let inner = loro::ContainerID::new_normal(
        loro::ID::new(alice.signer().peer.get(), 0),
        loro::ContainerType::Map,
    );
    for op in update.changes.iter_mut().flat_map(|c| c.ops.iter_mut()) {
        if let loro::json::JsonOpContent::Map(loro::json::MapOp::Insert { key, value }) =
            &mut op.content
            && MessageKey::parse(key) == Some(MessageKey::Ts)
        {
            *value = LoroValue::List(vec![LoroValue::Container(inner.clone())].into());
        }
    }
    let doc = LoroDoc::new();
    doc.import(&bob.doc().export(ExportMode::Snapshot).expect("export"))
        .expect("import");
    let was = written(&doc);
    crate::logic::delta::import_arrivals(
        &doc,
        vec![crate::logic::delta::Arrival::Signed {
            seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
            update,
            signer: alice.signer(),
        }],
        bob.segment(),
        crate::logic::delta::Rules::Segment,
    )
    .expect("the document opens");
    assert_eq!(written(&doc), was);
}

// --- MURMURE-890 ---

/// Alice sends a third message, and her delta is changed to place it first,
/// before the two Bob holds. Bob refuses it, and his copy holds nothing new.
/// The delta as sent lands at the end (audit `W427`).
#[test]
fn a_message_placed_before_the_end_its_writer_held_is_refused() {
    use loro::json::{JsonOpContent, ListOp};
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let segment = alice.segment();
    for (seq, text) in [(1, "one"), (2, "two")] {
        let sent = alice
            .state
            .send(&draft(text), alice.user, NOW)
            .expect("send");
        bob.state
            .apply_signed(segment, Seq::<Relay>::new(seq), &sent.delta, alice.signer())
            .expect("lands");
    }
    let third = alice
        .state
        .send(&draft("three"), alice.user, NOW)
        .expect("send");
    let mut moved = crate::logic::delta::read(&third.delta).expect("a JSON update");
    let mut placed = 0;
    for op in moved.changes.iter_mut().flat_map(|c| c.ops.iter_mut()) {
        if let JsonOpContent::List(ListOp::Insert { pos, .. }) = &mut op.content {
            *pos = 0;
            placed += 1;
        }
    }
    assert_eq!(placed, 1, "one message insert");
    let moved = crate::logic::delta::encode(&moved).expect("encode");
    let was = bob.everything();
    assert_eq!(
        refusal(
            bob.state
                .apply_signed(segment, Seq::<Relay>::new(3), &moved, alice.signer())
        ),
        Some(Refusal::Misplaced)
    );
    assert_eq!(bob.everything(), was);
    bob.state
        .apply_signed(segment, Seq::<Relay>::new(4), &third.delta, alice.signer())
        .expect("the delta as sent lands");
}

/// Bob joins, takes Alice's message, then sends his first. His delta holds
/// his registry entry in one change, and his message in a later change. The
/// message change depends on the entry change, and the end of the list
/// counts there too. The message lands.
#[test]
fn a_first_message_after_its_entry_in_one_delta_is_appended() {
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let segment = alice.segment();
    let sent = alice
        .state
        .send(&draft("one"), alice.user, NOW)
        .expect("send");
    bob.state
        .apply_signed(segment, Seq::<Relay>::new(1), &sent.delta, alice.signer())
        .expect("lands");
    let first = bob.state.send(&draft("two"), bob.user, NOW).expect("send");
    let update = crate::logic::delta::read(&first.delta).expect("a JSON update");
    assert!(update.changes.len() > 1, "the entry and the message apart");
    alice
        .state
        .apply_signed(segment, Seq::<Relay>::new(2), &first.delta, bob.signer())
        .expect("the first message of a session lands");
    let texts: Vec<String> = alice
        .state
        .messages(alice.state.active_id())
        .expect("read")
        .into_iter()
        .map(|message| message.text)
        .collect();
    assert_eq!(texts, ["one", "two"]);
}

// --- MURMURE-885 ---

/// Alice's second message reaches Bob before her first. It waits on an
/// operation his copy lacks, so it is refused and changes nothing. Loro
/// would hold it back and apply it later with no check (audit `W421`).
#[test]
fn a_delta_that_waits_on_an_operation_the_document_lacks_is_refused() {
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let first = alice
        .state
        .send(&draft("one"), alice.user, NOW)
        .expect("send");
    let second = alice
        .state
        .send(&draft("two"), alice.user, NOW)
        .expect("send");
    let segment = alice.segment();
    let was = bob.everything();
    assert_eq!(
        refusal(bob.state.apply_signed(
            segment,
            Seq::<Relay>::new(1),
            &second.delta,
            alice.signer()
        )),
        Some(Refusal::Waiting)
    );
    assert_eq!(bob.everything(), was);
    bob.state
        .apply_signed(segment, Seq::<Relay>::new(2), &first.delta, alice.signer())
        .expect("the first lands");
    bob.state
        .apply_signed(segment, Seq::<Relay>::new(3), &second.delta, alice.signer())
        .expect("the second lands after it");
}

/// `MURMURE-894`: a delta names one thread at most. Alice sets the `thread`
/// field of two of her own messages in one delta, and Bob refuses it. One
/// name in one delta passes.
#[test]
fn a_delta_that_names_two_threads_is_refused() {
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let segment = bob.segment();
    for (seq, text) in [(1, "one"), (2, "two")] {
        let sent = alice
            .state
            .send(&draft(text), alice.user, NOW)
            .expect("send");
        bob.state
            .apply_signed(segment, Seq::<Relay>::new(seq), &sent.delta, alice.signer())
            .expect("accepted");
    }
    let name = |doc: &LoroDoc, at: usize| {
        message_at(doc, at)
            .insert(MessageKey::Thread, Id::<Document>::mint().to_string())
            .expect("name");
    };
    let two = alice.forge(&bob, |doc| {
        name(doc, 0);
        name(doc, 1);
    });
    assert_eq!(
        refusal(
            bob.state
                .apply_signed(segment, Seq::<Relay>::new(3), &two, alice.signer())
        ),
        Some(Refusal::ThreadNames)
    );
    let one = alice.forge(&bob, |doc| name(doc, 0));
    assert_eq!(
        refusal(
            bob.state
                .apply_signed(segment, Seq::<Relay>::new(3), &one, alice.signer())
        ),
        None
    );
}

// --- MURMURE-895 ---

/// Bob plants a message past the end of the list, made to wait on the next
/// operation of Alice (audit `W428`). Carol refuses it before import, and
/// Alice's next message then lands on her copy. The same insert on what Carol
/// holds is refused too. Loro alone holds the planted change back until
/// Alice's delta releases it. Loro then fails to apply the state and rolls
/// back both, so Alice's message is lost. A Loro that fixes this fails the
/// last assertion, and the refusal still stands.
#[test]
fn a_change_planted_past_the_end_to_wait_on_another_member_is_refused() {
    use loro::ID;
    use loro::json::{JsonOpContent, ListOp};
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let mut carol = join(&alice);
    let segment = alice.segment();
    let alice_peer = alice.signer().peer.get();
    let next = alice
        .doc()
        .oplog_vv()
        .get(&alice_peer)
        .copied()
        .unwrap_or(0);
    let planted = bob
        .state
        .send(&draft("planted"), bob.user, NOW)
        .expect("send");
    let mut past_end = crate::logic::delta::read(&planted.delta).expect("a JSON update");
    let mut moved = 0;
    for op in past_end.changes.iter_mut().flat_map(|c| c.ops.iter_mut()) {
        if let JsonOpContent::List(ListOp::Insert { pos, .. }) = &mut op.content {
            *pos = 1000;
            moved += 1;
        }
    }
    assert_eq!(moved, 1, "one message insert");
    let mut waiting = past_end.clone();
    for change in &mut waiting.changes {
        change.deps.push(ID::new(alice_peer, next));
    }
    let bare = carol.doc().fork();
    let was = carol.everything();
    for (seq, update, refused) in [
        (1, &waiting, Refusal::Waiting),
        (2, &past_end, Refusal::Misplaced),
    ] {
        let bytes = crate::logic::delta::encode(update).expect("encode");
        assert_eq!(
            refusal(carol.state.apply_signed(
                segment,
                Seq::<Relay>::new(seq),
                &bytes,
                bob.signer()
            )),
            Some(refused)
        );
        assert_eq!(carol.everything(), was);
    }
    let sent = alice
        .state
        .send(&draft("after"), alice.user, NOW)
        .expect("send");
    carol
        .state
        .apply_signed(segment, Seq::<Relay>::new(3), &sent.delta, alice.signer())
        .expect("Alice's message lands");
    let messages = |doc: &LoroDoc| doc.get_list(Root::Messages.as_str()).len();
    assert_eq!(messages(carol.doc()), 1);

    // Loro alone, with no check before it.
    let held_back = bare
        .import_json_updates(waiting)
        .expect("Loro holds it back");
    assert!(held_back.pending.is_some(), "the planted change waits");
    let released = bare.import_json_updates(crate::logic::delta::read(&sent.delta).expect("JSON"));
    assert!(released.is_err(), "the release fails the state");
    assert_eq!(messages(&bare), 0, "and Alice's message is rolled back");
}

// --- MURMURE-002, MURMURE-678 ---

/// Mallory learns the identifier of Alice's next message and claims it first,
/// on her own new message. The relay hands that claim to Carol alone (audit
/// `W408`). The identifier derives from the operation that creates
/// Alice's map, so no peer takes Mallory's claim. Alice's message then lands
/// at Bob and at Carol alike, under its identifier. Mallory's own message,
/// under the identifier her map derives, lands as well.
#[test]
fn a_message_identifier_claimed_first_by_another_member_reaches_every_peer() {
    let mut alice = founder(ChannelType::Public);
    let mallory = join(&alice);
    let mut bob = join(&alice);
    let mut carol = join(&alice);
    let segment = alice.segment();
    let sent = alice
        .state
        .send(&draft("alice wrote this"), alice.user, NOW)
        .expect("send");
    let MurmureEvent::Messages { messages, .. } = &sent.event else {
        panic!("the sent message");
    };
    let claimed = messages[0].id;
    let mut mallory = mallory;
    let own = mallory
        .state
        .send(&draft("mallory"), mallory.user, NOW)
        .expect("send");
    let mut update = crate::logic::delta::read(&own.delta).expect("read");
    with_id(&mut update, &claimed.to_string());
    let claim = crate::logic::delta::encode(&update).expect("encode");
    let was = carol.everything();
    assert_eq!(
        refusal(
            carol
                .state
                .apply_signed(segment, Seq::<Relay>::new(1), &claim, mallory.signer())
        ),
        Some(Refusal::MessageId)
    );
    assert_eq!(carol.everything(), was);
    for (peer, seq) in [(&mut carol, 2), (&mut bob, 1)] {
        peer.state
            .apply_signed(segment, Seq::<Relay>::new(seq), &sent.delta, alice.signer())
            .expect("Alice's message lands");
        peer.state
            .apply_signed(
                segment,
                Seq::<Relay>::new(seq + 1),
                &own.delta,
                mallory.signer(),
            )
            .expect("Mallory's own message lands");
    }
    let read = |member: &Member| {
        member
            .state
            .messages(member.state.active_id())
            .expect("read")
            .into_iter()
            .map(|m| (m.id, m.author, m.text))
            .collect::<Vec<_>>()
    };
    assert_eq!(read(&bob), read(&carol));
    assert!(
        read(&carol).iter().any(|(id, author, text)| *id == claimed
            && *author == alice.user
            && text == "alice wrote this"),
        "Alice's message holds its identifier at every peer"
    );
}
