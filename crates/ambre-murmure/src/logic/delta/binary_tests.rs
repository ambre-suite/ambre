//! The check of a binary delta against hostile writes on a channel `meta`
//! and a space document (`MURMURE-876`, `MURMURE-877`, `MURMURE-878`).

use super::{Binary, check_binary};
use crate::logic::channel::push_segment_entry;
use crate::logic::document::schema::{self, DocumentKind, Root, SegmentKey, SegmentState};
use crate::{Refusal, Signer};
use ambre_bus::{Authored, Instant};
use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::id::{Channel, Id, Message, Segment, Space, User};
use ambre_core::{DeltaBytes, Payload, PeerId};
use loro::{ExportMode, LoroDoc, LoroMap, LoroValue};
use std::collections::HashMap;

const NOW: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);
const ALICE: PeerId = PeerId::new(1);
const MALLORY: PeerId = PeerId::new(3);

/// The signer of a delta under `peer`, a member the directory names.
fn signer(peer: PeerId) -> Signer {
    Signer {
        peer,
        user: Some(Id::<User>::from_bytes([3; 16])),
        nonce: crate::logic::delta::TEST_NONCE,
    }
}

/// A `meta` document Alice created, listing one final, one closing and one
/// active segment. The amendments of the final one are not folded yet.
fn meta() -> (LoroDoc, [Id<Segment>; 3]) {
    let doc = LoroDoc::new();
    doc.set_peer_id(ALICE.get()).expect("a PeerID");
    schema::write_header(&doc, DocumentKind::Meta, Id::<Channel>::mint(), NOW).expect("header");
    let ids = [
        Id::<Segment>::mint(),
        Id::<Segment>::mint(),
        Id::<Segment>::mint(),
    ];
    for (id, state) in ids.iter().zip([
        SegmentState::Final,
        SegmentState::Closing,
        SegmentState::Active,
    ]) {
        push_segment_entry(&doc, *id, NOW, state).expect("entry");
    }
    entry(&doc, 0)
        .insert(SegmentKey::Amendments, "amendments")
        .expect("amendments");
    pin(&doc, &PINNED.to_string(), &[]);
    doc.commit();
    (doc, ids)
}

/// Entry `at` of the `segments` list of `doc`.
fn entry(doc: &LoroDoc, at: usize) -> schema::Fields<SegmentKey> {
    schema::root_list(doc, Root::Segments)
        .get(at)
        .and_then(schema::fields_of::<SegmentKey>)
        .expect("an entry")
}

/// The message the `meta` of the tests pins.
const PINNED: Id<Message> = Id::<Message>::from_bytes([0xab; 16]);

/// Write a pin of `doc` under `key`, with the fields of `other` over the ones
/// a whole pin holds.
fn pin(doc: &LoroDoc, key: &str, other: &[(&str, LoroValue)]) {
    let mut fields: HashMap<String, LoroValue> = [
        (
            "segment".to_owned(),
            Id::<Segment>::mint().to_string().into(),
        ),
        ("pinned_at".to_owned(), 1_700_000_000_000_i64.into()),
    ]
    .into();
    fields.extend(
        other
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone())),
    );
    schema::root_map(doc, Root::Pinned)
        .insert(key, fields)
        .expect("a pin");
}

