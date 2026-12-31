//! The check of a snapshot an open held back, on honest and on hostile
//! snapshots (`MURMURE-950`).

use super::*;
use crate::logic::authorship_tests::{Member, draft, entry, founder, join, message_at};
use crate::logic::delta::{Arrival, Kept, TEST_NONCE};
use crate::logic::document::schema::{MessageKey, Root, SegmentKey};
use crate::logic::space::SpaceState;
use crate::{ChannelType, OpeningChannel, Receipt, Successor};
use ambre_bus::{Authored, Instant};
use ambre_core::id::{Category, Message, Segment, Space, User};
use loro::ExportMode;

const NOW: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);

fn seq(n: u64) -> Seq<Relay> {
    Seq::<Relay>::new(n)
}

/// The deltas of a segment the relay still holds, with who signed each.
type Relayed = Vec<(Seq<Relay>, Payload<DeltaBytes>, Signer)>;

/// Hand `delta`, numbered `number` and signed by `from`, to `to`.
fn relay(from: &Member, to: &mut Member, number: u64, delta: &Payload<DeltaBytes>) {
    to.state
        .apply_signed(from.segment(), seq(number), delta, from.signer())
        .expect("an honest delta lands");
}

/// The message `of` sent last.
fn newest(of: &Member) -> Id<Message> {
    let messages = of.state.messages(of.state.active_id()).expect("read");
    messages.last().expect("a message").id
}

/// Alice creates a channel, and talks in it with Bob. Each writes on top of
/// the words of the other: messages, a reaction to each side, an edit and a
/// delete. Returns both, with the deltas of Bob: the relay dropped each one
/// Alice sent, under the snapshot she confirmed alone (`SRV-130`).
fn talk() -> (Member, Member, Relayed) {
    let mut alice = founder(ChannelType::Public);
    let mut bob = join(&alice);
    let segment = alice.state.active_id();
    let mut kept = Relayed::new();
    let heart = ambre_bus::Emoji::from_static("\u{2764}\u{fe0f}");

    let first = alice
        .state
        .send(&draft("Alice one"), alice.user, NOW)
        .expect("send");
    let greeting = newest(&alice);
    relay(&alice, &mut bob, 2, &first.delta);
    let answer = bob
        .state
        .send(&draft("Bob one"), bob.user, NOW)
        .expect("send");
    let reply = newest(&bob);
    relay(&bob, &mut alice, 3, &answer.delta);
    kept.push((seq(3), answer.delta.clone(), bob.signer()));
    let react = alice
        .state
        .react(segment, reply, &heart, alice.user, NOW)
        .expect("react")
        .expect("a delta");
    relay(&alice, &mut bob, 4, &react.delta);
    let react = bob
        .state
        .react(segment, greeting, &heart, bob.user, NOW)
        .expect("react")
        .expect("a delta");
    relay(&bob, &mut alice, 5, &react.delta);
    kept.push((seq(5), react.delta, bob.signer()));
    let edit = alice
        .state
        .edit(segment, greeting, &draft("Alice, edited"), alice.user)
        .expect("edit")
        .expect("a delta");
    relay(&alice, &mut bob, 6, &edit.delta);
    let gone = alice
        .state
        .send(&draft("gone"), alice.user, NOW)
        .expect("send");
    let erased = newest(&alice);
    relay(&alice, &mut bob, 7, &gone.delta);
    let delete = alice
        .state
        .delete(segment, erased, alice.user)
        .expect("delete");
    relay(&alice, &mut bob, 8, &delete.delta);
    let last = bob
        .state
        .send(&draft("Bob two"), bob.user, NOW)
        .expect("send");
    relay(&bob, &mut alice, 9, &last.delta);
    kept.push((seq(9), last.delta, bob.signer()));
    (alice, bob, kept)
}

