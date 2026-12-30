//! The fold of the amendments of a final segment against its contract rows.
//! They hold when the fold lease is asked, the fold snapshot the holder
//! builds, the check another member runs, and the fold every member settles.

use ambre_bus::Char;
use ambre_core::index::Span;
use std::collections::HashMap;

use crate::PinStep;
use crate::message::PinShown;
use crate::message::{MessageDraft, MessageView, MurmureEvent, StyleMark, TextStyle};
use ambre_bus::{Authored, FoldAnswer, Instant, SnapshotVerdict};
use ambre_core::id::{Channel, Document, Id, Lease, Message, Segment, User};
use ambre_core::{DeltaBytes, Payload, PeerEntryBytes, Relay, Seq, SnapshotBytes};
use loro::{Container, ExportMode, LoroDoc, ValueOrContainer};

use crate::logic::document::schema::{MessageKey, Root, SegmentKey};
use crate::logic::error::MurmureError;
use crate::logic::session::next_peer;
use crate::{ChangeTarget, ChannelState, ChannelType, FINALIZE_RETRY, FOLD_DELAY, Replay, Signer};
use ambre_core::{Ms, TimeSpan};

const NOW: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);
const LEASE_MS: u64 = 30_000;

fn at(ms: u64) -> Instant<Authored> {
    Instant::<Authored>::new(NOW.get() + ms)
}

/// The style the amendments put on the edited message.
fn bold() -> StyleMark {
    StyleMark {
        style: TextStyle::Bold,
        range: Span::<Char>::from_usize_range(1..3),
    }
}

fn draft(text: &str) -> MessageDraft {
    MessageDraft {
        text: text.to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
    }
}

/// A second member's copy of `state`, opened from its live segments.
fn peer_of(state: &ChannelState) -> ChannelState {
    let segments: HashMap<Id<Segment>, Payload<SnapshotBytes>> = state
        .held_segments()
        .into_iter()
        .map(|segment| {
            let bytes = state.snapshot(segment.document_id()).expect("segment");
            (segment, bytes)
        })
        .collect();
    let meta = state.snapshot(state.meta_id().document_id()).expect("meta");
    ChannelState::open(state.channel_id(), state.meta_id(), &meta, &segments)
        .expect("peer")
        .identify()
}

/// Alice's channel with a final segment holding "one", "two" and "three".
/// Its amendments edit the first and delete the second, and the relay
/// numbered their three deltas, header first.
struct Amended {
    alice: ChannelState,
    author: Id<User>,
    segment: Id<Segment>,
    amendments: Id<Document>,
    ids: Vec<Id<Message>>,
    /// The `meta` delta that names the amendments.
    meta: Payload<DeltaBytes>,
    /// The three amendment deltas, in the relay's order.
    deltas: Vec<Payload<DeltaBytes>>,
    /// The final snapshot of the segment, as the relay holds it.
    sealed: Payload<SnapshotBytes>,
}

fn amended() -> Amended {
    let styled = MessageDraft {
        styles: vec![bold()],
        ..draft("uno")
    };
    amended_with(&draft("one"), &styled)
}

/// [`amended`], with `first` as the first message and `edit` as its edit.
fn amended_with(first: &MessageDraft, edit: &MessageDraft) -> Amended {
    let author = Id::<User>::mint();
    let mut alice = ChannelState::create(Id::<Channel>::mint(), ChannelType::Public, None, NOW)
        .expect("create")
        .with_segment_size(ambre_core::Count::<ambre_bus::Messages>::new(3))
        .identify();
    for message in [first, &draft("two"), &draft("three")] {
        alice.send(message, author, NOW).expect("send");
    }
    let segment = alice.wants_close().expect("full");
    let successor = Id::<Segment>::mint();
    alice
        .close_into(segment, successor, crate::Successor::Created)
        .expect("close");
    let peer = next_peer();
    alice
        .adopt_session(
            successor.document_id(),
            peer,
            Payload::<PeerEntryBytes>::new(peer.get().to_le_bytes().to_vec()),
        )
        .expect("adopt");
    assert_eq!(alice.lease_to_ask(NOW), Some(segment));
    alice.lease_granted(
        segment,
        Id::<Lease>::mint(),
        ambre_core::Seq::<ambre_core::Relay>::new(0),
        TimeSpan::<Ms>::new(LEASE_MS),
    );
    let sealed = alice
        .final_snapshot(NOW, ambre_core::Seq::<ambre_core::Relay>::new(0))
        .expect("export")
        .expect("in");
    alice.mark_final(segment).expect("mark");
    assert_eq!(alice.final_segments(), vec![segment]);

    let ChangeTarget::Create(amendments) = alice.change_target(segment, NOW).expect("target")
    else {
        panic!("a final segment with no amendments creates them");
    };
    let peer = next_peer();
    let first = alice
        .adopt_session(
            amendments,
            peer,
            Payload::<PeerEntryBytes>::new(peer.get().to_le_bytes().to_vec()),
        )
        .expect("adopt")
        .expect("the header travels");
    let meta = alice
        .amendments_linked(segment, amendments)
        .expect("link")
        .meta
        .expect("meta names them");
    let ids: Vec<Id<Message>> = alice
        .messages(segment)
        .expect("held")
        .iter()
        .map(|m| m.id)
        .collect();
    let edited = alice
        .edit(segment, ids[0], edit, author)
        .expect("edit")
        .expect("a change");
    let deleted = alice.delete(segment, ids[1], author).expect("delete");
    let deltas = vec![first, edited.delta, deleted.delta];
    let mut amended = Amended {
        alice,
        author,
        segment,
        amendments,
        ids,
        meta,
        deltas,
        sealed: sealed.payload,
    };
    // The relay echoes each delta to its author.
    let alice_signer = amended.signer();
    for (seq, delta) in (1..).zip(amended.deltas.clone()) {
        amended
            .alice
            .apply_signed(amendments, Seq::<Relay>::new(seq), &delta, alice_signer)
            .expect("echo");
    }
    amended
}