/// One write a test drives, and the words that name it.
type Case = (&'static str, Box<dyn Fn(&LoroDoc)>);

/// What Mallory writes on her own copy of `doc`, as one binary delta.
fn written(doc: &LoroDoc, write: impl FnOnce(&LoroDoc)) -> Payload<DeltaBytes> {
    written_by(doc, MALLORY, write)
}

/// What the member under `peer` writes on their own copy of `doc`, as one
/// binary delta.
fn written_by(doc: &LoroDoc, peer: PeerId, write: impl FnOnce(&LoroDoc)) -> Payload<DeltaBytes> {
    let copy = LoroDoc::new();
    copy.import(&doc.export(ExportMode::all_updates()).expect("an export"))
        .expect("an import");
    copy.set_peer_id(peer.get()).expect("a PeerID");
    let before = copy.oplog_vv();
    write(&copy);
    copy.commit();
    Payload::<DeltaBytes>::new(
        copy.export(ExportMode::updates(&before))
            .expect("an export"),
    )
}

/// `MURMURE-876`: each hostile write of one member on `meta` is refused
/// before import, and `doc` stays as it was.
#[test]
fn a_hostile_meta_delta_is_refused_whole() {
    let (doc, _) = meta();
    let hostile: Vec<Case> = vec![
        ("a pin under no message", Box::new(|d| pin(d, "plans", &[]))),
        (
            "a pin under a second spelling of its message",
            Box::new(|d| pin(d, &PINNED.to_string().to_uppercase(), &[])),
        ),
        (
            "a pin with a field past its own",
            Box::new(|d| pin(d, &PINNED.to_string(), &[("note", "x".into())])),
        ),
        (
            "a pin of no segment",
            Box::new(|d| pin(d, &PINNED.to_string(), &[("segment", "x".into())])),
        ),
        (
            "a pin before all time",
            Box::new(|d| pin(d, &PINNED.to_string(), &[("pinned_at", (-1_i64).into())])),
        ),
        (
            "a pin that is a container",
            Box::new(|d| {
                schema::root_map(d, Root::Pinned)
                    .insert_container(&PINNED.to_string(), LoroMap::new())
                    .expect("a write");
            }),
        ),
        (
            "a header rewritten",
            Box::new(|d| {
                schema::root_map(d, Root::Header)
                    .insert("kind", "segment")
                    .expect("a write");
            }),
        ),
        (
            "a version raised",
            Box::new(|d| {
                d.get_map(FoundationRoot::Meta.as_str())
                    .insert("schema_version", 99)
                    .expect("a write");
            }),
        ),
        (
            "an entry deleted",
            Box::new(|d| {
                schema::root_list(d, Root::Segments)
                    .delete(2, 1)
                    .expect("a delete");
            }),
        ),
        (
            "the active segment marked final",
            Box::new(|d| {
                entry(d, 2)
                    .insert(SegmentKey::State, SegmentState::Final.as_str())
                    .expect("a write");
            }),
        ),
        (
            "the active segment closed with no successor",
            Box::new(|d| {
                entry(d, 2)
                    .insert(SegmentKey::State, SegmentState::Closing.as_str())
                    .expect("a write");
            }),
        ),
        (
            "a final segment opened again",
            Box::new(|d| {
                entry(d, 0)
                    .insert(SegmentKey::State, SegmentState::Active.as_str())
                    .expect("a write");
            }),
        ),
        (
            "an active entry placed ahead",
            Box::new(|d| {
                let map = schema::root_list(d, Root::Segments)
                    .insert_container(0, LoroMap::new())
                    .expect("an entry");
                let map = schema::Fields::<SegmentKey>::new(map);
                map.insert(SegmentKey::Document, Id::<Segment>::mint().to_string())
                    .expect("a write");
                map.insert(SegmentKey::State, SegmentState::Active.as_str())
                    .expect("a write");
            }),
        ),
        (
            "amendments renamed",
            Box::new(|d| {
                entry(d, 0)
                    .insert(SegmentKey::Amendments, "elsewhere")
                    .expect("a write");
            }),
        ),
        (
            "a fold of the amendments of another entry",
            Box::new(|d| {
                entry(d, 0)
                    .insert(SegmentKey::Folded, "elsewhere")
                    .expect("a write");
            }),
        ),
        (
            "a fold of a segment not final",
            Box::new(|d| {
                entry(d, 1)
                    .insert(SegmentKey::Amendments, "late")
                    .expect("a write");
                entry(d, 1)
                    .insert(SegmentKey::Folded, "late")
                    .expect("a write");
            }),
        ),
        (
            "a root meta does not hold",
            Box::new(|d| {
                d.get_map("pinned").insert("x", 1).expect("a write");
            }),
        ),
    ];
    for (what, write) in hostile {
        let payload = written(&doc, |d| write(d));
        let before = doc.oplog_vv();
        assert!(
            check_binary(&doc, Binary::Meta, &payload, signer(MALLORY)).is_err(),
            "{what} passed"
        );
        assert_eq!(doc.oplog_vv(), before, "{what} reached the document");
    }
}

/// `MURMURE-876`: the writes of an honest member pass: a close that lists
/// its successor, a finalization, an amendments document and its fold, and a
/// rename.
#[test]
fn the_writes_of_an_honest_member_pass() {
    let (doc, _) = meta();
    let honest: Vec<Case> = vec![
        (
            "a close",
            Box::new(|d| {
                entry(d, 2)
                    .insert(SegmentKey::State, SegmentState::Closing.as_str())
                    .expect("a write");
                push_segment_entry(d, Id::<Segment>::mint(), NOW, SegmentState::Active)
                    .expect("a successor");
            }),
        ),
        (
            "a finalization",
            Box::new(|d| {
                entry(d, 1)
                    .insert(SegmentKey::State, SegmentState::Final.as_str())
                    .expect("a write");
            }),
        ),
        (
            "amendments of a closing segment",
            Box::new(|d| {
                entry(d, 1)
                    .insert(SegmentKey::Amendments, "late")
                    .expect("a write");
            }),
        ),
        (
            "a fold",
            Box::new(|d| {
                entry(d, 0)
                    .insert(SegmentKey::Folded, "amendments")
                    .expect("a write");
            }),
        ),
        (
            "a pin",
            Box::new(|d| pin(d, &Id::<Message>::mint().to_string(), &[])),
        ),
        (
            "an unpin",
            Box::new(|d| {
                schema::root_map(d, Root::Pinned)
                    .delete(&PINNED.to_string())
                    .expect("a delete");
            }),
        ),
        (
            "a rename",
            Box::new(|d| {
                schema::root_map(d, Root::Channel)
                    .insert("name", "plans")
                    .expect("a write");
            }),
        ),
        (
            "a topic and a category",
            Box::new(|d| {
                let channel = schema::root_map(d, Root::Channel);
                channel.insert("topic", "the offsite").expect("a write");
                let category = Id::<ambre_core::id::Category>::mint();
                channel
                    .insert("category_id", category.to_string())
                    .expect("a write");
            }),
        ),
    ];
    for (what, write) in honest {
        let payload = written(&doc, |d| write(d));
        assert_eq!(
            check_binary(&doc, Binary::Meta, &payload, signer(MALLORY)),
            Ok(()),
            "{what} was refused"
        );
    }
}

/// `MURMURE-876`: Alice and Mallory close the active
/// segment at once, each listing the successor the relay named. Each close
/// passes on a copy that holds the other already, whichever of the two
/// entries Loro places first, so every client keeps both.
#[test]
fn two_concurrent_closes_pass_in_either_order() {
    let (doc, _) = meta();
    let successor = Id::<Segment>::mint();
    let close = |d: &LoroDoc| {
        entry(d, 2)
            .insert(SegmentKey::State, SegmentState::Closing.as_str())
            .expect("a write");
        push_segment_entry(d, successor, NOW, SegmentState::Active).expect("a successor");
    };
    let by_alice = written_by(&doc, ALICE, close);
    let by_mallory = written_by(&doc, MALLORY, close);
    for (held, payload, by) in [
        (&by_alice, &by_mallory, MALLORY),
        (&by_mallory, &by_alice, ALICE),
    ] {
        let copy = doc.fork();
        copy.import(held.as_bytes()).expect("the first close");
        assert_eq!(
            check_binary(&copy, Binary::Meta, payload, signer(by)),
            Ok(()),
            "the close of {by:?} was refused"
        );
    }
}

/// `MURMURE-878`: a delta that waits on an operation the document lacks
/// names nothing yet, and is refused.
#[test]
fn a_delta_waiting_on_a_missing_operation_is_refused() {
    let (doc, _) = meta();
    let copy = LoroDoc::new();
    copy.import(&doc.export(ExportMode::all_updates()).expect("an export"))
        .expect("an import");
    copy.set_peer_id(MALLORY.get()).expect("a PeerID");
    schema::root_map(&copy, Root::Channel)
        .insert("name", "first")
        .expect("a write");
    copy.commit();
    let skipped = copy.oplog_vv();
    schema::root_map(&copy, Root::Channel)
        .insert("name", "second")
        .expect("a write");
    copy.commit();
    let payload = Payload::<DeltaBytes>::new(
        copy.export(ExportMode::updates(&skipped))
            .expect("an export"),
    );
    assert_eq!(
        check_binary(&doc, Binary::Meta, &payload, signer(MALLORY)),
        Err(Refusal::Waiting)
    );
}

/// `MURMURE-877`: a space delta that rewrites the header is refused, and so
/// is one that writes a root a space does not hold. The name and the
/// catalogue take their writes.
#[test]
fn a_hostile_space_delta_is_refused_and_a_catalogue_write_passes() {
    let doc = LoroDoc::new();
    doc.set_peer_id(ALICE.get()).expect("a PeerID");
    schema::write_space_header(&doc, Id::<Space>::mint(), NOW).expect("header");
    doc.commit();
    let header = written(&doc, |d| {
        schema::root_map(d, Root::Header)
            .insert("kind", "meta")
            .expect("a write");
    });
    assert_eq!(
        check_binary(&doc, Binary::Space, &header, signer(MALLORY)),
        Err(Refusal::ForeignRoot)
    );
    let foreign = written(&doc, |d| {
        d.get_map("emoji").insert("x", 1).expect("a write");
    });
    assert_eq!(
        check_binary(&doc, Binary::Space, &foreign, signer(MALLORY)),
        Err(Refusal::ForeignRoot)
    );
    for value in [LoroValue::from("today"), (-1_i64).into(), 1.5.into()] {
        let deleted = written(&doc, |d| {
            schema::root_map(d, Root::Catalogue)
                .ensure_mergeable_map(&Id::<Channel>::mint().to_string())
                .expect("an entry")
                .insert("deleted_at", value.clone())
                .expect("a write");
        });
        assert_eq!(
            check_binary(&doc, Binary::Space, &deleted, signer(MALLORY)),
            Err(Refusal::ForeignRoot),
            "a delete at {value:?}"
        );
    }
    let listed = written(&doc, |d| {
        let entry = schema::root_map(d, Root::Catalogue)
            .ensure_mergeable_map(&Id::<Channel>::mint().to_string())
            .expect("an entry");
        entry.insert("name", "general").expect("a write");
        entry.insert("deleted_at", 5_i64).expect("a write");
        schema::root_map(d, Root::Space)
            .insert("name", "team")
            .expect("a write");
    });
    assert_eq!(
        check_binary(&doc, Binary::Space, &listed, signer(MALLORY)),
        Ok(())
    );
}

/// `MURMURE-876`: once a fold erased the amendments of a final segment, a
/// later edit names another amendments document, and passes.
#[test]
fn amendments_after_a_fold_pass() {
    let (doc, _) = meta();
    entry(&doc, 0)
        .insert(SegmentKey::Folded, "amendments")
        .expect("a fold");
    doc.commit();
    let payload = written(&doc, |d| {
        entry(d, 0)
            .insert(SegmentKey::Amendments, "again")
            .expect("a write");
    });
    assert_eq!(
        check_binary(&doc, Binary::Meta, &payload, signer(MALLORY)),
        Ok(())
    );
}