fn arrivals(kept: &Relayed) -> Vec<Arrival> {
    kept.iter()
        .map(|(seq, delta, signer)| Arrival::Signed {
            seq: *seq,
            update: crate::logic::delta::read(delta).expect("a JSON update"),
            signer: *signer,
        })
        .collect()
}

/// The sessions the check names as unsigned, for a snapshot of `doc` against
/// the deltas `kept` of the segment of `of`.
fn unsigned(of: &Member, doc: &LoroDoc, kept: &Relayed) -> Result<Vec<PeerId>, SnapshotVerdict> {
    let bytes = doc.export(ExportMode::Snapshot).expect("snapshot");
    named(vouch(
        of.segment(),
        Checked::Json(Rules::Segment),
        arrivals(kept).iter().map(Into::into),
        seq(9),
        &Payload::<SnapshotBytes>::new(bytes),
    ))
}

fn named(verdict: SnapshotVerdict) -> Result<Vec<PeerId>, SnapshotVerdict> {
    match verdict {
        SnapshotVerdict::Match { extras } => Ok(extras.into_iter().map(|(peer, _)| peer).collect()),
        refused => Err(refused),
    }
}

/// `MURMURE-950`: the relay kept none of what Alice sent, the creation of the
/// segment included. Her snapshot passes, and names her session alone.
#[test]
fn a_snapshot_whose_author_lost_every_delta_names_that_author_alone() {
    let (alice, _, kept) = talk();
    let author = alice.signer().peer;
    assert_eq!(unsigned(&alice, alice.doc(), &kept), Ok(vec![author]));
}

/// `MURMURE-950`: the channel then opens with every word of both, and with
/// what Bob sent past the snapshot, on top of words only it holds.
#[test]
fn an_opening_channel_reads_the_snapshot_and_the_deltas_past_it() {
    let (alice, mut bob, mut kept) = talk();
    let segment = alice.segment();
    let snapshot = alice.state.snapshot(segment).expect("snapshot");
    let late = bob
        .state
        .send(&draft("Bob three"), bob.user, NOW)
        .expect("send");
    kept.push((seq(10), late.delta, bob.signer()));

    let meta_id = alice.state.meta_id();
    let meta = alice.state.snapshot(meta_id.document_id()).expect("meta");
    let mut opening = OpeningChannel::new(alice.state.channel_id(), meta_id);
    assert_eq!(
        opening.receive(meta_id.document_id(), (&meta).into()),
        Receipt::Kept
    );
    opening
        .ready(meta_id.document_id())
        .expect("the live segment");
    for (seq, delta, signer) in &kept {
        opening
            .receive_signed(segment, *seq, delta, *signer)
            .expect("kept");
    }
    assert!(matches!(
        opening.check_snapshot(segment, seq(9), &snapshot),
        SnapshotVerdict::Match { .. }
    ));
    assert_eq!(opening.receive(segment, (&snapshot).into()), Receipt::Kept);
    let Ok(crate::Opening::Open(opened)) = opening.ready(segment) else {
        panic!("the channel opens");
    };
    let texts: Vec<String> = opened
        .messages(opened.active_id())
        .expect("read")
        .into_iter()
        .map(|m| m.text)
        .collect();
    assert_eq!(
        texts,
        ["Alice, edited", "Bob one", "", "Bob two", "Bob three"]
    );
}

/// `MURMURE-950`: a delta that would change a message of Bob is refused. So is
/// a snapshot that hides the same write among the dropped deltas.
#[test]
fn an_edit_of_another_author_hidden_in_a_snapshot_is_a_mismatch() {
    let (alice, _, kept) = talk();
    let doc = alice.doc().fork();
    doc.set_peer_id(alice.signer().peer.get()).expect("peer");
    message_at(&doc, 1)
        .insert(MessageKey::Edited, true)
        .expect("write");
    doc.commit();
    assert_eq!(
        unsigned(&alice, &doc, &kept),
        Err(SnapshotVerdict::Mismatch)
    );
}