impl Amended {
    fn signer(&self) -> Signer {
        Signer {
            nonce: crate::logic::delta::TEST_NONCE,
            peer: self.alice.peer(self.amendments).expect("a session"),
            user: Some(self.author),
        }
    }

    /// A member's copy holding the final segment, whose `meta` names the
    /// amendments.
    fn loading(&self) -> ChannelState {
        let mut copy = peer_of(&self.alice);
        copy.apply_remote(copy.meta_id().document_id(), (&self.meta).into())
            .expect("meta");
        copy.load_older(self.segment, &self.sealed)
            .expect("the final snapshot loads");
        copy
    }

    /// Bob's copy, holding the first `received` amendment deltas.
    fn bob(&self, received: usize) -> ChannelState {
        let mut bob = self.loading();
        assert_eq!(bob.amendments_to_open(), [self.amendments]);
        let signer = self.signer();
        for (seq, delta) in (1..).zip(&self.deltas).take(received) {
            bob.apply_signed(self.amendments, Seq::<Relay>::new(seq), delta, signer)
                .expect("waits");
        }
        bob.older_ready(self.amendments).expect("admitted");
        assert_eq!(bob.amendments_id(self.segment), Some(self.amendments));
        bob
    }

    /// Alice takes the fold lease and builds the fold snapshot.
    fn fold(&mut self) -> crate::FoldSnapshot {
        assert_eq!(self.alice.fold_lease_to_ask(NOW), Some(self.segment));
        self.alice.fold_answered(
            self.segment,
            FoldAnswer::Granted {
                lease: Id::<Lease>::mint(),
                horizon: ambre_core::Seq::<ambre_core::Relay>::new(0),
                amendments: self.amendments,
                amendments_seq: ambre_core::Seq::<ambre_core::Relay>::new(3),
                expires_in: TimeSpan::<Ms>::new(LEASE_MS),
            },
        );
        self.alice
            .fold_snapshot(NOW)
            .expect("fold")
            .expect("every amendment is in")
    }
}

fn messages_of(event: &MurmureEvent) -> &[MessageView] {
    let MurmureEvent::Messages { messages, .. } = event else {
        panic!("messages");
    };
    messages
}

fn holds(bytes: &[u8], word: &str) -> bool {
    bytes.windows(word.len()).any(|w| w == word.as_bytes())
}

// --- MURMURE-075 ---

/// The fold lease is asked at the first tick past the link of the
/// amendments, then as late as the relay says. A failure waits a delay that
/// doubles, and an accepted fold waits out the fold delay.
#[test]
fn the_fold_lease_is_asked_as_the_relay_says() {
    let Amended {
        mut alice, segment, ..
    } = amended();
    assert_eq!(
        alice.fold_lease_to_ask(NOW),
        Some(segment),
        "the first tick"
    );
    assert_eq!(alice.fold_lease_to_ask(NOW), None, "asked once");

    alice.fold_answered(
        segment,
        FoldAnswer::Deferred {
            retry_in: TimeSpan::<Ms>::new(5_000),
        },
    );
    assert_eq!(alice.fold_lease_to_ask(NOW), None, "the tick dates it");
    assert_eq!(alice.fold_lease_to_ask(at(4_999)), None);
    assert_eq!(alice.fold_lease_to_ask(at(5_000)), Some(segment));

    alice.fold_failed(segment);
    let base = 5_000;
    assert_eq!(alice.fold_lease_to_ask(at(base)), None, "the tick dates it");
    assert_eq!(
        alice.fold_lease_to_ask(at(base + FINALIZE_RETRY.get())),
        Some(segment)
    );
    alice.fold_failed(segment);
    let base = base + FINALIZE_RETRY.get();
    assert_eq!(alice.fold_lease_to_ask(at(base)), None);
    assert_eq!(
        alice.fold_lease_to_ask(at(base + FINALIZE_RETRY.get())),
        None,
        "the delay doubled"
    );
    assert_eq!(
        alice.fold_lease_to_ask(at(base + 2 * FINALIZE_RETRY.get())),
        Some(segment)
    );

    alice.fold_committed(segment);
    let base = base + 2 * FINALIZE_RETRY.get();
    assert_eq!(alice.fold_lease_to_ask(at(base)), None, "the tick dates it");
    assert_eq!(
        alice.fold_lease_to_ask(at(base + FOLD_DELAY.get() - 1)),
        None
    );
    assert_eq!(
        alice.fold_lease_to_ask(at(base + FOLD_DELAY.get())),
        Some(segment)
    );
}

