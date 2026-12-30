//! The check of a segment snapshot against the hostile snapshots of one
//! writer (`MURMURE-881`, `MURMURE-882`, `MURMURE-883`).

use super::*;
use crate::logic::document::schema::{HeaderKey, Root};
use crate::logic::session::next_peer;
use crate::message::MessageDraft;
use crate::{ChannelType, Signer};
use ambre_bus::{Authored, Instant};
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Channel, Lease, Segment, User};
use ambre_core::{Ms, TimeSpan};
use loro::{ExportMode, LoroText};
use std::collections::HashMap;

const NOW: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);

fn draft(text: &str) -> MessageDraft {
    MessageDraft {
        text: text.to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
    }
}

/// Alice's channel of two-message segments, and Bob's copy holding both of
/// her deltas. Alice closes the segment and seals its final snapshot.
fn finalized() -> (
    ChannelState,
    ChannelState,
    Id<Segment>,
    Payload<SnapshotBytes>,
) {
    let mut alice = ChannelState::create(Id::<Channel>::mint(), ChannelType::Public, None, NOW)
        .expect("create")
        .with_segment_size(ambre_core::Count::<ambre_bus::Messages>::new(2))
        .identify();
    let segments: HashMap<Id<Segment>, Payload<SnapshotBytes>> = alice
        .held_segments()
        .into_iter()
        .map(|segment| {
            (
                segment,
                alice.snapshot(segment.document_id()).expect("segment"),
            )
        })
        .collect();
    let meta = alice.snapshot(alice.meta_id().document_id()).expect("meta");
    let mut bob = ChannelState::open(alice.channel_id(), alice.meta_id(), &meta, &segments)
        .expect("open")
        .identify();
    let segment = alice.active_id();
    let author = Id::<User>::mint();
    let signer = Signer {
        nonce: crate::logic::delta::TEST_NONCE,
        peer: alice.peer(segment.document_id()).expect("a session"),
        user: Some(author),
    };
    for seq in 1..=2 {
        let sent = alice.send(&draft("text"), author, NOW).expect("send");
        bob.apply_signed(
            segment.document_id(),
            Seq::<Relay>::new(seq),
            &sent.delta,
            signer,
        )
        .expect("delivered");
    }
    let closing = alice.wants_close().expect("full");
    alice
        .close_into(closing, Id::<Segment>::mint(), crate::Successor::Created)
        .expect("close");
    let _ = alice.lease_to_ask(NOW);
    alice.lease_granted(
        closing,
        Id::<Lease>::mint(),
        Seq::<Relay>::new(2),
        TimeSpan::<Ms>::new(30_000),
    );
    let snapshot = alice
        .final_snapshot(NOW, Seq::<Relay>::new(2))
        .expect("export")
        .expect("in");
    (alice, bob, closing, snapshot.payload)
}

/// `MURMURE-881`: two documents of one plain value whose marks differ read
/// apart, and so do two whose containers differ.
#[test]
fn the_view_a_check_compares_reads_marks_and_container_identities() {
    let write = |key: &str| {
        let doc = LoroDoc::new();
        doc.set_peer_id(1).expect("a peer");
        let text = doc
            .get_list("messages")
            .push_container(LoroText::new())
            .expect("a text");
        text.insert(0, "see here").expect("a write");
        text.mark(4..8, key, true).expect("a mark");
        doc.commit();
        doc
    };
    let (bold, link) = (write("bold"), write("link"));
    assert_eq!(bold.get_deep_value(), link.get_deep_value());
    assert_ne!(reader_view(&bold), reader_view(&link));
    assert_eq!(reader_view(&bold), reader_view(&write("bold")));
    // A root something asked for, and nobody wrote, reads as no difference.
    let _ = bold.get_map("asked");
    assert_eq!(reader_view(&bold), reader_view(&write("bold")));
}

/// `MURMURE-882`: a snapshot whose header names a fold of amendments `meta`
/// does not name is a mismatch, never left unchecked.
#[expect(
    clippy::disallowed_methods,
    reason = "a sealed segment of Murmure keeps no history"
)]
#[test]
fn a_snapshot_naming_a_fold_meta_does_not_name_is_a_mismatch() {
    let (alice, bob, closing, _) = finalized();
    let fork = alice.doc(closing.document_id()).expect("held").fork();
    fork.set_peer_id(next_peer().get()).expect("a peer");
    let header = crate::logic::document::schema::root_map(&fork, Root::Header);
    header
        .insert(
            HeaderKey::Folded.as_str(),
            Id::<Document>::mint().to_string(),
        )
        .expect("a fold");
    header
        .insert(HeaderKey::FoldedSeq.as_str(), 2_i64)
        .expect("a number");
    fork.commit();
    let forged = Payload::<SnapshotBytes>::new(
        fork.export(ExportMode::shallow_snapshot(&fork.oplog_frontiers()))
            .expect("export"),
    );
    assert_eq!(
        bob.check_snapshot(closing.document_id(), Seq::<Relay>::new(2), &forged)
            .expect("check"),
        SnapshotVerdict::Mismatch
    );
}

/// `MURMURE-883`: a range the relay delivered and this copy never imported,
/// a refused or a pending delta, is owed by no snapshot. The honest final
/// snapshot still matches.
#[test]
fn a_range_this_copy_never_imported_vetoes_no_snapshot() {
    let (_alice, mut bob, closing, payload) = finalized();
    let mut end = VersionVector::new();
    end.insert(next_peer().get(), 1_000);
    bob.sequences
        .entry(closing.document_id())
        .or_default()
        .note_range(Seq::<Relay>::new(2), (VersionVector::new(), end));
    assert_eq!(
        bob.check_snapshot(closing.document_id(), Seq::<Relay>::new(2), &payload)
            .expect("check"),
        SnapshotVerdict::Match { extras: Vec::new() }
    );
}