/// `MURMURE-950`: Alice cannot sign a message as Bob under her own session.
#[test]
fn a_message_in_the_name_of_another_member_is_a_mismatch() {
    let (mut alice, bob, kept) = talk();
    alice
        .state
        .send(&draft("as Bob"), bob.user, NOW)
        .expect("send");
    assert_eq!(
        unsigned(&alice, alice.doc(), &kept),
        Err(SnapshotVerdict::Mismatch)
    );
}

/// `MURMURE-950`: words added under the session of Bob name that session. Its
/// entry never resolves to Alice, so the Sync worker refuses the snapshot.
#[test]
fn words_added_under_the_session_of_another_member_name_that_session() {
    let (alice, mut bob, kept) = talk();
    bob.state
        .send(&draft("never sent"), bob.user, NOW)
        .expect("send");
    let peers = unsigned(&alice, bob.doc(), &kept).expect("a match");
    assert!(peers.contains(&bob.signer().peer), "{peers:?}");
}

/// `MURMURE-950`: a kept delta of Bob whose words the snapshot changed. The
/// operations stand under the same counters, and read otherwise.
#[test]
fn words_changed_under_a_kept_delta_are_a_mismatch() {
    let (alice, _, kept) = talk();
    let mut history = alice
        .doc()
        .export_json_updates_without_peer_compression(
            &loro::VersionVector::default(),
            &alice.doc().oplog_vv(),
        )
        .expect("export");
    let mut changed = 0;
    for op in history.changes.iter_mut().flat_map(|c| &mut c.ops) {
        if let loro::json::JsonOpContent::Text(loro::json::TextOp::Insert { text, .. }) =
            &mut op.content
            && text == "Bob two"
        {
            "Bob 2nd".clone_into(text);
            changed += 1;
        }
    }
    assert_eq!(changed, 1, "his words travel as one insert");
    let doc = LoroDoc::new();
    doc.import_json_updates(history).expect("import");
    assert_eq!(
        unsigned(&alice, &doc, &kept),
        Err(SnapshotVerdict::Mismatch)
    );
}

/// `MURMURE-950`: a snapshot that claims to cover a delta of Bob and leaves it
/// out is a mismatch. One that stops before it is not.
#[test]
fn a_kept_delta_left_out_is_a_mismatch_under_its_number_alone() {
    let (mut alice, mut bob, mut kept) = talk();
    let before = alice.doc().fork();
    let late = bob
        .state
        .send(&draft("Bob three"), bob.user, NOW)
        .expect("send");
    relay(&bob, &mut alice, 10, &late.delta);
    kept.push((seq(10), late.delta, bob.signer()));
    assert!(
        unsigned(&alice, &before, &kept).is_ok(),
        "covered through 9"
    );
    let bytes = Payload::<SnapshotBytes>::new(before.export(ExportMode::Snapshot).expect("bytes"));
    assert_eq!(
        vouch(
            alice.segment(),
            Checked::Json(Rules::Segment),
            arrivals(&kept).iter().map(Into::into),
            seq(10),
            &bytes,
        ),
        SnapshotVerdict::Mismatch
    );
}

/// `MURMURE-950`: a final snapshot holds no history, so nothing says who
/// wrote what in it.
#[expect(
    clippy::disallowed_methods,
    reason = "a sealed segment of Murmure keeps no history"
)]
#[test]
fn a_snapshot_with_no_history_stays_unchecked() {
    let (alice, _, kept) = talk();
    let doc = alice.doc();
    let bytes = doc
        .export(ExportMode::shallow_snapshot(&doc.oplog_frontiers()))
        .expect("shallow");
    assert_eq!(
        vouch(
            alice.segment(),
            Checked::Json(Rules::Segment),
            arrivals(&kept).iter().map(Into::into),
            seq(9),
            &Payload::<SnapshotBytes>::new(bytes),
        ),
        SnapshotVerdict::Unchecked
    );
}