/// A channel with no amendments asks for no fold lease.
#[test]
fn a_segment_without_amendments_asks_for_no_fold_lease() {
    let mut state = ChannelState::create(Id::<Channel>::mint(), ChannelType::Public, None, NOW)
        .expect("create")
        .identify();
    assert_eq!(state.fold_lease_to_ask(NOW), None);
    assert!(state.fold_snapshot(NOW).expect("fold").is_none());
}

/// The lease holder folds the amendments into a shallow snapshot of the
/// segment, once it holds them up to the number the relay returned. A new
/// copy loading it reads the folded messages, and fetches no amendments.
#[test]
fn the_lease_holder_folds_the_amendments_into_the_segment() {
    let mut amended = amended();
    let (segment, amendments) = (amended.segment, amended.amendments);
    let before = amended.alice.messages(segment).expect("held");
    assert_eq!(amended.alice.fold_lease_to_ask(NOW), Some(segment));
    let lease = Id::<Lease>::mint();
    amended.alice.fold_answered(
        segment,
        FoldAnswer::Granted {
            lease,
            horizon: ambre_core::Seq::<ambre_core::Relay>::new(0),
            amendments,
            amendments_seq: ambre_core::Seq::<ambre_core::Relay>::new(4),
            expires_in: TimeSpan::<Ms>::new(LEASE_MS),
        },
    );
    assert!(
        amended.alice.fold_snapshot(NOW).expect("fold").is_none(),
        "an amendment the relay numbered is missing"
    );
    amended.alice.fold_answered(
        segment,
        FoldAnswer::Granted {
            lease,
            horizon: ambre_core::Seq::<ambre_core::Relay>::new(0),
            amendments,
            amendments_seq: ambre_core::Seq::<ambre_core::Relay>::new(3),
            expires_in: TimeSpan::<Ms>::new(LEASE_MS),
        },
    );
    let fold = amended
        .alice
        .fold_snapshot(at(1))
        .expect("fold")
        .expect("in");
    assert_eq!((fold.segment, fold.lease), (segment, lease));
    assert_eq!(
        (fold.horizon, fold.amendments),
        (ambre_core::Seq::<ambre_core::Relay>::new(0), amendments)
    );
    assert_eq!(
        fold.amendments_seq,
        ambre_core::Seq::<ambre_core::Relay>::new(3)
    );
    assert!(holds(fold.payload.as_bytes(), "uno"));
    assert!(
        !holds(fold.payload.as_bytes(), "two"),
        "shallow: the deleted body is gone"
    );
    assert!(
        amended.alice.fold_snapshot(at(2)).expect("fold").is_none(),
        "built once"
    );
    assert_eq!(
        amended.alice.messages(segment).expect("held"),
        before,
        "this copy stays as it is"
    );

    // Carol opens the channel once `meta` marks the amendments folded.
    let mut bob = amended.bob(3);
    let marked = bob
        .mark_folded(segment, amendments)
        .expect("mark")
        .expect("a delta");
    let mut carol = peer_of(&bob);
    carol
        .apply_remote(carol.meta_id().document_id(), (&marked).into())
        .expect("meta");
    let loaded = carol
        .load_older(segment, &fold.payload)
        .expect("the fold loads");
    assert_eq!(carol.amendments_to_open(), [], "the fold holds them");
    let read = messages_of(&loaded).to_vec();
    assert_eq!(
        read.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(),
        ["uno", "", "three"]
    );
    assert_eq!(read[0].edited, crate::message::Revision::Edited);
    assert_eq!(read[1].deleted, crate::message::Deletion::Deleted);
    // `MURMURE-562`: the fold keeps the styles of the edit.
    assert_eq!(read[0].styles, [bold()]);
    assert_eq!(read, before, "the fold reads as the amendments did");
}

/// A lease naming other amendments than this copy holds fails, and is asked
/// again past the retry delay. One that runs out is asked again.
#[test]
fn a_fold_lease_at_odds_with_this_copy_is_asked_again() {
    let Amended {
        mut alice,
        segment,
        amendments,
        ..
    } = amended();
    assert_eq!(alice.fold_lease_to_ask(NOW), Some(segment));
    alice.fold_answered(
        segment,
        FoldAnswer::Granted {
            lease: Id::<Lease>::mint(),
            horizon: ambre_core::Seq::<ambre_core::Relay>::new(0),
            amendments: Id::<Document>::mint(),
            amendments_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
            expires_in: TimeSpan::<Ms>::new(LEASE_MS),
        },
    );
    assert!(alice.fold_snapshot(NOW).expect("fold").is_none());
    assert_eq!(alice.fold_lease_to_ask(NOW), None, "the tick dates it");
    assert_eq!(
        alice.fold_lease_to_ask(at(FINALIZE_RETRY.get())),
        Some(segment)
    );

    alice.fold_answered(
        segment,
        FoldAnswer::Granted {
            lease: Id::<Lease>::mint(),
            horizon: ambre_core::Seq::<ambre_core::Relay>::new(0),
            amendments,
            amendments_seq: ambre_core::Seq::<ambre_core::Relay>::new(9),
            expires_in: TimeSpan::<Ms>::new(LEASE_MS),
        },
    );
    let base = FINALIZE_RETRY.get();
    assert!(alice.fold_snapshot(at(base)).expect("fold").is_none());
    assert_eq!(alice.fold_lease_to_ask(at(base + LEASE_MS - 1)), None);
    assert_eq!(
        alice.fold_lease_to_ask(at(base + LEASE_MS)),
        Some(segment),
        "the lease ran out"
    );
}

/// Bob holds the amendments up to the number the fold names: he folds his
/// own copy and finds the same. A forged fold is a mismatch, and a copy
/// holding another number of amendments leaves it unchecked.
#[expect(
    clippy::disallowed_methods,
    reason = "a sealed segment of Murmure keeps no history"
)]
#[test]
fn another_member_checks_the_fold_by_folding_its_own_copy() {
    let mut amended = amended();
    let segment = amended.segment;
    let fold = amended.fold();
    let bob = amended.bob(3);
    let document_id = segment.document_id();
    let before = bob.messages(segment).expect("held");
    assert_eq!(
        bob.check_snapshot(
            document_id,
            ambre_core::Seq::<ambre_core::Relay>::new(0),
            &fold.payload
        )
        .expect("check"),
        SnapshotVerdict::Match { extras: Vec::new() }
    );
    assert_eq!(bob.messages(segment).expect("held"), before, "only read");

    let forged = LoroDoc::new();
    crate::logic::sequence::import(&forged, (&fold.payload).into()).expect("import");
    let Some(message) = crate::logic::document::schema::root_list(&forged, Root::Messages)
        .get(2)
        .and_then(crate::logic::document::schema::fields_of)
    else {
        panic!("a message");
    };
    let Some(ValueOrContainer::Container(Container::Text(body))) = message.get(MessageKey::Content)
    else {
        panic!("a body");
    };
    body.insert(0, "planted ").expect("forge");
    forged.commit();
    let forged = Payload::<SnapshotBytes>::new(
        forged
            .export(ExportMode::shallow_snapshot(&forged.oplog_frontiers()))
            .expect("export"),
    );
    assert_eq!(
        bob.check_snapshot(
            document_id,
            ambre_core::Seq::<ambre_core::Relay>::new(0),
            &forged
        )
        .expect("check"),
        SnapshotVerdict::Mismatch
    );

    let short = amended.bob(2);
    assert_eq!(
        short
            .check_snapshot(
                document_id,
                ambre_core::Seq::<ambre_core::Relay>::new(0),
                &fold.payload
            )
            .expect("check"),
        SnapshotVerdict::Unchecked,
        "he misses an amendment the fold holds"
    );
}

/// A change written after the fold began reaches Bob before his check. His
/// copy holds more than the fold, so the check leaves it unchecked, and the
/// relay keeps the amendments.
#[test]
fn a_change_past_the_fold_leaves_it_unchecked() {
    let mut amended = amended();
    let (segment, amendments) = (amended.segment, amended.amendments);
    let fold = amended.fold();
    let mut bob = amended.bob(3);
    let later = amended
        .alice
        .edit(segment, amended.ids[2], &draft("tres"), amended.author)
        .expect("edit")
        .expect("a change");
    bob.apply_signed(
        amendments,
        Seq::<Relay>::new(4),
        &later.delta,
        amended.signer(),
    )
    .expect("applies");
    assert_eq!(
        bob.check_snapshot(
            segment.document_id(),
            ambre_core::Seq::<ambre_core::Relay>::new(0),
            &fold.payload
        )
        .expect("check"),
        SnapshotVerdict::Unchecked
    );
    assert_eq!(bob.amendments_id(segment), Some(amendments));
}

/// A client waits out one week after its own fold, the delay of the budget
/// row the relay holds too.
#[test]
fn the_fold_delay_is_one_week() {
    assert_eq!(FOLD_DELAY.get(), 604_800_000);
}