/// The sessions the check names for a snapshot of the `meta` document `doc`,
/// opened from `reference`. The relay dropped every delta since.
fn unsigned_meta(
    document_id: Id<Document>,
    reference: &LoroPayload,
    doc: &LoroDoc,
) -> Result<Vec<PeerId>, SnapshotVerdict> {
    let bytes = doc.export(ExportMode::Snapshot).expect("snapshot");
    named(vouch(
        document_id,
        Checked::Binary(Binary::Meta),
        std::iter::once(Came::Bytes(reference)),
        seq(9),
        &Payload::<SnapshotBytes>::new(bytes),
    ))
}

/// `MURMURE-950`: one session closed a segment and marked it final. Loro
/// merges the two deltas in one change, and no rule takes both steps in one
/// delta. The check cuts the change where the rules do.
#[test]
fn a_meta_that_closed_and_finalized_a_segment_names_its_author_alone() {
    let mut alice = founder(ChannelType::Public);
    let meta_id = alice.state.meta_id().document_id();
    let closing = alice.state.active_id();
    let reference = LoroPayload::Snapshot(alice.state.snapshot(meta_id).expect("meta"));
    alice
        .state
        .close_into(closing, Id::<Segment>::mint(), Successor::Created)
        .expect("close");
    alice
        .state
        .mark_final(closing)
        .expect("mark")
        .expect("a delta");
    let meta = alice.state.doc(meta_id).expect("meta");
    let peer = alice.state.peer(meta_id).expect("a session");
    assert_eq!(unsigned_meta(meta_id, &reference, meta), Ok(vec![peer]));

    // A session never reopens a segment, in a delta or in a snapshot.
    let doc = meta.fork();
    doc.set_peer_id(peer.get()).expect("peer");
    schema::root_list(&doc, Root::Segments)
        .get(0)
        .and_then(schema::fields_of::<SegmentKey>)
        .expect("an entry")
        .insert(SegmentKey::State, "active")
        .expect("write");
    doc.commit();
    assert_eq!(
        unsigned_meta(meta_id, &reference, &doc),
        Err(SnapshotVerdict::Mismatch)
    );
}

/// `MURMURE-950`: a space whose creation the relay dropped, with an entry
/// another admin wrote on top of it.
#[test]
fn a_space_whose_creation_was_dropped_names_its_author_alone() {
    let name = crate::logic::fit_name("Acme");
    let mut alice = SpaceState::create(Id::<Space>::mint(), &name, NOW).expect("create");
    let document_id = alice.document_id();
    let (author, admin) = (
        crate::logic::session::next_peer(),
        crate::logic::session::next_peer(),
    );
    let (alice_user, bob_user) = (Id::<User>::mint(), Id::<User>::mint());
    alice
        .adopt_session(author, entry(alice_user))
        .expect("adopt")
        .expect("the creation");
    let snapshot = alice.snapshot().expect("snapshot");
    let mut bob = SpaceState::open(alice.space_id(), &[(&snapshot).into()]).expect("open");
    bob.adopt_session(admin, entry(bob_user)).expect("adopt");
    let delta = bob
        .put_category(
            Id::<Category>::mint(),
            &crate::logic::fit_name("Projects"),
            ambre_core::Rank::<crate::message::CatalogPosition>::new(0),
        )
        .expect("category");
    let signer = Signer {
        peer: admin,
        user: Some(bob_user),
        nonce: TEST_NONCE,
    };
    alice.apply_signed(&delta, signer).expect("lands");
    let kept = [Kept::Signed {
        seq: seq(2),
        payload: delta,
        signer,
    }];
    let verdict = vouch(
        document_id,
        Checked::Binary(Binary::Space),
        kept.iter().map(Into::into),
        seq(2),
        &alice.snapshot().expect("snapshot"),
    );
    assert_eq!(named(verdict), Ok(vec![author]));
}