// --- MURMURE-076, MURMURE-077 ---

/// `meta` marks the amendments folded, and every member folds its own copy
/// and drops them. A change of Alice's the relay never sequenced comes back
/// as a replay, and the next change creates new amendments.
#[test]
fn a_marked_fold_settles_every_copy_and_replays_what_never_left() {
    let mut amended = amended();
    let (segment, amendments) = (amended.segment, amended.amendments);
    amended.fold();
    let mut bob = amended.bob(3);
    // Alice edits the third message; the relay never sequences it.
    amended
        .alice
        .edit(segment, amended.ids[2], &draft("tres"), amended.author)
        .expect("edit")
        .expect("a change");
    assert_eq!(
        bob.settle_folds().expect("settle").len(),
        0,
        "not marked yet"
    );

    let meta = bob
        .mark_folded(segment, amendments)
        .expect("mark")
        .expect("a delta");
    assert_eq!(bob.mark_folded(segment, amendments).expect("mark"), None);
    let settled = bob.settle_folds().expect("settle");
    assert_eq!(settled.len(), 1);
    assert_eq!(
        (settled[0].segment, settled[0].amendments),
        (segment, amendments)
    );
    assert!(settled[0].replay.is_empty(), "Bob changed nothing");
    assert_eq!(bob.amendments_id(segment), None, "dropped");
    let read = messages_of(&settled[0].event);
    assert_eq!(
        read.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(),
        ["uno", "", "three"]
    );

    amended
        .alice
        .apply_remote(amended.alice.meta_id().document_id(), (&meta).into())
        .expect("meta");
    let settled = amended.alice.settle_folds().expect("settle");
    assert_eq!(settled.len(), 1);
    assert_eq!(
        settled[0].replay,
        [Replay {
            segment,
            message: amended.ids[2],
            draft: Some(draft("tres")),
        }]
    );
    assert_eq!(messages_of(&settled[0].event), read, "the fold, as Bob's");
    assert_eq!(amended.alice.amendments_id(segment), None);
    assert_eq!(
        amended.alice.fold_lease_to_ask(NOW),
        None,
        "nothing to fold"
    );
    assert!(
        amended.alice.settle_folds().expect("settle").is_empty(),
        "once"
    );
    assert!(matches!(
        amended.alice.change_target(segment, NOW),
        Ok(ChangeTarget::Create(other)) if other != amendments
    ));
}

// --- MURMURE-483, MURMURE-886 ---

/// Amendments the relay reports gone are no fold while the segment this
/// copy holds names none of them. Once it names them in its fold header,
/// they are marked folded, once. The change the relay refused is
/// replayed, and only linked amendments are marked so.
#[test]
fn amendments_reported_gone_are_marked_folded_and_replay_the_refused_change() {
    let mut amended = amended();
    let (segment, amendments) = (amended.segment, amended.amendments);
    let mut bob = amended.bob(3);
    assert!(matches!(
        amended.alice.amendments_gone(Id::<Document>::mint()),
        Err(MurmureError::NotHeld(_))
    ));
    assert!(
        matches!(
            amended.alice.amendments_gone(amendments),
            Err(MurmureError::UnprovenFold(id)) if id == amendments
        ),
        "a not found of the relay proves no fold"
    );
    // The segment this copy holds now names the fold in its header.
    amended.alice.fold_in_place(segment).expect("fold");
    // The relay refuses this edit: it erased the amendments meanwhile.
    amended
        .alice
        .edit(segment, amended.ids[2], &draft("tres"), amended.author)
        .expect("edit")
        .expect("a change");

    let meta = amended
        .alice
        .amendments_gone(amendments)
        .expect("gone")
        .expect("a delta");
    assert_eq!(
        amended.alice.amendments_gone(amendments).expect("gone"),
        None
    );
    let settled = amended.alice.settle_folds().expect("settle");
    assert_eq!(
        settled[0].replay,
        [Replay {
            segment,
            message: amended.ids[2],
            draft: Some(draft("tres")),
        }]
    );
    bob.apply_remote(bob.meta_id().document_id(), (&meta).into())
        .expect("meta");
    assert_eq!(bob.settle_folds().expect("settle").len(), 1, "every copy");
}

// --- MURMURE-887 ---

/// A `meta` mark of folded amendments is a claim. A copy that loaded the
/// final snapshot from before the fold asks for the amendments all the
/// same. A copy that loaded the fold asks nothing
/// (`the_lease_holder_folds_the_amendments_into_the_segment`).
#[test]
fn a_fold_mark_no_loaded_segment_proves_opens_the_amendments() {
    let amended = amended();
    let (segment, amendments) = (amended.segment, amended.amendments);
    let mut bob = amended.bob(3);
    let marked = bob
        .mark_folded(segment, amendments)
        .expect("mark")
        .expect("a delta");
    let mut stale = peer_of(&amended.alice);
    let meta = stale.meta_id().document_id();
    for delta in [&amended.meta, &marked] {
        stale.apply_remote(meta, delta.into()).expect("meta");
    }
    stale
        .load_older(segment, &amended.sealed)
        .expect("the final snapshot loads");
    assert_eq!(stale.amendments_to_open(), [amendments]);
}

/// Each segment whose mark no loaded segment proves asks for its own
/// amendments, in list order.
#[test]
fn each_fold_mark_with_no_proof_opens_its_own_amendments() {
    let amended = amended();
    let copy = amended.loading();
    let meta = LoroDoc::new();
    let bytes = copy.snapshot(copy.meta_id().document_id()).expect("meta");
    meta.import(bytes.as_bytes()).expect("a snapshot");
    let mut marked = Vec::new();
    crate::logic::document::schema::root_list(&meta, Root::Segments).for_each(|item| {
        let entry = crate::logic::document::schema::fields_of::<SegmentKey>(item).expect("entry");
        let id = Id::<Document>::mint();
        entry
            .insert(SegmentKey::Amendments, id.to_string())
            .expect("named");
        entry
            .insert(SegmentKey::Folded, id.to_string())
            .expect("marked");
        marked.push(id);
    });
    assert_eq!(marked.len(), 2, "the final segment and the active one");
    meta.commit();
    let bytes = meta.export(ExportMode::Snapshot).expect("export");
    let active = copy.active_id();
    let held = copy.snapshot(active.document_id()).expect("active");
    let mut stale = ChannelState::open(
        copy.channel_id(),
        copy.meta_id(),
        &Payload::new(bytes),
        &HashMap::from([(active, held)]),
    )
    .expect("open");
    stale
        .load_older(amended.segment, &amended.sealed)
        .expect("the final snapshot loads");
    assert_eq!(stale.amendments_to_open(), marked);
}

/// Amendments `meta` marks folded while they still arrive are dropped
/// unopened.
#[test]
fn amendments_still_arriving_are_dropped_once_folded() {
    let amended = amended();
    let (segment, amendments) = (amended.segment, amended.amendments);
    let mut bob = amended.loading();
    assert_eq!(bob.amendments_to_open(), [amendments]);
    let mut carol = amended.bob(3);
    let meta = carol
        .mark_folded(segment, amendments)
        .expect("mark")
        .expect("a delta");
    bob.apply_remote(bob.meta_id().document_id(), (&meta).into())
        .expect("meta");
    assert!(bob.settle_folds().expect("settle").is_empty());
    assert!(bob.older_ready(amendments).is_err(), "no longer arriving");
}

/// An edit that drops a mention and keeps its characters folds into a body
/// with no mention (`MURMURE-076`).
#[test]
fn a_fold_drops_a_mention_the_edit_removed() {
    let bob = Id::<User>::mint();
    let mentioned = MessageDraft {
        mentions: vec![crate::message::Mention {
            target: crate::message::MentionTarget::User(bob),
            range: Span::<Char>::from_usize_range(0..4),
        }],
        ..draft("@bob hi")
    };
    let mut amended = amended_with(&mentioned, &draft("@bob hi!"));
    let segment = amended.segment;
    amended.fold();
    amended
        .alice
        .mark_folded(segment, amended.amendments)
        .expect("mark")
        .expect("a delta");
    let settled = amended.alice.settle_folds().expect("settle");
    let first = &messages_of(&settled[0].event)[0];
    assert_eq!(first.text, "@bob hi!");
    assert!(first.mentions.is_empty(), "the edit removed the mention");
}

/// A settle with no fold marked keeps the amendments still arriving, which
/// open once every delta is in (`MURMURE-076`).
#[test]
fn a_settle_with_nothing_marked_keeps_the_amendments_still_arriving() {
    let amended = amended();
    let mut bob = amended.loading();
    assert_eq!(bob.amendments_to_open(), [amended.amendments]);
    assert!(bob.settle_folds().expect("settle").is_empty());
    let signer = amended.signer();
    for (seq, delta) in (1..).zip(&amended.deltas) {
        bob.apply_signed(amended.amendments, Seq::<Relay>::new(seq), delta, signer)
            .expect("waits");
    }
    bob.older_ready(amended.amendments).expect("still arriving");
    assert_eq!(bob.amendments_id(amended.segment), Some(amended.amendments));
}

/// A settle ends the fold of its segment: the next amendments of it ask the
/// fold lease at once, as the first ones did (`MURMURE-075`).
#[test]
fn the_next_amendments_after_a_settle_ask_the_fold_lease_at_once() {
    let mut amended = amended();
    let segment = amended.segment;
    amended.fold();
    amended
        .alice
        .mark_folded(segment, amended.amendments)
        .expect("mark")
        .expect("a delta");
    assert_eq!(amended.alice.settle_folds().expect("settle").len(), 1);
    let ChangeTarget::Create(next) = amended.alice.change_target(segment, NOW).expect("target")
    else {
        panic!("the settle dropped the amendments");
    };
    let peer = next_peer();
    amended
        .alice
        .adopt_session(
            next,
            peer,
            Payload::<PeerEntryBytes>::new(peer.get().to_le_bytes().to_vec()),
        )
        .expect("adopt");
    amended
        .alice
        .amendments_linked(segment, next)
        .expect("link");
    assert_eq!(amended.alice.fold_lease_to_ask(NOW), Some(segment));
}

// --- SYNC-321 ---

/// `SYNC-321`: a member holding the live segment alone reads the final
/// segment, then its amendments, for the thread they record. Each opens for
/// the read alone. Amendments that name another segment end the read, and
/// the next one starts anew.
#[test]
fn a_removal_reads_the_thread_the_amendments_of_a_segment_record() {
    let mut a = amended();
    let root = a.ids[2];
    let crate::ThreadTarget::Create(thread) = a.alice.reply_target(root, NOW).expect("target")
    else {
        panic!("a root with no thread creates one");
    };
    let peer = next_peer();
    a.alice
        .adopt_session(
            thread,
            peer,
            Payload::<PeerEntryBytes>::new(peer.get().to_le_bytes().to_vec()),
        )
        .expect("adopt");
    let linked = a
        .alice
        .thread_linked(a.segment, root, thread, None)
        .expect("link");
    assert_eq!(
        linked.root.map(|sent| sent.document),
        Some(a.amendments),
        "the amendments record it"
    );
    let segment = a.segment.document_id();
    let amendments = a.alice.snapshot(a.amendments).expect("amendments");

    let crate::SweepStep::Done(swept) = a.alice.sweep_step() else {
        panic!("the segment and its amendments are read where they are held");
    };
    assert_eq!(swept.threads, [thread]);

    let mut bob = peer_of(&a.alice);
    assert!(!bob.holds(segment));
    assert_eq!(bob.sweep_step(), crate::SweepStep::Open(segment));
    assert_eq!(bob.sweep_step(), crate::SweepStep::Wait, "one at a time");
    let _ = bob.apply_remote(segment, (&a.sealed).into()).expect("kept");
    assert_eq!(bob.sweep_ready(segment), Ok(Some(a.amendments)));
    assert!(!bob.holds(segment), "read, then dropped");
    let _ = bob
        .apply_remote(a.amendments, (&amendments).into())
        .expect("kept");
    assert_eq!(bob.sweep_ready(a.amendments), Ok(None));
    let crate::SweepStep::Done(swept) = bob.sweep_step() else {
        panic!("every document is read");
    };
    for document_id in [segment, a.amendments] {
        assert!(swept.documents.contains(&document_id), "{swept:?}");
    }
    assert_eq!(swept.threads, [thread]);
    assert!(!bob.holds(a.amendments));

    let mut bob = peer_of(&a.alice);
    let _ = bob.sweep_step();
    let _ = bob.apply_remote(segment, (&a.sealed).into()).expect("kept");
    assert_eq!(bob.sweep_ready(segment), Ok(Some(a.amendments)));
    let other = amended();
    let foreign = other.alice.snapshot(other.amendments).expect("foreign");
    let _ = bob
        .apply_remote(a.amendments, (&foreign).into())
        .expect("kept");
    assert!(bob.sweep_ready(a.amendments).is_err(), "another segment's");
    assert_eq!(bob.end_sweep(), None, "the read ended");
    assert_eq!(
        bob.sweep_step(),
        crate::SweepStep::Open(segment),
        "a new read starts anew"
    );
    assert_eq!(bob.end_sweep(), Some(segment));
}

/// Bob opens the list of pins of a channel that pinned three messages of an
/// old segment. The segment opens alone, then its amendments. The edited one
/// shows its edit and the deleted one leaves. The segment joins no list of
/// messages. The next opening reads it again, and shows the words meanwhile.
#[test]
fn a_pin_of_an_old_segment_reads_that_segment_alone() {
    let mut a = amended();
    for (ms, id) in (1_u64..).zip(a.ids.clone()) {
        let at = Instant::<Authored>::new(NOW.get() + ms);
        let _ = a.alice.pin(a.segment, id, at);
    }
    let segment = a.segment.document_id();
    let amendments = a.alice.snapshot(a.amendments).expect("amendments");
    let mut bob = peer_of(&a.alice);
    let shown = |pins: Vec<crate::message::PinView>| -> Vec<String> {
        let words = |pin: crate::message::PinView| match pin.shown {
            PinShown::Message(message) => message.text,
            PinShown::Loading => "loading".to_owned(),
            PinShown::Unreadable => "unreadable".to_owned(),
        };
        pins.into_iter().map(words).collect()
    };
    let first = shown(bob.pins_news().expect("the pins of a channel just opened"));
    assert!(first.iter().all(|words| words == "loading"), "{first:?}");
    assert_eq!(bob.pin_step(), PinStep::Rest, "nobody asked for the list");

    bob.list_pins();
    assert_eq!(bob.pin_step(), PinStep::Open(segment));
    assert_eq!(bob.pin_step(), PinStep::Rest, "one at a time");
    let _ = bob.apply_remote(segment, (&a.sealed).into()).expect("kept");
    assert_eq!(bob.pin_ready(segment), Ok(Some(a.amendments)));
    let _ = bob
        .apply_remote(a.amendments, (&amendments).into())
        .expect("kept");
    assert_eq!(bob.pin_ready(a.amendments), Ok(None));
    let read = ["three".to_owned(), "uno".to_owned()];
    assert_eq!(shown(bob.pins_news().expect("read")), read);
    assert_eq!(bob.pins_news(), None, "said once");
    assert_eq!(bob.pin_step(), PinStep::Rest);
    assert!(!bob.holds(segment) && !bob.holds(a.amendments));
    assert_eq!(
        bob.request_older(bob.active_id()),
        Some(a.segment),
        "no hole"
    );
    assert!(bob.cancel_older(segment));

    bob.list_pins();
    assert_eq!(bob.pins_news(), None, "the words stay meanwhile");
    assert_eq!(bob.pin_step(), PinStep::Open(segment));
    assert_eq!(bob.sweep_step(), crate::SweepStep::Wait, "a removal waits");
    bob.pin_failed(segment);
    assert_eq!(
        bob.pin_step(),
        PinStep::Rest,
        "asked again at the next opening"
    );
    assert_eq!(
        bob.pins_news(),
        None,
        "a failure hides no words read before"
    );

    let mut carol = peer_of(&a.alice);
    carol.list_pins();
    let _ = carol.pin_step();
    carol.pin_failed(segment);
    let failed = shown(carol.pins_news().expect("told"));
    assert!(
        failed.iter().all(|words| words == "unreadable"),
        "{failed:?}"
    );
}

/// The snapshot an open held back is checked under the rules of the document
/// that waits for it. That is one open for a removal, an older segment or its
/// amendments. A final snapshot holds no history, so it stays unchecked. One
/// that is no document of Loro is refused.
#[test]
fn a_snapshot_is_checked_for_each_document_still_arriving() {
    let a = amended();
    let segment = a.segment.document_id();
    let numbered = ambre_core::Seq::<ambre_core::Relay>::new(9);
    let amendments = a.alice.snapshot(a.amendments).expect("amendments");
    let garbage = Payload::<SnapshotBytes>::new(b"no snapshot".to_vec());
    let mut bob = peer_of(&a.alice);
    let check = |bob: &ChannelState, document_id, bytes: &Payload<SnapshotBytes>| {
        bob.check_arriving(document_id, numbered, bytes)
    };
    let arriving = |bob: &ChannelState, document_id, bytes: &Payload<SnapshotBytes>| {
        assert_eq!(
            check(bob, document_id, &garbage),
            Some(SnapshotVerdict::Mismatch)
        );
        assert_ne!(
            check(bob, document_id, bytes),
            Some(SnapshotVerdict::Mismatch)
        );
        assert!(check(bob, document_id, bytes).is_some());
    };
    assert_eq!(check(&bob, segment, &a.sealed), None, "nothing arrives");

    assert_eq!(bob.sweep_step(), crate::SweepStep::Open(segment));
    arriving(&bob, segment, &a.sealed);
    assert_eq!(check(&bob, a.amendments, &amendments), None, "not yet");
    let _ = bob.apply_remote(segment, (&a.sealed).into()).expect("kept");
    assert_eq!(bob.sweep_ready(segment), Ok(Some(a.amendments)));
    arriving(&bob, a.amendments, &amendments);
    assert_eq!(check(&bob, segment, &a.sealed), None, "read already");
    assert_eq!(bob.end_sweep(), Some(a.amendments));
    assert_eq!(check(&bob, a.amendments, &amendments), None);

    assert_eq!(bob.request_older(bob.active_id()), Some(a.segment));
    arriving(&bob, segment, &a.sealed);
}

/// `MURMURE-346`: a message its own segment deleted stays deleted, whatever
/// the amendments of that segment say. Its pin leaves the list.
#[test]
fn amendments_that_say_nothing_revive_no_deleted_message() {
    let mut a = amended();
    let place = (a.segment, a.ids[2]);
    let _ = a.alice.pin(place.0, place.1, NOW).expect("a pin");
    assert_eq!(a.alice.pins().len(), 1);
    let doc = a.alice.doc(a.segment.document_id()).expect("held");
    let list = crate::logic::document::schema::root_list(doc, Root::Messages);
    let message = list
        .get(2)
        .and_then(crate::logic::document::schema::fields_of::<MessageKey>)
        .expect("the third message");
    message
        .insert(MessageKey::Deleted, true)
        .expect("the mark of a delete");
    doc.commit();
    assert!(a.alice.pins().is_empty());
}
